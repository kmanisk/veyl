#!/usr/bin/env python3
"""Signed runtime worker families and native companion receipts."""
import hashlib
import json
import struct
import subprocess
import unittest

import cos_sessions
import product_features as product
import provider_turns as turns


class Caller:
    def __init__(self, fixture, conversation, token=product.TOKEN):
        self.fixture = fixture
        self.token, self.conversation = token, conversation
        self.session, self.binding = fixture.connect(token)
        self.number = 0

    def call(self, action, *, turn=1, error=None, **args):
        return self.tool("agents", {"action": action, **args}, turn=turn, error=error)

    def tool(self, name, args, *, turn=1, error=None):
        p = self.fixture
        number = self.number + 1
        wire = p.message(name, args, number)
        proof = p.proof(wire, number, turn, binding=self.binding, conversation=self.conversation)
        result = p.send(wire, proof, self.session, self.token)
        if error:
            p.denied(result, error)
            return None
        p.assertFalse(result["isError"], result)
        self.number = number
        return json.loads(result["content"][0]["text"])


class WorkerLifecycle(unittest.TestCase):
    def setUp(self):
        fixture = cos_sessions.Sessions()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.f, self.p = fixture.f, fixture.p
        self.prime = Caller(self.p, turns.CONVERSATION)
        self.p.proc = fixture.p.proc

    def native(self, action, **fields):
        data = json.dumps({"action": action, **fields}).encode()
        process = subprocess.run(
            [product.BIN, "goal", "browser", "native", "--config", self.f.config],
            input=struct.pack("<I", len(data)) + data, capture_output=True, timeout=5,
        )
        self.assertEqual(process.returncode, 0, process.stderr)
        (size,) = struct.unpack("<I", process.stdout[:4])
        self.assertEqual(size, len(process.stdout) - 4)
        return json.loads(process.stdout[4:])

    def operator(self, *args, ok=True):
        process = subprocess.run(
            [product.BIN, "provider-sessions", *args, "--config", self.f.config],
            capture_output=True, text=True, timeout=4,
        )
        self.assertEqual(process.returncode == 0, ok, process.stderr)
        return json.loads(process.stdout) if ok else process.stderr

    def boot(self, ticket, destination, *, wake=False):
        prepared = self.native("prepared")["worker_entries"]
        self.assertIn(ticket, [worker["ticket"] for worker in prepared])
        claim = self.native("launch", conversation=ticket)
        self.assertEqual(claim["kind"], "worker")
        self.assertEqual(claim["destination"], destination if wake else None)
        self.assertRegex(claim["id"], r"^[a-f0-9]{32}$")
        self.assertTrue(claim["prompt"].endswith(claim["id"] + "."))
        self.assertFalse(self.native("bootstrap_check", conversation=ticket, id="0" * 32)["ok"])
        self.assertEqual(self.native("bootstrap_check", conversation=ticket, id=claim["id"])["status"], "authorized")
        self.assertFalse(self.native("bootstrap_check", conversation=ticket, id=claim["id"])["ok"])
        user = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"
        ack = dict(conversation=ticket, id=claim["id"], destination=destination, user=user)
        self.assertEqual(self.native("bootstrap_ack", **ack)["status"], "acknowledged")
        self.assertEqual(self.native("bootstrap_ack", **ack)["status"], "acknowledged")
        return claim

    def test_spawn_slots_finish_and_same_conversation_wake(self):
        prime = self.prime
        for invalid in ({"task": "task", "model": "path/not-a-slug"}, {"task": "task", "reasoning_effort": "fast"}):
            prime.call("spawn", workers=[invalid], error="CONTINUATION_INVALID_ARGUMENTS")
        prime.call("spawn", workers=[{"task": "task"}] * 9, error="CONTINUATION_INVALID_ARGUMENTS")
        spawned = prime.call("spawn", context="Shared brief", workers=[
            {"label":"First", "task":"Inspection", "model":"gpt-5.5", "reasoning_effort":"high"},
            {"label":"Second", "task":"Verification"},
        ])
        repeated = prime.call("spawn", context="Shared brief", workers=[
            {"label":"First", "task":"Inspection", "model":"gpt-5.5", "reasoning_effort":"high"},
            {"label":"Second", "task":"Verification"},
        ])
        self.assertEqual(repeated["workers"], spawned["workers"])
        run = spawned["run_id"]
        workers = spawned["workers"]
        args = ["set-max-workers", "--run-id", run]
        for invalid in ("0", "9", "1"):
            self.operator(*args, "--limit", invalid, "--confirm", ok=False)
        self.assertEqual(self.operator(*args, "--limit", "2", "--confirm")["free_worker_slots"], 0)
        prime.call("spawn", run_id=run, workers=[{"task": "full"}], error="PROVIDER_SESSION_CAPACITY")
        self.assertEqual(self.operator("runs")["runs"][0]["run_id"], run)

        destination = "12345678-1234-4234-8234-123456789abc"
        first = workers[0]
        claim = self.boot(first["launch_ticket"], destination)
        self.assertIn("Shared brief", claim["prompt"])
        self.assertEqual((claim["model"], claim["reasoning_effort"]), ("gpt-5.5", "high"))
        worker = Caller(self.p, hashlib.sha256(destination.encode()).digest())
        self.assertEqual(worker.call("status")["self"], first["id"])
        worker.tool(turns.TOOL, {"action":"compact_session", "brief":"x" * 220, "confirm":True}, error="SESSION_ACCESS_DENIED")
        report = worker.call("finish", result="Inspection report")
        self.assertEqual((report["state"], report["free_worker_slots"]), ("sleeping", 1))
        self.assertTrue(worker.call("finish", result="Do not deliver twice")["repeat"])
        self.assertEqual([row["text"] for row in prime.call("status")["inbox"]], ["Inspection report"])
        self.assertNotIn("inbox", prime.call("status"))

        prime.call("message", messages=[{"to": first["id"], "text":"not published"},
            {"to": "unknown", "text":"invalid target"}], error="CONTINUATION_INVALID_ARGUMENTS")
        self.assertEqual(prime.call("status")["agents"][1]["state"], "sleeping")
        wake = prime.call("message", messages=[{"to": first["id"], "text":"second task"},
            {"to":first["id"], "text":"another message"}, {"to":workers[1]["id"], "text":"parallel work"}])
        self.assertEqual(wake["waking"], [first["id"]])
        self.assertEqual(wake["free_worker_slots"], 0)
        worker.call("finish", result="Stale previous turn", error="CONTINUATION_PENDING")
        pending = next(row for row in self.native("prepared")["worker_entries"] if row["wake"])
        self.assertIn("second task", self.boot(pending["ticket"], destination, wake=True)["prompt"])
        inbox = worker.call("status", turn=2)["inbox"]
        self.assertEqual([row["text"] for row in inbox], ["second task", "another message"])

        recorded = self.operator("record-context", "--run-id", run, "--worker", first["id"],
                                 "--tokens", "400000", "--confirm")
        self.assertEqual((recorded["context_tokens"], recorded["state"]), (400000, "active"))
        final = worker.call("finish", turn=2, result="Ceiling report")
        self.assertEqual((final["state"], final["revivable"]), ("finished", False))
        prime.call("message", to=first["id"], text="never respawn", error="SESSION_FINISHED")
        self.assertEqual([row["text"] for row in prime.call("status")["inbox"]], ["Ceiling report"])
        self.assertFalse(any(row["worker_id"] == first["id"] for row in self.native("prepared")["worker_entries"]))

    def test_native_bootstrap_accepts_maximum_unicode_brief(self):
        spawned = self.prime.call("spawn", context="日" * 4000, workers=[{"task":"本" * 4000}])
        claim = self.boot(spawned["workers"][0]["launch_ticket"],
                          "44444444-4444-4444-8444-444444444444")
        self.assertIn("日" * 4000, claim["prompt"])
        self.assertIn("本" * 4000, claim["prompt"])

    def test_foreign_callers_and_prime_only_cross_run_message(self):
        prime = self.prime
        original = prime.call("spawn", workers=[{"task":"Review"}])
        run = original["run_id"]
        first = original["workers"][0]
        destination = "22222222-2222-4222-8222-222222222222"
        self.boot(first["launch_ticket"], destination)
        foreign = Caller(self.p, hashlib.sha256(destination.encode()).digest(), product.OTHER_TOKEN)
        for action, fields in [
            ("status", {}), ("message", {"to": first["id"], "text":"foreign"}),
            ("finish", {"result":"foreign"}), ("spawn", {"workers":[{"task":"foreign"}]}),
        ]:
            foreign.call(action, run_id=run, error="SESSION_ACCESS_DENIED", **fields)
        foreign_conv = Caller(self.p, hashlib.sha256(b"new-prime").digest())
        foreign_conv.call("status", run_id=run, error="SESSION_ACCESS_DENIED")
        second = foreign_conv.call("spawn", workers=[{"task":"Second family"}])["run_id"]
        foreign_run = foreign.call("spawn", workers=[{"task":"Foreign family"}])["run_id"]
        worker = Caller(self.p, hashlib.sha256(destination.encode()).digest())
        worker.call("message", target_run_id=second, text="workers cannot cross", error="SESSION_ACCESS_DENIED")
        prime.call("message", target_run_id=foreign_run, text="wrong client", error="SESSION_ACCESS_DENIED")
        prime.call("message", target_run_id=second, text="authorized prime handoff")
        inbox = foreign_conv.call("status")["inbox"]
        self.assertEqual([(row["from_run_id"], row["text"]) for row in inbox],
                         [(run, "authorized prime handoff")])
        self.assertEqual(prime.call("status")["agents"][1]["state"], "active")


if __name__ == "__main__":
    unittest.main(verbosity=2)
