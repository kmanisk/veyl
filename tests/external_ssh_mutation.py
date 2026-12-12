#!/usr/bin/env python3
"""Real OpenSSH atomic mutations with explicit independent operator scope."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import subprocess
import unittest

import external_ssh_project as ssh


class SSHMutation(unittest.TestCase):
    setUp = ssh.SSHProject.setUp
    stop = ssh.SSHProject.stop
    write_project = ssh.SSHProject.write_project

    def allow_mutation(self):
        state = self.root / "mutation-state"
        state.mkdir(mode=0o700)
        audit = state / "audit.jsonl"
        audit.touch(mode=0o600)
        self.write_project(write_audit=str(audit))
        return audit

    def apply(self, path, request):
        return subprocess.run(
            [ssh.BIN, "ssh-project", "mutate", "--project", self.project, "--path", path],
            input=json.dumps(request).encode(), capture_output=True, timeout=20,
        )

    def assert_update(self, result, expected):
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout),
                         {"sha256": hashlib.sha256(expected).hexdigest()})

    def test_create_write_edit_and_patch_with_hash_guards(self):
        audit = self.allow_mutation()
        path = "new.txt"
        first = {"kind": "write", "content": "first α\n"}
        self.assert_update(self.apply(path, first), first["content"].encode())
        self.assertNotEqual(self.apply(path, first).returncode, 0)
        old_hash = hashlib.sha256(first["content"].encode()).hexdigest()
        edit = {"kind": "edit", "expected_sha256": old_hash,
                "target": "first", "replacement": "second"}
        second = b"second \xce\xb1\n"
        self.assert_update(self.apply(path, edit), second)
        self.assertNotEqual(self.apply(path, edit).returncode, 0)
        patch = {"kind": "patch", "expected_sha256": hashlib.sha256(second).hexdigest(),
                 "old": "second", "new": "third"}
        self.assert_update(self.apply(path, patch), b"third \xce\xb1\n")
        self.assertEqual((self.workspace / path).read_bytes(), b"third \xce\xb1\n")
        self.assertGreaterEqual(len(audit.read_text().splitlines()), 10)

    def test_mutation_denials_and_no_scope_expansion(self):
        request = {"kind": "write", "content": "new"}
        self.assertNotEqual(self.apply("missing", request).returncode, 0)
        self.assertFalse((self.workspace / "missing").exists())
        self.allow_mutation()
        unsafe = self.workspace / "unsafe"
        unsafe.mkdir()
        unsafe.chmod(0o777)
        for name in ("../outside.txt", "link", "hardlink", "fifo", "unsafe/missing"):
            with self.subTest(name=name):
                self.assertNotEqual(self.apply(name, request).returncode, 0)
        self.assertEqual((self.root / "outside.txt").read_text(), "OUTSIDE-SCOPE")
        self.assertFalse((unsafe / "missing").exists())
        overlap = self.workspace / "audit.jsonl"
        overlap.touch(mode=0o600)
        self.write_project(write_audit=str(overlap))
        self.assertNotEqual(self.apply("missing", request).returncode, 0)
        self.assertEqual(overlap.read_bytes(), b"")

    def test_two_atomic_edits_do_not_both_consume_same_snapshot(self):
        self.allow_mutation()
        before = (self.workspace / "hello.txt").read_bytes()
        common = {"kind": "patch", "expected_sha256": hashlib.sha256(before).hexdigest(),
                  "old": "fixture"}
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(lambda value: self.apply(
                "hello.txt", common | {"new": value}), ("one", "two")))
        self.assertEqual(sum(result.returncode == 0 for result in results), 1, results)
        self.assertIn((self.workspace / "hello.txt").read_bytes(),
                      [b"External SSH one\n", b"External SSH two\n"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
