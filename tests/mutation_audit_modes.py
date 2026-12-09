#!/usr/bin/env python3
"""SEC-04 current contract: actual mode on every mutation record."""
import hashlib
import json
import os
import threading
import time
import unittest
from unittest.mock import patch
import product_features as product

HOOKS = os.environ.get("VEYL_MUTATION_AUDIT_TEST_HOOK") == "1"


class MutationAuditMode(unittest.TestCase):
    def setUp(self):
        self.f = f = product.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc["policy_version"] = 4
        # SEC-04 historical record format is now the explicit opt-in.
        f.doc["audit_retain_history"] = True
        for c in f.doc["clients"]:
            c.update(mode="standard", disabled=False,
                     tools=["read_file", "write_file", "apply_patch"])
        f.write_config()

    def prepare(self, native):
        f = self.f
        if native:
            f.cli("mode", "yolo", "primary", "--confirm-native")
            path = f.base / "outside.txt"
            arg = str(path)
        else:
            path = f.workspace / "inside.txt"
            arg = path.name
        path.write_text("original\n")
        return path, arg

    def records(self, tool):
        return [r for line in self.f.audit.read_text().splitlines()
                if (r := json.loads(line)).get("principal") == "primary"
                and r.get("tool") == tool]

    def verify_records(self, tool, native, phases):
        records = self.records(tool)
        stages = [r for r in records if "staging" in r]
        self.assertEqual([r["phase"] for r in stages], phases)
        self.assertTrue(records)
        for r in records:
            self.assertIs(r.get("yolo"), native, r)
            self.assertEqual(r.get("effective_mode"),
                             "native_yolo" if native else "standard", r)
        for r in stages:
            self.assertEqual(r["staging"].get("host_parent", False), native, r)
        self.assertIn("VERIFY_RESULT=VALID", self.f.cli("audit", "verify"))

    def positive(self, native):
        f = self.f
        path, arg = self.prepare(native)
        server = f.start()
        s = f.connect()
        if native:
            other = f.connect(product.OTHER_TOKEN)
            self.assertTrue(f.call("read_file", {"path": arg}, other,
                                   product.OTHER_TOKEN)["isError"])
        self.assertFalse(f.call("write_file", {"path": arg, "content": "first\n",
                                              "overwrite": True}, s)["isError"])
        self.assertFalse(f.call("apply_patch", {
            "path": arg, "expected_sha256": hashlib.sha256(b"first\n").hexdigest(),
            "old": "first", "new": "second"}, s)["isError"])
        self.assertEqual(path.read_bytes(), b"second\n")
        r = f.call("read_file", {"path": arg}, s)
        self.assertFalse(r["isError"])
        self.assertEqual(r["content"][0]["text"], "second\n")
        f.stop(server)
        for tool in ("write_file", "apply_patch"):
            self.verify_records(tool, native, ["intent", "success"])
        if native:
            self.assertEqual([r["phase"] for r in self.records("read_file")],
                             ["intent", "success"])
            for r in self.records("read_file"):
                self.assertIs(r.get("yolo"), True)
                self.assertEqual(r.get("effective_mode"), "native_yolo")
        for canary in ("first\\n", "second\\n", product.TOKEN, product.OTHER_TOKEN):
            self.assertNotIn(canary, f.audit.read_text())

    def test_native_write_patch_and_read(self):
        self.positive(True)

    def test_standard_write_and_patch(self):
        self.positive(False)

    def unavailable(self, native):
        f = self.f
        path, arg = self.prepare(native)
        server = f.start()
        s = f.connect()
        self.assertFalse(f.call("write_file", {"path": arg, "content": "before\n",
                                              "overwrite": True}, s)["isError"])
        f.stop(server)
        f.audit.chmod(0o400)
        self.addCleanup(f.audit.chmod, 0o600)
        before = f.audit.read_bytes()
        server = f.start()
        s = f.connect()
        for tool, args in [
            ("write_file", {"path": arg, "content": "denied\n", "overwrite": True}),
            ("apply_patch", {"path": arg,
                             "expected_sha256": hashlib.sha256(b"before\n").hexdigest(),
                             "old": "before", "new": "denied"})]:
            self.assertTrue(f.call(tool, args, s)["isError"], tool)
            self.assertEqual(path.read_bytes(), b"before\n")
            self.assertFalse(list(path.parent.glob(".mcp-stage-*")))
        f.stop(server)
        self.assertEqual(f.audit.read_bytes(), before)
        f.audit.chmod(0o600)
        self.assertIn("VERIFY_RESULT=VALID", f.cli("audit", "verify"))

    def test_native_audit_unavailable_denies_mutations(self):
        self.unavailable(True)

    def test_standard_audit_unavailable_denies_mutations(self):
        self.unavailable(False)

    def crash(self, native, tool):
        f = self.f
        path, arg = self.prepare(native)
        marker = f.base / "ready-to-rename"
        with patch.dict(os.environ, {"MCP_TEST_AUDIT_PRE_RENAME_HOOK": str(marker)}):
            server = f.start()
        s = f.connect()
        args = ({"path": arg, "content": "replacement\n", "overwrite": True}
                if tool == "write_file" else {
                    "path": arg, "expected_sha256": hashlib.sha256(b"original\n").hexdigest(),
                    "old": "original", "new": "replacement"})
        errors = []

        def request():
            try:
                f.call(tool, args, s)
            except Exception as e:
                errors.append(e)

        t = threading.Thread(target=request)
        t.start()
        try:
            deadline = time.monotonic() + 5
            while not marker.exists():
                self.assertLess(time.monotonic(), deadline, "pre-rename marker missing")
                self.assertIsNone(server.poll())
                time.sleep(.01)
            self.assertEqual(path.read_bytes(), b"original\n")
            stages = list(path.parent.glob(".mcp-stage-*"))
            self.assertEqual(len(stages), 1)
            self.verify_records(tool, native, ["intent"])
            prior = f.audit.read_bytes()
        finally:
            if server.poll() is None:
                server.kill()
                server.wait(timeout=5)
            t.join(timeout=8)
        self.assertEqual(server.returncode, -9)
        self.assertFalse(t.is_alive())
        self.assertTrue(errors, "interrupted request must not succeed")
        self.assertTrue(stages[0].exists())
        if native:
            f.cli("mode", "standard", "primary")
        server = f.start()
        f.stop(server)
        self.assertEqual(path.read_bytes(), b"original\n")
        self.assertFalse(stages[0].exists())
        self.assertTrue(f.audit.read_bytes().startswith(prior))
        self.verify_records(tool, native, ["intent"])
        cleanup = [r for line in f.audit.read_text().splitlines()
                   if (r := json.loads(line)).get("tool") == "stage_cleanup"]
        self.assertEqual([r["phase"] for r in cleanup], ["intent", "success"])
        self.assertEqual(cleanup[0]["staging"], self.records(tool)[-1]["staging"])

    @unittest.skipUnless(HOOKS, "requires test-hooks executable")
    def test_native_write_crash_and_recovery(self):
        self.crash(True, "write_file")

    @unittest.skipUnless(HOOKS, "requires test-hooks executable")
    def test_native_patch_crash_and_recovery(self):
        self.crash(True, "apply_patch")

    @unittest.skipUnless(HOOKS, "requires test-hooks executable")
    def test_standard_write_crash_and_recovery(self):
        self.crash(False, "write_file")

    @unittest.skipUnless(HOOKS, "requires test-hooks executable")
    def test_standard_patch_crash_and_recovery(self):
        self.crash(False, "apply_patch")


if __name__ == "__main__":
    unittest.main(verbosity=2)
