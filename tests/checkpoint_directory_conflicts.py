#!/usr/bin/env python3
"""Missing-directory diagnostics and refusal to delete type replacements."""
import unittest
import project_checkpoints as pc

class DirectoryConflicts(unittest.TestCase):
    def setUp(self):
        self.f = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init", "-q")
        f.git("add", "a.txt", "b.txt")
        self.root = f.f.workspace

    def test_original_directory_replaced_by_file_is_not_a_creation(self):
        f = self.f
        original = self.root / "previous-dir"
        original.mkdir()
        checkpoint = f.ok("capture_tree", request_id="directory-type-conflict")["checkpoint"]
        original.rmdir()
        original.write_bytes(b"replacement must be preserved")
        before = (original.read_bytes(), original.stat().st_ino)
        f.new.write_bytes(b"genuine new file")
        preview = f.batch_preview(checkpoint)
        entries = {r["path"]: r["state"] for r in preview["changes"]}
        self.assertEqual(entries["previous-dir"], "unsupported_or_changed")
        self.assertEqual(entries["new.txt"], "created")
        self.assertEqual(preview["unavailable_directories"],
                         [{"path":"previous-dir","state":"type_conflict"}])
        result = f.batch_restore(checkpoint, preview["revision"])
        outcomes = {r["path"]: r["status"] for r in result["paths"]}
        self.assertEqual(outcomes["previous-dir"], "skipped")
        self.assertEqual(outcomes["new.txt"], "restored")
        self.assertEqual((original.read_bytes(), original.stat().st_ino), before)
        self.assertFalse(f.new.exists())
        self.assertEqual(result["unavailable_directories"], preview["unavailable_directories"])

    def test_missing_empty_and_nested_directories_are_visible_without_creation(self):
        f = self.f
        parent = self.root / "missing"
        child = parent / "nested"
        child.mkdir(parents=True)
        empty = self.root / "empty"
        empty.mkdir()
        keep = self.root / "keep"
        keep.mkdir()
        checkpoint = f.ok("capture_tree", request_id="missing-directories")["checkpoint"]
        child.rmdir()
        parent.rmdir()
        empty.rmdir()
        f.restart()
        expected = [{"path":"empty","state":"missing"},
                    {"path":"missing","state":"missing"},
                    {"path":"missing/nested","state":"missing"}]
        preview = f.batch_preview(checkpoint)
        self.assertEqual(preview["unavailable_directories"], expected)
        self.assertEqual(preview["changes"], [])
        result = f.batch_restore(checkpoint, preview["revision"])
        self.assertFalse(result["confirmed"])
        self.assertEqual(result["unavailable_directories"], expected)
        self.assertIsNone(result["undo_checkpoint"])
        self.assertFalse(parent.exists())
        self.assertFalse(empty.exists())
        self.assertTrue(keep.is_dir())

    def test_replaced_ancestor_is_not_followed(self):
        f = self.f
        parent = self.root / "prior"
        child = parent / "nested"
        child.mkdir(parents=True)
        checkpoint = f.ok("capture_tree", request_id="directory-link")["checkpoint"]
        child.rmdir()
        parent.rmdir()
        outside = f.f.base / "outside"
        outside.mkdir()
        (outside / "nested").mkdir()
        secret = outside / "nested" / "sentinel"
        secret.write_text("outside untouched")
        parent.symlink_to(outside, target_is_directory=True)
        preview = f.batch_preview(checkpoint)
        self.assertEqual(preview["unavailable_directories"],
                         [{"path":"prior","state":"type_conflict"},
                          {"path":"prior/nested","state":"unavailable"}])
        result = f.batch_restore(checkpoint, preview["revision"])
        self.assertEqual(result["unavailable_directories"], preview["unavailable_directories"])
        self.assertTrue(parent.is_symlink())
        self.assertEqual(secret.read_text(), "outside untouched")

if __name__ == "__main__":
    unittest.main(verbosity=2)
