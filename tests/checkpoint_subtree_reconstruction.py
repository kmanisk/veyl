#!/usr/bin/env python3
"""Atomic deleted-subtree reconstruction positive and fail-closed negative controls."""
import hashlib
import os
from pathlib import Path
import stat
import unittest
from unittest.mock import patch

import project_checkpoints as pc


class SubtreeReconstruction(unittest.TestCase):
    def setUp(self):
        self.f = f = pc.ProjectCheckpoints()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.git("init", "-q")
        f.git("add", "a.txt", "b.txt")
        self.root = f.f.workspace

    def plan_row(self, checkpoint, path):
        rows = self.f.batch_preview(checkpoint).get("reconstruction_candidates", [])
        return next(r for r in rows if r["path"] == path)

    def reconstruct(self, checkpoint, path, expect=None, **extra):
        if expect is None:
            expect = self.plan_row(checkpoint, path)["plan_revision"]
        return self.f.ok(
            "reconstruct_subtree",
            checkpoint=checkpoint,
            path=path,
            expect=expect,
            confirm=True,
            **extra,
        )

    def test_reconstructs_nested_and_empty_dirs_with_exact_bytes_and_metadata(self):
        f = self.f
        top = self.root / "lost"
        nested = top / "nested"
        empty = top / "empty"
        nested.mkdir(parents=True)
        empty.mkdir()
        payload = nested / "data.bin"
        raw = b"\x00\x01\xfe\xffexact subtree payload"
        payload.write_bytes(raw)
        payload.chmod(0o444)
        file_times = (1_650_000_111_123_456_789, 1_660_000_222_987_654_321)
        os.utime(payload, ns=file_times)
        dir_times = (1_655_000_000_000_000_000, 1_655_000_000_111_222_333)
        os.utime(empty, ns=dir_times)
        os.utime(nested, ns=dir_times)
        os.utime(top, ns=dir_times)
        empty.chmod(0o750)
        nested.chmod(0o700)
        top.chmod(0o755)
        f.git("add", "lost/nested/data.bin")
        # Git reads the payload and may advance atime on relatime mounts.
        # Establish the intended metadata after indexing, before capture.
        os.utime(payload, ns=file_times)
        self.assertEqual((payload.stat().st_atime_ns, payload.stat().st_mtime_ns), file_times)
        index_before = (self.root / ".git/index").read_bytes()
        head_before = (self.root / ".git/HEAD").read_bytes()
        sibling_before = f.a.read_bytes()

        cp = f.ok("capture_tree", request_id="recon-basic")["checkpoint"]
        payload.unlink()
        empty.rmdir()
        nested.rmdir()
        top.rmdir()

        row = self.plan_row(cp, "lost")
        self.assertEqual(row["state"], "ready_for_planning")
        # confirm=false and wrong client must fail closed before mutation
        f.denied("reconstruct_subtree", checkpoint=cp, path="lost", expect=row["plan_revision"])
        f.denied("reconstruct_subtree", other=True, checkpoint=cp, path="lost",
                 expect=row["plan_revision"], confirm=True)

        res = self.reconstruct(cp, "lost", row["plan_revision"])
        self.assertTrue(res["confirmed"])
        self.assertEqual(res["state"], "complete")
        self.assertEqual(res["path"], "lost")
        self.assertRegex(res["reconstruction"], r"^[0-9a-f]{32}$")
        self.assertEqual(res["directories"], 3)
        self.assertEqual(res["files"], 1)

        self.assertTrue(top.is_dir() and nested.is_dir() and empty.is_dir())
        self.assertEqual(f.read_noatime(payload), raw)
        self.assertEqual(stat.S_IMODE(payload.stat().st_mode), 0o444)
        self.assertEqual(stat.S_IMODE(empty.stat().st_mode), 0o750)
        self.assertEqual(stat.S_IMODE(nested.stat().st_mode), 0o700)
        self.assertEqual(stat.S_IMODE(top.stat().st_mode), 0o755)
        pst = payload.stat()
        self.assertEqual((pst.st_atime_ns, pst.st_mtime_ns), file_times)
        self.assertEqual(top.stat().st_mtime_ns, dir_times[1])
        self.assertEqual(nested.stat().st_mtime_ns, dir_times[1])
        self.assertEqual(empty.stat().st_mtime_ns, dir_times[1])
        self.assertEqual((self.root / ".git/index").read_bytes(), index_before)
        self.assertEqual((self.root / ".git/HEAD").read_bytes(), head_before)
        self.assertEqual(f.a.read_bytes(), sibling_before)
        # No leftover staging artifacts in workspace
        self.assertEqual([p.name for p in self.root.iterdir() if p.name.startswith(".mcp-")], [])
        # Preview is now clean (no missing directories)
        self.assertNotIn("unavailable_directories", f.batch_preview(cp))

    def test_reconstructs_readonly_directory_metadata(self):
        f = self.f
        ro = self.root / "readonly-dir"
        ro.mkdir()
        inner = ro / "file.txt"
        inner.write_bytes(b"readonly parent")
        f.git("add", "readonly-dir/file.txt")
        ro.chmod(0o555)
        try:
            cp = f.ok("capture_tree", request_id="recon-ro")["checkpoint"]
        finally:
            ro.chmod(0o700)
        inner.unlink()
        ro.rmdir()
        res = self.reconstruct(cp, "readonly-dir")
        self.assertEqual(res["state"], "complete")
        self.assertEqual(stat.S_IMODE(ro.stat().st_mode), 0o555)
        self.assertEqual(inner.read_bytes(), b"readonly parent")
        ro.chmod(0o700)

    def test_rejects_existing_destination_symlink_type_conflict_and_changed_anchor(self):
        f = self.f
        anchor = self.root / "anchor"
        sub = anchor / "sub"
        sub.mkdir(parents=True)
        leaf = sub / "item.txt"
        leaf.write_bytes(b"hello")
        f.git("add", "anchor/sub/item.txt")
        cp = f.ok("capture_tree", request_id="recon-neg")["checkpoint"]
        plan_rev = None
        leaf.unlink()
        sub.rmdir()
        plan_rev = self.plan_row(cp, "anchor/sub")["plan_revision"]

        # 1) Regular file at destination blocks without overwrite
        sub.write_bytes(b"third party file")
        f.denied("reconstruct_subtree", checkpoint=cp, path="anchor/sub", expect=plan_rev, confirm=True)
        self.assertEqual(sub.read_bytes(), b"third party file")
        sub.unlink()

        # 2) Directory at destination blocks without merge
        sub.mkdir()
        third = sub / "keep.txt"
        third.write_bytes(b"keep")
        f.denied("reconstruct_subtree", checkpoint=cp, path="anchor/sub", expect=plan_rev, confirm=True)
        self.assertEqual(third.read_bytes(), b"keep")
        third.unlink()
        sub.rmdir()

        # 3) Symlink at destination blocks without following
        outside = f.f.base / "outside-target"
        outside.mkdir()
        sub.symlink_to(outside, target_is_directory=True)
        f.denied("reconstruct_subtree", checkpoint=cp, path="anchor/sub", expect=plan_rev, confirm=True)
        self.assertTrue(sub.is_symlink())
        self.assertEqual(list(outside.iterdir()), [])
        sub.unlink()

        # 4) Replaced anchor blocks even with previously obtained plan_revision
        anchor.rmdir()
        anchor.mkdir()
        f.denied("reconstruct_subtree", checkpoint=cp, path="anchor/sub", expect=plan_rev, confirm=True)
        self.assertFalse(sub.exists())

    def test_rejects_stale_revision_opaque_protected_and_legacy_records(self):
        f = self.f
        d = self.root / "pkg"
        d.mkdir()
        target = d / "file.txt"
        target.write_bytes(b"v1")
        f.git("add", "pkg/file.txt")
        cp1 = f.ok("capture_tree", request_id="recon-v1")["checkpoint"]
        target.write_bytes(b"v2")
        cp2 = f.ok("capture_tree", request_id="recon-v2")["checkpoint"]
        target.unlink()
        d.rmdir()

        rev1 = self.plan_row(cp1, "pkg")["plan_revision"]
        rev2 = self.plan_row(cp2, "pkg")["plan_revision"]
        # Stale/mismatched revision denied
        f.denied("reconstruct_subtree", checkpoint=cp1, path="pkg", expect=rev2, confirm=True)
        f.denied("reconstruct_subtree", checkpoint=cp1, path="pkg", expect="0" * 64, confirm=True)
        self.assertFalse(d.exists())

        # Opaque subtree rejected (separate clean tree)
        f_opq = pc.ProjectCheckpoints()
        self.addCleanup(f_opq.doCleanups)
        f_opq.setUp()
        f_opq.git("init", "-q")
        f_opq.git("add", "a.txt", "b.txt")
        opq = f_opq.f.workspace / "opq"
        opq.mkdir()
        (opq / "ignored.bin").write_bytes(b"secret")
        (f_opq.f.workspace / ".gitignore").write_text("opq/ignored.bin\n")
        f_opq.git("add", ".gitignore")
        cp_opq = f_opq.ok("capture_tree", request_id="recon-opq")["checkpoint"]
        (opq / "ignored.bin").unlink()
        opq.rmdir()
        f_opq.denied("reconstruct_subtree", checkpoint=cp_opq, path="opq", expect=rev1, confirm=True)
        # Protected path rejected
        f.denied("reconstruct_subtree", checkpoint=cp1, path=".git/hooks", expect=rev1, confirm=True)
        f.denied("reconstruct_subtree", checkpoint=cp1, path=".mcp-evil", expect=rev1, confirm=True)

        # Authorization: missing write_file or rewind_restore denied
        f.f.doc["clients"][0]["tools"].remove("write_file")
        f.f.write_config()
        f.denied("reconstruct_subtree", checkpoint=cp1, path="pkg", expect=rev1, confirm=True)
        f.f.doc["clients"][0]["tools"].append("write_file")
        f.f.doc["clients"][0]["tools"].remove("rewind_restore")
        f.f.write_config()
        f.denied("reconstruct_subtree", checkpoint=cp1, path="pkg", expect=rev1, confirm=True)

        # Previous 6C.3c capture lacks nothing? Wait: 6C.3b/0.9.6 capture lacks plan coverage
        other = pc.ProjectCheckpoints()
        self.addCleanup(other.doCleanups)
        other.setUp()
        other.git("init", "-q")
        other.git("add", "a.txt", "b.txt")
        old_dir = other.f.workspace / "old"
        old_dir.mkdir()
        other.f.stop(other.proc)
        with patch.object(pc.pf, "BIN", Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()):
            other.restart()
            cp_legacy = other.ok("capture_tree", request_id="recon-legacy")["checkpoint"]
            other.f.stop(other.proc)
        other.restart()
        old_dir.rmdir()
        other.denied("reconstruct_subtree", checkpoint=cp_legacy, path="old", expect="0" * 64, confirm=True)
        self.assertFalse(old_dir.exists())


if __name__ == "__main__":
    unittest.main(verbosity=2)
