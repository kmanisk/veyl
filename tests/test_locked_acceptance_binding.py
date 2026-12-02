#!/usr/bin/env python3
"""Candidate-side runner controls; never modify independent pinned tests."""
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import run_locked_acceptance as runner


class BinaryBinding(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="veyl-binding-test-")
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.binary = self.root / "candidate"
        self.binary.write_bytes(b"exact candidate bytes")
        self.sha = hashlib.sha256(self.binary.read_bytes()).hexdigest()

    def execute(self, script, **kwargs):
        with contextlib.redirect_stdout(io.StringIO()):
            return runner.run_suite("binding", [sys.executable, "-I", "-B", "-c", script],
                                    self.root, self.root,
                                    binary_binding=(self.binary, self.sha), **kwargs)

    def test_explicit_binding_and_receipt(self):
        script = ("import os,pathlib; p=pathlib.Path(os.environ['VEYL_BIN']);"
                  f"assert p==pathlib.Path({str(self.binary)!r});"
                  "assert p.read_bytes()==b'exact candidate bytes';"
                  "print('Ran 1 test in 0.01s')")
        with patch.dict(os.environ, {"VEYL_BIN": "/not-the-candidate"}):
            result = self.execute(script)
        self.assertTrue(result["pass"])
        self.assertEqual(result["binary_sha256"], self.sha)
        self.assertEqual(result["binary_sha256_after"], self.sha)
        self.assertEqual(json.loads((self.root / "suites.jsonl").read_text()), result)

    def test_wrong_digest_denies_before_launch(self):
        self.binary.write_bytes(b"wrong binary")
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            self.execute("raise AssertionError('must never run')")
        self.assertFalse((self.root / "binding.log").exists())

    def test_explicit_override_denied(self):
        with self.assertRaisesRegex(ValueError, "override"):
            self.execute("raise AssertionError('must never run')",
                         extra={"VEYL_BIN": "/not-the-candidate"})
        self.assertFalse((self.root / "binding.log").exists())

    def check_main_binding(self, release):
        prepared = self.root / "prepared"
        bin_dir = prepared / "target/debug"
        bin_dir.mkdir(parents=True)
        for alias in runner.BINS:
            (bin_dir / alias).write_bytes(b"prepared debug")
        identity = {"head": "fixture", "working_tree_sha256": "fixture"}
        expected = (self.sha if release else
                    hashlib.sha256(b"prepared debug").hexdigest())
        (prepared / "receipt.json").write_text(json.dumps({
            **identity, "locked_pins": {},
            "artifact_sha256": {"target/debug/veyl":
                                hashlib.sha256(b"prepared debug").hexdigest()},
        }))
        output = self.root / "output"
        args = ["run_locked_acceptance.py", str(prepared), str(output)]
        if release:
            args += ["--release", str(self.binary), "--release-sha256", self.sha]
        bound = []

        def record(name, cmd, cwd, out, extra=None, binary_binding=None):
            if name == Path(runner.THREE[0]).stem:
                self.assertEqual(binary_binding, (output / "fixture/target/debug/veyl", expected))
                self.assertEqual(runner.digest(binary_binding[0]), expected)
                bound.append(name)
            else:
                self.assertIsNone(binary_binding)
            return {"pass": True}

        # This checks adapter routing only, not a locked-suite acceptance result.
        with (patch.object(sys, "argv", args),
              patch.object(runner, "verify_pins", return_value=({}, {})),
              patch.object(runner, "source_identity", return_value=identity),
              patch.object(runner, "verify_artifacts"),
              patch.object(runner, "run_suite", side_effect=record)):
            self.assertEqual(runner.main(), 0)
        self.assertEqual(bound, [Path(runner.THREE[0]).stem])

    def test_main_selects_release(self):
        self.check_main_binding(True)

    def test_main_selects_receipt_debug_without_release(self):
        self.check_main_binding(False)

    def test_changed_binary_invalidates_success(self):
        result = self.execute("import os,pathlib; pathlib.Path(os.environ['VEYL_BIN']).write_bytes(b'changed');"
                              "print('Ran 1 test in 0.01s')")
        self.assertEqual(result["exit"], 0)
        self.assertFalse(result["pass"])
        self.assertNotEqual(result["binary_sha256_after"], self.sha)


if __name__ == "__main__":
    unittest.main(verbosity=2)
