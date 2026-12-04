#!/usr/bin/env python3
"""Complete, bounded path-absence evidence for new tree snapshots."""
import os
from pathlib import Path
import unittest
from unittest.mock import patch
import project_checkpoints as pc

class AbsenceEvidence(unittest.TestCase):
    def setUp(self):
        self.f = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init", "-q")
        self.root = f.f.workspace
        self.ignore = self.root / ".gitignore"
        self.ignore.write_text("secret.bin\nnested/private.txt\n")
        self.secret = self.root / "secret.bin"
        self.secret.write_bytes(b"\x00\xffprivate original")
        self.nested = self.root / "nested"
        self.nested.mkdir()
        self.private = self.nested / "private.txt"
        self.private.write_text("private unchanged")
        f.git("add", "a.txt", "b.txt", ".gitignore")

    def test_individual_ignored_paths_are_not_inferred_absent_even_after_replacement(self):
        f = self.f
        checkpoint = f.ok("capture_tree", request_id="individual-exclusion")["checkpoint"]
        self.ignore.write_text("")
        replacement = self.root / "replacement.tmp"
        replacement.write_bytes(b"replacement at previously excluded path")
        replacement.replace(self.secret)
        before = {p: (p.read_bytes(), p.stat().st_ino) for p in (self.secret, self.private)}
        f.new.write_text("genuine new file")
        other = self.nested / "new.txt"
        other.write_text("new sibling")
        f.a.write_text("changed tracked file")
        f.restart()
        preview = f.batch_preview(checkpoint)
        entries = {r["path"]: r["state"] for r in preview["changes"]}
        self.assertEqual(entries["secret.bin"], "unsupported_or_changed")
        self.assertEqual(entries["nested/private.txt"], "unsupported_or_changed")
        self.assertEqual(entries["nested/new.txt"], "created")
        self.assertEqual(entries["new.txt"], "created")
        result = f.batch_restore(checkpoint, preview["revision"])
        rows = {r["path"]: r["status"] for r in result["paths"]}
        for path, value in before.items():
            self.assertEqual(rows[path.relative_to(self.root).as_posix()], "skipped")
            self.assertEqual((path.read_bytes(), path.stat().st_ino), value)
        self.assertFalse(f.new.exists())
        self.assertFalse(other.exists())
        self.assertEqual(f.a.read_text(), "original a\n")
        self.assertEqual(self.ignore.read_text(), "secret.bin\nnested/private.txt\n")

    def test_legacy_tree_without_coverage_cannot_delete_unknown_paths(self):
        f = self.f
        prior = Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()
        f.f.stop(f.proc)
        with patch.object(pc.pf, "BIN", prior):
            f.restart()
            checkpoint = f.ok("capture_tree", request_id="legacy-exclusion")["checkpoint"]
            f.f.stop(f.proc)
        f.restart()
        self.ignore.write_text("")
        f.new.write_text("unknown to legacy inventory")
        f.a.write_text("changed tracked file")
        preview = f.batch_preview(checkpoint)
        entries = {r["path"]: r["state"] for r in preview["changes"]}
        self.assertEqual(entries["secret.bin"], "unsupported_or_changed")
        self.assertEqual(entries["new.txt"], "unsupported_or_changed")
        result = f.batch_restore(checkpoint, preview["revision"])
        rows = {r["path"]: r["status"] for r in result["paths"]}
        self.assertEqual(rows["secret.bin"], "skipped")
        self.assertEqual(rows["new.txt"], "skipped")
        self.assertEqual(f.a.read_text(), "original a\n")
        self.assertEqual(self.secret.read_bytes(), b"\x00\xffprivate original")
        self.assertEqual(f.new.read_text(), "unknown to legacy inventory")

if __name__ == "__main__":
    unittest.main(verbosity=2)
