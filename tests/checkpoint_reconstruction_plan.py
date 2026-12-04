#!/usr/bin/env python3
"""Read-only reconstruction revisions and complete immediate-child evidence."""
import hashlib
import os
from pathlib import Path
import unittest
from unittest.mock import patch
import project_checkpoints as pc

class ReconstructionPlan(unittest.TestCase):
    def setUp(self):
        self.f = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init","-q")
        f.git("add","a.txt","b.txt")
        self.root = f.f.workspace

    def row(self, checkpoint, path):
        return next(x for x in self.f.batch_preview(checkpoint)["reconstruction_candidates"] if x["path"] == path)

    def test_revision_binds_snapshot_and_bytes(self):
        f = self.f
        top = self.root/"lost"
        nested = top/"nested"
        nested.mkdir(parents=True)
        file = nested/"payload.bin"
        data = b"\x00\xfforiginal bytes"
        file.write_bytes(data)
        f.git("add","lost/nested/payload.bin")
        a = f.ok("capture_tree",request_id="plan-a")["checkpoint"]
        file.write_bytes(b"another snapshot")
        b = f.ok("capture_tree",request_id="plan-b")["checkpoint"]
        file.unlink()
        nested.rmdir()
        top.rmdir()
        one = self.row(a,"lost")
        two = self.row(b,"lost")
        self.assertEqual(one["state"],"ready_for_planning")
        self.assertRegex(one["plan_revision"],r"^[0-9a-f]{64}$")
        self.assertNotEqual(one["plan_revision"],two["plan_revision"])
        self.assertEqual(one["total_bytes"],len(data))
        f.restart()
        self.assertEqual(self.row(a,"lost"),one)
        self.assertFalse(top.exists())

    def test_reserved_entries_prevent_complete_plan(self):
        f = self.f
        top = self.root/"reserved"
        top.mkdir()
        reserved = top/".mcp-hidden-fixture"
        reserved.write_bytes(b"not captured")
        cp = f.ok("capture_tree",request_id="plan-reserved")["checkpoint"]
        reserved.unlink()
        top.rmdir()
        row = self.row(cp,"reserved")
        self.assertEqual(row["state"],"blocked")
        self.assertEqual(row["reason"],"incomplete_directory_coverage")
        self.assertNotIn("plan_revision",row)
        self.assertFalse(top.exists())

    def test_old_metadata_is_not_complete_coverage(self):
        f = self.f
        top = self.root/"legacy-metadata"
        top.mkdir()
        f.f.stop(f.proc)
        with patch.object(pc.pf,"BIN",Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()):
            f.restart()
            cp = f.ok("capture_tree",request_id="plan-legacy")["checkpoint"]
            f.f.stop(f.proc)
        f.restart()
        top.rmdir()
        row = self.row(cp,"legacy-metadata")
        self.assertEqual(row["state"],"blocked")
        self.assertEqual(row["reason"],"incomplete_directory_coverage")
        self.assertNotIn("plan_revision",row)

if __name__=="__main__":
    unittest.main(verbosity=2)
