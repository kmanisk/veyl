#!/usr/bin/env python3
"""Real interrupted staging recovery with session-only retention.

Run with a guarded test-hooks executable in MCP_GATEWAY_BIN.
Only disposable fixture processes and paths are affected.
"""
import hashlib
import json
import os
from pathlib import Path
import threading
import time
import unittest
from unittest.mock import patch
import product_features as product


class SessionStageRecovery(unittest.TestCase):
    def exercise(self, native, tool, published=False):
        f = product.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc["policy_version"] = 4
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False,
                          tools=["read_file", "write_file", "apply_patch"])
        f.write_config()
        if native:
            f.cli("mode", "yolo", "primary", "--confirm-native")
            path = f.base / "outside.txt"
            arg = str(path)
        else:
            path = f.workspace / "inside.txt"
            arg = path.name
        path.write_text("original")
        marker = f.base / "ready-to-rename"
        with patch.dict(os.environ, {"MCP_TEST_AUDIT_PRE_RENAME_HOOK": str(marker)}):
            server = f.start()
        session = f.connect()
        prior = f.audit.read_bytes()
        args = ({"path": arg, "content": "replacement", "overwrite": True}
                if tool == "write_file" else {
                    "path": arg, "expected_sha256": hashlib.sha256(b"original").hexdigest(),
                    "old": "original", "new": "replacement"})
        errors = []
        replies = []
        def request():
            try:
                replies.append(f.call(tool, args, session))
            except Exception as e:
                errors.append(e)
        worker = threading.Thread(target=request)
        worker.start()
        try:
            deadline = time.monotonic() + 8
            while not marker.exists():
                self.assertLess(time.monotonic(), deadline, "pre-rename marker missing")
                self.assertIsNone(server.poll())
                time.sleep(.01)
            self.assertEqual(path.read_text(), "original")
            stages = list(path.parent.glob(".mcp-stage-*"))
            self.assertEqual(len(stages), 1)
            head_path = Path(str(f.audit) + ".head")
            head = json.loads(head_path.read_bytes())
            self.assertEqual(head["version"], 3)
            self.assertIn(stages[0].name, head["recovery"]["pending"])
            self.assertEqual(f.audit.read_bytes(), prior)
        finally:
            if server.poll() is None:
                server.kill()
                server.wait(timeout=5)
            worker.join(timeout=10)
        self.assertEqual(server.returncode, -9)
        self.assertFalse(worker.is_alive())
        self.assertTrue(errors or all(reply["isError"] for reply in replies))
        self.assertTrue(stages[0].exists())
        if published:
            # Model the durable post-rename/pre-receipt crash boundary.
            # The exact staged inode now belongs to the destination; its
            # original name is absent. Restart must retire only its proof.
            os.replace(stages[0], path)
            fd = os.open(path.parent, os.O_DIRECTORY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
        if native:
            f.cli("mode", "standard", "primary")
        server = f.start()
        f.stop(server)
        self.assertEqual(path.read_text(), "replacement" if published else "original")
        self.assertFalse(stages[0].exists())
        self.assertEqual(json.loads(head_path.read_bytes())["version"], 2)
        self.assertNotIn(stages[0].name, head_path.read_text())
        self.assertTrue(f.audit.read_bytes().startswith(prior))
        self.assertIn("VERIFY_RESULT=VALID", f.cli("audit", "verify"))

    def test_standard_write_crash(self):
        self.exercise(False, "write_file")

    def test_native_patch_crash(self):
        self.exercise(True, "apply_patch")

    def test_published_stage_proof_retired(self):
        self.exercise(False, "write_file", published=True)



if __name__ == "__main__":
    unittest.main(verbosity=2)
