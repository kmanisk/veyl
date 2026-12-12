#!/usr/bin/env python3
"""Signed MCP, native messaging, paired HTTP and owner OAuth event receipts."""
import hashlib
import http.client
import json
import struct
import subprocess
import sys
import unittest

import product_features as product
import provider_turns as provider
from dashboard_live_events import LiveEvents
from goal_browser_bridge import uid

# The existing OAuth fixture consumes its executable argument on import.
sys.argv.insert(1, str(product.BIN))
from global_authorization import GlobalAuthorization


def native(config, conversation, action, **fields):
    message = json.dumps(dict(action=action, conversation=conversation, **fields)).encode()
    process = subprocess.run(
        [product.BIN, "goal", "browser", "native", "--config", config],
        input=struct.pack("<I", len(message)) + message, capture_output=True, check=True, timeout=5,
    )
    size, = struct.unpack("<I", process.stdout[:4])
    assert size == len(process.stdout) - 4
    return json.loads(process.stdout[4:])


def goal_args(label):
    return {"description": "Private goal description", "request_id": label,
            "acceptance_criteria": [{"description": "Private acceptance criterion"}]}


class ChronologicalEvents(unittest.TestCase):
    frame = LiveEvents.frame
    until = LiveEvents.until

    def setUp(self):
        self.p = provider.ProviderTurns()
        self.p.setUp()
        self.addCleanup(self.p.doCleanups)
        self.f = self.p.f
        self.f.stop(self.p.proc)
        for client in self.f.doc["clients"]:
            client["tools"] += ["goal_create", "goal_get", "goal_checkpoint", "update_plan", "usage"]
        self.f.write_config()
        self.p.proc = self.f.start()
        self.p.session, self.p.binding = self.p.connect()
        self.goal = self.call("goal_create", goal_args("chronological-events"))
        self.path = "/api/dashboard/goal-session/events?goal_id=" + self.goal["id"]
        self.headers = self.f.pair()
        self.conversation = uid()

    def call(self, tool, args):
        reply = self.f.call(tool, args, self.p.session)
        self.assertFalse(reply["isError"], reply)
        return json.loads(reply["content"][0]["text"])

    def page(self, suffix="", *, path=None, headers=None, expected=200):
        status, _, raw = self.f.request(self.f.admin, "GET", (path or self.path) + suffix,
                                       **(self.headers if headers is None else headers))
        self.assertEqual(status, expected, raw)
        return json.loads(raw) if status == 200 else None

    def signed(self, tool, arguments):
        p = self.p
        p.number += 1
        body = p.message(tool, arguments, p.number)
        proof = p.proof(body, p.number, conversation=hashlib.sha256(self.conversation.encode()).digest())
        result = p.send(body, proof)
        self.assertFalse(result["isError"], result)
        return result

    def stream(self, cursor):
        conn = http.client.HTTPConnection("127.0.0.1", self.f.admin, timeout=8)
        self.addCleanup(conn.close)
        conn.request("GET", self.path + "&after=0&limit=2",
                     headers=self.headers | {"Accept": "text/event-stream", "Last-Event-ID": cursor})
        response = conn.getresponse()
        self.addCleanup(response.close)
        self.assertEqual(response.status, 200)
        self.assertEqual(response.headers["Content-Type"], "text/event-stream; charset=utf-8")
        self.assertEqual(response.headers["Cache-Control"], "no-store")
        return conn, response

    def test_order_redaction_pagination_and_live_resume(self):
        checkpoint = {"completed_work": "Private handoff path /private/handoff.txt",
                      "outstanding_work": "Review", "test_results": "Observed", "next_action": "Review"}
        self.call("goal_checkpoint", {"goal_id": self.goal["id"], "revision": self.goal["revision"],
                                     "handoff": checkpoint})
        enrollment = json.loads(self.f.cli("goal", "browser", "arm", self.goal["id"], self.conversation,
                                           "--turns", "2", "--seconds", "600", "--confirm"))
        self.assertEqual(enrollment["status"], "armed")
        config = self.f.config
        self.assertEqual(native(config, self.conversation, "pause")["status"], "paused")
        turn = {"turn_key": uid(), "user_text": "Please summarize the build.",
                "assistant_text": "Build passed. /private/browser-report.txt token=sk-fixture-hidden"}
        self.assertTrue(native(config, self.conversation, "capture_transcript", turn=turn)["saved"])
        self.assertTrue(native(config, self.conversation, "capture_transcript", turn=turn)["duplicate"])

        target = "private-read-token.txt"
        (self.f.workspace / target).write_text("RAW_READ_RESULT_CANARY")
        self.signed("update_plan", {"plan": [{"step": "PLAN_SECRET_CANARY", "status": "in_progress"}]})
        self.signed("read_file", {"path": target})
        self.f.call("read_file", {"path": target}, self.p.session)  # unsigned
        view = self.page()
        rows = view["events"]
        self.assertEqual([r["kind"] for r in rows], [
            "goal_created", "checkpoint", "visible_turn", "tool_call", "tool_result",
            "tool_call", "tool_result",
        ])
        self.assertEqual([int(r["sequence"]) for r in rows], list(range(1, 8)))
        self.assertEqual([r["at"] for r in rows], sorted(r["at"] for r in rows))
        self.assertEqual(rows[2]["user_text"], turn["user_text"])
        self.assertEqual(rows[2]["assistant_text"], "[redacted]")
        for call, result, name in [(rows[3], rows[4], "update_plan"), (rows[5], rows[6], "read_file")]:
            self.assertEqual((call["tool"], result["tool"]), (name, name))
            self.assertEqual(result["call_sequence"], call["sequence"])
            self.assertEqual(result["status"], "success")
        for sensitive in ("PLAN_SECRET_CANARY", "RAW_READ_RESULT_CANARY", target, "/private/",
                          "sk-fixture-hidden", self.conversation, "Private goal description"):
            self.assertNotIn(sensitive, json.dumps(view))
        first = self.page("&limit=2")
        self.assertTrue(first["has_more"])
        self.assertEqual(first["events"], rows[:2])
        second = self.page("&after=" + first["next_after"] + "&kinds=tool_result")
        self.assertEqual(second["events"], [rows[4], rows[6]])
        self.assertFalse(second["has_more"])
        self.assertEqual(second["next_after"], view["next_after"])

        conn, stream = self.stream(rows[4]["sequence"])
        self.assertEqual(self.until(stream, "tool_call")["data"], rows[5])
        last = self.until(stream, "tool_result")
        self.assertEqual(last["data"], rows[6])
        stream.close()
        conn.close()
        _, resumed = self.stream(last["id"])
        self.signed("read_file", {"path": target})
        live = self.until(resumed, "tool_call")
        self.assertEqual(int(live["id"]), int(last["id"]) + 1)
        self.assertEqual(self.until(resumed, "tool_result")["data"]["call_sequence"], live["id"])

        # Clearing the separate transcript also removes its text from replay.
        transcript = "/api/dashboard/goal-session/transcript?goal_id=" + self.goal["id"]
        status, _, _ = self.f.request(self.f.admin, "POST", transcript,
            {"confirm": True, "sequence": "1"}, **self.headers)
        self.assertEqual(status, 200)
        self.assertNotIn("visible_turn", [row["kind"] for row in self.page()["events"]])

    def test_negative_local_admission(self):
        self.page(headers={}, expected=401)
        self.page(headers={"Authorization": "Bearer " + product.OTHER_TOKEN}, expected=401)
        self.page(headers=self.headers | {"X-CSRF-Token": "invalid"}, expected=403)
        self.page(headers=self.headers | {"Origin": "https://foreign.example"}, expected=403)
        self.page(headers=self.headers | {"X-Forwarded-For": "127.0.0.1"}, expected=403)
        self.page(path=self.path.split("?")[0], expected=400)
        self.page(path=self.path.split("=")[0] + "=broken", expected=400)
        self.page(path=self.path.split("=")[0] + "=" + "e" * 32, expected=404)
        for ending in ("&unknown=x", "&limit=0", "&limit=101", "&after=-1",
                       "&after=01", "&kinds=unknown", "&goal_id=" + self.goal["id"]):
            with self.subTest(ending=ending):
                self.page(ending, expected=400)


class OAuthChronologicalEvents(GlobalAuthorization):
    def test_owner_feed_and_foreign_family_denial(self):
        self.prep(initial_mode="standard", workspace_jobs=True)
        _, owner = self.pair("chronological owner")
        _, other = self.pair("chronological foreign")
        token = owner["access_token"]
        session = self.session(token)
        goal = self.tool_json(token, session, "goal_create", goal_args("oauth-chronology"))
        path = f"/api/oauth/goals/{goal['id']}/events"
        owner_headers = {"Authorization": "Bearer " + token}
        self.assertEqual(self.request("GET", path)[0], 401)
        self.assertEqual(self.request("GET", path, headers={
            "Authorization": "Bearer " + other["access_token"],
        })[0], 404)
        code, _, raw = self.request("GET", path + "?limit=1", headers=owner_headers)
        self.assertEqual(code, 200, raw)
        event, = json.loads(raw)["events"]
        self.assertEqual(event["kind"], "goal_created")
        self.assertNotIn("Private goal", raw.decode())
        self.assertEqual(self.request("GET", path + "?goal_id=" + goal["id"], headers=owner_headers)[0], 400)
        self.assertEqual(self.request("GET", path, headers=owner_headers | {"X-CSRF-Token": "wrong"})[0], 403)
        self.assertEqual(self.request("GET", path, headers=owner_headers | {"Origin": "https://foreign.example"})[0], 403)


if __name__ == "__main__":
    unittest.main(defaultTest=["ChronologicalEvents",
        "OAuthChronologicalEvents.test_owner_feed_and_foreign_family_denial"], verbosity=2)
