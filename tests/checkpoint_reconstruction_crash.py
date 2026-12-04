#!/usr/bin/env python3
"""Real SIGKILL crash-consistency tests across all 6C.3e reconstruction, undo, and clear boundaries."""
import os
from pathlib import Path
import stat
import unittest
from unittest.mock import patch

import project_checkpoints as pc


class ReconstructionCrashHooks(unittest.TestCase):
    def setUp(self):
        self.f = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init", "-q")
        f.git("add", "a.txt", "b.txt")
        self.root = f.f.workspace

    def capture_lost(self, name="lost", mode=0o755, file_mode=0o444):
        f = self.f
        top = self.root / name
        sub = top / "nested"
        sub.mkdir(parents=True)
        payload = sub / "item.bin"
        raw = b"\x00\x01\xffcrash-consistency-payload"
        payload.write_bytes(raw)
        f.git("add", f"{name}/nested/item.bin")
        payload.chmod(file_mode)
        sub.chmod(mode)
        top.chmod(mode)
        try:
            cp = f.ok("capture_tree", request_id=f"cap-{name}")["checkpoint"]
        finally:
            top.chmod(0o700)
            sub.chmod(0o700)
        payload.unlink()
        sub.rmdir()
        top.rmdir()
        f.git("rm", "--cached", "-q", f"{name}/nested/item.bin")
        rev = next(
            r for r in f.batch_preview(cp)["reconstruction_candidates"] if r["path"] == name
        )["plan_revision"]
        return cp, rev, top, sub, payload, raw

    def single_recon_id(self):
        timeshift = self.f.f.config.parent / "timeshift"
        dirs = [p for p in timeshift.rglob("reconstructions/*") if p.is_dir()]
        self.assertEqual(len(dirs), 1, dirs)
        return dirs[0].name

    def expect_sigkill(self, crash_point, action, **kwargs):
        self.f.f.stop(self.f.proc)
        with patch.dict(os.environ, {"VEYL_TEST_RECONSTRUCT_CRASH": crash_point}):
            self.f.restart()
            with self.assertRaises(Exception):
                self.f.call(action, **kwargs)
        self.f.restart()

    def test_pre_rename_sigkill_aborts_and_never_replays_or_deletes_third_party(self):
        for point in ("after_intent", "after_stage_create", "after_stage_populate", "before_rename"):
            with self.subTest(point=point):
                f = pc.ProjectCheckpoints()
                self.addCleanup(f.doCleanups)
                f.setUp()
                f.git("init", "-q")
                f.git("add", "a.txt", "b.txt")
                top = f.f.workspace / "pre"
                sub = top / "nested"
                sub.mkdir(parents=True)
                item = sub / "data.bin"
                item.write_bytes(b"pre-rename-bytes")
                f.git("add", "pre/nested/data.bin")
                top.chmod(0o555)
                sub.chmod(0o555)
                try:
                    cp = f.ok("capture_tree", request_id=f"pre-{point}")["checkpoint"]
                finally:
                    top.chmod(0o700)
                    sub.chmod(0o700)
                item.unlink()
                sub.rmdir()
                top.rmdir()
                rev = next(
                    r for r in f.batch_preview(cp)["reconstruction_candidates"] if r["path"] == "pre"
                )["plan_revision"]

                f.f.stop(f.proc)
                with patch.dict(os.environ, {"VEYL_TEST_RECONSTRUCT_CRASH": point}):
                    f.restart()
                    with self.assertRaises(Exception):
                        f.call("reconstruct_subtree", checkpoint=cp, path="pre", expect=rev, confirm=True)
                f.restart()

                recon_dirs = [p for p in (f.f.config.parent / "timeshift").rglob("reconstructions/*") if p.is_dir()]
                self.assertEqual(len(recon_dirs), 1)
                recon_id = recon_dirs[0].name

                # Preview/restore and source clear blocked while unsettled
                f.denied("preview_tree", checkpoint=cp)
                f.denied("clear", checkpoint=cp, confirm=True)
                f.denied("clear", checkpoint=recon_id, confirm=True)

                # Third-party content placed at destination before recovery must be preserved untouched
                top.mkdir()
                keep = top / "user.txt"
                keep.write_bytes(b"third-party survivor")

                rec = f.ok("recover_reconstruction", checkpoint=recon_id, confirm=True)
                self.assertEqual(rec["state"], "aborted")
                self.assertTrue(rec["recovered"])
                self.assertEqual(keep.read_bytes(), b"third-party survivor")
                self.assertFalse((f.f.workspace / f".mcp-reconstruct-{recon_id}").exists())

                # Repeat recovery is idempotent with no duplicate effects
                rec2 = f.ok("recover_reconstruction", checkpoint=recon_id, confirm=True)
                self.assertFalse(rec2["recovered"])
                self.assertTrue(rec2["already_settled"])
                self.assertEqual(keep.read_bytes(), b"third-party survivor")

    def test_foreign_entry_in_stage_refuses_cleanup(self):
        cp, rev, top, _, _, _ = self.capture_lost("foreign", mode=0o755, file_mode=0o644)
        self.expect_sigkill("before_rename", "reconstruct_subtree", checkpoint=cp, path="foreign", expect=rev, confirm=True)
        recon_id = self.single_recon_id()
        stage = self.root / f".mcp-reconstruct-{recon_id}"
        self.assertTrue(stage.is_dir())
        rogue = stage / "rogue.txt"
        rogue.write_bytes(b"foreign entry")
        self.f.denied("recover_reconstruction", checkpoint=recon_id, confirm=True)
        self.assertEqual(rogue.read_bytes(), b"foreign entry")

    def test_post_rename_sigkill_finishes_verification_and_supports_undo(self):
        for point in ("after_rename", "before_outcome"):
            with self.subTest(point=point):
                f = pc.ProjectCheckpoints()
                self.addCleanup(f.doCleanups)
                f.setUp()
                f.git("init", "-q")
                f.git("add", "a.txt", "b.txt")
                top = f.f.workspace / "post"
                top.mkdir()
                item = top / "ok.bin"
                item.write_bytes(b"post-rename-bytes")
                f.git("add", "post/ok.bin")
                cp = f.ok("capture_tree", request_id=f"post-{point}")["checkpoint"]
                item.unlink()
                top.rmdir()
                rev = next(
                    r for r in f.batch_preview(cp)["reconstruction_candidates"] if r["path"] == "post"
                )["plan_revision"]

                f.f.stop(f.proc)
                with patch.dict(os.environ, {"VEYL_TEST_RECONSTRUCT_CRASH": point}):
                    f.restart()
                    with self.assertRaises(Exception):
                        f.call("reconstruct_subtree", checkpoint=cp, path="post", expect=rev, confirm=True)
                f.restart()
                recon_id = [p for p in (f.f.config.parent / "timeshift").rglob("reconstructions/*") if p.is_dir()][0].name
                rec = f.ok("recover_reconstruction", checkpoint=recon_id, confirm=True)
                self.assertEqual(rec["state"], "complete")
                self.assertTrue(rec["recovered"])
                self.assertEqual(item.read_bytes(), b"post-rename-bytes")
                st = f.ok("reconstruct_status", checkpoint=recon_id)
                self.assertTrue(st["undoable"])
                f.ok("undo_reconstruction", checkpoint=recon_id, expect=st["undo_revision"], confirm=True)
                f.ok("clear", checkpoint=recon_id, confirm=True)

    def test_undo_and_clear_sigkill_boundaries_recover_safely(self):
        # 1) undo_after_intent cleanly aborts undo without touching reconstructed tree
        cp, rev, top, _, item, raw = self.capture_lost("undo-intent")
        recon_id = self.f.ok("reconstruct_subtree", checkpoint=cp, path="undo-intent", expect=rev, confirm=True)["reconstruction"]
        undo_rev = self.f.ok("reconstruct_status", checkpoint=recon_id)["undo_revision"]
        self.expect_sigkill("undo_after_intent", "undo_reconstruction", checkpoint=recon_id, expect=undo_rev, confirm=True)
        rec = self.f.ok("recover_reconstruction", checkpoint=recon_id, confirm=True)
        self.assertEqual(rec["state"], "complete")
        self.assertEqual(self.f.read_noatime(item), raw)
        # Can undo cleanly now
        undo_rev2 = self.f.ok("reconstruct_status", checkpoint=recon_id)["undo_revision"]
        self.f.ok("undo_reconstruction", checkpoint=recon_id, expect=undo_rev2, confirm=True)
        self.f.ok("clear", checkpoint=recon_id, confirm=True)

        # 2) undo_after_rename + undo_before_outcome recover back to destination
        for point in ("undo_after_rename", "undo_before_outcome"):
            with self.subTest(point=point):
                cp2, rev2, top2, _, item2, raw2 = self.capture_lost(f"u-{point}")
                rid2 = self.f.ok("reconstruct_subtree", checkpoint=cp2, path=f"u-{point}", expect=rev2, confirm=True)["reconstruction"]
                urev2 = self.f.ok("reconstruct_status", checkpoint=rid2)["undo_revision"]
                self.expect_sigkill(point, "undo_reconstruction", checkpoint=rid2, expect=urev2, confirm=True)
                rec2 = self.f.ok("recover_reconstruction", checkpoint=rid2, confirm=True)
                self.assertEqual(rec2["state"], "recovered_undo")
                self.assertEqual(self.f.read_noatime(item2), raw2)

        # 3) clear_after_marker and clear_after_finalize resume clear and retain historical cp
        for point in ("clear_after_marker", "clear_after_finalize"):
            with self.subTest(point=point):
                cp3, rev3, top3, _, _, _ = self.capture_lost(f"c-{point}")
                rid3 = self.f.ok("reconstruct_subtree", checkpoint=cp3, path=f"c-{point}", expect=rev3, confirm=True)["reconstruction"]
                urev3 = self.f.ok("reconstruct_status", checkpoint=rid3)["undo_revision"]
                self.f.ok("undo_reconstruction", checkpoint=rid3, expect=urev3, confirm=True)
                self.expect_sigkill(point, "clear", checkpoint=rid3, confirm=True)
                self.f.denied("recover_reconstruction", checkpoint=rid3, confirm=True)
                res = self.f.ok("clear", checkpoint=rid3, confirm=True)
                self.assertEqual(res["cleared"], rid3)
                self.assertFalse((self.root / f".mcp-reconstruct-undo-{rid3}").exists())
                self.assertIn(cp3, [c["checkpoint"] for c in self.f.ok("list")["checkpoints"]])


if __name__ == "__main__":
    unittest.main(verbosity=2)
