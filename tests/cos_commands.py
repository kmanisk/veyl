#!/usr/bin/env python3
"""Real sandboxed command-session and signed checkpoint fixtures."""
import json
import os
import threading
import time
import unittest
from pathlib import Path

import product_features as pf
import provider_turns as pt


def configure(f):
    state = f.base / "command-state"
    state.mkdir(mode=0o700)
    jobs = state / "jobs"
    jobs.mkdir(mode=0o700)
    f.doc.update(policy_version=4, job_state_dir=str(jobs),
                 job_profiles={"true": {"executable": "/usr/bin/true",
                     "args": [], "timeout_seconds": 1, "max_output_bytes": 4096}})
    for c in f.doc["clients"]:
        c.update(mode="standard", disabled=False, job_output_limit_bytes=4096)
        c["tools"] = sorted(set(c["tools"]) | {"read_file", "write_file", "cos_exec_command", "cos_write_stdin"})
    f.write_config()
    return jobs


def processes(tag):
    result = []
    for p in Path("/proc").iterdir():
        if not p.name.isdecimal():
            continue
        try:
            if p.stat().st_uid == os.getuid() and (p / "cmdline").read_bytes().split(b"\0")[0] == tag.encode():
                result.append(p)
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            pass
    return result


class Assertions:
    def structured(self, result):
        self.assertFalse(result["isError"], result)
        return result["structuredContent"]

    def gone(self, tag):
        until = time.monotonic() + 5
        while processes(tag) and time.monotonic() < until:
            time.sleep(.05)
        self.assertEqual(processes(tag), [])

    def live(self, tag):
        until = time.monotonic() + 3
        while not processes(tag) and time.monotonic() < until:
            time.sleep(.03)
        self.assertTrue(processes(tag), tag)


class Commands(Assertions, unittest.TestCase):
    def setUp(self):
        self.f = pf.ProductFeatures()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.jobs = configure(self.f)
        self.proc = self.f.start()
        self.session = self.f.connect()

    def run_cmd(self, cmd, **args):
        return self.structured(self.f.call("exec_command", {"cmd": cmd, "yield_time_ms": 1000, **args}, self.session))

    def poll(self, sid, chars=""):
        return self.structured(self.f.call("write_stdin", {"session_id":sid,"chars":chars,"yield_time_ms":1000}, self.session))

    def test_short_batch_and_bounds(self):
        out = self.run_cmd("printf out; printf err >&2; exit 7")
        self.assertEqual((out["stdout"],out["stderr"],out["exit_code"]),("out","err",7))
        self.assertNotIn("session_id",out)
        out = self.structured(self.f.call("exec_command",{"cmds":["printf a","exit 9","printf b"],"yield_time_ms":2000},self.session))
        self.assertEqual((out["stdout"],out["exit_code"]),("ab",9))
        out = self.run_cmd("python3 -c 'import sys; sys.stdout.write(\"x\"*8192); sys.stderr.write(\"y\"*8192)'",yield_time_ms=2000)
        self.assertEqual((len(out["stdout"]),len(out["stderr"]),out["output_omitted_bytes"]),(2048,2048,12288))
        self.assertTrue(out["output_truncated"])
        self.assertTrue(out["stdout_truncated"])
        self.assertTrue(out["stderr_truncated"])

    def test_interactive_owner_and_consumption(self):
        out = self.run_cmd("read -r x; printf 'ACK:%s\\n' \"$x\"",tty=True,yield_time_ms=250)
        sid = out["session_id"]
        for session, token in [(self.f.connect(),pf.TOKEN),(self.f.connect(pf.OTHER_TOKEN),pf.OTHER_TOKEN)]:
            r = self.f.call("write_stdin",{"session_id":sid,"chars":"foreign\n"},session,token)
            self.assertTrue(r["isError"],r)
        self.assertTrue(self.f.call("write_stdin",{"session_id":0},self.session)["isError"])
        result = self.f.call("write_stdin",{"session_id":-1},self.session)
        self.assertEqual(json.loads(result["content"][0]["text"])["code"],"EXEC_SESSION_UNAVAILABLE")
        out = self.poll(sid,"hello\n")
        if "session_id" in out:
            out = self.poll(sid)
        self.assertIn("ACK:hello",out["stdout"])
        self.assertEqual(out["exit_code"],0)
        self.assertNotIn("session_id",out)
        self.assertTrue(self.f.call("write_stdin",{"session_id":sid},self.session)["isError"])

    def test_containment_and_cancellation(self):
        sub = self.f.workspace / "sub"
        sub.mkdir()
        (self.f.workspace / "link").symlink_to(self.f.base)
        for d in ("..","link",str(self.f.base)):
            r = self.f.call("exec_command",{"cmd":"touch denied","workdir":d},self.session)
            self.assertTrue(r["isError"],r)
        self.assertFalse((self.f.base / "denied").exists())
        self.assertFalse((self.f.workspace / "denied").exists())
        (self.f.workspace / "link").unlink()
        self.assertEqual(self.run_cmd("pwd",workdir="sub")["stdout"].strip(),str(sub))
        tag = "veyl-cos-cancel-" + self.f.base.name
        out = self.run_cmd("exec -a "+tag+" /usr/bin/sleep 60",yield_time_ms=500)
        self.live(tag)
        out = self.poll(out["session_id"],"\x03")
        self.assertEqual(out["termination_reason"],"cancelled",out)
        self.gone(tag)

    def test_notification_cancel_and_shutdown(self):
        tag = "veyl-cos-notification-" + self.f.base.name
        received = []
        def call():
            msg = {"jsonrpc":"2.0","id":77,"method":"tools/call","params":{
                "name":"exec_command","arguments":{"cmd":"exec -a "+tag+" /usr/bin/sleep 60","yield_time_ms":5000}}}
            status,_,body = self.f.request(self.f.mcp,"POST","/mcp",msg,
                **{"Authorization":"Bearer "+pf.TOKEN,"Mcp-Session-Id":self.session})
            received.append((status,json.loads(body)))
        thread = threading.Thread(target=call)
        thread.start()
        try:
            self.live(tag)
            self.f.rpc("notifications/cancelled",self.session,params={"requestId":77})
        finally:
            thread.join(timeout=8)
        self.assertFalse(thread.is_alive())
        self.assertEqual(received[0][0],200)
        out = self.structured(received[0][1]["result"])
        self.assertEqual(out["termination_reason"],"cancelled",out)
        self.gone(tag)
        tag += "-shutdown"
        out = self.run_cmd("exec -a "+tag+" /usr/bin/sleep 60",yield_time_ms=500)
        self.live(tag)
        self.proc.terminate()
        self.assertEqual(self.proc.wait(timeout=6),0)
        self.gone(tag)
        self.proc = self.f.start()
        self.session = self.f.connect()
        self.assertTrue(self.f.call("write_stdin",{"session_id":out["session_id"]},self.session)["isError"])

    def test_idle_expiry_and_descendants(self):
        tag = "veyl-cos-idle-" + self.f.base.name
        out = self.run_cmd("exec -a "+tag+" /usr/bin/sleep 60",yield_time_ms=500)
        self.live(tag)
        time.sleep(31)
        self.gone(tag)
        self.assertTrue(self.f.call("write_stdin",{"session_id":out["session_id"]},self.session)["isError"])
        tag += "-descendant"
        out = self.run_cmd("bash -c 'exec -a "+tag+" /usr/bin/sleep 60' & sleep 2",yield_time_ms=500)
        self.live(tag)
        out = self.poll(out["session_id"])
        self.assertEqual(out["exit_code"],0,out)
        self.gone(tag)

    def test_separate_grant_and_legacy_contract(self):
        self.f.stop(self.proc)
        self.f.doc["clients"][0]["tools"] += ["exec_command","job_status"]
        self.f.write_config()
        self.proc = self.f.start()
        self.session = self.f.connect()
        _,reply = self.f.rpc("tools/list",self.session)
        tools = [t for t in reply["result"]["tools"] if t["name"]=="exec_command"]
        self.assertEqual(len(tools),1,tools)
        self.assertEqual(len(tools[0]["inputSchema"]["oneOf"]),2)
        self.assertEqual(self.run_cmd("printf cos")["stdout"],"cos")
        legacy = self.f.call("exec_command",{"command":"printf legacy","timeout_seconds":6},self.session)
        self.assertFalse(legacy["isError"],legacy)
        self.assertEqual(json.loads(legacy["content"][0]["text"])["stdout"],"legacy")

    def test_read_only_denied(self):
        self.f.stop(self.proc)
        self.f.doc["clients"][0]["tools"] = ["read_file","cos_exec_command","cos_write_stdin"]
        self.f.write_config()
        self.proc = self.f.start()
        self.session = self.f.connect()
        r = self.f.call("exec_command",{"cmd":"touch denied"},self.session)
        self.assertTrue(r["isError"],r)
        self.assertFalse((self.f.workspace / "denied").exists())


class Fenced(Assertions, unittest.TestCase):
    def setUp(self):
        self.p = pt.ProviderTurns()
        self.p.setUp()
        self.addCleanup(self.p.doCleanups)
        self.f = self.p.f
        self.f.stop(self.p.proc)
        self.jobs = configure(self.f)
        self.p.proc = self.f.start()
        self.p.session,self.p.binding = self.p.connect()

    def signed(self, name, args, turn=1, **proof):
        p = self.p
        p.number += 1
        msg = p.message(name,args,p.number)
        return p.send(msg,p.proof(msg,p.number,turn,**proof))

    def cmd(self, cmd, turn=1, **args):
        return self.structured(self.signed("exec_command",{"cmd":cmd,"yield_time_ms":1000,**args},turn))

    def restore(self, checkpoint, turn=2):
        preview = self.p.signed(pt.TOOL,{"action":"preview_tree","checkpoint":checkpoint},turn)
        r = self.p.signed(pt.TOOL,{"action":"restore_tree","checkpoint":checkpoint,
                                  "expect":preview["revision"],"confirm":True},turn)
        self.assertEqual(r["state"],"complete",r)
        self.assertEqual(self.p.a.read_bytes(),b"before a")
        self.assertEqual(self.p.git_bytes(),self.p.before_git)

    def test_evidence_and_checkpoint_restore(self):
        p = self.p
        msg = p.message("exec_command",{"cmd":"printf after > a.txt; touch canary","yield_time_ms":1000})
        before = sorted(str(x.relative_to(self.jobs)) for x in self.jobs.rglob("*"))
        for evidence in (None,p.proof(msg,1,key=p.wrong_key),p.proof(msg,1,issued=int(time.time())-60)):
            p.denied(p.send(msg,evidence))
            self.assertEqual(p.a.read_bytes(),b"before a")
            self.assertEqual(p.git_bytes(),p.before_git)
            self.assertFalse((self.f.workspace / "canary").exists())
            self.assertEqual(sorted(str(x.relative_to(self.jobs)) for x in self.jobs.rglob("*")),before)
        self.assertEqual(self.cmd("printf after > a.txt")["exit_code"],0)
        self.assertEqual(p.a.read_bytes(),b"after")
        rows = p.signed(pt.TOOL,{"action":"list"})["checkpoints"]
        self.assertEqual(len(rows),1)
        self.restore(rows[0]["checkpoint"])

    def test_git_warning(self):
        out = self.cmd("printf x >> .git/index")
        self.assertEqual(out["exit_code"],0)
        self.assertEqual(out["git_integrity"],"changed",out)
        self.assertIn("supplemental_context",out)
        self.assertIn("cos_exec_git_integrity",self.f.audit.read_text())

    def test_turn_replacement_and_expiry(self):
        tag = "veyl-cos-turn-" + self.f.base.name
        out = self.cmd("printf after > a.txt; exec -a "+tag+" /usr/bin/sleep 60",yield_time_ms=500)
        self.live(tag)
        sid = out["session_id"]
        result = self.signed("read_file",{"path":"a.txt"},turn=2)
        self.assertFalse(result["isError"],result)
        self.gone(tag)
        rows = self.p.signed(pt.TOOL,{"action":"list"},turn=2)["checkpoints"]
        self.assertTrue(self.signed("write_stdin",{"session_id":sid},turn=2)["isError"])
        self.restore(rows[0]["checkpoint"],turn=2)
        tag += "-expiry"
        issued = int(time.time())
        out = self.structured(self.signed("exec_command",{"cmd":"(sleep 5; printf late > a.txt) & exec -a "+tag+" /usr/bin/sleep 60","yield_time_ms":500},
                                            turn=3,issued=issued,expires=issued+4))
        self.live(tag)
        out = self.structured(self.signed("write_stdin",{"session_id":out["session_id"],"yield_time_ms":500},turn=3))
        self.assertEqual(out["termination_reason"],"timed_out",out)
        self.gone(tag)
        time.sleep(2.5)
        self.assertEqual(self.p.a.read_bytes(),b"before a")

    @unittest.skipUnless(os.environ.get("VEYL_COS_COMMAND_TEST_HOOK") == "1", "explicit crash probe")
    def test_crash_recovery(self):
        p = self.p
        status = p.signed(pt.TOOL,{"action":"session_status"})
        tag = "veyl-cos-crash-" + self.f.base.name
        out = self.cmd("printf after > a.txt; exec -a "+tag+" /usr/bin/sleep 60",yield_time_ms=500)
        self.live(tag)
        self.assertEqual(p.a.read_bytes(),b"after")
        p.proc.kill()
        p.proc.wait(timeout=5)
        p.proc = self.f.start()
        self.gone(tag)
        p.session,p.binding = p.connect()
        p.signed(pt.TOOL,{"action":"recover_session","cursor":status["recovery_cursor"],"confirm":True},turn=2)
        self.assertTrue(self.signed("write_stdin",{"session_id":out["session_id"]},turn=2)["isError"])
        rows = p.signed(pt.TOOL,{"action":"list"},turn=2)["checkpoints"]
        self.restore(rows[0]["checkpoint"])


if __name__ == "__main__":
    unittest.main()
