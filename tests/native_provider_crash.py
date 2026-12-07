#!/usr/bin/env python3
"""Crash and exact-replay checks for the native policy transaction."""
import json
import os
from pathlib import Path
import subprocess
import time
import unittest

import native_providers as fixture

class NativeCrash(unittest.TestCase):
    def setup_fixture(self):
        f = fixture.NativeProviders()
        f.setUp()
        self.addCleanup(f.doCleanups)
        return f

    def crash(self, f, phase, *args):
        marker = Path(f.tmp.name) / ("crash-" + phase)
        env = dict(os.environ, VEYL_TEST_UPSTREAM_POLICY_PHASE=phase,
                   VEYL_TEST_UPSTREAM_POLICY_MARKER=str(marker))
        process = subprocess.Popen([fixture.pf.BIN, "mcp-servers", *map(str,args),
                                    "--config", f.f.config],
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
        try:
            deadline = time.monotonic() + 10
            while process.poll() is None and time.monotonic() < deadline:
                if marker.exists() and marker.read_text() == phase: break
                time.sleep(.02)
            self.assertTrue(marker.exists(), process.poll())
            self.assertEqual(marker.read_text(), phase)
            process.kill()
            process.communicate(timeout=5)
            self.assertEqual(process.returncode, -9)
        finally:
            if process.poll() is None:
                process.kill()
                process.communicate(timeout=5)

    def test_registration_before_publish_source_removed(self):
        f = self.setup_fixture()
        version = f.plan(f.first)
        args = ("register-native", "native", f.first, version)
        self.crash(f, "before_publish", *args)
        self.assertNotIn("native", json.loads(f.f.config.read_text()).get("mcp_servers", {}))
        f.first.unlink()
        f.cli(*args)
        self.assertFalse(f.entry()["enabled"])
        f.approve()
        f.grant()
        f.f.start()
        f.call(f.f.connect(), label="first")
        self.assertIn("VERIFY_RESULT=VALID", f.f.cli("audit", "verify"))

    def test_update_after_publish_exact_recovery_no_old_grants(self):
        f = self.setup_fixture()
        first, second = f.plan(f.first), f.plan(f.second)
        f.cli("register-native", "native", f.first, first)
        f.approve()
        f.grant()
        args = ("update-native", "native", first, f.second, second)
        self.crash(f, "after_publish", *args)
        self.assertFalse(f.entry()["enabled"])
        registration = f.entry()["registration_id"]
        f.second.unlink()
        f.cli(*args)
        self.assertEqual(f.entry()["registration_id"], registration)
        self.assertFalse(f.entry()["enabled"])
        f.approve()
        f.f.start()
        session = f.f.connect()
        f.call(session, denied=True)
        f.grant()
        f.call(session, label="second")
        self.assertIn("VERIFY_RESULT=VALID", f.f.cli("audit", "verify"))

if __name__ == "__main__":
    unittest.main(verbosity=2)
