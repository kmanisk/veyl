#!/usr/bin/env python3
"""Real release-binary inspection tests; no provider or skill execution."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

BIN = Path(sys.argv.pop(1)).resolve()

class Inspect(unittest.TestCase):
    def setUp(self):
        # The ordinary user service can use a private/symlinked TMPDIR.
        # Use the same explicit Linux scratch contract as the existing
        # security fixtures; do not weaken descriptor path validation.
        self.tmp = tempfile.TemporaryDirectory(dir=Path.home() / ".cache")
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name) / "collection"
        self.root.mkdir(mode=0o700)

    def skill(self, path, name="demo", header="description: Inspect this document"):
        p = self.root / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(f"---\nname: {name}\n{header}\n---\n# Instructions\nNever execute the fixture script.\n")
        return p

    def call(self, path=None, success=True):
        r = subprocess.run([BIN, "extensions", "inspect", path or self.root],
                           capture_output=True, text=True, timeout=8)
        self.assertEqual(r.returncode == 0, success, r.stderr)
        return json.loads(r.stdout) if success else r.stderr

    def test_collection_and_original_hashes(self):
        one = self.skill("demo/SKILL.md")
        two = self.skill("nested/other/SKILL.md", "other",
                         "description: >-\n  Multi-line\n  description\nmetadata:\n  version: '2'\nallowed-tools: Bash")
        script = one.parent / "setup.sh"
        marker = self.root / "never-executed"
        script.write_text(f"#!/bin/sh\ntouch '{marker}'\n")
        script.chmod(0o755)
        before = {p: p.read_bytes() for p in (one,two,script)}
        result = self.call()
        self.assertEqual([x["path"] for x in result["skills"]],
                         ["demo/SKILL.md", "nested/other/SKILL.md"])
        self.assertEqual(result["rejected"], [])
        self.assertTrue(result["read_only"])
        self.assertFalse(result["installable"])
        for x in result["skills"]:
            self.assertEqual(x["sha256"], hashlib.sha256((self.root / x["path"]).read_bytes()).hexdigest())
        self.assertTrue(result["skills"][0]["legacy_import_compatible"])
        self.assertFalse(result["skills"][1]["legacy_import_compatible"])
        self.assertTrue(result["skills"][1]["metadata"]["declares_allowed_tools"])
        self.assertFalse(marker.exists())
        self.assertEqual({p: p.read_bytes() for p in before}, before)

    def test_single_manifest_and_duplicate_names(self):
        one = self.skill("demo/SKILL.md")
        self.skill("other/SKILL.md")
        result = self.call()
        self.assertEqual(result["duplicate_names"], ["demo"])
        self.assertTrue(all(x["duplicate_name"] for x in result["skills"]))
        single = self.call(one)
        self.assertEqual(len(single["skills"]), 1)
        self.assertEqual(single["skills"][0]["path"], "SKILL.md")
        self.assertTrue(single["skills"][0]["legacy_import_compatible"])

    def test_no_link_follow_or_fifo_open(self):
        outside = Path(self.tmp.name) / "outside"
        outside.mkdir()
        secret = outside / "SKILL.md"
        secret.write_text("---\nname: secret\ndescription: SECRET_CANARY\n---\nbody")
        (self.root / "linked-dir").symlink_to(outside, target_is_directory=True)
        for n in ("symlink", "hardlink", "fifo"):
            (self.root / n).mkdir()
        (self.root / "symlink/SKILL.md").symlink_to(secret)
        os.link(secret, self.root / "hardlink/SKILL.md")
        os.mkfifo(self.root / "fifo/SKILL.md")
        result = self.call()
        self.assertEqual(len(result["rejected"]), 3)
        self.assertEqual(result["skills"], [])
        self.assertEqual(result["skipped_links"], 1)
        self.assertNotIn("SECRET_CANARY", json.dumps(result))
        self.call(self.root / "linked-dir", success=False)

    def test_invalid_and_oversized_manifest(self):
        self.skill("bad/SKILL.md", header="description: &alias invalid")
        big = self.skill("big/SKILL.md")
        with big.open("a") as f:
            f.write("x" * 65536)
        result = self.call()
        self.assertEqual(len(result["rejected"]), 2)
        self.assertEqual(result["skills"], [])
        self.call(Path("relative"), success=False)

    def test_case_collisions_and_depth(self):
        (self.root / "Demo").mkdir()
        (self.root / "demo").mkdir()
        self.assertIn("collision", self.call(success=False))
        (self.root / "Demo").rmdir()
        (self.root / "demo").rmdir()
        self.skill("/".join(["nested"] * 13 + ["SKILL.md"]))
        self.assertIn("limit", self.call(success=False))

    def test_manifest_bind_mount_denied(self):
        target = self.skill("SKILL.md", "original")
        outside = Path(self.tmp.name) / "outside.md"
        outside.write_text("---\nname: outside\ndescription: mounted canary\n---\nbody\n")
        cmd = ["/usr/bin/bwrap", "--unshare-user", "--uid", str(os.getuid()),
               "--gid", str(os.getgid()), "--bind", "/", "/", "--dev-bind", "/dev", "/dev",
               "--ro-bind", str(outside), str(target), "--cap-drop", "ALL", "--",
               BIN, "extensions", "inspect", self.root]
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=8)
        self.assertEqual(r.returncode, 0, r.stderr)
        result = json.loads(r.stdout)
        self.assertEqual(result["skills"], [])
        self.assertEqual(len(result["rejected"]), 1)
        self.assertNotIn("mounted canary", r.stdout)
        self.assertIn("name: original", target.read_text())

    def test_manifest_and_entry_budgets(self):
        for i in range(129):
            self.skill(f"p{i}/SKILL.md", f"p{i}")
        self.assertIn("limit", self.call(success=False))
        other = Path(self.tmp.name) / "too-many"
        other.mkdir()
        for i in range(8193):
            (other / f"x{i}").touch()
        self.assertIn("limit", self.call(other, success=False))

    def test_missing_approval_and_config_denied(self):
        r = subprocess.run([BIN, "extensions", "install", self.root],
                           capture_output=True, text=True, timeout=8)
        self.assertNotEqual(r.returncode, 0)
        self.assertEqual(list(self.root.iterdir()), [])

if __name__ == "__main__":
    unittest.main(verbosity=2)
