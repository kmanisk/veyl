#!/usr/bin/env python3
"""Opt-in native host sudo acceptance; only harmless commands in a disposable fixture."""
import json
import os
import time
import unittest

from global_authorization import GlobalAuthorization


class NativeSudo(GlobalAuthorization):
    def test_native_sudo_and_standard(self):
        # The operator explicitly opts this isolated gateway into OS sudo.
        self.env["VEYL_YOLO_NATIVE_SUDO"] = "1"
        self.prep(initial_mode="yolo", workspace_jobs=True)
        _, issued = self.pair("native sudo fixture")
        access = issued["access_token"]
        session = self.session(access)
        def call(name, args):
            return self.tool_json(access, session, name, args)
        def wait(result):
            if result["state"] not in ("completed", "failed", "timed_out", "canceled"):
                job = {"job_id": result["job_id"]}
                end = time.monotonic() + 12
                while time.monotonic() < end:
                    result = call("job_status", job)
                    if result["state"] in ("completed", "failed", "timed_out", "canceled", "uncertain"):
                        break
                    time.sleep(0.1)
                result["stdout"] = call("job_logs", job)["stdout"]
            return result
        def completed(args):
            return wait(call("exec_command", dict(args, timeout_seconds=10)))
        cases = [
            ({"argv": ["/usr/bin/id", "-u"]}, str(os.getuid())),
            ({"argv": ["/usr/bin/sudo", "-n", "/usr/bin/id", "-u"]}, "0"),
            ({"command": "sudo -n /usr/bin/id -u"}, "0"),
            ({"privileged": True, "argv": ["/usr/bin/id", "-u"]}, "0"),
        ]
        for args, uid in cases:
            with self.subTest(args=args):
                result = completed(args)
                self.assertEqual(result["exit_code"], 0, result)
                self.assertEqual(result["stdout"].strip(), uid, result)
                self.assertNotIn("local_approval", result)
                self.assertTrue(result["native_sudo"], result)
        authority = call("system_info", {})["execution_authority"]
        self.assertTrue(authority["native_sudo_configured"], authority)
        self.assertFalse(authority["host_root_execution_requires_local_approval"], authority)
        active = call("exec_command", {"argv": ["/usr/bin/sudo", "-n", "/usr/bin/sh",
            "-c", "echo $$; exec /usr/bin/sleep 8"], "timeout_seconds": 10})
        job = {"job_id": active["job_id"]}
        pid = int(call("job_logs", job)["stdout"].strip())
        self.assertTrue(os.path.exists(f"/proc/{pid}"))
        self.assertTrue(call("job_cancel", job)["cancel_requested"])
        end = time.monotonic() + 5
        while time.monotonic() < end:
            state = call("job_status", job)["state"]
            if state == "canceled":
                break
            time.sleep(0.1)
        self.assertEqual(state, "canceled")
        self.assertFalse(os.path.exists(f"/proc/{pid}"), "root sleep survived cancel")
        detached = completed({"argv": ["/usr/bin/sudo", "-n", "/usr/bin/sh",
            "-c", "/usr/bin/setsid /usr/bin/sleep 3 & echo $!"]})
        self.assertEqual(detached["state"], "completed", detached)
        self.assertEqual(detached["exit_code"], 0, detached)
        detached_pid = int(detached["stdout"].strip())
        self.assertFalse(os.path.exists(f"/proc/{detached_pid}"),
                         "detached root child survived completion")
        self.choose("standard")
        denied = self.call(access, session, "exec_command", {"privileged": True,
            "argv": ["/usr/bin/id", "-u"]})
        self.assertTrue(denied["isError"], denied)
        direct = self.call(access, session, "exec_command", {"argv":
            ["/usr/bin/sudo", "-n", "/usr/bin/id", "-u"], "timeout_seconds": 3})
        if not direct["isError"]:
            receipt = wait(json.loads(direct["content"][0]["text"]))
            self.assertEqual(receipt["state"], "completed", receipt)
            self.assertNotEqual(receipt["exit_code"], 0, receipt)
            self.assertNotEqual(receipt.get("stdout"), "0\n", receipt)
        self.choose("yolo")
        result = completed({"argv": ["/usr/bin/sudo", "-n", "/usr/bin/id", "-u"]})
        self.assertEqual(result["exit_code"], 0, result)
        self.assertEqual(result["stdout"].strip(), "0", result)

if __name__ == "__main__":
    if os.environ.get("VEYL_TEST_NATIVE_SUDO") != "1" or os.getuid() == 0:
        raise SystemExit("Run as an explicitly authorized disposable test operator with existing passwordless sudo")
    suite = unittest.TestSuite([NativeSudo("test_native_sudo_and_standard")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
