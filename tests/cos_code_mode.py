#!/usr/bin/env python3
"""Native structured Code Mode, real provider fence and disposable gateway."""
import http.client
import json
import os
from pathlib import Path
import signal
import threading
import time
import unittest
from unittest.mock import patch

import cos_commands as cc
import product_features as pf
import provider_turns as pt


def read(path):
    return {"tool":"read_file","arguments":{"path":path}}


def write(path,content,overwrite=True,**kwargs):
    return {"tool":"write_file","arguments":{"path":path,"content":content,"overwrite":overwrite},**kwargs}


class CodeMode(unittest.TestCase):
    def setUp(self):
        self.conversation=pt.CONVERSATION
        self.p=p=pt.ProviderTurns()
        p.setUp()
        self.addCleanup(p.doCleanups)
        self.f=f=p.f
        f.stop(p.proc)
        cc.configure(f)
        for client in f.doc["clients"]:
            client["tools"]=sorted(set(client["tools"])|{"exec","session_finish","agents"})
        f.write_config()
        p.proc=f.start()
        p.session,p.binding=p.connect()

    def run_program(self,steps,**kw):
        p=self.p
        p.number+=1
        msg=p.message("exec",{"steps":steps,**kw},p.number)
        result=p.send(msg,p.proof(msg,p.number,conversation=self.conversation))
        return result,json.loads(result["content"][0]["text"])

    def ok(self,steps,**kw):
        result,body=self.run_program(steps,**kw)
        self.assertFalse(result["isError"],result)
        return body

    def denied(self,steps,code=None,**kw):
        result,body=self.run_program(steps,**kw)
        self.assertTrue(result["isError"],result)
        if code is not None:
            self.assertEqual(body["code"],code,body)
        return body

    def children(self):
        # Exact gateway descendants, including exited-but-unreaped tasks.
        p=self.p
        rows={}
        for proc in Path("/proc").iterdir():
            if not proc.name.isdecimal():
                continue
            try:
                fields=(proc/"stat").read_text().rsplit(")",1)[1].split()
                rows[int(proc.name)]=(int(fields[1]),int(fields[19]))
            except (FileNotFoundError,ProcessLookupError,PermissionError):
                pass
        parents={p.proc.pid}
        found={}
        while True:
            added={pid:stamp for pid,(parent,stamp) in rows.items() if parent in parents and pid not in parents}
            if not added:
                return found
            found.update(added)
            parents.update(added)

    def assert_clean_children(self,baseline):
        deadline=time.monotonic()+3
        while self.children()!=baseline and time.monotonic()<deadline:
            time.sleep(.02)
        self.assertEqual(self.children(),baseline)

    def test_multistep_reference_and_condition(self):
        p=self.p
        before=self.children()
        body=self.ok([read("a.txt"),write("new.txt",{"step":0},False),
            write("b.txt","must skip",when={"step":0,"equals":"wrong"}),
            read("new.txt"),write("a.txt","matched",when={"step":3,"equals":"before a"})])
        self.assertEqual(body["results"][0],"before a")
        self.assertIsNone(body["results"][2])
        self.assertEqual(body["results"][3],"before a")
        self.assertEqual(p.a.read_bytes(),b"matched")
        self.assertEqual(p.b.read_bytes(),b"before b")
        self.assertEqual((self.f.workspace/"new.txt").read_bytes(),b"before a")
        self.assertEqual(p.git_bytes(),p.before_git)
        rows=p.signed(pt.TOOL,{"action":"list"})["checkpoints"]
        self.assertEqual(len([r for r in rows if r["request_id"].startswith("auto:")]),1)
        self.assertEqual(len([r for r in rows if r["request_id"].startswith("code:")]),1)
        self.assert_clean_children(before)

    def test_unverified_and_disabled(self):
        p=self.p
        msg=p.message("exec",{"steps":[write("a.txt","denied")]})
        p.denied(p.send(msg))
        p.denied(p.send(msg,p.proof(msg,1,key=p.wrong_key)))
        self.assertEqual(p.a.read_bytes(),b"before a")
        self.f.stop(p.proc)
        self.f.doc["clients"][0]["tools"].remove("exec")
        self.f.write_config()
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        _,reply=self.f.rpc("tools/list",p.session)
        self.assertNotIn("exec",{t["name"] for t in reply["result"]["tools"]})
        p.denied(p.send(msg,p.proof(msg,1)))
        self.assertEqual(p.a.read_bytes(),b"before a")

    def test_unauthorized_and_process_tools_fail_closed(self):
        p=self.p
        # The direct command grant exists, but no code-mode step can call it.
        before=self.children()
        for name in ("exec","session_finish","agents","exec_command","write_stdin","job_start","mcp_servers_call","upstreams_call"):
            self.denied([write("a.txt","must not publish"),
                {"tool":name,"arguments":{"cmd":"not executed"}}],"CODE_MODE_TOOL_DENIED")
            self.assertEqual(p.a.read_bytes(),b"before a")
        self.assert_clean_children(before)
        self.denied([{"tool":"exec_command","arguments":{"cmd":"spawn descendants repeatedly"}}],"CODE_MODE_TOOL_DENIED")
        self.assert_clean_children(before)
        self.f.stop(p.proc)
        self.f.doc["clients"][0]["tools"].remove("write_file")
        self.f.write_config()
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        p.number=0
        self.conversation=bytes([91])*32
        self.denied([read("a.txt"),write("b.txt","denied")],"CODE_MODE_TOOL_DENIED")
        self.assertEqual(p.b.read_bytes(),b"before b")

    def test_signed_read_between_programs_without_command_grant(self):
        p=self.p
        self.f.stop(p.proc)
        self.f.doc["clients"][0]["tools"]=["read_file","write_file","project_checkpoint","rewind","rewind_restore","exec"]
        self.f.write_config()
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        self.ok([read("a.txt")])
        p.number+=1
        message=p.message("read_file",{"path":"b.txt"},p.number)
        result=p.send(message,p.proof(message,p.number))
        self.assertFalse(result["isError"],result)
        self.ok([write("a.txt","after signed read")])
        self.assertEqual(p.a.read_bytes(),b"after signed read")

    def test_escape_and_limits(self):
        p=self.p
        outside=self.f.base/"outside.txt"
        outside.write_text("outside")
        (self.f.workspace/"escape.txt").symlink_to(outside)
        for path in ("../outside.txt",str(outside),".git/config"):
            self.denied([write(path,"denied")],"CODE_MODE_INVALID")
        self.denied([read("escape.txt")],"CODE_MODE_PATH_DENIED")
        self.denied([read("a.txt")]*33,"CODE_MODE_LIMIT")
        self.denied([write("a.txt",{"step":0})],"CODE_MODE_INVALID")
        self.denied([write("a.txt","x"*64000)],"CODE_MODE_LIMIT")
        self.assertEqual(outside.read_bytes(),b"outside")
        self.assertEqual(p.a.read_bytes(),b"before a")

    def test_failure_and_output_rollback_preserve_prior_turn_edit(self):
        p=self.p
        p.signed("write_file",{"path":"b.txt","content":"earlier","overwrite":True})
        large=self.f.workspace/"large.txt"
        large.write_bytes(b"x"*45000)
        body=self.denied([write("a.txt","temporary"),write("new.txt","new",False),read("large.txt")],"CODE_MODE_OUTPUT_LIMIT")
        self.assertTrue(body["rolled_back"],body)
        self.assertEqual(p.a.read_bytes(),b"before a")
        self.assertFalse((self.f.workspace/"new.txt").exists())
        self.assertEqual(p.b.read_bytes(),b"earlier")
        body=self.denied([write("a.txt","temporary"),read("missing.txt")],"CODE_MODE_PATH_DENIED")
        self.assertTrue(body["rolled_back"],body)
        self.assertEqual(p.a.read_bytes(),b"before a")
        self.assertEqual(p.git_bytes(),p.before_git)

    @unittest.skipUnless(os.environ.get("VEYL_CODE_MODE_TEST_HOOK")=="1","dedicated test-hooks binary")
    def test_timeout_after_publication_rolls_back(self):
        p=self.p
        self.f.stop(p.proc)
        with patch.dict(os.environ,{"VEYL_TEST_CODE_MODE_EVAL_TIMEOUT":"1"}):
            p.proc=self.f.start()
        p.session,p.binding=p.connect()
        before=self.children()
        received=[]
        def call():
            received.append(self.run_program([write("a.txt","temporary"),read("a.txt")],timeout_ms=1500))
        thread=threading.Thread(target=call)
        thread.start()
        observed={}
        try:
            deadline=time.monotonic()+1.4
            while thread.is_alive() and time.monotonic()<deadline:
                for pid,stamp in self.children().items():
                    try:
                        argv=Path(f"/proc/{pid}/cmdline").read_bytes().split(b"\0")
                    except (FileNotFoundError,ProcessLookupError,PermissionError):
                        continue
                    if b"--code-mode-evaluate-hang" in argv:
                        observed[pid]=stamp
                if observed:
                    break
                time.sleep(.01)
            self.assertTrue(observed,"no live evaluator observed during timeout probe")
        finally:
            thread.join(timeout=8)
        self.assertFalse(thread.is_alive())
        self.assertEqual(len(received),1)
        result,body=received[0]
        self.assertTrue(result["isError"],result)
        self.assertEqual(body["code"],"CODE_MODE_TIMEOUT")
        self.assertTrue(body["rolled_back"],body)
        for pid,stamp in observed.items():
            try:
                fields=Path(f"/proc/{pid}/stat").read_text().rsplit(")",1)[1].split()
            except FileNotFoundError:
                continue
            self.assertNotEqual(int(fields[19]),stamp,"evaluator survived the deadline")
        self.assertEqual(p.a.read_bytes(),b"before a")
        self.assert_clean_children(before)

    def crash(self,point,changed):
        p=self.p
        cursor=p.signed(pt.TOOL,{"action":"session_status"})["recovery_cursor"]
        self.f.stop(p.proc)
        with patch.dict(os.environ,{"VEYL_TEST_CODE_MODE_CRASH":point}):
            p.proc=self.f.start()
        p.session,p.binding=p.connect()
        status=p.signed(pt.TOOL,{"action":"recover_session","cursor":cursor,"confirm":True},2)
        msg=p.message("exec",{"steps":[write("a.txt","temporary"),write("b.txt","unreached")]},p.number+1)
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            p.send(msg,p.proof(msg,p.number+1,2))
        self.assertEqual(p.proc.wait(timeout=6),-signal.SIGKILL)
        self.assertEqual(p.a.read_bytes(),b"temporary" if changed else b"before a")
        self.assertEqual(p.b.read_bytes(),b"before b")
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        p.number+=1
        p.signed(pt.TOOL,{"action":"recover_session","cursor":status["recovery_cursor"],"confirm":True},3)
        rows=p.signed(pt.TOOL,{"action":"list"},3)["checkpoints"]
        code=[r for r in rows if r["request_id"].startswith("code:")]
        self.assertEqual(len(code),1,rows)
        checkpoint=code[0]["checkpoint"]
        preview=p.signed(pt.TOOL,{"action":"preview","checkpoint":checkpoint},3)
        a=next(f for f in preview["files"] if f["path"]=="a.txt")
        if changed:
            self.assertEqual(a["state"],"modified")
            p.signed(pt.TOOL,{"action":"restore","checkpoint":checkpoint,"path":"a.txt","expect":a["expect"],"confirm":True},3)
        else:
            self.assertEqual(a["state"],"unchanged")
        self.assertEqual(p.a.read_bytes(),b"before a")
        self.assertEqual(p.b.read_bytes(),b"before b")
        self.assertEqual(p.git_bytes(),p.before_git)

    @unittest.skipUnless(os.environ.get("VEYL_CODE_MODE_TEST_HOOK")=="1","dedicated test-hooks binary")
    def test_crash_after_capture(self):
        self.crash("after_capture",False)

    @unittest.skipUnless(os.environ.get("VEYL_CODE_MODE_TEST_HOOK")=="1","dedicated test-hooks binary")
    def test_crash_after_write(self):
        self.crash("after_write",True)


if __name__=="__main__":
    if os.environ.get("VEYL_CODE_MODE_TEST_HOOK")!="1":
        for name in ("test_timeout_after_publication_rolls_back","test_crash_after_capture","test_crash_after_write"):
            delattr(CodeMode,name)
    unittest.main(verbosity=2)
