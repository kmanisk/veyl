#!/usr/bin/env python3
"""Verify TimeShift pending-stage protection and automatic-rollover SIGKILL via test-hooks."""
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import threading
import time
import unittest

SOURCE_TESTS = Path(__file__).resolve().parent / "tests"
sys.path.insert(0, str(SOURCE_TESTS))

import product_features as pf
import upstream_workspace_jobs as uwj


class TimeShiftHooksChecks(unittest.TestCase):
    def _start_with_env(self, f, extra_env, log_name="hook-gateway.log"):
        env = dict(os.environ, HOME=str(f.base), VEYL_TEST_TOKEN_CANARY="SYNTHETIC_NO_LEAK", **extra_env)
        log = (f.base / log_name).open("wb")
        self.addCleanup(log.close)
        proc = subprocess.Popen([os.environ["MCP_GATEWAY_BIN"], "http", "--listen", "127.0.0.1:0", "--config", str(f.config)],
                                env=env, stderr=log, stdout=subprocess.DEVNULL)
        self.addCleanup(f.stop, proc)
        for _ in range(200):
            trace = (f.base / log_name).read_text(errors="replace")
            admin = re.search(r"ADMIN_HTTP_LISTEN=127\.0\.0\.1:(\d+)", trace)
            mcp = re.search(r"MCP_HTTP_LISTEN=127\.0\.0\.1:(\d+)", trace)
            if admin and mcp:
                f.admin, f.mcp = int(admin[1]), int(mcp[1])
                return proc
            if proc.poll() is not None:
                break
            time.sleep(0.015)
        self.fail("Hook gateway did not start")

    def test_01_pending_stage_blocks_rollover_manual_archive_and_expiry(self):
        case = uwj.WorkspaceJobs()
        case.setUp()
        self.addCleanup(case.doCleanups)
        f = case.f
        f.stop(case.process)
        for c in f.doc["clients"]:
            c["tools"] = sorted(set(c["tools"]) | {"rewind", "rewind_restore", "rewind_clear"})
            c["timeshift_retention_count"] = 1
        f.write_config()

        (f.workspace / "project/a").mkdir()
        (f.workspace / "project/b").mkdir()
        (f.workspace / "project/a/pending.txt").write_text("base\n")
        (f.workspace / "project/b/other.txt").write_text("other\n")

        marker = f.base / "pre-rename.marker"
        proc1 = self._start_with_env(f, {"MCP_TEST_AUDIT_PRE_RENAME_HOOK": str(marker)}, "hook1.log")
        sess1 = f.connect(pf.TOKEN)

        # Fire write_file on project/a/pending.txt in background; proc1 pauses BEFORE rename while holding project/a lock and leaving pending stage in audit
        def do_write():
            try:
                f.call("write_file", {"path": "project/a/pending.txt", "content": "pending-new\n", "overwrite": True}, sess1, token=pf.TOKEN)
            except Exception:
                pass
        t = threading.Thread(target=do_write, daemon=True)
        t.start()
        for _ in range(200):
            if marker.exists():
                break
            time.sleep(0.02)
        self.assertTrue(marker.exists(), "Pre-rename marker never appeared")
        proc1.send_signal(signal.SIGKILL)
        proc1.wait(timeout=5)
        t.join(timeout=5)

        # Replace project/a with a fresh directory before restart so directory identity differs
        # and startup recover_stage preserves the unresolved stage entry while project/a exists
        (f.workspace / "project/a").rename(f.workspace / "project/a-moved")
        (f.workspace / "project/a").mkdir()

        proc2 = self._start_with_env(f, {}, "hook2.log")
        sess2 = f.connect(pf.TOKEN)
        store = f.config.parent / "timeshift" / hashlib.sha256(str(f.config).encode()).hexdigest() / hashlib.sha256(b"primary").hexdigest()
        pending_files = [p for p in store.iterdir() if p.suffix == ".json"]
        self.assertEqual(len(pending_files), 1)
        pending_id = pending_files[0].stem

        # 1) Manual archive must refuse because the stage is unresolved
        arch_denied = f.call("rewind_clear", {"path": "project/a/pending.txt", "checkpoint": pending_id, "archive": True, "confirm": True}, sess2, token=pf.TOKEN)
        self.assertTrue(arch_denied["isError"], arch_denied)
        self.assertIn("Resolve the interrupted mutation", arch_denied["content"][0]["text"])
        self.assertTrue((store / f"{pending_id}.json").is_file(), "Rejected manual archive must retain pending checkpoint")

        # 2) Automatic rollover on project/b/other.txt at limit=1 must refuse while only active checkpoint is pending!
        roll_denied = f.call("write_file", {"path": "project/b/other.txt", "content": "other2\n", "overwrite": True}, sess2, token=pf.TOKEN)
        self.assertTrue(roll_denied["isError"], roll_denied)
        self.assertIn("unresolved mutations", roll_denied["content"][0]["text"])

        # 3) Expiry protection: clone the pending record into archive with old 31d timestamp & mtime,
        # raise limit to 2 so project/b/other.txt can add 1 active and then roll over its own non-pending record,
        # triggering expire_archived -> arch_pending MUST NOT be expired because its stage.name is pending!
        key = (store / "key").read_bytes()
        archive = store.parent / ("archive-" + store.name)
        archive.mkdir(mode=0o700, exist_ok=True)
        env = json.loads((store / f"{pending_id}.json").read_text())
        pl = json.loads(env["payload"])
        old_31d = int(time.time()) - 31 * 86400
        pl["id"] = "a" * 32
        pl["at"] = old_31d
        env["payload"] = json.dumps(pl, separators=(",", ":"))
        env["mac"] = list(hmac.new(key, env["payload"].encode(), hashlib.sha256).digest())
        arch_pending = archive / ("a" * 32 + ".json")
        arch_pending.write_text(json.dumps(env))
        os.chmod(arch_pending, 0o600)
        os.utime(arch_pending, (old_31d, old_31d))

        headers = f.pair()
        st, _, body = f.request(f.admin, "POST", "/api/dashboard/clients/grants",
                               {"client": "primary", "timeshift_retention_count": 2, "confirm": True}, **headers)
        self.assertEqual(st, 200, body)
        r1 = f.call("write_file", {"path": "project/b/other.txt", "content": "other2\n", "overwrite": True}, sess2, token=pf.TOKEN)
        self.assertFalse(r1["isError"], r1)
        # Restart proc2 to ensure hourly sweep cache is clear, then trigger rollover of project/b/other.txt (non-pending)
        f.stop(proc2)
        proc2 = self._start_with_env(f, {}, "hook2b.log")
        sess2 = f.connect(pf.TOKEN)
        r2 = f.call("write_file", {"path": "project/b/other.txt", "content": "other3\n", "overwrite": True}, sess2, token=pf.TOKEN)
        self.assertFalse(r2["isError"], r2)
        self.assertTrue(arch_pending.exists(), "Pending-stage archive record was wrongly expired!")

    def test_02_automatic_rollover_sigkill_after_rename_recovers_cleanly(self):
        case = uwj.WorkspaceJobs()
        case.setUp()
        self.addCleanup(case.doCleanups)
        f = case.f
        f.stop(case.process)
        for c in f.doc["clients"]:
            c["tools"] = sorted(set(c["tools"]) | {"rewind", "rewind_restore", "rewind_clear"})
            c["timeshift_retention_count"] = 1
        f.write_config()

        proc = f.start()
        sess = f.connect(pf.TOKEN)
        (f.workspace / "project/roll.txt").write_text("v0\n")
        self.assertFalse(f.call("write_file", {"path": "project/roll.txt", "content": "v1\n", "overwrite": True}, sess, token=pf.TOKEN)["isError"])
        f.stop(proc)

        # Restart with VEYL_TEST_TIMESHIFT_ARCHIVE=after_rename -> auto-rollover SIGKILLs right after renameat_with!
        proc_crash = self._start_with_env(f, {"VEYL_TEST_TIMESHIFT_ARCHIVE": "after_rename"})
        sess_crash = f.connect(pf.TOKEN)
        with self.assertRaises(Exception):
            f.call("write_file", {"path": "project/roll.txt", "content": "v2\n", "overwrite": True}, sess_crash, token=pf.TOKEN)
        rc = proc_crash.wait(timeout=5)
        self.assertEqual(rc, -signal.SIGKILL)

        # Restart normally and verify rolled-over record is safely in archive, v1 wasn't overwritten, and subsequent writes/restores work!
        proc3 = f.start()
        sess3 = f.connect(pf.TOKEN)
        self.assertEqual((f.workspace / "project/roll.txt").read_text(), "v1\n")
        h = json.loads(f.call("rewind", {"path": "project/roll.txt", "action": "list"}, sess3, token=pf.TOKEN)["content"][0]["text"])
        self.assertEqual(h["retained"], 0)
        self.assertEqual(h["archived"], 1)
        arch_id = h["checkpoints"][0]["checkpoint"]
        self.assertFalse(f.call("write_file", {"path": "project/roll.txt", "content": "v2-recovered\n", "overwrite": True}, sess3, token=pf.TOKEN)["isError"])
        preview = json.loads(f.call("rewind", {"path": "project/roll.txt", "action": "preview", "checkpoint": arch_id}, sess3, token=pf.TOKEN)["content"][0]["text"])
        self.assertTrue(preview["restorable"])
        res = f.call("rewind_restore", {"path": "project/roll.txt", "checkpoint": arch_id,
                                        "current_checkpoint": preview["current_checkpoint"], "confirm": True}, sess3, token=pf.TOKEN)
        self.assertFalse(res["isError"], res)
        self.assertEqual((f.workspace / "project/roll.txt").read_text(), "v0\n")


if __name__ == "__main__":
    unittest.main(verbosity=2)
