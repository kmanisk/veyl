#!/usr/bin/env python3
"""Actual MCP requests for bounded project checkpoints, isolated disposable state."""
import hashlib
import json
import os
import subprocess
import threading
import time
import unittest

import product_features as pf

TOOL = "project_checkpoint"

class ProjectCheckpoints(unittest.TestCase):
    def setUp(self):
        f = self.f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc["policy_version"] = 4
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False, tools=["read_file", TOOL])
        f.doc["clients"][0]["tools"] += ["write_file", "rewind", "rewind_restore", "rewind_clear"]
        f.write_config()
        self.proc = f.start()
        self.session = f.connect()
        self.other = f.connect(pf.OTHER_TOKEN)
        self.a = f.workspace / "a.txt"
        self.b = f.workspace / "b.txt"
        self.new = f.workspace / "new.txt"
        self.a.write_text("original a\n")
        self.b.write_text("original b\n")
        self.b.chmod(0o640)

    def call(self, action, other=False, **args):
        return self.f.call(TOOL, {"action":action, **args}, self.other if other else self.session,
                           pf.OTHER_TOKEN if other else pf.TOKEN)

    def ok(self, action, **args):
        result = self.call(action, **args)
        self.assertFalse(result["isError"], result)
        return json.loads(result["content"][0]["text"])

    def denied(self, action, **args):
        self.assertTrue(self.call(action, **args)["isError"], (action, args))

    def capture(self, key="turn-1"):
        return self.ok("capture", request_id=key, paths=["b.txt", "a.txt", "new.txt"])["checkpoint"]

    def preview(self, checkpoint):
        return {f["path"]:f for f in self.ok("preview", checkpoint=checkpoint)["files"]}

    def restore(self, checkpoint, path, expect, **extra):
        return self.ok("restore", checkpoint=checkpoint, path=path, expect=expect, confirm=True, **extra)

    def restart(self):
        self.f.stop(self.proc)
        self.proc = self.f.start()
        self.session = self.f.connect()
        self.other = self.f.connect(pf.OTHER_TOKEN)

    def git(self, *args):
        return subprocess.check_output(["/usr/bin/git", "-c", "core.hooksPath=/dev/null", *args],
            cwd=self.f.workspace, env={"HOME":str(self.f.base),"PATH":"/usr/bin:/bin","GIT_CONFIG_NOSYSTEM":"1"},
            stderr=subprocess.DEVNULL, timeout=5)

    def batch_preview(self, checkpoint):
        return self.ok("preview_tree",checkpoint=checkpoint)

    def batch_restore(self, checkpoint, revision=None):
        if revision is None:
            revision=self.batch_preview(checkpoint)["revision"]
        return self.ok("restore_tree",checkpoint=checkpoint,expect=revision,confirm=True)

    def test_batch_mixed_restore_and_undo(self):
        self.git("init","-q")
        (self.f.workspace/".gitignore").write_text("ignored.txt\n")
        ignored=self.f.workspace/"ignored.txt"
        ignored.write_bytes(b"leave alone")
        old=b"\x00\xff"*40000
        self.a.write_bytes(old)
        self.a.chmod(0o751)
        self.git("add","a.txt","b.txt",".gitignore")
        times=(1_650_000_000_123_456_789,1_660_000_000_987_654_321)
        os.utime(self.a,ns=times)
        os.utime(self.b,ns=times)
        index=self.f.workspace/".git/index"
        head=self.f.workspace/".git/HEAD"
        before=(index.read_bytes(),head.read_bytes())
        checkpoint=self.ok("capture_tree",request_id="batch")["checkpoint"]
        self.a.write_bytes(b"\xffnew")
        self.a.chmod(0o600)
        self.b.unlink()
        self.new.write_bytes(b"\xffcreated")
        preview=self.batch_preview(checkpoint)
        self.assertEqual({e["path"]:e["state"] for e in preview["changes"]},
                         {"a.txt":"modified","b.txt":"deleted","new.txt":"created"})
        self.denied("restore_tree",checkpoint=checkpoint,expect=preview["revision"],confirm=False)
        self.denied("restore_tree",other=True,checkpoint=checkpoint,expect=preview["revision"],confirm=True)
        self.a.write_bytes(b"\xffchanged")
        self.denied("restore_tree",checkpoint=checkpoint,expect=preview["revision"],confirm=True)
        self.assertFalse(self.b.exists())
        self.assertTrue(self.new.exists())
        result=self.batch_restore(checkpoint)
        self.assertTrue(result["confirmed"])
        self.assertEqual(result["state"],"complete")
        self.assertEqual({p["status"] for p in result["paths"]},{"restored"})
        undo=result["undo_checkpoint"]
        audit=[json.loads(line) for line in self.f.audit.read_text().splitlines()]
        staged=[r for r in audit if r.get("tool")=="write_file" and r.get("staging")]
        self.assertEqual([r["phase"] for r in staged],["intent","success","intent","success"])
        self.assertEqual(staged[0]["staging"],staged[1]["staging"])
        self.assertEqual(staged[2]["staging"],staged[3]["staging"])
        self.assertNotEqual(staged[0]["staging"]["name"],staged[2]["staging"]["name"])
        self.assertEqual(self.read_noatime(self.a),old)
        self.assertEqual(self.read_noatime(self.b),b"original b\n")
        self.assertFalse(self.new.exists())
        self.assertEqual(self.a.stat().st_mode&0o777,0o751)
        for p in (self.a,self.b):
            st=p.stat()
            self.assertEqual((st.st_atime_ns,st.st_mtime_ns),times)
        self.assertEqual((index.read_bytes(),head.read_bytes()),before)
        self.assertEqual(self.read_noatime(ignored),b"leave alone")
        self.restart()
        durable=self.ok("batch_status",checkpoint=undo)
        self.assertEqual(durable["paths"],result["paths"])
        self.denied("batch_status",other=True,checkpoint=undo)
        self.denied("clear",checkpoint=undo,confirm=False)
        unrelated=self.f.workspace/"unrelated.txt"
        unrelated.write_text("not part of undo")
        self.batch_restore(undo)
        self.assertEqual(self.read_noatime(self.a),b"\xffchanged")
        self.assertEqual(self.a.stat().st_mode&0o777,0o600)
        self.assertFalse(self.b.exists())
        self.assertEqual(self.read_noatime(self.new),b"\xffcreated")
        self.assertEqual(unrelated.read_text(),"not part of undo")
        self.ok("clear",checkpoint=undo,confirm=True)
        self.denied("batch_status",checkpoint=undo)
        self.assertFalse(any(r["checkpoint"]==undo for r in self.ok("list")["checkpoints"]))

    def test_batch_reports_unsupported_paths_and_receipt_tamper(self):
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="batch-skips")["checkpoint"]
        self.a.write_text("changed a")
        self.b.write_text("changed b")
        os.setxattr(self.b,"user.batch",b"preserve")
        result=self.batch_restore(checkpoint)
        self.assertEqual({p["path"]:p["status"] for p in result["paths"]},
                         {"a.txt":"restored","b.txt":"skipped"})
        self.assertEqual(self.read_noatime(self.a),b"original a\n")
        self.assertEqual(self.read_noatime(self.b),b"changed b")
        self.assertEqual(os.getxattr(self.b,"user.batch"),b"preserve")
        undo=result["undo_checkpoint"]
        namespace=self.f.config.parent/"timeshift"/hashlib.sha256(str(self.f.config).encode()).hexdigest()
        store=namespace/("project-"+hashlib.sha256(b"primary").hexdigest())
        outcome=store/"batches"/undo/"0-outcome"
        raw=outcome.read_bytes()
        outcome.write_bytes(raw.replace(b"restored",b"tampered"))
        self.assertNotEqual(outcome.read_bytes(),raw)
        self.denied("batch_status",checkpoint=undo)
        outcome.write_bytes(raw)
        self.assertEqual(self.ok("batch_status",checkpoint=undo)["paths"],result["paths"])
        foreign=outcome.parent/"foreign"
        foreign.write_bytes(b"must not delete")
        foreign.chmod(0o600)
        self.denied("clear",checkpoint=undo,confirm=True)
        self.assertEqual(foreign.read_bytes(),b"must not delete")
        foreign.unlink()
        self.ok("clear",checkpoint=undo,confirm=True)

    def test_batch_all_skipped_and_empty_comparison(self):
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="batch-all-skipped")["checkpoint"]
        empty=self.batch_restore(checkpoint)
        self.assertFalse(empty["confirmed"])
        self.assertEqual(empty["paths"],[])
        self.assertIsNone(empty["undo_checkpoint"])
        for p in (self.a,self.b):
            p.write_text("preserve unsupported")
            os.setxattr(p,"user.batch",b"preserve")
        result=self.batch_restore(checkpoint)
        self.assertTrue(result["confirmed"])
        self.assertEqual(result["state"],"complete")
        self.assertEqual({p["path"]:p["status"] for p in result["paths"]},
                         {"a.txt":"skipped","b.txt":"skipped"})
        undo=result["undo_checkpoint"]
        self.assertIsNotNone(undo)
        self.restart()
        self.assertEqual(self.ok("batch_status",checkpoint=undo)["paths"],result["paths"])
        self.denied("batch_status",other=True,checkpoint=undo)
        for p in (self.a,self.b):
            self.assertEqual(self.read_noatime(p),b"preserve unsupported")
            self.assertEqual(os.getxattr(p,"user.batch"),b"preserve")
        self.ok("clear",checkpoint=undo,confirm=True)
        self.denied("batch_status",checkpoint=undo)

    def test_batch_directory_pruning_and_inode_preserving_undo(self):
        self.git("init","-q")
        root=self.f.workspace
        kept=root/"kept"
        kept.mkdir()
        old=root/"old-directory"
        old.mkdir()
        old_inode=old.stat().st_ino
        (root/".gitignore").write_text("ignored-dir/\nwith-ignored/secret\n")
        self.git("add","a.txt","b.txt",".gitignore")
        checkpoint=self.ok("capture_tree",request_id="prune-dirs")["checkpoint"]
        time.sleep(0.02)
        moved=root/"moved-old-directory"
        old.rename(moved)
        top=root/"newdir"
        leaf=top/"inner"
        leaf.mkdir(parents=True)
        file=leaf/"file.bin"
        file.write_bytes(b"\x00\xff"*40000)
        file.chmod(0o751)
        times=(1_650_000_000_123_456_789,1_660_000_000_987_654_321)
        os.utime(file,ns=times)
        only=root/"only-empty"
        deeper=only/"deeper"
        deeper.mkdir(parents=True)
        ignored=root/"ignored-dir"
        ignored.mkdir()
        with_ignored=root/"with-ignored"
        with_ignored.mkdir()
        (with_ignored/"secret").write_text("preserve")
        protected=root/"with-xattr"
        protected.mkdir()
        os.setxattr(protected,"user.batch",b"preserve")
        identities={p.relative_to(root).as_posix():p.stat().st_ino for p in (top,leaf,only,deeper)}
        index=(root/".git/index").read_bytes()
        head=(root/".git/HEAD").read_bytes()
        preview=self.batch_preview(checkpoint)
        self.assertEqual({d["path"] for d in preview["directories"]},
                         {"newdir","newdir/inner","only-empty","only-empty/deeper",
                          "with-ignored","with-xattr","moved-old-directory"})
        self.denied("restore_tree",checkpoint=checkpoint,expect=preview["revision"],confirm=False)
        deeper.chmod(0o750 if deeper.stat().st_mode&0o777 != 0o750 else 0o700)
        self.denied("restore_tree",checkpoint=checkpoint,expect=preview["revision"],confirm=True)
        result=self.batch_restore(checkpoint)
        self.assertEqual(result["state"],"complete",result)
        directories=[r for r in result["paths"] if r.get("kind")=="directory"]
        self.assertEqual({r["path"]:r["status"] for r in directories},
            {**{p:"pruned" for p in identities},"with-ignored":"skipped","with-xattr":"skipped",
             "moved-old-directory":"skipped"})
        self.assertEqual([r["path"] for r in directories[:2]],["newdir/inner","only-empty/deeper"])
        self.assertTrue(kept.is_dir())
        self.assertEqual(moved.stat().st_ino,old_inode)
        self.assertTrue(ignored.is_dir())
        self.assertEqual((with_ignored/"secret").read_text(),"preserve")
        self.assertEqual(os.getxattr(protected,"user.batch"),b"preserve")
        self.assertFalse(top.exists())
        self.assertFalse(only.exists())
        undo=result["undo_checkpoint"]
        self.assertEqual({p.stat().st_ino for p in root.glob(".mcp-batch-dir-*")},set(identities.values()))
        self.restart()
        self.assertEqual(self.ok("batch_status",checkpoint=undo)["paths"],result["paths"])
        self.denied("batch_status",checkpoint=undo,other=True)
        self.denied("preview_tree",checkpoint=undo)
        self.denied("recover_batch_delete",checkpoint=undo,path="newdir/inner",confirm=True)
        self.denied("recover_batch_delete",checkpoint=undo,path="newdir",confirm=False)
        self.denied("recover_batch_delete",checkpoint=undo,path="newdir",confirm=True,other=True)
        top.mkdir()
        self.denied("recover_batch_delete",checkpoint=undo,path="newdir",confirm=True)
        top.rmdir()
        for path in ("newdir","newdir/inner","only-empty","only-empty/deeper"):
            self.ok("recover_batch_delete",checkpoint=undo,path=path,confirm=True)
            self.assertEqual((root/path).stat().st_ino,identities[path])
        self.assertEqual(list(root.glob(".mcp-batch-dir-*")),[])
        self.batch_restore(undo)
        self.assertEqual(self.read_noatime(file),b"\x00\xff"*40000)
        self.assertEqual(file.stat().st_mode&0o777,0o751)
        self.assertEqual((file.stat().st_atime_ns,file.stat().st_mtime_ns),times)
        self.assertEqual((root/".git/index").read_bytes(),index)
        self.assertEqual((root/".git/HEAD").read_bytes(),head)
        self.ok("clear",checkpoint=undo,confirm=True)

    def test_batch_directory_inventory_ignores_large_opaque_subtrees(self):
        root=self.f.workspace
        self.git("init","-q")
        (root/".gitignore").write_text("ignored-tree/\n")
        ignored=root/"ignored-tree"
        ignored.mkdir()
        for i in range(300):
            (ignored/f"dir-{i}").mkdir()
        self.git("add","a.txt","b.txt",".gitignore")
        checkpoint=self.ok("capture_tree",request_id="opaque-dirs")["checkpoint"]
        time.sleep(0.02)
        fresh=root/"fresh"
        fresh.mkdir()
        result=self.batch_restore(checkpoint)
        self.assertEqual(result["state"],"complete",result)
        self.assertEqual([(p["path"],p["status"]) for p in result["paths"]],[("fresh","pruned")])
        self.assertFalse(fresh.exists())
        self.assertEqual(len(list(ignored.iterdir())),300)
        self.ok("clear",checkpoint=result["undo_checkpoint"],confirm=True)
        self.assertEqual(list(root.glob(".mcp-batch-dir-*")),[])

    def test_batch_directory_pruning_crash_recovery(self):
        import http.client
        from unittest.mock import patch
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="prune-crash")["checkpoint"]
        time.sleep(0.02)
        root=self.f.workspace
        parent=root/"newdir"
        leaf=parent/"inner"
        leaf.mkdir(parents=True)
        file=leaf/"file.bin"
        file.write_bytes(b"\x00created")
        inode=leaf.stat().st_ino
        revision=self.batch_preview(checkpoint)["revision"]
        self.f.stop(self.proc)
        with patch.dict(os.environ,{"VEYL_TEST_BATCH_DIR_CRASH":"after_prune_rename"}):
            self.proc=self.f.start()
        self.session=self.f.connect()
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            self.call("restore_tree",checkpoint=checkpoint,expect=revision,confirm=True)
        self.assertEqual(self.proc.wait(timeout=5),97)
        self.restart()
        undo=next(r["checkpoint"] for r in self.ok("list")["checkpoints"] if r["request_id"].startswith("batch:"))
        status=self.ok("batch_status",checkpoint=undo)
        self.assertEqual(status["state"],"interrupted_or_uncertain")
        directories={r["path"]:r for r in status["paths"] if r.get("kind")=="directory"}
        self.assertEqual(directories["newdir/inner"]["status"],"uncertain")
        self.assertTrue(directories["newdir/inner"]["retained_for_undo"])
        self.assertEqual(directories["newdir"]["status"],"not_started")
        self.assertFalse(leaf.exists())
        self.assertTrue(parent.is_dir())
        held,=root.glob(".mcp-batch-dir-*")
        self.assertEqual(held.stat().st_ino,inode)
        self.f.stop(self.proc)
        with patch.dict(os.environ,{"VEYL_TEST_BATCH_DIR_CRASH":"after_recover_rename"}):
            self.proc=self.f.start()
        self.session=self.f.connect()
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            self.call("recover_batch_delete",checkpoint=undo,path="newdir/inner",confirm=True)
        self.assertEqual(self.proc.wait(timeout=5),98)
        self.restart()
        self.ok("recover_batch_delete",checkpoint=undo,path="newdir/inner",confirm=True)
        self.assertEqual(leaf.stat().st_ino,inode)
        self.assertEqual(list(root.glob(".mcp-batch-dir-*")),[])
        self.batch_restore(undo)
        self.assertEqual(self.read_noatime(file),b"\x00created")

    def test_batch_directory_pruning_clear_crash(self):
        import http.client
        from unittest.mock import patch
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="prune-clear")["checkpoint"]
        time.sleep(0.02)
        root=self.f.workspace
        leaf=root/"newdir"/"inner"
        leaf.mkdir(parents=True)
        (leaf/"file.bin").write_bytes(b"created")
        undo=self.batch_restore(checkpoint)["undo_checkpoint"]
        self.assertEqual(len(list(root.glob(".mcp-batch-dir-*"))),2)
        self.f.stop(self.proc)
        with patch.dict(os.environ,{"VEYL_TEST_BATCH_DIR_CRASH":"after_finalize_rmdir"}):
            self.proc=self.f.start()
        self.session=self.f.connect()
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            self.call("clear",checkpoint=undo,confirm=True)
        self.assertEqual(self.proc.wait(timeout=5),99)
        self.restart()
        self.assertEqual(self.ok("batch_status",checkpoint=undo)["state"],"clearing")
        self.ok("clear",checkpoint=undo,confirm=True)
        self.denied("batch_status",checkpoint=undo)
        self.assertEqual(list(root.glob(".mcp-batch-dir-*")),[])
        self.assertFalse((root/"newdir").exists())

    def test_batch_interruption_receipts(self):
        import http.client
        from unittest.mock import patch
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="batch-crash")["checkpoint"]
        self.a.write_text("modified a")
        self.b.write_text("modified b")
        self.new.write_text("created")
        revision=self.batch_preview(checkpoint)["revision"]
        self.f.stop(self.proc)
        with patch.dict(os.environ,{"VEYL_TEST_BATCH_CRASH_INTENT":"1"}):
            self.proc=self.f.start()
        self.session=self.f.connect()
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            self.call("restore_tree",checkpoint=checkpoint,expect=revision,confirm=True)
        self.assertEqual(self.proc.wait(timeout=5),93)
        self.restart()
        undo=next(r["checkpoint"] for r in self.ok("list")["checkpoints"] if r["request_id"].startswith("batch:"))
        status=self.ok("batch_status",checkpoint=undo)
        self.assertEqual(status["state"],"interrupted_or_uncertain")
        self.assertEqual({p["path"]:p["status"] for p in status["paths"]},
                         {"a.txt":"restored","b.txt":"uncertain","new.txt":"not_started"})
        self.assertEqual(self.read_noatime(self.a),b"original a\n")
        self.assertEqual(self.read_noatime(self.b),b"modified b")
        self.assertEqual(self.read_noatime(self.new),b"created")
        self.assertEqual(list(self.f.workspace.glob(".mcp-stage-*")),[])
        # No automatic replay. New explicit revision may restore remaining paths.
        self.batch_restore(checkpoint)
        self.assertEqual(self.read_noatime(self.b),b"original b\n")
        self.assertFalse(self.new.exists())
        self.assertEqual(self.ok("batch_status",checkpoint=undo)["paths"],status["paths"])

    def test_batch_quarantine_interruption(self):
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="batch-delete-crash")["checkpoint"]
        self.new.write_bytes(b"\xff\x00"*40000)
        self.new.chmod(0o751)
        times=(1_650_000_000_123_456_789,1_660_000_000_987_654_321)
        os.utime(self.new,ns=times)
        inode=self.new.stat().st_ino
        revision=self.batch_preview(checkpoint)["revision"]
        self.start_delete_crash("after_quarantine_rename")
        self.expect_delete_crash("restore_tree",checkpoint=checkpoint,expect=revision,confirm=True)
        self.restart()
        undo=next(r["checkpoint"] for r in self.ok("list")["checkpoints"] if r["request_id"].startswith("batch:"))
        status=self.ok("batch_status",checkpoint=undo)
        path,=status["paths"]
        self.assertEqual(path["path"],"new.txt")
        self.assertEqual(path["status"],"uncertain")
        self.assertTrue(path["quarantine_pending"])
        self.assertFalse(self.new.exists())
        q,=self.f.workspace.glob(".mcp-delete-*")
        self.assertEqual(q.stat().st_ino,inode)
        self.denied("recover_batch_delete",checkpoint=undo,path="new.txt",confirm=False)
        self.denied("recover_batch_delete",other=True,checkpoint=undo,path="new.txt",confirm=True)
        self.denied("clear",checkpoint=undo,confirm=True)
        self.ok("recover_batch_delete",checkpoint=undo,path="new.txt",confirm=True)
        self.assertEqual(self.new.stat().st_ino,inode)
        self.assertEqual(self.new.stat().st_mode&0o777,0o751)
        self.assertEqual((self.new.stat().st_atime_ns,self.new.stat().st_mtime_ns),times)
        self.assertEqual(self.read_noatime(self.new),b"\xff\x00"*40000)
        self.assertFalse(q.exists())
        path,=self.ok("batch_status",checkpoint=undo)["paths"]
        self.assertTrue(path["recovered"])
        self.assertFalse(path["quarantine_pending"])
        self.ok("clear",checkpoint=undo,confirm=True)

    def test_batch_clear_interruption_retries_safely(self):
        import http.client
        from unittest.mock import patch
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="clear-batch")["checkpoint"]
        self.a.write_text("modified a")
        undo=self.batch_restore(checkpoint)["undo_checkpoint"]
        for phase,exit_code in (("after_marker",95),("after_record",96)):
            self.f.stop(self.proc)
            with patch.dict(os.environ,{"VEYL_TEST_BATCH_CLEAR_CRASH":phase}):
                self.proc=self.f.start()
            self.session=self.f.connect()
            with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
                self.call("clear",checkpoint=undo,confirm=True)
            self.assertEqual(self.proc.wait(timeout=5),exit_code)
            self.restart()
            if phase=="after_marker":
                self.assertEqual(self.ok("batch_status",checkpoint=undo)["state"],"clearing")
                self.denied("preview_tree",checkpoint=undo)
            else:
                self.denied("batch_status",checkpoint=undo)
        self.ok("clear",checkpoint=undo,confirm=True)
        self.denied("clear",checkpoint=undo,confirm=True)
        self.assertEqual(self.read_noatime(self.a),b"original a\n")
        namespace=self.f.config.parent/"timeshift"/hashlib.sha256(str(self.f.config).encode()).hexdigest()
        store=namespace/("project-"+hashlib.sha256(b"primary").hexdigest())
        self.assertEqual(list((store/"batches").iterdir()),[])

    def test_git_tree_capture_and_ignore(self):
        self.git("init", "-q")
        (self.f.workspace/".gitignore").write_text("ignored.txt\ntracked-ignore.txt\n")
        (self.f.workspace/"ignored.txt").write_text("never captured")
        (self.f.workspace/"tracked-ignore.txt").write_text("tracked")
        self.git("add", "-f", "a.txt", "b.txt", "tracked-ignore.txt")
        for n in range(20):
            (self.f.workspace/f"leaf-{n}.txt").write_bytes(b"x"*65536)
        index = self.f.workspace/".git/index"
        original_index = index.read_bytes()
        original_head = (self.f.workspace/".git/HEAD").read_bytes()
        self.a.write_text("unstaged before")
        result = self.ok("capture_tree", request_id="tree-one")
        checkpoint = result["checkpoint"]
        self.assertTrue(result["whole_project"])
        self.assertEqual(result["files"], 24)
        files = self.preview(checkpoint)
        self.assertNotIn("ignored.txt", files)
        self.assertIn("tracked-ignore.txt", files)
        self.a.write_text("unstaged after")
        self.assertEqual(self.ok("capture_tree", request_id="tree-one")["checkpoint"],checkpoint)
        self.denied("capture",request_id="tree-one",paths=["a.txt"])
        self.restore(checkpoint,"a.txt",self.preview(checkpoint)["a.txt"]["expect"])
        self.assertEqual(self.a.read_text(),"unstaged before")
        self.assertEqual(index.read_bytes(),original_index)
        self.assertEqual((self.f.workspace/".git/HEAD").read_bytes(),original_head)
        self.denied("preview",other=True,checkpoint=checkpoint)

    def test_checkpoint_private_index_rejects_aliases_and_preserves_index(self):
        self.git("init", "-q")
        index = self.f.workspace/".git/index"
        head = self.f.workspace/".git/HEAD"
        original_head = head.read_bytes()
        self.assertFalse(index.exists())
        self.assertTrue(self.ok("capture_tree", request_id="empty-index")["whole_project"])
        self.assertFalse(index.exists())
        self.git("add", "a.txt", "b.txt")
        before = index.read_bytes()
        alias = index.with_name("index-alias")
        os.link(index, alias)
        self.denied("capture_tree", request_id="hardlink-index")
        self.assertEqual(index.read_bytes(), before)
        alias.unlink()
        index.rename(alias)
        index.symlink_to("index-alias")
        self.denied("capture_tree", request_id="symlink-index")
        self.assertEqual(alias.read_bytes(), before)
        index.unlink()
        alias.rename(index)
        self.assertTrue(self.ok("capture_tree", request_id="private-index")["whole_project"])
        self.assertEqual(index.read_bytes(), before)
        self.assertEqual(head.read_bytes(), original_head)

    def test_unverified_provider_turn_is_rejected(self):
        self.git("init", "-q")
        self.git("add", "a.txt", "b.txt")
        self.f.doc["clients"][0]["automatic_project_checkpoints"] = True
        self.f.write_config()
        for rid, session in [(100, self.session), (100, self.session),
                             (101, self.f.connect())]:
            request = {"jsonrpc": "2.0", "method": "tools/call", "id": rid,
                       "params": {"name": "write_file", "arguments": {
                           "path": "a.txt", "content": "must not publish", "overwrite": True}}}
            status, _, body = self.f.request(
                self.f.mcp, "POST", "/mcp", request, Authorization="Bearer " + pf.TOKEN,
                **{"Mcp-Session-Id": session, "X-Request-Id": "forged-turn",
                   "X-Provider-Id": "forged-provider"})
            self.assertEqual(status, 200, body)
            result = json.loads(body)["result"]
            self.assertTrue(result["isError"], body)
            self.assertEqual(json.loads(result["content"][0]["text"])["code"],
                             "PROVIDER_TURN_UNVERIFIED")
            self.assertEqual(self.read_noatime(self.a), b"original a\n")
        self.assertEqual(list(self.f.workspace.glob(".mcp-stage-*")), [])

    def test_provider_fence_opt_in_blocks_mutations_and_checkpoint_access(self):
        self.git("init", "-q")
        self.git("add", "a.txt", "b.txt")
        checkpoint = self.ok("capture_tree", request_id="manual-before-opt-in")["checkpoint"]
        index = self.f.workspace/".git/index"
        head = self.f.workspace/".git/HEAD"
        before = (index.read_bytes(), head.read_bytes())
        self.f.doc["clients"][0]["tools"] += ["create_directory", "edit_file", "apply_patch"]
        self.f.doc["clients"][0]["automatic_project_checkpoints"] = True
        self.f.write_config()
        self.assertFalse(self.f.call("read_file", {"path": "a.txt"}, self.session)["isError"])
        for name, args in [
            ("write_file", {"path":"new.txt","content":"new"}),
            ("create_directory", {"path":"new-dir"}),
            ("edit_file", {"path":"a.txt","old_text":"original","new_text":"edited"}),
            ("apply_patch", {"path":"a.txt","patch":"invalid"}),
            (TOOL, {"action":"list"}),
            (TOOL, {"action":"preview","checkpoint":checkpoint}),
            (TOOL, {"action":"restore_tree","checkpoint":checkpoint,"expect":"x","confirm":True}),
            (TOOL, {"action":"capture_tree","request_id":"auto:forged"}),
            ("rewind", {"path":"a.txt"}),
            ("rewind_clear", {"path":"a.txt","checkpoint":checkpoint,"confirm":True}),
        ]:
            with self.subTest(name=name, args=args):
                result = self.f.call(name, args, self.session)
                self.assertTrue(result["isError"], result)
                self.assertEqual(json.loads(result["content"][0]["text"])["code"],
                                 "PROVIDER_TURN_UNVERIFIED")
        self.denied("preview", other=True, checkpoint=checkpoint)
        self.assertFalse(self.new.exists())
        self.assertFalse((self.f.workspace/"new-dir").exists())
        self.assertEqual(self.read_noatime(self.a), b"original a\n")
        self.assertEqual((index.read_bytes(), head.read_bytes()), before)
        # An explicit operator opt-out preserves the legacy manual facility.
        self.f.doc["clients"][0]["automatic_project_checkpoints"] = False
        self.f.write_config()
        self.assertEqual(len(self.ok("list")["checkpoints"]), 1)
        self.assertFalse(self.f.call("write_file", {"path":"a.txt","content":"manual",
                                                  "overwrite":True}, self.session)["isError"])

    def test_tree_rejects_unsafe_entries_and_over_limit(self):
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        outside = self.f.base/"outside"
        outside.write_text("outside")
        link = self.f.workspace/"unsafe"
        link.symlink_to(outside)
        self.denied("capture_tree",request_id="symlink")
        link.unlink()
        os.link(outside,link)
        self.denied("capture_tree",request_id="hardlink")
        link.unlink()
        self.assertEqual(outside.read_text(),"outside")
        for i in range(255):
            (self.f.workspace/f"extra-{i}").write_text("small")
        self.denied("capture_tree",request_id="over-count")
        self.assertEqual(self.ok("list")["checkpoints"],[])

    def test_missing_provider_evidence_blocks_non_git_and_restart(self):
        self.f.doc["clients"][0]["automatic_project_checkpoints"] = True
        self.f.write_config()
        args = {"path":"a.txt","content":"must not publish","overwrite":True}
        for _ in range(2):
            result = self.f.call("write_file", args, self.session)
            self.assertTrue(result["isError"], result)
            self.assertEqual(json.loads(result["content"][0]["text"])["code"],
                             "PROVIDER_TURN_UNVERIFIED")
            self.assertEqual(self.read_noatime(self.a), b"original a\n")
            self.restart()
        self.assertEqual(list(self.f.workspace.glob(".mcp-stage-*")), [])

    def test_manual_tree_capture_survives_pre_rename_crash(self):
        import http.client
        from unittest.mock import patch
        self.git("init","-q")
        self.git("add","a.txt","b.txt")
        checkpoint=self.ok("capture_tree",request_id="manual-crash")["checkpoint"]
        self.f.stop(self.proc)
        marker=self.f.base/"pre-rename"
        with patch.dict(os.environ,{"MCP_TEST_AUDIT_PRE_RENAME_HOOK":str(marker)}):
            self.proc=self.f.start()
        self.session=self.f.connect()
        errors=[]
        def mutate():
            try:
                self.f.call("write_file",{"path":"a.txt","content":"must not publish","overwrite":True},self.session)
                errors.append("unexpected response")
            except (http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError):
                pass
            except Exception as exc:
                errors.append(repr(exc))
        worker=threading.Thread(target=mutate)
        worker.start()
        try:
            deadline=time.monotonic()+4
            while not marker.exists() and time.monotonic()<deadline:
                time.sleep(.01)
            self.assertTrue(marker.exists(),"mutation never reached pre-rename hook")
            self.assertEqual(self.read_noatime(self.a),b"original a\n")
        finally:
            self.proc.kill()
            self.proc.wait(timeout=5)
            worker.join(timeout=7)
        self.assertFalse(worker.is_alive())
        self.assertEqual(errors,[])
        self.restart()
        self.assertEqual(self.read_noatime(self.a),b"original a\n")
        records=self.ok("list")["checkpoints"]
        self.assertEqual(len(records),1,records)
        self.assertTrue(records[0]["whole_project"])
        self.assertEqual(records[0]["checkpoint"],checkpoint)
        self.assertEqual(self.preview(records[0]["checkpoint"])["a.txt"]["state"],"unchanged")
        self.assertEqual(list(self.f.workspace.glob(".mcp-stage-*")),[])

    @staticmethod
    def read_noatime(path):
        fd=os.open(path,os.O_RDONLY|os.O_NOATIME)
        with os.fdopen(fd,"rb") as f:
            return f.read()

    def test_binary_restore_exact_bytes_mode_and_times(self):
        data=bytes(range(256))*1025
        self.a.write_bytes(data)
        self.a.chmod(0o751)
        times=(1_650_000_000_123_456_789,1_660_000_000_987_654_321)
        os.utime(self.a,ns=times)
        capture=self.ok("capture_binary",request_id="binary",paths=["a.txt","new.txt"])
        self.assertTrue(capture["binary"])
        checkpoint=capture["checkpoint"]
        self.denied("capture",request_id="binary",paths=["a.txt","new.txt"])
        self.a.write_bytes(b"\xffnew")
        self.a.chmod(0o600)
        self.new.write_bytes(b"\x00\xff")
        before=self.a.stat()
        files=self.preview(checkpoint)
        self.assertEqual(files["a.txt"]["before_sha256"],hashlib.sha256(data).hexdigest())
        self.assertEqual(files["a.txt"]["state"],"modified")
        self.assertTrue(files["a.txt"]["restorable"])
        undo=self.restore(checkpoint,"a.txt",files["a.txt"]["expect"])["undo_checkpoint"]
        self.assertEqual(self.read_noatime(self.a),data)
        actual=self.a.stat()
        self.assertEqual(actual.st_mode&0o777,0o751)
        self.assertEqual((actual.st_atime_ns,actual.st_mtime_ns),times)
        self.assertEqual(self.preview(checkpoint)["a.txt"]["state"],"unchanged")
        self.restore(undo,"a.txt",self.preview(undo)["a.txt"]["expect"])
        self.assertEqual(self.read_noatime(self.a),b"\xffnew")
        actual=self.a.stat()
        self.assertEqual(actual.st_mode&0o777,0o600)
        self.assertEqual((actual.st_atime_ns,actual.st_mtime_ns),(before.st_atime_ns,before.st_mtime_ns))
        removed=self.restore(checkpoint,"new.txt",self.preview(checkpoint)["new.txt"]["expect"])
        self.assertTrue(removed["removed"])
        self.assertFalse(self.new.exists())
        undo=removed["undo_checkpoint"]
        self.restore(undo,"new.txt",self.preview(undo)["new.txt"]["expect"])
        self.assertEqual(self.read_noatime(self.new),b"\x00\xff")
        self.a.unlink()
        self.restore(checkpoint,"a.txt",self.preview(checkpoint)["a.txt"]["expect"])
        self.assertEqual(self.read_noatime(self.a),data)
        self.assertEqual(self.a.stat().st_mode&0o777,0o751)

    @staticmethod
    def hash_noatime(path):
        fd=os.open(path,os.O_RDONLY|os.O_NOATIME)
        with os.fdopen(fd,"rb") as f:
            return hashlib.file_digest(f,"sha256").hexdigest()

    def test_binary_crash_before_restore_publication(self):
        import http.client
        from unittest.mock import patch
        self.assertEqual(os.environ.get("VEYL_PROJECT_CHECKPOINT_TEST_HOOK"),"1")
        old=b"\xff\0"*65536
        new=b"\x00\xff"*65537
        self.a.write_bytes(old)
        checkpoint=self.ok("capture_binary",request_id="binary-crash",paths=["a.txt"])["checkpoint"]
        self.a.write_bytes(new)
        expect=self.preview(checkpoint)["a.txt"]["expect"]
        self.f.stop(self.proc)
        marker=self.f.base/"binary-pre-rename"
        with patch.dict(os.environ,{"MCP_TEST_AUDIT_PRE_RENAME_HOOK":str(marker)}):
            self.proc=self.f.start()
        self.session=self.f.connect()
        errors=[]
        def restore():
            try:
                self.call("restore",checkpoint=checkpoint,path="a.txt",expect=expect,confirm=True)
                errors.append("unexpected response")
            except (http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError):
                pass
            except Exception as exc:
                errors.append(repr(exc))
        worker=threading.Thread(target=restore)
        worker.start()
        try:
            deadline=time.monotonic()+4
            while not marker.exists() and time.monotonic()<deadline:
                time.sleep(.01)
            self.assertTrue(marker.exists())
            self.assertTrue(list(self.f.workspace.glob(".mcp-stage-*")))
        finally:
            self.proc.kill()
            self.proc.wait(timeout=5)
            worker.join(timeout=7)
        self.assertFalse(worker.is_alive())
        self.assertEqual(errors,[])
        self.restart()
        self.assertEqual(self.read_noatime(self.a),new)
        self.assertEqual(list(self.f.workspace.glob(".mcp-stage-*")),[])
        records=self.ok("list")["checkpoints"]
        self.assertEqual(len(records),2)
        redo=next(r["checkpoint"] for r in records if r["checkpoint"]!=checkpoint)
        self.assertEqual(self.preview(redo)["a.txt"]["state"],"unchanged")
        self.restore(checkpoint,"a.txt",self.preview(checkpoint)["a.txt"]["expect"])
        self.assertEqual(self.read_noatime(self.a),old)

    def test_binary_64_mib_limit_and_streamed_restore(self):
        limit=64*1024*1024
        with self.a.open("wb") as f:
            f.write(b"\xfffirst")
            f.seek(limit-5)
            f.write(b"\x00tail")
        expected=self.hash_noatime(self.a)
        checkpoint=self.ok("capture_binary",request_id="limit",paths=["a.txt"])["checkpoint"]
        self.a.write_bytes(b"short")
        preview=self.preview(checkpoint)["a.txt"]
        self.assertEqual(preview["before_sha256"],expected)
        self.restore(checkpoint,"a.txt",preview["expect"])
        self.assertEqual(self.a.stat().st_size,limit)
        self.assertEqual(self.hash_noatime(self.a),expected)
        with self.b.open("wb") as f:
            f.truncate(limit+1)
        self.denied("capture_binary",request_id="oversize",paths=["b.txt"])
        self.b.write_bytes(b"x")
        self.denied("capture_binary",request_id="combined",paths=["a.txt","b.txt"])

    def test_binary_scope_xattrs_and_stale_guard(self):
        self.a.write_bytes(b"\xffold")
        checkpoint=self.ok("capture_binary",request_id="binary",paths=["a.txt"])["checkpoint"]
        self.a.write_bytes(b"\xffnew")
        guard=self.preview(checkpoint)["a.txt"]["expect"]
        self.a.write_bytes(b"\xffchanged")
        self.denied("restore",checkpoint=checkpoint,path="a.txt",expect=guard,confirm=True)
        outside=self.f.base/"outside"
        outside.write_bytes(b"\xffoutside")
        self.a.unlink()
        self.a.symlink_to(outside)
        self.denied("preview",checkpoint=checkpoint)
        self.denied("capture_binary",request_id="symlink",paths=["a.txt"])
        self.a.unlink()
        self.a.write_bytes(b"\xff")
        os.setxattr(self.a,"user.test",b"preserve")
        self.denied("capture_binary",request_id="xattr",paths=["a.txt"])
        self.denied("preview",checkpoint=checkpoint)
        self.assertEqual(os.getxattr(self.a,"user.test"),b"preserve")
        self.assertEqual(outside.read_bytes(),b"\xffoutside")

    def test_binary_tamper_after_scratch_boundary(self):
        self.a.write_bytes(b"\xff\x00"*100000)
        checkpoint=self.ok("capture_binary",request_id="raw-tamper",paths=["a.txt"])["checkpoint"]
        namespace=self.f.config.parent/"timeshift"/hashlib.sha256(str(self.f.config).encode()).hexdigest()
        store=namespace/("project-"+hashlib.sha256(b"primary").hexdigest())
        record=store/(checkpoint+".json")
        raw=record.read_bytes()
        with record.open("r+b") as file:
            file.seek(8+65536+5)
            file.write(bytes([raw[8+65536+5]^1]))
        self.denied("preview",checkpoint=checkpoint)
        self.denied("list")
        record.write_bytes(raw)
        self.assertEqual(self.preview(checkpoint)["a.txt"]["state"],"unchanged")

    def test_binary_quarantine_crash_recovers_inode(self):
        self.assertEqual(os.environ.get("VEYL_PROJECT_CHECKPOINT_TEST_HOOK"),"1")
        checkpoint=self.ok("capture_binary",request_id="absent-binary",paths=["new.txt"])["checkpoint"]
        self.new.write_bytes(b"\x00\xff"*100000)
        self.new.chmod(0o751)
        times=(1_650_000_000_123_456_789,1_660_000_000_987_654_321)
        os.utime(self.new,ns=times)
        inode=self.new.stat().st_ino
        guard=self.preview(checkpoint)["new.txt"]["expect"]
        self.start_delete_crash("after_quarantine_rename")
        self.expect_delete_crash("restore",checkpoint=checkpoint,path="new.txt",expect=guard,confirm=True)
        self.restart()
        backup=self.delete_backup()
        q,=self.f.workspace.glob(".mcp-delete-*")
        self.assertEqual(q.stat().st_ino,inode)
        self.denied("clear",checkpoint=backup,confirm=True)
        self.ok("recover_delete",checkpoint=backup,confirm=True)
        self.assertEqual(self.new.stat().st_ino,inode)
        self.assertEqual(self.new.stat().st_mode&0o777,0o751)
        self.assertEqual((self.new.stat().st_atime_ns,self.new.stat().st_mtime_ns),times)
        self.assertEqual(self.read_noatime(self.new),b"\x00\xff"*100000)
        self.ok("clear",checkpoint=backup,confirm=True)

    def test_tree_includes_binary_content(self):
        self.git("init","-q")
        self.a.write_bytes(b"\x00\xff"*50000)
        self.b.write_text("mixed project text\n")
        self.a.chmod(0o751)
        times=(1_650_000_000_123_456_789,1_660_000_000_987_654_321)
        self.git("add","a.txt","b.txt")
        os.utime(self.a,ns=times)
        os.utime(self.b,ns=times)
        index=self.f.workspace/".git/index"
        head=self.f.workspace/".git/HEAD"
        original_index=index.read_bytes()
        original_head=head.read_bytes()
        checkpoint=self.ok("capture_tree",request_id="mixed")["checkpoint"]
        self.a.write_bytes(b"replacement")
        self.a.chmod(0o600)
        self.b.unlink()
        self.restart()
        entries=self.preview(checkpoint)
        self.assertEqual({p:e["state"] for p,e in entries.items()},
                         {"a.txt":"modified","b.txt":"deleted"})
        for path in ("a.txt","b.txt"):
            self.restore(checkpoint,path,entries[path]["expect"])
        self.assertEqual(self.read_noatime(self.a),b"\x00\xff"*50000)
        self.assertEqual(self.read_noatime(self.b),b"mixed project text\n")
        self.assertEqual(self.a.stat().st_mode&0o777,0o751)
        for path in (self.a,self.b):
            actual=path.stat()
            self.assertEqual((actual.st_atime_ns,actual.st_mtime_ns),times)
        self.assertEqual({e["state"] for e in self.preview(checkpoint).values()},{"unchanged"})
        self.assertEqual(index.read_bytes(),original_index)
        self.assertEqual(head.read_bytes(),original_head)

    def test_capture_preview_restore_restart_and_index(self):
        self.git("init", "-q")
        self.git("add", "a.txt", "b.txt")
        index = self.f.workspace / ".git/index"
        before_index = index.read_bytes()
        before_head = (self.f.workspace / ".git/HEAD").read_bytes()
        self.a.write_text("captured unstaged a\n")
        checkpoint = self.capture()
        self.assertEqual(index.read_bytes(), before_index)
        self.assertEqual(self.capture(), checkpoint)
        self.denied("capture", request_id="turn-1", paths=["a.txt"])
        self.a.write_text("changed a\n")
        self.b.unlink()
        self.new.write_text("new file")
        self.assertEqual(self.capture(), checkpoint)
        self.restart()
        files = self.preview(checkpoint)
        self.assertEqual({k:v["state"] for k,v in files.items()}, {"a.txt":"modified","b.txt":"deleted","new.txt":"created"})
        self.assertEqual(files["a.txt"]["before_sha256"], hashlib.sha256(b"captured unstaged a\n").hexdigest())
        self.assertTrue(files["b.txt"]["restorable"])
        self.assertTrue(files["new.txt"]["restorable"])
        self.denied("restore", checkpoint=checkpoint,path="a.txt",expect=files["a.txt"]["expect"],confirm=False)
        self.a.write_text("changed again\n")
        self.denied("restore", checkpoint=checkpoint,path="a.txt",expect=files["a.txt"]["expect"],confirm=True)
        self.assertEqual(self.a.read_text(), "changed again\n")
        files = self.preview(checkpoint)
        undo = self.restore(checkpoint,"a.txt",files["a.txt"]["expect"])["undo_checkpoint"]
        self.assertEqual(self.a.read_text(),"captured unstaged a\n")
        self.restore(checkpoint,"b.txt",files["b.txt"]["expect"])
        self.assertEqual(self.b.read_text(),"original b\n")
        self.assertEqual(self.b.stat().st_mode & 0o777,0o640)
        old_guard = files["new.txt"]["expect"]
        self.new.write_text("new file changed")
        self.denied("restore",checkpoint=checkpoint,path="new.txt",expect=old_guard,confirm=True)
        removed = self.restore(checkpoint,"new.txt",self.preview(checkpoint)["new.txt"]["expect"])
        self.assertTrue(removed["removed"])
        self.assertFalse(self.new.exists())
        self.assertEqual(list(self.f.workspace.glob(".mcp-delete-*")),[])
        backup = removed["undo_checkpoint"]
        self.restore(backup,"new.txt",self.preview(backup)["new.txt"]["expect"])
        self.assertEqual(self.new.read_text(),"new file changed")
        self.restore(undo,"a.txt",self.preview(undo)["a.txt"]["expect"])
        self.assertEqual(self.a.read_text(),"changed again\n")
        self.assertEqual(index.read_bytes(),before_index)
        self.assertEqual((self.f.workspace/".git/HEAD").read_bytes(),before_head)
        self.assertNotIn("captured unstaged a", self.f.audit.read_text())
        self.assertNotIn("original b", self.f.audit.read_text())

    def test_owner_grants_scope_and_tamper(self):
        checkpoint = self.capture()
        self.assertEqual(self.ok("list", other=True)["checkpoints"],[])
        self.denied("preview",other=True,checkpoint=checkpoint)
        self.denied("restore",other=True,checkpoint=checkpoint,path="a.txt",expect="0"*64,confirm=True)
        other = self.ok("capture",other=True,request_id="other",paths=["a.txt"])["checkpoint"]
        self.denied("clear",other=True,checkpoint=other,confirm=True)
        self.denied("clear",checkpoint=checkpoint,confirm=False)
        outside = self.f.base/"outside.txt"
        outside.write_text("outside")
        (self.f.workspace/"link.txt").symlink_to(outside)
        os.link(outside,self.f.workspace/"hard.txt")
        os.mkfifo(self.f.workspace/"fifo",0o600)
        (self.f.workspace/".git").mkdir()
        (self.f.workspace/".git/config").write_text("git config")
        for path in ["../outside.txt",str(outside),"link.txt","hard.txt","fifo",".git/config","a.txt/","./a.txt","missing-dir/file"]:
            self.denied("capture",request_id="invalid",paths=[path])
        self.denied("capture",request_id="duplicates",paths=["a.txt","a.txt"])
        self.denied("capture",request_id="many",paths=[f"x-{i}" for i in range(17)])
        self.assertEqual(len(self.ok("list")["checkpoints"]),1)
        self.f.doc["clients"][0]["tools"].remove("rewind_restore")
        self.f.write_config()
        self.denied("restore",checkpoint=checkpoint,path="a.txt",expect=self.preview(checkpoint)["a.txt"]["expect"],confirm=True)
        namespace = self.f.config.parent/"timeshift"/hashlib.sha256(str(self.f.config).encode()).hexdigest()
        store = namespace/("project-"+hashlib.sha256(b"primary").hexdigest())
        record = store/(checkpoint+".json")
        self.assertEqual(record.stat().st_mode&0o777,0o600)
        self.assertEqual(store.stat().st_mode&0o777,0o700)
        raw = record.read_bytes()
        if raw.startswith(b"VEYLPC3\n"):
            # Both file bytes and signed metadata must fail closed independently.
            payload_length = int.from_bytes(raw[-4:],"little")
            metadata_offset = len(raw)-36-payload_length
            self.assertGreater(metadata_offset,8)
            for offset in (8,metadata_offset,len(raw)-36):
                damaged = bytearray(raw)
                damaged[offset] ^= 1
                record.write_bytes(damaged)
                self.denied("preview",checkpoint=checkpoint)
                self.denied("list")
            record.write_bytes(raw[:-1])
            self.denied("preview",checkpoint=checkpoint)
            self.denied("list")
            # A valid fixture MAC must not bypass the range/offset validator.
            import hmac
            metadata = json.loads(raw[metadata_offset:-36])
            first = next(e["file"] for e in metadata["files"] if e["file"] is not None)
            encoded = first["content"]
            first["content"] = f"{int(encoded[:8],16)+1:08x}" + encoded[8:]
            payload = json.dumps(metadata,separators=(",",":")).encode()
            key = hmac.digest((store/"key").read_bytes(),b"VEYLPC3\n","sha256")
            signature = hmac.digest(key,payload,"sha256")
            record.write_bytes(raw[:metadata_offset]+payload+signature+len(payload).to_bytes(4,"little"))
            self.denied("preview",checkpoint=checkpoint)
            self.denied("list")
        else:
            document = json.loads(raw)
            document["payload"] += " "
            record.write_text(json.dumps(document))
            self.denied("preview",checkpoint=checkpoint)
            self.denied("list")
        record.write_bytes(raw)
        self.ok("clear",checkpoint=checkpoint,confirm=True)
        self.denied("preview",checkpoint=checkpoint)
        self.assertEqual(self.a.read_text(),"original a\n")

    def test_streamed_utf8_and_combined_limit(self):
        # UTF-8 near the scratch limit, including multibyte and escaped characters.
        data = ('λ"\\\n\x00' * 10000).encode()
        self.assertLessEqual(len(data),65536)
        self.a.write_bytes(data)
        checkpoint = self.ok("capture",request_id="utf8",paths=["a.txt"])["checkpoint"]
        self.a.write_text("new")
        self.restore(checkpoint,"a.txt",self.preview(checkpoint)["a.txt"]["expect"])
        self.assertEqual(self.a.read_bytes(),data)
        self.a.write_bytes(b"\xff")
        self.denied("capture",request_id="binary",paths=["a.txt"])
        self.a.write_bytes(b"x"*65536)
        paths = ["a.txt"]
        for i in range(4):
            path = f"max-{i}"
            (self.f.workspace/path).write_bytes(b"x"*65536)
            paths.append(path)
        self.denied("capture",request_id="over-limit",paths=paths)
        self.assertFalse(any(r["request_id"]=="over-limit" for r in self.ok("list")["checkpoints"]))

    def test_parent_identity_quota_and_root_replacement(self):
        directory = self.f.workspace/"sub"
        directory.mkdir()
        (directory/"file").write_text("old")
        checkpoint = self.ok("capture", request_id="parent",paths=["sub/file"])["checkpoint"]
        directory.rename(self.f.workspace/"sub-old")
        directory.mkdir()
        (directory/"file").write_text("old")
        self.denied("preview",checkpoint=checkpoint)
        for i in range(19):
            self.ok("capture",request_id=f"limit-{i}",paths=["a.txt"])
        self.denied("capture",request_id="full",paths=["a.txt"])
        self.assertEqual(len(self.ok("list")["checkpoints"]),20)
        self.f.stop(self.proc)
        self.f.workspace.rename(self.f.base/"workspace-old")
        self.f.workspace.mkdir(mode=0o700)
        (self.f.workspace/"a.txt").write_text("original a\n")
        self.proc = self.f.start()
        self.session = self.f.connect()
        self.denied("preview",checkpoint=checkpoint)
        self.assertEqual(self.ok("list")["checkpoints"],[])

    def test_crash_before_restore_publication(self):
        self.assertEqual(os.environ.get("VEYL_PROJECT_CHECKPOINT_TEST_HOOK"), "1",
                         "Run this case only against a hook-enabled binary")
        checkpoint = self.capture()
        self.a.write_text("before interrupted restore\n")
        expect = self.preview(checkpoint)["a.txt"]["expect"]
        self.f.stop(self.proc)
        marker = self.f.base / "restore-boundary"
        old = os.environ.get("MCP_TEST_AUDIT_PRE_RENAME_HOOK")
        try:
            os.environ["MCP_TEST_AUDIT_PRE_RENAME_HOOK"] = str(marker)
            self.proc = self.f.start()
        finally:
            if old is None:
                os.environ.pop("MCP_TEST_AUDIT_PRE_RENAME_HOOK", None)
            else:
                os.environ["MCP_TEST_AUDIT_PRE_RENAME_HOOK"] = old
        self.session = self.f.connect()
        outcomes = []
        def restore():
            try:
                outcomes.append(self.call("restore",checkpoint=checkpoint,path="a.txt",expect=expect,confirm=True))
            except Exception as error:
                outcomes.append(error)
        thread = threading.Thread(target=restore)
        thread.start()
        try:
            deadline = time.monotonic() + 5
            while not marker.exists() and time.monotonic() < deadline:
                time.sleep(.01)
            self.assertTrue(marker.exists(), "restore did not reach the staged-publication boundary")
            self.assertTrue(list(self.f.workspace.glob(".mcp-stage-*")))
            self.proc.kill()
            self.proc.wait(timeout=5)
        finally:
            thread.join(timeout=8)
        self.assertFalse(thread.is_alive())
        self.assertEqual(len(outcomes),1)
        self.assertIsInstance(outcomes[0],Exception)
        self.assertEqual(self.a.read_text(),"before interrupted restore\n")
        self.proc = self.f.start()
        self.session = self.f.connect()
        self.assertEqual(list(self.f.workspace.glob(".mcp-stage-*")),[])
        records = self.ok("list")["checkpoints"]
        self.assertEqual(len(records),2)
        recovery = next(r["checkpoint"] for r in records if r["checkpoint"]!=checkpoint)
        self.assertEqual(self.preview(recovery)["a.txt"]["state"],"unchanged")
        self.restore(checkpoint,"a.txt",self.preview(checkpoint)["a.txt"]["expect"])
        self.assertEqual(self.a.read_text(),"original a\n")

    def test_readonly_large_empty_and_nanosecond_guards(self):
        directory=self.f.workspace/"existing"
        directory.mkdir()
        empty=directory/"empty"
        large=directory/"large"
        checkpoint=self.ok("capture",request_id="readonly",paths=["existing/empty","existing/large"])["checkpoint"]
        empty.touch()
        large.write_bytes(b"x"*65536)
        large.chmod(0o444)
        stat=large.stat()
        # Explicit nanosecond difference in the same second, no sleeps.
        second=stat.st_mtime_ns//1_000_000_000*1_000_000_000
        os.utime(large,ns=(stat.st_atime_ns,second+123_456_789))
        first=self.preview(checkpoint)["existing/large"]["expect"]
        os.utime(large,ns=(stat.st_atime_ns,second+123_456_790))
        self.assertEqual(large.stat().st_mtime_ns,second+123_456_790)
        self.denied("restore",checkpoint=checkpoint,path="existing/large",expect=first,confirm=True)
        self.assertEqual(large.read_bytes(),b"x"*65536)
        for path,file in (("existing/large",large),("existing/empty",empty)):
            out=self.restore(checkpoint,path,self.preview(checkpoint)[path]["expect"])
            self.assertTrue(out["removed"])
            self.assertFalse(file.exists())
            self.assertFalse(list(directory.glob(".mcp-delete-*")))
            self.assertTrue(directory.is_dir())
            if file==large:
                backup=out["undo_checkpoint"]
        self.assertEqual(list(directory.iterdir()),[])
        self.restore(backup,"existing/large",self.preview(backup)["existing/large"]["expect"])
        self.assertEqual(large.read_bytes(),b"x"*65536)
        self.assertEqual(large.stat().st_mode&0o777,0o444)
        self.ok("clear",checkpoint=backup,confirm=True)

    def test_extended_attributes_fail_closed(self):
        checkpoint=self.capture()
        self.new.write_text("post checkpoint")
        os.setxattr(self.new,"user.veyl-test",b"retain")
        self.denied("capture",request_id="xattr",paths=["new.txt"])
        self.denied("preview",checkpoint=checkpoint)
        self.denied("restore",checkpoint=checkpoint,path="new.txt",expect="0"*64,confirm=True)
        self.assertEqual(os.getxattr(self.new,"user.veyl-test"),b"retain")
        self.assertEqual(self.new.read_text(),"post checkpoint")

    def test_directory_conflicts_preserve_existing_and_untracked_directories(self):
        parent=self.f.workspace/"existing-parent"
        parent.mkdir()
        checkpoint=self.ok("capture",request_id="directory-conflict",paths=["existing-parent/new"])["checkpoint"]
        nested=parent/"new"
        nested.mkdir()
        child=nested/"child"
        child.mkdir()
        # Current file checkpoints do not attest directory creation. A
        # file/directory conflict must not become recursive deletion.
        self.denied("preview",checkpoint=checkpoint)
        self.denied("restore",checkpoint=checkpoint,path="existing-parent/new",expect="0"*64,confirm=True)
        self.assertTrue(child.is_dir())
        self.assertTrue(parent.is_dir())

    def test_explicit_directory_capture_prunes_bottom_up(self):
        parent=self.f.workspace/"existing-parent"
        parent.mkdir()
        parent_inode=parent.stat().st_ino
        paths=["existing-parent/new","existing-parent/new/inner","existing-parent/new/inner/leaf"]
        self.denied("capture_dirs",request_id="existing",paths=["existing-parent"])
        capture=self.ok("capture_dirs",request_id="directories",paths=paths)
        checkpoint=capture["checkpoint"]
        self.assertEqual(capture["directories"],3)
        self.assertEqual(self.ok("capture_dirs",request_id="directories",paths=list(reversed(paths)))["checkpoint"],checkpoint)
        self.denied("capture",request_id="directories",paths=[paths[0]])
        # Linux birth time can use a coarser clock than SystemTime; leave
        # a small gap so the positive fixture proves strictly newer birth.
        time.sleep(.02)
        (self.f.workspace/paths[-1]).mkdir(parents=True)
        self.restart()
        preview=self.ok("preview",checkpoint=checkpoint)
        self.assertEqual([r["path"] for r in preview["directories"]],list(reversed(paths)))
        self.denied("prune_dirs",other=True,checkpoint=checkpoint,expect=preview["expect"],confirm=True)
        self.denied("prune_dirs",checkpoint=checkpoint,expect=preview["expect"],confirm=False)
        leaf=self.f.workspace/paths[-1]
        unrelated=leaf/"untracked.txt"
        unrelated.write_text("keep")
        self.denied("prune_dirs",checkpoint=checkpoint,expect=preview["expect"],confirm=True)
        self.assertEqual(unrelated.read_text(),"keep")
        unrelated.unlink()
        preview=self.ok("preview",checkpoint=checkpoint)
        result=self.ok("prune_dirs",checkpoint=checkpoint,expect=preview["expect"],confirm=True)
        self.assertEqual(result["removed"],list(reversed(paths)))
        self.assertEqual(result["skipped"],[])
        self.assertFalse((self.f.workspace/paths[0]).exists())
        self.assertEqual(parent.stat().st_ino,parent_inode)

    def test_directory_pruning_retains_untracked_children_and_moved_old_inode(self):
        old=self.f.workspace/"old"
        old.mkdir()
        inode=old.stat().st_ino
        time.sleep(.02)
        moved=self.ok("capture_dirs",request_id="moved",paths=["relocated"])["checkpoint"]
        old.rename(self.f.workspace/"relocated")
        self.denied("preview",checkpoint=moved)
        self.denied("prune_dirs",checkpoint=moved,expect="0"*64,confirm=True)
        self.assertEqual((self.f.workspace/"relocated").stat().st_ino,inode)
        checkpoint=self.ok("capture_dirs",request_id="untracked",paths=["new-parent","new-parent/child"])["checkpoint"]
        time.sleep(.02)
        parent=self.f.workspace/"new-parent"
        (parent/"child").mkdir(parents=True)
        (parent/"untracked").mkdir()
        preview=self.ok("preview",checkpoint=checkpoint)
        result=self.ok("prune_dirs",checkpoint=checkpoint,expect=preview["expect"],confirm=True)
        self.assertEqual(result["removed"],["new-parent/child"])
        self.assertEqual(result["skipped"],[{"path":"new-parent","reason":"nonempty_or_untracked"}])
        self.assertTrue((parent/"untracked").is_dir())
        self.assertFalse((parent/"child").exists())
        external=self.f.base/"external-dir"
        external.mkdir()
        symlink=self.ok("capture_dirs",request_id="link",paths=["new-link"])["checkpoint"]
        (self.f.workspace/"new-link").symlink_to(external,target_is_directory=True)
        self.denied("preview",checkpoint=symlink)
        self.denied("prune_dirs",checkpoint=symlink,expect="0"*64,confirm=True)
        self.assertTrue(external.is_dir())
        self.assertTrue((self.f.workspace/"new-link").is_symlink())

    def start_delete_crash(self, point):
        from unittest.mock import patch
        self.f.stop(self.proc)
        with patch.dict(os.environ, {"VEYL_TEST_PROJECT_DELETE_CRASH":point}):
            self.proc = self.f.start()
        self.session = self.f.connect()

    def expect_delete_crash(self, action, **kwargs):
        import http.client
        self.assertEqual(os.environ.get("VEYL_PROJECT_CHECKPOINT_TEST_HOOK"),"1")
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            self.call(action, **kwargs)
        self.assertEqual(self.proc.wait(timeout=5), -9)

    def delete_backup(self):
        records = self.ok("list")["checkpoints"]
        return next(r["checkpoint"] for r in records if r["request_id"].startswith("delete:"))

    def test_quarantine_rename_before_sync_and_recovery_before_sync(self):
        checkpoint = self.capture()
        self.new.write_text("exact inode")
        self.new.chmod(0o444)
        inode = self.new.stat().st_ino
        guard = self.preview(checkpoint)["new.txt"]["expect"]
        self.start_delete_crash("after_quarantine_rename")
        self.expect_delete_crash("restore",checkpoint=checkpoint,path="new.txt",expect=guard,confirm=True)
        self.restart()
        backup = self.delete_backup()
        q, = self.f.workspace.glob(".mcp-delete-*")
        self.assertEqual(q.stat().st_ino, inode)
        self.assertTrue(self.ok("preview",checkpoint=backup)["pending_deletion"])
        self.denied("clear",checkpoint=backup,confirm=True)
        self.start_delete_crash("after_recovery_rename")
        self.expect_delete_crash("recover_delete",checkpoint=backup,confirm=True)
        self.restart()
        self.assertFalse(q.exists())
        self.assertEqual(self.new.stat().st_ino, inode)
        self.assertEqual(self.new.stat().st_mode & 0o777, 0o444)
        self.assertEqual(self.new.read_text(),"exact inode")
        self.assertFalse(self.ok("preview",checkpoint=backup)["pending_deletion"])
        self.start_delete_crash("before_backup_clear")
        self.expect_delete_crash("clear",checkpoint=backup,confirm=True)
        self.restart()
        self.assertEqual(self.preview(backup)["new.txt"]["state"],"unchanged")
        self.ok("clear",checkpoint=backup,confirm=True)
        self.denied("preview",checkpoint=backup)
        self.assertEqual(self.new.stat().st_ino,inode)

    def test_quarantine_unlink_before_sync_keeps_signed_undo(self):
        checkpoint = self.capture()
        self.new.write_text("signed undo survives")
        self.new.chmod(0o444)
        guard = self.preview(checkpoint)["new.txt"]["expect"]
        self.start_delete_crash("after_quarantine_unlink")
        self.expect_delete_crash("restore",checkpoint=checkpoint,path="new.txt",expect=guard,confirm=True)
        self.restart()
        self.assertFalse(self.new.exists())
        self.assertEqual(list(self.f.workspace.glob(".mcp-delete-*")),[])
        backup = self.delete_backup()
        preview = self.ok("preview",checkpoint=backup)
        self.assertFalse(preview["pending_deletion"])
        self.assertEqual(preview["files"][0]["state"],"deleted")
        self.restore(backup,"new.txt",preview["files"][0]["expect"])
        self.assertEqual(self.new.read_text(),"signed undo survives")
        self.assertEqual(self.new.stat().st_mode & 0o777, 0o444)
        self.ok("clear",checkpoint=backup,confirm=True)

    def test_unrecognized_old_quarantine_is_never_automatically_purged(self):
        unknown = self.f.workspace / (".mcp-delete-" + "f"*32)
        unknown.write_text("unrecognized data")
        os.utime(unknown,ns=(1_000_000_000,1_000_000_000))
        inode = unknown.stat().st_ino
        checkpoint = self.capture()
        self.restart()
        self.assertEqual(len(self.ok("list")["checkpoints"]),1)
        self.denied("capture",request_id="reserved",paths=[unknown.name])
        self.denied("recover_delete",checkpoint="f"*32,confirm=True)
        self.ok("clear",checkpoint=checkpoint,confirm=True)
        self.assertEqual(unknown.read_text(),"unrecognized data")
        self.assertEqual(unknown.stat().st_ino,inode)

    def test_interrupted_deletion_preserves_exact_inode(self):
        self.assertEqual(os.environ.get("VEYL_PROJECT_CHECKPOINT_TEST_HOOK"),"1")
        checkpoint=self.capture()
        self.new.write_text("preserve this file")
        self.new.chmod(0o444)
        inode=self.new.stat().st_ino
        guard=self.preview(checkpoint)["new.txt"]["expect"]
        self.f.stop(self.proc)
        prior=os.environ.get("VEYL_TEST_PROJECT_DELETE_CRASH")
        try:
            os.environ["VEYL_TEST_PROJECT_DELETE_CRASH"]="1"
            self.proc=self.f.start()
        finally:
            if prior is None:
                os.environ.pop("VEYL_TEST_PROJECT_DELETE_CRASH",None)
            else:
                os.environ["VEYL_TEST_PROJECT_DELETE_CRASH"]=prior
        self.session=self.f.connect()
        import http.client
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            self.call("restore",checkpoint=checkpoint,path="new.txt",expect=guard,confirm=True)
        self.assertEqual(self.proc.wait(timeout=5),-9)
        self.assertFalse(self.new.exists())
        quarantine=list(self.f.workspace.glob(".mcp-delete-*"))
        self.assertEqual(len(quarantine),1)
        q=quarantine[0]
        self.assertEqual(q.stat().st_ino,inode)
        self.assertEqual(q.read_text(),"preserve this file")
        self.proc=self.f.start()
        self.session=self.f.connect()
        self.other=self.f.connect(pf.OTHER_TOKEN)
        backups=[r for r in self.ok("list")["checkpoints"] if r["request_id"].startswith("delete:")]
        self.assertEqual(len(backups),1)
        backup=backups[0]["checkpoint"]
        preview=self.ok("preview",checkpoint=backup)
        self.assertTrue(preview["pending_deletion"])
        self.assertFalse(preview["files"][0]["restorable"])
        self.denied("clear",checkpoint=backup,confirm=True)
        self.denied("recover_delete",other=True,checkpoint=backup,confirm=True)
        self.denied("recover_delete",checkpoint=backup,confirm=False)
        self.denied("restore",checkpoint=backup,path="new.txt",expect=preview["files"][0]["expect"],confirm=True)
        self.new.write_text("new competing file")
        self.denied("recover_delete",checkpoint=backup,confirm=True)
        self.assertEqual(self.new.read_text(),"new competing file")
        self.assertEqual(q.read_text(),"preserve this file")
        self.new.unlink()
        # Substituted names and extra links cannot authorize recovery.
        retained=self.f.workspace/"retained-inode"
        q.rename(retained)
        outside=self.f.base/"outside-quarantine"
        outside.write_text("external untouched")
        q.symlink_to(outside)
        self.denied("recover_delete",checkpoint=backup,confirm=True)
        self.denied("clear",checkpoint=backup,confirm=True)
        self.assertEqual(outside.read_text(),"external untouched")
        q.unlink()
        os.mkfifo(q,0o600)
        self.denied("recover_delete",checkpoint=backup,confirm=True)
        q.unlink()
        retained.rename(q)
        alias=self.f.workspace/"quarantine-alias"
        os.link(q,alias)
        self.denied("recover_delete",checkpoint=backup,confirm=True)
        alias.unlink()
        q.chmod(0o644)
        os.setxattr(q,"user.veyl-test",b"changed")
        q.chmod(0o444)
        self.denied("recover_delete",checkpoint=backup,confirm=True)
        q.chmod(0o644)
        os.removexattr(q,"user.veyl-test")
        q.chmod(0o444)
        result=self.ok("recover_delete",checkpoint=backup,confirm=True)
        self.assertTrue(result["recovered"])
        self.assertEqual(self.new.stat().st_ino,inode)
        self.assertEqual(self.new.stat().st_mode&0o777,0o444)
        self.assertEqual(self.new.read_text(),"preserve this file")
        self.assertFalse(q.exists())
        self.denied("recover_delete",checkpoint=backup,confirm=True)
        self.ok("clear",checkpoint=backup,confirm=True)

    def test_interrupted_deletion_refuses_modified_quarantine(self):
        self.assertEqual(os.environ.get("VEYL_PROJECT_CHECKPOINT_TEST_HOOK"),"1")
        checkpoint=self.capture()
        self.new.write_text("original bytes")
        guard=self.preview(checkpoint)["new.txt"]["expect"]
        self.f.stop(self.proc)
        from unittest.mock import patch
        with patch.dict(os.environ,{"VEYL_TEST_PROJECT_DELETE_CRASH":"1"}):
            self.proc=self.f.start()
        self.session=self.f.connect()
        import http.client
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            self.call("restore",checkpoint=checkpoint,path="new.txt",expect=guard,confirm=True)
        self.assertEqual(self.proc.wait(timeout=5),-9)
        q,=self.f.workspace.glob(".mcp-delete-*")
        st=q.stat()
        q.write_text("changed! bytes")
        os.utime(q,ns=(st.st_atime_ns,st.st_mtime_ns))
        self.proc=self.f.start()
        self.session=self.f.connect()
        backup=next(r["checkpoint"] for r in self.ok("list")["checkpoints"] if r["request_id"].startswith("delete:"))
        self.denied("recover_delete",checkpoint=backup,confirm=True)
        self.denied("clear",checkpoint=backup,confirm=True)
        self.assertEqual(q.read_text(),"changed! bytes")
        self.assertFalse(self.new.exists())

if __name__ == "__main__":
    if os.environ.get("VEYL_PROJECT_CHECKPOINT_TEST_HOOK") == "1":
        unittest.main(verbosity=2)
    else:
        names = ("test_capture_preview_restore_restart_and_index",
                 "test_owner_grants_scope_and_tamper",
                 "test_parent_identity_quota_and_root_replacement",
                 "test_readonly_large_empty_and_nanosecond_guards",
                 "test_extended_attributes_fail_closed",
                 "test_directory_conflicts_preserve_existing_and_untracked_directories",
                 "test_explicit_directory_capture_prunes_bottom_up",
                 "test_directory_pruning_retains_untracked_children_and_moved_old_inode",
                 "test_unrecognized_old_quarantine_is_never_automatically_purged",
                 "test_streamed_utf8_and_combined_limit",
                 "test_git_tree_capture_and_ignore",
                 "test_checkpoint_private_index_rejects_aliases_and_preserves_index",
                 "test_unverified_provider_turn_is_rejected",
                 "test_provider_fence_opt_in_blocks_mutations_and_checkpoint_access",
                 "test_tree_rejects_unsafe_entries_and_over_limit",
                 "test_missing_provider_evidence_blocks_non_git_and_restart",
                 "test_binary_restore_exact_bytes_mode_and_times",
                 "test_binary_64_mib_limit_and_streamed_restore",
                 "test_binary_scope_xattrs_and_stale_guard",
                 "test_tree_includes_binary_content",
                 "test_binary_tamper_after_scratch_boundary",
                 "test_batch_mixed_restore_and_undo",
                 "test_batch_reports_unsupported_paths_and_receipt_tamper",
                 "test_batch_all_skipped_and_empty_comparison",
                 "test_batch_directory_pruning_and_inode_preserving_undo",
                 "test_batch_directory_inventory_ignores_large_opaque_subtrees")
        suite = unittest.TestSuite(ProjectCheckpoints(name) for name in names)
        raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
