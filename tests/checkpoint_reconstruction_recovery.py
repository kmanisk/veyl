#!/usr/bin/env python3
"""Guarded subtree reconstruction undo, explicit recovery, finalization, and restart/compat controls."""
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import unittest
from unittest.mock import patch

import project_checkpoints as pc
import provider_revocation_update as pru


class ReconstructionUndoAndRecovery(unittest.TestCase):
    def setUp(self):
        self.f = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init", "-q")
        f.git("add", "a.txt", "b.txt")
        self.root = f.f.workspace

    def make_lost_tree(self, name="lost", payload=b"\x00\xfeundoable payload"):
        f = self.f
        top = self.root / name
        nested = top / "nested"
        nested.mkdir(parents=True)
        item = nested / "file.bin"
        item.write_bytes(payload)
        item.chmod(0o640)
        f.git("add", f"{name}/nested/file.bin")
        cp = f.ok("capture_tree", request_id=f"cap-{name}")["checkpoint"]
        item.unlink()
        nested.rmdir()
        top.rmdir()
        rev = next(
            r for r in f.batch_preview(cp)["reconstruction_candidates"] if r["path"] == name
        )["plan_revision"]
        recon = f.ok(
            "reconstruct_subtree",
            checkpoint=cp,
            path=name,
            expect=rev,
            confirm=True,
        )
        return cp, recon["reconstruction"], top, item

    def test_guarded_undo_quarantine_recover_and_clear_finalization(self):
        f = self.f
        cp, recon_id, top, item = self.make_lost_tree()
        st = f.ok("reconstruct_status", checkpoint=recon_id)
        self.assertEqual(st["state"], "complete")
        self.assertTrue(st["undoable"])
        undo_rev = st["undo_revision"]
        self.assertRegex(undo_rev, r"^[0-9a-f]{64}$")

        # confirm=false, other client, and stale expect denied without moving tree
        f.denied("undo_reconstruction", checkpoint=recon_id, expect=undo_rev)
        f.denied("undo_reconstruction", other=True, checkpoint=recon_id, expect=undo_rev, confirm=True)
        f.denied("undo_reconstruction", checkpoint=recon_id, expect="0" * 64, confirm=True)
        self.assertTrue(top.is_dir())

        # Unexpected third-party child blocks undo_revision and undo_reconstruction
        top_stat = top.stat()
        extra = top / "third_party.txt"
        extra.write_bytes(b"keep third party")
        st_extra = f.ok("reconstruct_status", checkpoint=recon_id)
        self.assertFalse(st_extra["undoable"])
        self.assertNotIn("undo_revision", st_extra)
        f.denied("undo_reconstruction", checkpoint=recon_id, expect=undo_rev, confirm=True)
        self.assertEqual(extra.read_bytes(), b"keep third party")
        extra.unlink()
        # Directory mtime mutation alone also keeps undo blocked until metadata matches
        self.assertFalse(f.ok("reconstruct_status", checkpoint=recon_id)["undoable"])
        os.utime(top, ns=(top_stat.st_atime_ns, top_stat.st_mtime_ns))

        # Modified child also blocks old undo_revision (and restoring bytes alone still differs on mtime)
        orig_stat = item.stat()
        orig_bytes = item.read_bytes()
        item.write_bytes(b"modified child")
        self.assertFalse(f.ok("reconstruct_status", checkpoint=recon_id)["undoable"])
        f.denied("undo_reconstruction", checkpoint=recon_id, expect=undo_rev, confirm=True)
        item.write_bytes(orig_bytes)
        self.assertFalse(f.ok("reconstruct_status", checkpoint=recon_id)["undoable"])
        os.utime(item, ns=(orig_stat.st_atime_ns, orig_stat.st_mtime_ns))

        # Fresh revision succeeds again once unchanged; quarantine retains tree
        fresh_rev = f.ok("reconstruct_status", checkpoint=recon_id)["undo_revision"]
        undone = f.ok("undo_reconstruction", checkpoint=recon_id, expect=fresh_rev, confirm=True)
        self.assertEqual(undone["state"], "quarantined")
        self.assertTrue(undone["quarantined"])
        self.assertFalse(top.exists())
        quarantine = self.root / f".mcp-reconstruct-undo-{recon_id}"
        self.assertTrue(quarantine.is_dir())
        # Historical source checkpoint preserved
        self.assertIn(cp, [c["checkpoint"] for c in f.ok("list")["checkpoints"]])

        # recover_reconstruction reverses quarantine cleanly when destination is absent
        f.denied("recover_reconstruction", checkpoint=recon_id)
        f.denied("recover_reconstruction", other=True, checkpoint=recon_id, confirm=True)
        rec = f.ok("recover_reconstruction", checkpoint=recon_id, confirm=True)
        self.assertTrue(rec["recovered"])
        self.assertEqual(rec["state"], "recovered_undo")
        self.assertTrue(top.is_dir())
        self.assertEqual(item.read_bytes(), orig_bytes)
        self.assertFalse(quarantine.exists())

        # Idempotent repeat recovery makes no duplicate changes
        rec2 = f.ok("recover_reconstruction", checkpoint=recon_id, confirm=True)
        self.assertFalse(rec2["recovered"])
        self.assertTrue(rec2["already_settled"])

        # Undo again, then test finalization rejects unexpected entry without deleting it
        undo_rev2 = f.ok("reconstruct_status", checkpoint=recon_id)["undo_revision"]
        f.ok("undo_reconstruction", checkpoint=recon_id, expect=undo_rev2, confirm=True)
        self.assertTrue(quarantine.is_dir())
        q_stat = quarantine.stat()
        foreign = quarantine / "unexpected.txt"
        foreign.write_bytes(b"do not delete")
        f.denied("clear", checkpoint=recon_id, confirm=True)
        self.assertEqual(foreign.read_bytes(), b"do not delete")
        self.assertTrue((quarantine / "nested/file.bin").exists())

        # Directory mtime mutation alone also keeps clear blocked, and missing grant denies even when metadata matches
        foreign.unlink()
        f.denied("clear", checkpoint=recon_id, confirm=True)
        os.utime(quarantine, ns=(q_stat.st_atime_ns, q_stat.st_mtime_ns))
        f.f.doc["clients"][0]["tools"].remove("rewind_clear")
        f.f.write_config()
        f.denied("clear", checkpoint=recon_id, confirm=True)
        self.assertTrue(quarantine.is_dir())

        # Authorized clear finalizes quarantine cleanly while retaining historical checkpoint
        f.f.doc["clients"][0]["tools"].append("rewind_clear")
        f.f.write_config()
        cleared = f.ok("clear", checkpoint=recon_id, confirm=True)
        self.assertEqual(cleared["cleared"], recon_id)
        self.assertTrue(cleared["finalized_quarantine"])
        self.assertFalse(quarantine.exists())
        self.assertFalse(top.exists())
        self.assertIn(cp, [c["checkpoint"] for c in f.ok("list")["checkpoints"]])

    def test_restart_persistence_and_downgrade_refusal_on_undo(self):
        f = self.f
        cp, recon_id, top, item = self.make_lost_tree("persist")
        undo_rev = f.ok("reconstruct_status", checkpoint=recon_id)["undo_revision"]
        f.ok("undo_reconstruction", checkpoint=recon_id, expect=undo_rev, confirm=True)

        # Restart retains quarantined status and refuses third-party destination collision on recover
        f.restart()
        st = f.ok("reconstruct_status", checkpoint=recon_id)
        self.assertEqual(st["state"], "quarantined")
        self.assertTrue(st["quarantine_present"])
        top.mkdir()
        (top / "third.txt").write_bytes(b"keep")
        f.denied("recover_reconstruction", checkpoint=recon_id, confirm=True)
        self.assertEqual((top / "third.txt").read_bytes(), b"keep")

        # Update lock/downgrade check
        ru = pru.RevocationUpdate()
        ru.f = f.f
        ru.bin = f.f.base / ".local/bin/veyl"
        ru.bin.parent.mkdir(parents=True, mode=0o700)
        cand = Path(os.environ.get("MCP_GATEWAY_BIN", pc.pf.BIN)).resolve()
        shutil.copy2(cand, ru.bin)
        prev_c = Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()
        b_prev = ru.bundle("prev6c3c", prev_c)
        b_cand = ru.bundle("cand6c3e", cand)
        for upd, bnd in ((ru.bin, b_prev), (b_prev / "veyl", b_prev)):
            ru.assert_reader_refused(upd, bnd)
            self.assertEqual(ru.bin.read_bytes(), cand.read_bytes())
        ru.success(ru.update(b_cand / "veyl", "--from-dir", b_cand))
        ru.installed(cand)


if __name__ == "__main__":
    unittest.main(verbosity=2)
