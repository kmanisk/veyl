#!/usr/bin/env python3
"""Signed directory evidence and read-only reconstruction planning."""
import os
from pathlib import Path
import unittest
from unittest.mock import patch
import project_checkpoints as pc

class DirectoryMetadata(unittest.TestCase):
    def setUp(self):
        self.f = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init","-q")
        f.git("add","a.txt","b.txt")
        self.root = f.f.workspace

    def candidates(self, checkpoint):
        return {r["path"]:r for r in self.f.batch_preview(checkpoint)["reconstruction_candidates"]}

    def test_missing_nested_tree_has_signed_original_metadata(self):
        f = self.f
        top = self.root/"lost"
        child = top/"nested"
        child.mkdir(parents=True)
        top.chmod(0o750)
        child.chmod(0o700)
        file = child/"payload"
        file.write_bytes(b"\x00\xffcaptured")
        f.git("add","lost/nested/payload")
        cp = f.ok("capture_tree",request_id="metadata-nested")["checkpoint"]
        file.unlink()
        child.rmdir()
        top.rmdir()
        f.restart()
        row = self.candidates(cp)["lost"]
        self.assertEqual(row["state"],"ready_for_planning")
        self.assertEqual(row["directories"],2)
        self.assertEqual(row["files"],1)
        self.assertEqual(row["mode"],0o750)
        self.assertEqual(row["uid"],os.getuid())
        self.assertEqual(row["gid"],os.getgid())
        self.assertEqual(self.candidates(cp)["lost"],row)
        self.assertFalse(top.exists())

    def test_opaque_or_unsupported_metadata_blocks_subtree(self):
        f = self.f
        opaque = self.root/"opaque-parent"
        opaque.mkdir()
        secret = opaque/"secret"
        secret.write_bytes(b"uncaptured")
        (self.root/".gitignore").write_text("opaque-parent/secret\n")
        f.git("add",".gitignore")
        attr = self.root/"attribute-dir"
        attr.mkdir()
        os.setxattr(attr,"user.checkpoint",b"unsupported")
        cp = f.ok("capture_tree",request_id="metadata-exclusions")["checkpoint"]
        secret.unlink()
        opaque.rmdir()
        attr.rmdir()
        rows = self.candidates(cp)
        self.assertEqual(rows["opaque-parent"]["state"],"blocked")
        self.assertEqual(rows["opaque-parent"]["reason"],"opaque_content")
        self.assertEqual(rows["attribute-dir"]["state"],"blocked")
        self.assertEqual(rows["attribute-dir"]["reason"],"unsupported_directory_metadata")
        self.assertFalse(opaque.exists())
        self.assertFalse(attr.exists())

    def test_replaced_anchor_and_legacy_record_refused(self):
        f = self.f
        anchor = self.root/"anchor"
        child = anchor/"child"
        child.mkdir(parents=True)
        cp = f.ok("capture_tree",request_id="metadata-anchor")["checkpoint"]
        child.rmdir()
        anchor.rename(self.root/"moved-anchor")
        anchor.mkdir()
        row = self.candidates(cp)["anchor/child"]
        self.assertEqual(row["state"],"blocked")
        self.assertEqual(row["reason"],"anchor_changed")
        self.assertFalse(child.exists())
        # Use a separate old-format capture before any new-format write
        # in that fixture. The exact prior gateway cannot read the new floor.
        other = pc.ProjectCheckpoints()
        self.addCleanup(other.doCleanups)
        other.setUp()
        other.git("init","-q")
        other.git("add","a.txt","b.txt")
        legacy = other.f.workspace/"legacy"
        legacy.mkdir()
        other.f.stop(other.proc)
        with patch.object(pc.pf,"BIN",Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()):
            other.restart()
            prior = other.ok("capture_tree",request_id="metadata-legacy")["checkpoint"]
            other.f.stop(other.proc)
        other.restart()
        legacy.rmdir()
        rows = other.batch_preview(prior)["reconstruction_candidates"]
        self.assertEqual(rows,[{"path":"legacy","state":"blocked","reason":"unsupported_directory_metadata"}])
        self.assertFalse(legacy.exists())

if __name__=="__main__":
    unittest.main(verbosity=2)
