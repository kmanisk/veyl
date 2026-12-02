#!/usr/bin/env python3
"""Actual process interruption at upstream policy publication boundaries.

Run explicitly against a test-hooks executable, not the release matrix.
"""
import json
import os
import subprocess
import time
import unittest

import plugin_lifecycle as lifecycle
import product_features as pf


class PolicyCrash(lifecycle.Lifecycle):
    def interrupt(self, operation, stage):
        f = self.f
        before = f.config.read_bytes()
        ready = f.base / ("ready-" + stage)
        pending = f.config.with_name(".clients.json.policy-pending")
        env = dict(os.environ, VEYL_TEST_UPSTREAM_POLICY_PHASE=stage,
                   VEYL_TEST_UPSTREAM_POLICY_MARKER=str(ready))
        command = [pf.BIN, "mcp-servers", *map(str, operation), "--config", f.config]
        with subprocess.Popen(command, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE) as child:
            try:
                deadline = time.monotonic() + 5
                while not ready.exists() or ready.read_text() != stage:
                    self.assertIsNone(child.poll(), "operator exited before crash boundary")
                    self.assertLess(time.monotonic(), deadline, "missing crash marker")
                    time.sleep(.01)
                self.assertEqual(ready.read_text(), stage)
                self.assertTrue(pending.exists())
                if stage == "before_publish":
                    self.assertEqual(f.config.read_bytes(), before)
                else:
                    self.assertNotEqual(f.config.read_bytes(), before)
                    present = "lazy" in json.loads(f.config.read_text())["mcp_servers"]
                    self.assertEqual(present, operation[0] == "register-stdio")
            finally:
                if child.poll() is None:
                    child.kill()
                child.communicate(timeout=5)
        self.assertEqual(child.returncode, -9)
        self.assertTrue(pending.exists())
        self.rejected("status", "lazy")
        self.rejected("enable", "lazy")
        r = subprocess.run([pf.BIN, "http", "--listen", "127.0.0.1:0",
                            "--config", f.config], capture_output=True,
                           text=True, timeout=5)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("Interrupted policy update", r.stderr)
        self.cli(*operation)
        self.assertFalse(pending.exists())
        self.assertIn("VERIFY_RESULT=VALID", f.cli("audit", "verify"))
        self.assertFalse(self.observed)

    def register_crash(self, stage):
        self.interrupt(["register-stdio", "lazy", "/usr/bin/python3",
                        self.script, self.marker], stage)
        self.assertFalse(self.cli("status", "lazy")["enabled"])
        self.f.start()
        session = self.f.connect()
        self.assertNotIn("lazy__probe", self.names(session))
        self.assertTrue(self.f.call("lazy__probe", {}, session)["isError"])
        self.assertFalse(self.observed)
        self.idle()

    def remove_crash(self, stage):
        self.register()
        self.cli("grant", "primary", "lazy", "probe")
        self.cli("enable", "lazy")
        self.interrupt(["remove", "lazy"], stage)
        self.rejected("status", "lazy")
        self.register()
        self.cli("enable", "lazy")
        self.f.start()
        session = self.f.connect()
        self.assertNotIn("lazy__probe", self.names(session))
        self.assertTrue(self.f.call("lazy__probe", {}, session)["isError"])
        self.assertFalse(self.observed)
        self.idle()

    def test_register_before_publish(self):
        self.register_crash("before_publish")

    def test_register_after_publish(self):
        self.register_crash("after_publish")

    def test_register_after_audit(self):
        self.register_crash("after_audit")

    def test_remove_before_publish(self):
        self.remove_crash("before_publish")

    def test_remove_after_publish(self):
        self.remove_crash("after_publish")

    def test_remove_after_audit(self):
        self.remove_crash("after_audit")


if __name__ == "__main__":
    unittest.main(verbosity=2)
