#!/usr/bin/env python3
"""A previously opaque subtree is not evidence of file absence."""
import unittest
import project_checkpoints as pc

class OpaqueRestore(unittest.TestCase):
    def setUp(self):
        self.fixture = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init", "-q")
        root = f.f.workspace
        self.ignore = root / ".gitignore"
        self.ignore.write_text("opaque/\n")
        self.hidden = root / "opaque" / "nested" / "private.bin"
        self.hidden.parent.mkdir(parents=True)
        self.hidden.write_bytes(b"\x00\xffpre-existing excluded bytes")
        self.tracked = root / "opaque" / "tracked.txt"
        self.tracked.write_bytes(b"captured tracked bytes\n")
        f.git("add", "a.txt", "b.txt", ".gitignore")
        f.git("add", "-f", "opaque/tracked.txt")

    def test_unignore_does_not_delete_previously_opaque_content(self):
        f = self.fixture
        root = f.f.workspace
        before = (self.hidden.read_bytes(), self.hidden.stat().st_ino)
        checkpoint = f.ok("capture_tree", request_id="opaque-original")["checkpoint"]
        # A legitimate policy change reveals existing content. The captured
        # tracked file is still restorable, but the unobserved file is not
        # proven newly created.
        self.ignore.write_text("")
        self.tracked.write_bytes(b"modified\n")
        f.new.write_bytes(b"new ordinary file\n")
        prefix = root / "opaque-sibling"
        prefix.mkdir()
        fresh = prefix / "new.txt"
        fresh.write_bytes(b"new sibling\n")
        self.fixture.restart()
        index = (root / ".git/index").read_bytes()
        head = (root / ".git/HEAD").read_bytes()
        preview = f.batch_preview(checkpoint)
        entries = {row["path"]:row["state"] for row in preview["changes"]}
        self.assertEqual(entries["opaque/nested/private.bin"],"unsupported_or_changed")
        self.assertEqual(entries["opaque/tracked.txt"],"modified")
        self.assertEqual(entries["new.txt"],"created")
        self.assertEqual(entries["opaque-sibling/new.txt"],"created")
        result = f.batch_restore(checkpoint,preview["revision"])
        outcomes = {row["path"]:row["status"] for row in result["paths"]}
        self.assertEqual(outcomes["opaque/nested/private.bin"],"skipped")
        self.assertEqual(outcomes["opaque/tracked.txt"],"restored")
        self.assertEqual(outcomes["new.txt"],"restored")
        self.assertEqual(outcomes["opaque-sibling/new.txt"],"restored")
        self.assertEqual((self.hidden.read_bytes(), self.hidden.stat().st_ino), before)
        self.assertEqual(self.tracked.read_bytes(),b"captured tracked bytes\n")
        self.assertFalse(f.new.exists())
        self.assertFalse(fresh.exists())
        self.assertEqual((root/".git/index").read_bytes(),index)
        self.assertEqual((root/".git/HEAD").read_bytes(),head)
        self.assertEqual(self.ignore.read_text(),"opaque/\n")
        f.restart()
        self.assertEqual(f.ok("batch_status",checkpoint=result["undo_checkpoint"])["paths"],result["paths"])
        self.assertEqual((self.hidden.read_bytes(),self.hidden.stat().st_ino),before)

if __name__ == "__main__":
    unittest.main(verbosity=2)
