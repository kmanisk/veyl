#!/usr/bin/env python3
"""The pre-undo reconstruction reader must never be admitted after undo receipts."""
import os
from pathlib import Path
import shutil
import subprocess
import unittest
import checkpoint_reconstruction_recovery as rec
import provider_revocation_update as pru

BIN=Path(os.environ["MCP_GATEWAY_BIN"]).resolve()
OLD=Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()
FORMAT="veyl-linux-state-5-checkpoint-undo-1"

class UndoFence(unittest.TestCase):
    def setUp(self):
        f=self.f=rec.ReconstructionUndoAndRecovery()
        self.addCleanup(f.doCleanups)
        f.setUp()

    def assert_fence(self):
        f=self.f
        ru=pru.RevocationUpdate()
        ru.f=f.f.f
        ru.bin=ru.f.base/".local/bin/veyl"
        ru.bin.parent.mkdir(parents=True,mode=0o700)
        shutil.copy2(BIN,ru.bin)
        for name in ('mcp-gateway','veyl-monitor'):
            (ru.bin.parent/name).symlink_to('veyl')
        old=ru.bundle("pre-undo-reader",OLD)
        new=ru.bundle("undo-reader",BIN)
        # Both updater entry points must reject downgrade. Same package
        # version is not proof of persistent state compatibility.
        for updater in (ru.bin,old/"veyl"):
            ru.assert_reader_refused(updater,old)
            ru.installed(BIN)
        ru.success(ru.update(new/"veyl","--from-dir",new))
        ru.installed(BIN)
        self.assertEqual(subprocess.check_output([BIN,"--checkpoint-undo-format"],text=True).strip(),FORMAT)

    def test_quarantined_undo_cannot_downgrade(self):
        f=self.f
        cp,rid,top,item=f.make_lost_tree("undo-fence")
        rev=f.f.ok("reconstruct_status",checkpoint=rid)["undo_revision"]
        f.f.ok("undo_reconstruction",checkpoint=rid,expect=rev,confirm=True)
        f.f.denied("clear",checkpoint=cp,confirm=True)
        self.assert_fence()
        f.f.restart()
        self.assertEqual(f.f.ok("reconstruct_status",checkpoint=rid)["state"],"quarantined")
        self.assertIn(cp,[c["checkpoint"] for c in f.f.ok("list")["checkpoints"]])
        self.assertFalse(top.exists())

    def test_reconstruction_clear_without_undo_also_fences(self):
        f=self.f
        cp,rid,top,item=f.make_lost_tree("clear-fence")
        before=item.read_bytes()
        f.f.ok("clear",checkpoint=rid,confirm=True)
        self.assertEqual(item.read_bytes(),before)
        self.assert_fence()
        f.f.restart()
        self.assertIn(cp,[c["checkpoint"] for c in f.f.ok("list")["checkpoints"]])
        self.assertEqual(item.read_bytes(),before)

if __name__=="__main__":
    unittest.main(verbosity=2)
