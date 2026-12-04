#!/usr/bin/env python3
"""Published reconstruction tolerates access-time drift, not content drift."""
import os
import unittest
import checkpoint_reconstruction_recovery as recovery


class AccessTimeUndo(unittest.TestCase):
    setUp = recovery.ReconstructionUndoAndRecovery.setUp
    make_lost_tree = recovery.ReconstructionUndoAndRecovery.make_lost_tree

    def test_atime_only_drift_preserves_undo(self):
        _, recon_id, top, item = self.make_lost_tree()
        f = self.f
        initial = f.ok("reconstruct_status", checkpoint=recon_id)
        self.assertTrue(initial["undoable"])
        before = item.stat()
        original = item.read_bytes()
        # Deterministic equivalent of read-induced atime drift on noatime.
        if item.stat().st_atime_ns == before.st_atime_ns:
            os.utime(item, ns=(before.st_atime_ns + 1_000_000_000, before.st_mtime_ns))
        after = item.stat()
        self.assertNotEqual(before.st_atime_ns, after.st_atime_ns)
        self.assertEqual(before.st_mtime_ns, after.st_mtime_ns)
        self.assertEqual(before.st_ino, after.st_ino)
        fresh = f.ok("reconstruct_status", checkpoint=recon_id)
        self.assertTrue(fresh["undoable"])
        self.assertEqual(fresh["undo_revision"], initial["undo_revision"])
        item.write_bytes(bytes([original[0] ^ 1]) + original[1:])
        os.utime(item, ns=(after.st_atime_ns, before.st_mtime_ns))
        self.assertFalse(f.ok("reconstruct_status", checkpoint=recon_id)["undoable"])
        f.denied("undo_reconstruction", checkpoint=recon_id,
                 expect=fresh["undo_revision"], confirm=True)
        self.assertTrue(top.is_dir())
        item.write_bytes(original)
        os.utime(item, ns=(after.st_atime_ns, before.st_mtime_ns))
        restored = f.ok("reconstruct_status", checkpoint=recon_id)
        self.assertTrue(restored["undoable"])
        result = f.ok("undo_reconstruction", checkpoint=recon_id,
                      expect=restored["undo_revision"], confirm=True)
        self.assertEqual(result["state"], "quarantined")
        self.assertFalse(top.exists())


if __name__ == "__main__":
    unittest.main()
