#!/usr/bin/env python3
"""CoS patch compatibility: real disposable HTTP gateway and signed turn tests."""
import http.client
import json
import os
import re
import unittest
from unittest.mock import patch as env_patch

import product_features as pf
from provider_turns import ProviderTurns, TOOL


def patch(*lines):
    return "\n".join(("*** Begin Patch", *lines, "*** End Patch"))


def snapshot(path):
    # Read with NOATIME so the negative-control snapshot cannot mask a change.
    fd=os.open(path,os.O_RDONLY|os.O_NOATIME)
    with os.fdopen(fd,"rb") as f:
        st=os.fstat(f.fileno())
        return (st.st_dev,st.st_ino,st.st_mode,st.st_uid,st.st_gid,st.st_nlink,st.st_size,
                st.st_atime_ns,st.st_mtime_ns,st.st_ctime_ns,f.read())


def success(case,result,summary):
    case.assertEqual(set(result),{"content"},result)
    case.assertEqual(len(result["content"]),1,result)
    case.assertEqual(result["content"][0]["type"],"text")
    case.assertRegex(result["content"][0]["text"],r"^Exit code: 0\nWall time: \d+(?:\.\d+)? seconds\nOutput:\n")
    case.assertEqual(result["content"][0]["text"].split("\nOutput:\n",1)[1],
        "Success. Updated the following files:\n"+summary)


def denied(case,result,expected):
    case.assertEqual(result,{"content":[{"type":"text","text":expected}],"isError":True})


class Patch(unittest.TestCase):
    def setUp(self):
        self.f=pf.ProductFeatures()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.f.doc["policy_version"]=4
        for c,tools in zip(self.f.doc["clients"],[
            ["cos_apply_patch","read_file","edit_file","write_file"],["read_file"]]):
            c.update(mode="standard",disabled=False,tools=tools)
        self.f.write_config()
        self.root=self.f.workspace
        self.a=self.root/"a.txt"
        self.a.write_bytes(b"anchor\r\nold\r\ncontext\nlast \xe2\x80\x94 line")
        self.a.chmod(0o640)
        self.b=self.root/"b.txt"
        self.b.write_bytes(b"move me\n")
        self.c=self.root/"c.txt"
        self.c.write_text("delete me\n")
        self.proc=self.f.start()
        self.session=self.f.connect()
        self.other=self.f.connect(pf.OTHER_TOKEN)

    def call(self,p):
        return self.f.call("apply_patch",{"patch":p},self.session)

    def test_schema_and_grants(self):
        tools={t["name"]:t for t in self.f.rpc("tools/list",self.session)[1]["result"]["tools"]}
        self.assertEqual(tools["apply_patch"]["inputSchema"],{"type":"object","properties":{"patch":{"type":"string"}},"required":["patch"],"additionalProperties":False})
        self.assertNotIn("cos_apply_patch",tools)
        other={t["name"] for t in self.f.rpc("tools/list",self.other,pf.OTHER_TOKEN)[1]["result"]["tools"]}
        self.assertNotIn("apply_patch",other)
        p=patch("*** Add File: denied.txt","+bad")
        denied(self,self.f.call("apply_patch",{"patch":p},self.other,pf.OTHER_TOKEN),"Not authorized or capability unavailable")
        self.assertFalse((self.root/"denied.txt").exists())
        denied(self,self.f.call("apply_patch",{"patch":p,"path":"a.txt"},self.session),"INVALID_ARGUMENTS: expected only a patch string")

    def test_multifile_mixed_endings_and_move(self):
        p=patch("*** Update File: /WORKSPACE/a.txt","@@ anchor","-old","+new"," context","@@",
                "-last - line","+tail","*** End of File",
                "*** Add File: new.txt","+added",
                "*** Update File: b.txt","*** Move to: moved.txt","@@"," move me",
                "*** Delete File: c.txt")
        success(self,self.call(p),"A new.txt\nM /WORKSPACE/a.txt\nM moved.txt\nD c.txt\n")
        self.assertEqual(self.a.read_bytes(),b"anchor\r\nnew\r\ncontext\ntail\r\n")
        self.assertEqual(self.a.stat().st_mode&0o777,0o640)
        self.assertEqual((self.root/"new.txt").read_bytes(),b"added\n")
        self.assertEqual((self.root/"moved.txt").read_bytes(),b"move me\n")
        self.assertFalse(self.b.exists())
        self.assertFalse(self.c.exists())

    def test_single_and_repeated_update(self):
        success(self,self.call(patch("*** Update File: a.txt","@@","-old","+middle")),"M a.txt\n")
        success(self,self.call(patch("*** Update File: a.txt","@@","-middle","+next",
            "*** Update File: a.txt","@@","-next","+final")),"M a.txt\nM a.txt\n")
        self.assertIn(b"final\r\n",self.a.read_bytes())

    def test_move_only_preserves_bytes_and_denies_overwrite(self):
        # No Edit files permission: a pure move is not an edit.
        self.f.stop(self.proc)
        self.f.doc["clients"][0]["tools"]=["cos_apply_patch","read_file","write_file"]
        self.f.write_config()
        self.proc=self.f.start()
        self.session=self.f.connect()
        self.a.write_bytes(b"\xef\xbb\xbfanchor\r\nlast")
        before=snapshot(self.a),snapshot(self.b)
        denied(self,self.call(patch("*** Update File: a.txt","*** Move to: b.txt")),
            "apply_patch verification failed: target already exists: /workspace/b.txt")
        self.assertEqual((snapshot(self.a),snapshot(self.b)),before)
        denied(self,self.call(patch("*** Update File: a.txt","*** Move to: moved.txt","@@"," last")),
            "TOOL_DISABLED: this patch updates a file but Edit files is disabled.")
        self.assertEqual((snapshot(self.a),snapshot(self.b)),before)
        self.assertFalse((self.root/"moved.txt").exists())
        success(self,self.call(patch("*** Update File: a.txt","*** Move to: moved.txt")),"M moved.txt\n")
        self.assertFalse(self.a.exists())
        moved=self.root/"moved.txt"
        self.assertEqual(moved.read_bytes(),before[0][-1])
        self.assertEqual(moved.stat().st_mode&0o777,0o640)

    def test_whole_patch_preflight_preserves_identity(self):
        before=snapshot(self.a),snapshot(self.b)
        denied(self,self.call("not a patch"),"apply_patch verification failed: invalid patch: The first line of the patch must be '*** Begin Patch'")
        denied(self,self.call(""),"apply_patch verification failed: invalid patch: The last line of the patch must be '*** End Patch'")
        denied(self,self.call(patch("*** Environment ID: other","*** Add File: denied.txt","+bad")),"apply_patch environment selection is unavailable for this turn")
        denied(self,self.call(patch("*** Update File: a.txt","@@")),"apply_patch verification failed: invalid hunk at line 2, Update hunk does not contain any lines")
        result=self.call(patch("*** Update File: a.txt","@@","-old","+bad",
            "*** Add File: not-created.txt","+new","*** Update File: b.txt","@@","-not present","+bad"))
        denied(self,result,"apply_patch verification failed: Failed to find expected lines in /workspace/b.txt:\nUse the current file text as patch context; do not reconstruct or reformat the old lines.\nExpected text:\nnot present")
        self.assertEqual((snapshot(self.a),snapshot(self.b)),before)
        self.assertFalse((self.root/"not-created.txt").exists())

    def test_escape_and_overwrite_controls(self):
        outside=self.f.base/"outside.txt"
        outside.write_text("outside\n")
        (self.root/"link.txt").symlink_to(outside)
        os.link(outside,self.root/"hard.txt")
        before=snapshot(self.a),snapshot(outside)
        for name,expected in [
            ("../outside.txt","PATH_DENIED: path is outside the approved workspace or is an unsafe alias"),
            (str(outside),"PATH_DENIED: path is outside the approved workspace or is an unsafe alias"),
            ("link.txt","apply_patch verification failed: Target must be a regular file"),
            ("hard.txt","apply_patch verification failed: Protected or multiply-linked file identity")]:
            result=self.call(patch("*** Update File: a.txt","@@","-old","+bad",f"*** Delete File: {name}"))
            denied(self,result,expected)
            self.assertEqual((snapshot(self.a),snapshot(outside)),before)
        denied(self,self.call(patch("*** Add File: a.txt","+bad")),"apply_patch verification failed: target already exists: /workspace/a.txt")
        self.assertEqual(snapshot(self.a),before[0])
        denied(self,self.call(patch("*** Add File: .git/config","+bad")),"PATH_DENIED: path is outside the approved workspace or is an unsafe alias")

    def test_operation_permission_denial(self):
        self.f.stop(self.proc)
        self.f.doc["clients"][0]["tools"]=["cos_apply_patch","read_file","edit_file"]
        self.f.write_config()
        self.proc=self.f.start()
        self.session=self.f.connect()
        before=snapshot(self.a)
        denied(self,self.call(patch("*** Update File: a.txt","@@","-old","+bad","*** Add File: denied.txt","+bad")),
            "TOOL_DISABLED: this patch adds a file but Create files and folders is disabled.")
        self.assertEqual(snapshot(self.a),before)
        self.assertFalse((self.root/"denied.txt").exists())


class FencedPatch(unittest.TestCase):
    def setUp(self):
        self.p=ProviderTurns()
        self.p.setUp()
        self.addCleanup(self.p.doCleanups)
        p=self.p
        p.f.stop(p.proc)
        p.f.doc["clients"][0]["tools"].append("cos_apply_patch")
        p.f.write_config()
        p.proc=p.f.start()
        p.session,p.binding=p.connect()
        self.c=p.f.workspace/"c.txt"
        self.c.write_text("delete me\n")

    def make(self):
        return patch("*** Update File: a.txt","@@","-before a","+after a",
            "*** Add File: added.txt","+added",
            "*** Update File: b.txt","*** Move to: moved.txt","@@"," before b",
            "*** Delete File: c.txt")

    def message(self,body=None):
        return self.p.message("apply_patch",{"patch":body or self.make()})

    def verify_restored(self):
        p=self.p
        self.assertEqual(p.a.read_bytes(),b"before a")
        self.assertEqual(p.b.read_bytes(),b"before b")
        self.assertEqual(self.c.read_bytes(),b"delete me\n")
        self.assertFalse((p.f.workspace/"added.txt").exists())
        self.assertFalse((p.f.workspace/"moved.txt").exists())
        self.assertEqual(p.git_bytes(),p.before_git)

    def test_fenced_multifile_restore(self):
        p=self.p
        tools=[t for t in p.f.rpc("tools/list",p.session)[1]["result"]["tools"] if t["name"]=="apply_patch"]
        self.assertEqual(len(tools),1)
        self.assertEqual(len(tools[0]["inputSchema"]["oneOf"]),2)
        msg=self.message()
        before=snapshot(p.a),snapshot(p.b),snapshot(self.c)
        for proof in (None,p.proof(msg,1,key=p.wrong_key)):
            p.denied(p.send(msg,proof))
            self.assertEqual((snapshot(p.a),snapshot(p.b),snapshot(self.c)),before)
        success(self,p.send(msg,p.proof(msg,1)),"A added.txt\nM a.txt\nM moved.txt\nD c.txt\n")
        self.assertEqual(p.a.read_bytes(),b"after a\n")
        self.assertFalse(p.b.exists())
        self.assertFalse(self.c.exists())
        self.assertEqual((p.f.workspace/"added.txt").read_bytes(),b"added\n")
        self.assertEqual((p.f.workspace/"moved.txt").read_bytes(),b"before b\n")
        p.number=1
        rows=p.signed(TOOL,{"action":"list"})["checkpoints"]
        self.assertEqual(len(rows),1)
        checkpoint=rows[0]["checkpoint"]
        preview=p.signed(TOOL,{"action":"preview_tree","checkpoint":checkpoint})
        restored=p.signed(TOOL,{"action":"restore_tree","checkpoint":checkpoint,"expect":preview["revision"],"confirm":True},turn=2)
        self.assertEqual(restored["state"],"complete",restored)
        self.verify_restored()

    def test_capture_failure_and_ignored_destination(self):
        p=self.p
        before=snapshot(p.a),snapshot(p.b),snapshot(self.c)
        (p.f.workspace/"bad-link").symlink_to("a.txt")
        msg=self.message()
        p.denied(p.send(msg,p.proof(msg,1)),"PROVIDER_CAPTURE_FAILED")
        self.assertEqual((snapshot(p.a),snapshot(p.b),snapshot(self.c)),before)
        (p.f.workspace/"bad-link").unlink()
        (p.f.workspace/".gitignore").write_text("ignored.txt\n")
        msg=self.message(patch("*** Update File: a.txt","@@","-before a","+bad",
            "*** Add File: ignored.txt","+bad"))
        p.denied(p.send(msg,p.proof(msg,2)),"PROVIDER_CAPTURE_FAILED")
        self.assertEqual((snapshot(p.a),snapshot(p.b),snapshot(self.c)),before)
        self.assertFalse((p.f.workspace/"ignored.txt").exists())

    def test_fenced_move_only_restore(self):
        p=self.p
        before=snapshot(p.b)
        msg=self.message(patch("*** Update File: b.txt","*** Move to: moved.txt"))
        p.denied(p.send(msg,None))
        self.assertEqual(snapshot(p.b),before)
        self.assertFalse((p.f.workspace/"moved.txt").exists())
        success(self,p.send(msg,p.proof(msg,1)),"M moved.txt\n")
        self.assertFalse(p.b.exists())
        self.assertEqual((p.f.workspace/"moved.txt").read_bytes(),before[-1])
        p.number=1
        rows=p.signed(TOOL,{"action":"list"})["checkpoints"]
        self.assertEqual(len(rows),1)
        checkpoint=rows[0]["checkpoint"]
        preview=p.signed(TOOL,{"action":"preview_tree","checkpoint":checkpoint})
        restored=p.signed(TOOL,{"action":"restore_tree","checkpoint":checkpoint,"expect":preview["revision"],"confirm":True},turn=2)
        self.assertEqual(restored["state"],"complete",restored)
        self.verify_restored()

    def test_mid_patch_recovery(self):
        if os.environ.get("VEYL_COS_PATCH_TEST_HOOK")!="1":
            return
        p=self.p
        status=p.signed(TOOL,{"action":"session_status"})
        p.f.stop(p.proc)
        with env_patch.dict(os.environ,{"VEYL_TEST_COS_PATCH_CRASH":"after_first_publication"}):
            p.proc=p.f.start()
        session,binding=p.connect()
        msg=p.message(TOOL,{"action":"recover_session","cursor":status["recovery_cursor"],"confirm":True})
        res=p.send(msg,p.proof(msg,2,2,binding=binding),session)
        self.assertFalse(res["isError"],res)
        cursor=json.loads(res["content"][0]["text"])["recovery_cursor"]
        msg=self.message()
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,AssertionError)):
            p.send(msg,p.proof(msg,3,2,binding=binding),session)
        p.proc.wait(timeout=10)
        self.assertNotEqual(p.proc.returncode,0)
        self.assertEqual(p.a.read_bytes(),b"after a\n")
        self.assertEqual(p.b.read_bytes(),b"before b")
        self.assertEqual(self.c.read_bytes(),b"delete me\n")
        self.assertFalse((p.f.workspace/"added.txt").exists())
        p.proc=p.f.start()
        p.session,p.binding=p.connect()
        msg=p.message(TOOL,{"action":"recover_session","cursor":cursor,"confirm":True})
        res=p.send(msg,p.proof(msg,4,3),p.session)
        self.assertFalse(res["isError"],res)
        history=json.loads(res["content"][0]["text"])["history"]
        self.assertTrue(any(e["request"]==3 and e["outcome"]=="admitted" for e in history),history)
        p.number=4
        rows=p.signed(TOOL,{"action":"list"},turn=3)["checkpoints"]
        self.assertEqual(len(rows),1)
        checkpoint=rows[0]["checkpoint"]
        preview=p.signed(TOOL,{"action":"preview_tree","checkpoint":checkpoint},turn=3)
        restore=p.signed(TOOL,{"action":"restore_tree","checkpoint":checkpoint,"expect":preview["revision"],"confirm":True},turn=3)
        self.assertEqual(restore["state"],"complete",restore)
        self.verify_restored()


if __name__=="__main__":
    # Do not count hook-only tests as passing release controls.
    suite=unittest.TestSuite()
    loader=unittest.TestLoader()
    suite.addTests(loader.loadTestsFromTestCase(Patch))
    for name in loader.getTestCaseNames(FencedPatch):
        if name!="test_mid_patch_recovery" or os.environ.get("VEYL_COS_PATCH_TEST_HOOK")=="1":
            suite.addTest(FencedPatch(name))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
