#!/usr/bin/env python3
"""End-to-end phone notifications and paired local controls with disposable state."""
import datetime
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import queue
import stat
import subprocess
import threading
import time
import unittest
from unittest.mock import patch

from cos_worker_lifecycle import Caller
import product_features as product
import provider_turns as turns


class Receiver(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.messages.put((self.path, self.headers.get("Authorization"), body))
        self.send_response(self.server.response)
        self.end_headers()

    def log_message(self, *_args):
        pass


class Notifications(unittest.TestCase):
    PATH = "/api/dashboard/notifications"
    TOKEN = "synthetic-notification-secret"
    CANARY = "sensitive-prompt-file-token-canary"

    def setUp(self):
        self.p = p = turns.ProviderTurns()
        p.setUp()
        self.addCleanup(p.doCleanups)
        self.f = f = p.f
        f.stop(p.proc)
        for client in f.doc["clients"]:
            client["tools"] += [
                "ask_user_to_run", "user_request_status", "session_finish",
                "goal_create", "goal_get", "goal_pause", "goal_resume", "goal_cancel",
                "goal_update", "goal_complete",
            ]
        f.write_config()
        self.start()
        receiver = ThreadingHTTPServer(("127.0.0.1", 0), Receiver)
        receiver.messages = queue.Queue()
        receiver.response = 204
        worker = threading.Thread(target=receiver.serve_forever, daemon=True)
        worker.start()
        self.addCleanup(worker.join, 2)
        self.addCleanup(receiver.server_close)
        self.addCleanup(receiver.shutdown)
        self.receiver = receiver
        self.server = f"http://127.0.0.1:{receiver.server_port}"

    def start(self, tz="UTC"):
        with patch.dict(os.environ, {"TZ": tz}):
            self.p.proc = self.f.start()
        self.headers = self.f.pair()

    def cli(self, *args, data=None, ok=True):
        ran = subprocess.run(
            [product.BIN, "notifications", *args, "--config", self.f.config],
            input=None if data is None else json.dumps(data), text=True, capture_output=True, timeout=10,
            env={**os.environ, "HOME":str(self.f.base)},
        )
        self.assertNotIn(self.TOKEN, ran.stdout + ran.stderr)
        self.assertEqual(ran.returncode == 0, ok, ran.stderr)
        if ok:
            return json.loads(ran.stdout)
        self.assertEqual(ran.stdout, "")
        return ran.stderr

    def api(self, data=None, headers=None, expect=200):
        status, _, raw = self.f.request(
            self.f.admin, "GET" if data is None else "POST", self.PATH, data,
            **(self.headers if headers is None else headers),
        )
        self.assertNotIn(self.TOKEN.encode(), raw)
        self.assertEqual(status, expect, raw)
        return json.loads(raw) if status == 200 else raw

    def action(self, action, **fields):
        return self.api({"action":action, "confirm":True, **fields})

    def configure(self, **fields):
        return self.action("configure", settings=fields)

    def enable(self, **settings):
        return self.configure(enabled=True, ntfy={"enabled":True, "server":self.server,
                              "topic":"veyl-fixture", "token":self.TOKEN}, **settings)

    def wait_for(self, status, count=None, failed=None):
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            row = self.api()["delivery"]
            if row["last_status"] == status and (count is None or row["sent"] == count) and (
                failed is None or row["failed"] == failed
            ):
                return row
            time.sleep(.025)
        self.fail(f"Missing delivery status {status}: {row}")

    def received(self, expected):
        path, authorization, body = self.receiver.messages.get(timeout=5)
        self.assertEqual((path, authorization), ("/", "Bearer " + self.TOKEN))
        self.assertEqual(body["topic"], "veyl-fixture")
        self.assertEqual(body["message"], expected)
        self.assertNotIn(str(self.f.workspace), json.dumps(body))
        self.assertNotIn(self.CANARY, json.dumps(body))
        self.assertNotIn(self.TOKEN, json.dumps(body))

    def caller(self, label):
        return Caller(self.p, hashlib.sha256(label.encode()).digest())

    def ask(self, caller, suffix):
        return caller.tool("ask_user_to_run", {
            "command": f"touch never-created-{suffix}",
            "purpose": str(self.f.workspace / f"{self.CANARY}-{suffix}"),
        })

    def test_cli_defaults_settings_private_and_http_token_refusal(self):
        defaults = self.cli("status")
        settings = defaults["settings"]
        view = self.api()
        for name in ("quiet_hours", "privacy_redaction"):
            self.assertEqual(view[name], view["settings"][name])
        self.assertIn("pending_human_requests", view)
        self.assertFalse(settings["enabled"])
        self.assertTrue(settings["privacy_redaction"])
        self.assertEqual(settings["quiet_hours"], {"enabled":False, "start":"22:00", "end":"07:00"})
        self.assertEqual(settings["ntfy"], {"enabled":False, "server":"", "topic":"", "has_token":False})
        self.assertFalse(settings["telegram"]["enabled"])
        self.assertEqual(settings["finished_after_minutes"], 5)
        for command in ("configure", "test", "remote"):
            self.assertIn("NOTIFICATIONS_CONFIRM_REQUIRED", self.cli(command, ok=False))
        invalid = {"ntfy":{"enabled":True, "server":"http://192.0.2.8", "topic":"x", "token":self.TOKEN}}
        self.assertIn("NOTIFICATIONS_TOKEN_REQUIRES_HTTPS",
                      self.cli("configure", "--confirm", data=invalid, ok=False))
        self.assertFalse(self.cli("status")["settings"]["ntfy"]["has_token"])
        self.cli("configure", "--confirm", data={
            "ntfy":{"enabled":True, "server":self.server, "topic":"veyl-fixture", "token":self.TOKEN}})
        self.assertTrue(self.cli("status")["settings"]["ntfy"]["has_token"])
        folder = self.f.config.with_name("." + self.f.config.name + ".notifications")
        self.assertEqual(stat.S_IMODE(folder.stat().st_mode), 0o700)
        self.assertEqual(stat.S_IMODE((folder / "notifications.json").stat().st_mode), 0o600)
        self.assertEqual(self.cli("test", "--confirm")["status"], "sent")
        self.received("Veyl notification delivery works.")
        self.assertEqual(self.action("test")["status"], "sent")
        self.received("Veyl notification delivery works.")
        self.assertNotIn(self.TOKEN, (self.f.base / "gateway.log").read_text())

    def test_guards_deny_and_goal_pause_resume_stop(self):
        self.api(headers={}, expect=401)
        csrf = {name: value for name, value in self.headers.items() if name != "X-CSRF-Token"}
        self.api(headers=csrf, expect=403)
        self.api({"action":"test","confirm":True}, headers=csrf, expect=403)
        self.api({"action":"test","confirm":True}, headers={**self.headers,
                 "Origin":f"http://127.0.0.1:{self.f.mcp}"}, expect=403)
        self.api({"action":"test","confirm":False}, expect=403)
        self.api({"action":"test","confirm":True}, headers={**self.headers,
                 "X-Forwarded-For":"127.0.0.1"}, expect=403)
        caller = self.caller("human")
        first = self.ask(caller, "www")
        rows = self.api()["pending_human_requests"]
        self.assertEqual([row["id"] for row in rows], [first["id"]])
        self.assertEqual(set(rows[0]), {"id", "client", "session_id", "state"})
        self.api({"action":"remote","command":"approve","request_id":first["id"],"confirm":True}, expect=409)
        self.api({"action":"deny","request_id":first["id"],"session_id":"0" * 64,"confirm":True}, expect=409)
        self.api({"action":"deny","request_id":first["id"],"confirm":False}, expect=403)
        denied = self.action("remote", command="deny", request_id=first["id"], session_id=rows[0]["session_id"])
        self.assertEqual((denied["state"], denied["executes"]), ("denied", False))
        self.assertEqual(self.api()["pending_human_requests"], [])
        self.assertEqual(caller.tool("user_request_status", {"id":first["id"]})["state"], "denied")
        self.assertFalse((self.f.workspace / "never-created-www").exists())
        second = self.ask(caller, "cli")
        self.assertEqual(self.cli("remote", "deny", second["id"], "--confirm")["state"], "denied")

        goal = json.loads(self.f.cli("goal", "create", "Test remote controls",
                                     "--client", "primary", "--criterion", "Test"))
        identity = {"goal_id":goal["id"]}
        self.api({"action":"pause","confirm":True,"revision":0,**identity}, expect=409)
        self.api({"action":"pause","revision":goal["revision"],**identity}, expect=403)
        paused = self.action("remote", command="pause", revision=goal["revision"], **identity)
        self.assertEqual(paused["state"], "paused")
        self.assertEqual(self.cli("remote", "status", goal["id"], "--confirm"), paused)
        resumed = self.action("resume", revision=paused["revision"], **identity)
        self.assertEqual(resumed["state"], "running")
        stopped = self.cli("remote", "stop", goal["id"], str(resumed["revision"]), "--confirm")
        self.assertEqual(stopped["state"], "cancelled")

    def test_real_delivery_privacy_cooldown_and_failed_delivery_retry(self):
        self.enable()
        caller = self.caller("same-session")
        self.receiver.response = 503
        self.ask(caller, "fail")
        self.received("A Veyl session needs your attention.")
        stats = self.wait_for("delivery_failed", count=0, failed=1)
        self.assertEqual(stats["sent_last_hour"], 0)
        self.receiver.response = 204
        self.ask(caller, "retry")
        self.received("A Veyl session needs your attention.")
        self.wait_for("sent", count=1, failed=1)
        self.ask(caller, "cooldown")
        self.wait_for("cooldown", count=1)
        self.assertTrue(self.receiver.messages.empty())

        short = self.caller("short")
        short.tool("session_finish", {"summary":str(self.f.workspace / self.CANARY)})
        self.wait_for("short_turn", count=1)
        self.configure(finished_after_minutes=0)
        done = self.caller("done")
        done.tool("session_finish", {"summary":str(self.f.workspace / self.CANARY)})
        self.received("A Veyl operation finished.")
        self.wait_for("sent", count=2)

    def test_provider_and_goal_failures_send_generic_notices(self):
        self.enable()
        caller = self.caller("failed-write")
        args = {"path":"a.txt", "content":self.CANARY, "overwrite":False}
        wire = self.p.message("write_file", args)
        proof = self.p.proof(wire, 1, binding=caller.binding, conversation=caller.conversation)
        result = self.p.send(wire, proof, caller.session)
        self.assertTrue(result["isError"], result)
        self.received("A Veyl operation failed.")
        self.wait_for("sent", count=1)
        goal = json.loads(self.f.cli("goal", "create", str(self.f.workspace / self.CANARY),
                                     "--client", "primary", "--criterion", "Test"))
        ran = subprocess.run(
            [product.BIN, "goal", "update", "--client", "primary", "--config", self.f.config],
            input=json.dumps({"goal_id":goal["id"], "revision":goal["revision"], "state":"failed"}),
            text=True, capture_output=True, timeout=8,
        )
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(json.loads(ran.stdout)["state"], "failed")
        self.received("A Veyl operation failed.")
        self.wait_for("sent", count=2)

    def test_overnight_quiet_hours_on_both_sides_of_midnight(self):
        self.enable(quiet_hours={"enabled":True, "start":"22:00", "end":"07:00"})
        for local_hour in (23, 2, 14):
            offset = (local_hour - datetime.datetime.now(datetime.timezone.utc).hour + 12) % 24 - 12
            tz = f"Etc/GMT{-offset:+d}" if offset else "UTC"
            self.f.stop(self.p.proc)
            self.start(tz)
            self.ask(self.caller(f"local-hour-{local_hour}"), f"hour-{local_hour}")
            if local_hour == 14:
                self.received("A Veyl session needs your attention.")
                self.wait_for("sent", count=1)
            else:
                self.wait_for("quiet_hours", count=0)
                self.assertTrue(self.receiver.messages.empty())

    def test_hourly_cap_is_shared_across_sessions_and_persists(self):
        self.enable()
        cap = self.api()["delivery"]["hourly_cap"]
        self.assertEqual(cap, 20)
        for i in range(cap):
            self.ask(self.caller(f"cap-{i}"), str(i))
            self.received("A Veyl session needs your attention.")
            self.wait_for("sent", count=i + 1)
        self.f.stop(self.p.proc)
        self.start()
        self.ask(self.caller("over-cap"), "over-cap")
        self.assertEqual(self.wait_for("hourly_cap", count=cap)["sent_last_hour"], cap)
        self.assertTrue(self.receiver.messages.empty())


if __name__ == "__main__":
    unittest.main(verbosity=2)
