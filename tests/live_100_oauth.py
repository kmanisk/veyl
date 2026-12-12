#!/usr/bin/env python3
"""Managed OAuth loopback ingress with real PKCE, MCP dispatch and jobs."""
import hashlib
import json
import http.client
import os
import signal
import socket
from pathlib import Path
import time
import unittest

import oauth_scoped_parity


class LiveClosure(unittest.TestCase):
    def setUp(self):
        self.fixture = oauth_scoped_parity.ScopedParity()
        self.addCleanup(self.fixture.doCleanups)
        self.fixture.setUp()
        crash = os.environ.get("VEYL_TIMESHIFT_CRASH") == "1" and self._testMethodName == "test_archive_sigkill_recovery"
        if crash:
            self.fixture.env["VEYL_TEST_TIMESHIFT_ARCHIVE"] = "after_rename"
        self.fixture.prep(initial_mode="yolo", workspace_jobs=True)
        self.addCleanup(self.stop_fixture)
        self.client, token = self.fixture.pair("isolated live closure")
        self.refresh_token = token["refresh_token"]
        self.access = token["access_token"]
        self.session = self.fixture.session(self.access)
        self.assertEqual(Path(f"/proc/{self.fixture.process.pid}/exe").resolve(),
                         Path(self.fixture.BIN).resolve())

    def stop_fixture(self):
        if self.fixture.process.poll() is None:
            self.fixture.run_cli("down")
            self.fixture.process.wait(timeout=8)

    def call(self, name, args):
        return self.fixture.call(self.access, self.session, name, args)

    def ok(self, name, args):
        value = self.call(name, args)
        self.assertFalse(value["isError"], value)
        return json.loads(value["content"][0]["text"])

    def schema(self, name):
        from global_authorization import c
        status, _, reply = self.fixture.rpc(self.fixture.mcp, c.HOST, self.access,
                                            "tools/list", session=self.session)
        self.assertEqual(status, 200)
        return next(tool for tool in reply["result"]["tools"] if tool["name"] == name)

    def test_task_bounds_and_durable_lifecycle(self):
        props = self.schema("task_run")["inputSchema"]["properties"]
        rejected = self.call("task_run", {"argv": ["/usr/bin/true"], "wait_seconds": 5})
        self.assertTrue(rejected["isError"], rejected)
        self.assertEqual(props["wait_seconds"]["maximum"], 2, props["wait_seconds"])
        self.assertEqual(props["wait_seconds"]["default"], 2)
        for field in ("cpu_percent", "memory_bytes", "max_output_bytes", "timeout_seconds"):
            rejected = self.call("task_run", {"argv":["/usr/bin/true"], field:props[field]["maximum"] + 1})
            self.assertTrue(rejected["isError"], (field, rejected))
        args = {"argv": ["/usr/bin/printf", "live-closure"], "timeout_seconds": 5,
                "request_id": "task-default-wait"}
        result = self.ok("task_run", args)
        self.assertEqual(result["exit_code"], 0)
        replay = self.ok("task_run", args)
        self.assertEqual(replay["job_id"], result["job_id"])
        self.assertTrue(replay["idempotent_replay"])
        job = self.ok("task_run", {"argv": ["/usr/bin/sleep", "15"], "wait_seconds": 0})
        self.ok("job_cancel", {"job_id": job["job_id"]})
        for _ in range(120):
            state = self.ok("job_status", {"job_id": job["job_id"]})["state"]
            if state == "canceled":
                break
            time.sleep(.05)
        self.assertEqual(state, "canceled")

    def test_checkpoint_omitted_arrays(self):
        goal = self.ok("goal_create", {"description": "isolated live goal", "request_id": "live-goal",
                                      "acceptance_criteria": [{"description": "Save handoff"}]})
        handoff = {"completed_work": "done", "outstanding_work": "recheck",
                   "test_results": "passed", "next_action": "verify"}
        saved = self.ok("goal_checkpoint", {"goal_id": goal["id"], "revision": goal["revision"],
                                          "handoff": handoff})
        self.assertEqual({k: saved["checkpoints"][-1]["handoff"][k] for k in ("files", "commits", "jobs")},
                         {"files": [], "commits": [], "jobs": []})
        nullable = dict(handoff, commits=None, files=None, jobs=None)
        saved = self.ok("goal_checkpoint", {"goal_id": goal["id"], "revision": saved["revision"],
                                          "handoff": nullable})
        self.assertEqual(saved["checkpoints"][-1]["handoff"]["jobs"], [])
        malformed = self.call("goal_checkpoint", {"goal_id": goal["id"], "revision": saved["revision"],
                                                   "handoff": dict(handoff, commits="wrong")})
        self.assertTrue(malformed["isError"])

    def test_archive_at_capacity_then_restore_and_undo(self):
        path = "retention.txt"
        for i in range(16):
            self.ok("write_file", {"path": path, "content": f"v{i}\n", "overwrite": i > 0})
        args = {"path": path, "action": "list"}
        old = self.ok("rewind", args)
        self.assertEqual(old["retained"], 16)
        expected = next(item for item in old["checkpoints"]
                        if item["before_sha256"] == hashlib.sha256(b"v0\n").hexdigest())
        archive = {"path": path, "checkpoint": expected["checkpoint"], "confirm": True,
                   "archive": True}
        self.assertTrue(self.call("rewind_clear", dict(archive, confirm=False))["isError"])
        inventory = self.ok("rewind", {"path": path, "action": "inventory"})
        self.assertEqual(inventory["retained"], 16)
        self.assertTrue(any(item["checkpoint"] == expected["checkpoint"] and
                            item["path"].endswith("/retention.txt") for item in inventory["checkpoints"]))
        self.ok("write_file", {"path": path, "content": "full\n", "overwrite": True})
        after_rollover=self.ok("rewind",args)
        self.assertEqual(after_rollover["retained"],16)
        self.assertEqual(after_rollover["archived"],1)
        self.ok("rewind_clear", archive)
        self.ok("rewind_clear", archive)  # Idempotent under lost responses.
        preview = self.ok("rewind", dict(args, action="preview", checkpoint=expected["checkpoint"]))
        self.assertEqual(preview["before"], "v0\n")
        self.assertTrue(preview["restorable"])
        self.ok("rewind_restore", {"path": path, "checkpoint": preview["checkpoint"],
                                  "current_checkpoint": preview["current_checkpoint"], "confirm": True})
        redo = self.ok("rewind", args)
        self.assertEqual(redo["retained"], 16)
        self.assertEqual(redo["archived"], 2)
        new = next(i["checkpoint"] for i in redo["checkpoints"]
                   if i["after_sha256"] == hashlib.sha256(b"v0\n").hexdigest() and not i["created_file"])
        second = next(i["checkpoint"] for i in redo["checkpoints"]
                      if i["before_sha256"] == hashlib.sha256(b"v1\n").hexdigest())
        self.ok("rewind_clear", dict(archive, checkpoint=second))
        self.ok("rewind_restore", {"path": path, "checkpoint": new, "confirm": True})
        self.assertEqual((self.fixture.workspace / path).read_bytes(), b"full\n")
        for name, data in [
            ("edit_file", {"target":"full", "replacement":"single"}),
            ("edit_file", {"edits":[{"old_text":"single","new_text":"middle"},
                                   {"old_text":"middle","new_text":"batch"}]}),
            ("apply_patch", {"expected_sha256":hashlib.sha256(b"batch\n").hexdigest(),
                             "old":"batch","new":"patched"}),
        ]:
            current = self.ok("rewind", args)
            owned = next(i["checkpoint"] for i in current["checkpoints"] if not i.get("archived"))
            self.ok("rewind_clear", dict(archive, checkpoint=owned))
            self.ok(name, dict(data, path=path))
        self.assertEqual((self.fixture.workspace / path).read_bytes(), b"patched\n")
        self.fixture.run_cli("audit", "verify", "--config", str(self.fixture.cfg))


    @unittest.skipUnless(os.environ.get("VEYL_TIMESHIFT_CRASH") == "1", "requires test hooks")
    def test_archive_sigkill_recovery(self):
        path = "crash.txt"
        self.ok("write_file", {"path":path,"content":"before","overwrite":False})
        self.ok("edit_file", {"path":path,"target":"before","replacement":"after"})
        args = {"path":path,"action":"list"}
        history = self.ok("rewind", args)
        entry = next(row for row in history["checkpoints"] if not row["created_file"])
        payload = {"path":path,"checkpoint":entry["checkpoint"],"confirm":True,"archive":True}
        with self.assertRaises((http.client.RemoteDisconnected, ConnectionResetError)):
            self.call("rewind_clear", payload)
        self.assertEqual(self.fixture.process.wait(timeout=8), -signal.SIGKILL)
        self.fixture.env.pop("VEYL_TEST_TIMESHIFT_ARCHIVE")
        port = int(self.fixture.serve_args[-1].rsplit(":", 1)[1])
        deadline = time.monotonic() + 5
        while True:
            with socket.socket() as probe:
                probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                try:
                    probe.bind(("127.0.0.1", port))
                    break
                except OSError:
                    if time.monotonic() >= deadline:
                        self.fail("Disposable live route guard retained the old listener")
            time.sleep(.025)
        self.fixture.restart(serve=True)
        self.access = self.fixture.refresh(self.client, self.refresh_token)["access_token"]
        self.session = self.fixture.session(self.access)
        after = self.ok("rewind", args)
        self.assertEqual(after["retained"] + after["archived"], 2)
        self.assertEqual(self.ok("rewind_clear", payload)["archived"], entry["checkpoint"])
        self.assertEqual(self.ok("rewind", dict(args, action="preview", checkpoint=entry["checkpoint"]))["before"],"before")
        self.fixture.run_cli("audit", "verify", "--config", str(self.fixture.cfg))


if __name__ == "__main__":
    unittest.main(verbosity=2)
