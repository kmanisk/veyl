#!/usr/bin/env python3
"""Crash after durable proof publication; never release unrelated pending pins."""
import hashlib
import http.client
import json
import os
from pathlib import Path
import signal
import subprocess
import time
import unittest
from unittest.mock import patch

import product_features as product
import durable_goals as durable
import scoped_orchestration as scoped


def receipt(f, jid):
    return f.base / "jobs" / jid / "receipt.json"


def pending(path):
    return json.loads(path.read_bytes()).get("goal_pending", False)


def terminal(call, jid):
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        status = call(jid)
        if status["state"] not in ("starting", "queued", "running"):
            return status
        time.sleep(.05)
    raise AssertionError("job did not finish")


class WorkerPin(scoped.ScopedWorkers):
    def test_publication_crash_reconciles_only_exact_proof(self):
        with patch.dict(os.environ, {"VEYL_TEST_SCOPED_PIN_CRASH": "worker"}):
            f, tokens, sessions, call, gid, claims = self.prepare_workers()
        ids = [call(i, "worker_inbox", claims[i])["job_id"] for i in range(2)]
        for i, jid in enumerate(ids):
            s = terminal(lambda j: call(i, "job_status", {"job_id": j}), jid)
            self.assertEqual(s["state"], "completed", s)
            self.assertTrue(s["worktree_cleaned"])
            self.assertTrue(pending(receipt(f, jid)))
        ack = dict(claims[0], action="ack", result="verified")
        with self.assertRaises((http.client.RemoteDisconnected, ConnectionResetError, BrokenPipeError)):
            call(0, "worker_inbox", ack)
        self.assertEqual(self.gateway.wait(timeout=5), -signal.SIGKILL)
        registry = f.base / ".clients.json.goals" / "goals.json"
        original = registry.read_bytes()
        doc = json.loads(original)
        proof = doc["goals"][gid]["workers"]["offers"][0]["proof"]
        self.assertEqual(proof["job_id"], ids[0])
        self.assertEqual(proof["receipt_sha256"], hashlib.sha256(receipt(f, ids[0]).read_bytes()).hexdigest())
        self.assertTrue(pending(receipt(f, ids[0])))
        # Bad proof must retain the pin, even during startup.
        proof["receipt_sha256"] = "0"*64
        registry.write_text(json.dumps(doc, sort_keys=True, separators=(",", ":")))
        self.gateway = f.start()
        self.assertTrue(pending(receipt(f, ids[0])))
        f.stop(self.gateway)
        registry.write_bytes(original)
        self.gateway = f.start()
        self.session = f.connect()
        sessions[:] = [f.connect(t) for t in tokens]
        self.assertFalse(pending(receipt(f, ids[0])))
        self.assertTrue(pending(receipt(f, ids[1])))
        before = receipt(f, ids[0]).read_bytes()
        self.assertEqual(call(0, "worker_inbox", ack)["proof"]["job_id"], ids[0])
        self.assertEqual(receipt(f, ids[0]).read_bytes(), before)
        self.assertEqual(call(1, "worker_inbox", dict(claims[1], action="ack", result="verified"))["proof"]["job_id"], ids[1])
        self.assertFalse(pending(receipt(f, ids[1])))
        self.assertEqual(len(list((f.base/"jobs").glob("*/receipt.json"))), 2)
        self.assertEqual((f.workspace/"worker.txt").read_text(), "original")


class ReviewPin(durable.DurableGoals):
    def test_review_publication_crash_reconciles(self):
        f=self.f
        f.stop(self.gateway)
        config=json.loads(f.config.read_text())
        config["clients"][1]["tools"]=["review_run","job_wait","job_logs","job_status","list_jobs"]
        config["job_profiles"]["check"]={"executable":"/usr/bin/cat","args":["expected.txt"],"timeout_seconds":4}
        f.config.write_text(json.dumps(config))
        (f.workspace/"expected.txt").write_text("verified\\n".replace("\\n","\n"))
        for args in (["init","-q"],["add","expected.txt"],["-c","user.name=Fixture","-c","user.email=fixture@example.invalid","commit","-qm","fixture"]):
            subprocess.run(["git","-C",str(f.workspace),*args],check=True,timeout=5)
        self.gateway=f.start()
        self.session=f.connect()
        self.other=f.connect(product.OTHER_TOKEN)
        goal=self.call("goal_create",{"request_id":"review-pin-crash","description":"Verify recovery","require_review":True,
            "acceptance_criteria":[{"description":"Evidence","evidence":"reported"}]})
        gid=goal["id"]
        def review(*args, crash=False):
            env=dict(os.environ)
            if crash: env["VEYL_TEST_SCOPED_PIN_CRASH"]="review"
            r=subprocess.run([product.BIN,"goal","review",*map(str,args),"--confirm-review","--config",f.config],
                env=env,capture_output=True,text=True,timeout=15)
            if crash:
                self.assertEqual(r.returncode,-signal.SIGKILL,r.stderr)
                return
            self.assertEqual(r.returncode,0,r.stderr)
            return json.loads(r.stdout)
        plan=review("prepare",gid,goal["revision"],"secondary","check",hashlib.sha256(b"verified\n").hexdigest())
        job=self.call("review_run",{"goal_id":gid,"request_id":plan["review"]["request_id"]},other=True)["job_id"]
        self.assertEqual(terminal(lambda j:self.call("job_status",{"job_id":j},other=True),job)["state"],"completed")
        rev=self.call("goal_get",{"goal_id":gid})["revision"]
        review("accept",gid,rev,crash=True)
        accepted=self.call("goal_get",{"goal_id":gid})
        self.assertEqual(accepted["state"],"completed")
        self.assertEqual(accepted["review"]["proof"]["job_id"],job)
        self.assertTrue(pending(receipt(f,job)))
        f.stop(self.gateway)
        self.gateway=f.start()
        self.session=f.connect()
        self.assertFalse(pending(receipt(f,job)))
        self.assertEqual(self.call("goal_get",{"goal_id":gid}),accepted)
        before=receipt(f,job).read_bytes()
        f.stop(self.gateway)
        self.gateway=f.start()
        self.assertEqual(receipt(f,job).read_bytes(),before)


if __name__=="__main__":
    if os.environ.get("VEYL_CONTINUATION_CRASH_TEST") != "1":
        raise SystemExit("Dedicated test-hooks binary required")
    suite=unittest.TestSuite([WorkerPin("test_publication_crash_reconciles_only_exact_proof"),
                             ReviewPin("test_review_publication_crash_reconciles")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
