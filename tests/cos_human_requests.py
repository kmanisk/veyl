#!/usr/bin/env python3
"""Real signed human requests, local operator decisions, metadata and crash recovery."""
import hashlib
import http.client
import json
import os
import signal
import subprocess
import time
import unittest
from unittest.mock import patch

import product_features as pf
import provider_turns as pt

ASK="ask_user_to_run"
STATUS="user_request_status"
TOOLS={ASK,STATUS}


class HumanRequests(unittest.TestCase):
    def setUp(self):
        self.p=p=pt.ProviderTurns()
        p.setUp()
        self.addCleanup(p.doCleanups)
        self.f=f=p.f
        f.stop(p.proc)
        for c in f.doc["clients"]:
            c["tools"]=sorted(set(c["tools"])|TOOLS)
        f.write_config()
        p.proc=f.start()
        p.session,p.binding=p.connect()
        self.turn=1

    def ok(self,name,args):
        return self.p.signed(name,args,self.turn)

    def ask(self,command="touch never-created",**kw):
        return self.ok(ASK,{"command":command,"purpose":"Local operator action",**kw})

    def status(self,r):
        return self.ok(STATUS,{"id":r["id"]})

    def deny(self,name,args,code):
        p=self.p
        msg=p.message(name,args,p.number+1)
        p.denied(p.send(msg,p.proof(msg,p.number+1,self.turn)),code)

    def operator(self,*args,env=None,success=True):
        result=subprocess.run([pf.BIN,"human-requests",*args,"--config",self.f.config],
                              env=env,capture_output=True,text=True,timeout=5)
        if success:
            self.assertEqual(result.returncode,0,result.stderr)
            return json.loads(result.stdout)
        return result

    def list_rows(self):
        return self.operator("list")["requests"]

    def decision_args(self,r,decision):
        row=next(row for row in self.list_rows() if row["request"]["id"]==r["id"])
        return ["resolve","--client",row["client"],"--session",row["session_id"],"--id",r["id"],"--decision",decision,"--confirm"]

    def decide(self,r,decision,success=True):
        result=self.operator(*self.decision_args(r,decision),success=success)
        if not success:
            self.assertNotEqual(result.returncode,0,result.stdout)
        return result

    def restart(self,cursor,consumed=0):
        p=self.p
        self.f.stop(p.proc)
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        p.number+=consumed
        self.turn+=1
        return self.ok(pt.TOOL,{"action":"recover_session","cursor":cursor,"confirm":True})

    def registry(self):
        return self.f.config.parent/"timeshift"/hashlib.sha256(str(self.f.config).encode()).hexdigest()/"provider-sessions"/"sessions.json"

    def stored(self):
        return json.loads(json.loads(self.registry().read_text())["payload"])

    def test_create_poll_metadata_only_and_operator_decisions(self):
        p=self.p
        secret=self.f.workspace/"secret.bin"
        secret.write_bytes(b"\xff\x00private-canary")
        st=secret.stat()
        outside=self.f.base/"outside"
        outside.write_text("outside-secret")
        (self.f.workspace/"link").symlink_to(outside)
        os.link(secret,self.f.workspace/"hardlink")
        # Hardlinks and symlinks are unchecked, never opened for contents.
        isolated=self.f.workspace/"metadata.bin"
        isolated.write_bytes(b"\xff\x00metadata-canary")
        st=isolated.stat()
        r=self.ask(expected=["metadata.bin","missing","link","hardlink"])
        self.assertEqual(r["state"],"pending")
        self.assertFalse(r["executes"])
        self.assertEqual(r["expected"][0],{"path":"metadata.bin","state":"found","size":st.st_size,
            "mtime_seconds":st.st_mtime_ns//10**9,"mtime_nanoseconds":st.st_mtime_ns%10**9})
        self.assertEqual([x["state"] for x in r["expected"]],["found","missing","unchecked","unchecked"])
        self.assertNotIn("metadata-canary",json.dumps(r))
        self.assertNotIn("outside-secret",json.dumps(r))
        self.assertFalse((self.f.workspace/"never-created").exists())
        self.assertEqual(self.ask(expected=["missing"])["id"],r["id"])
        for key in ("approved","denied","cancelled"):
            request=r if key=="approved" else self.ask(command="inert "+key)
            self.assertEqual(self.decide(request,key)["state"],key)
            current=self.status(request)
            self.assertEqual(current["state"],key)
            self.assertIsInstance(current["resolved_at"],int)
            self.decide(request,key,success=False)
            self.decide(request,"denied" if key=="approved" else "approved",success=False)
            self.assertEqual(self.status(request),current)
        self.assertFalse((self.f.workspace/"never-created").exists())
        self.assertEqual(p.a.read_bytes(),b"before a")

    def test_open_cap_and_strict_validation(self):
        for args in [
            {"command":"","purpose":"test"},{"command":"x"*8193,"purpose":"test"},
            {"command":"x","purpose":"test","expected":["../outside"]},
            {"command":"x","purpose":"test","workdir":"../outside"},
            {"command":"x","purpose":"test","timeout_seconds":0},
            {"command":"x","purpose":"test","state":"approved"},
        ]:
            self.deny(ASK,args,"CONTINUATION_INVALID_ARGUMENTS")
        rows=[self.ask(command=f"inert-{i}") for i in range(20)]
        self.assertEqual(len({r["id"] for r in rows}),20)
        self.deny(ASK,{"command":"overflow","purpose":"test"},"PROVIDER_SESSION_CAPACITY")
        self.assertEqual(self.ask(command="inert-0")["id"],rows[0]["id"])
        self.decide(rows[0],"cancelled")
        self.assertEqual(self.ask(command="new-slot")["state"],"pending")
        self.assertEqual(len([r for r in self.list_rows() if r["request"]["state"]=="pending"]),20)

    def test_self_approval_and_foreign_sessions_denied(self):
        p=self.p
        msg=p.message(ASK,{"command":"inert","purpose":"test"})
        p.denied(p.send(msg))
        r=self.ask()
        state=self.ok(pt.TOOL,{"action":"session_status"})
        for decision in ("approved","denied","cancelled"):
            self.deny(STATUS,{"id":r["id"],"state":decision},"CONTINUATION_INVALID_ARGUMENTS")
        for token,conversation in ((pf.OTHER_TOKEN,pt.CONVERSATION),(pf.TOKEN,bytes([93])*32)):
            transport,binding=p.connect(token)
            msg=p.message(STATUS,{"id":r["id"]})
            p.denied(p.send(msg,p.proof(msg,1,binding=binding,conversation=conversation),transport,token),"SESSION_ACCESS_DENIED")
        foreign_args=self.decision_args(r,"approved")
        foreign_args[foreign_args.index("--client")+1]=hashlib.sha256(b"secondary").hexdigest()
        self.assertNotEqual(self.operator(*foreign_args,success=False).returncode,0)
        no_confirm=self.decision_args(r,"approved")[:-1]
        self.assertNotEqual(self.operator(*no_confirm,success=False).returncode,0)
        recovered=self.restart(state["recovery_cursor"])
        self.assertEqual(recovered["session_id"],state["session_id"])
        self.assertEqual(self.status(r)["state"],"pending")
        self.decide(r,"approved")
        self.assertEqual(self.status(r)["state"],"approved")

    def test_expiry_live_and_restart_before_poll(self):
        r=self.ask(command="live expiry",timeout_seconds=1)
        time.sleep(max(0,r["expires_at"]-time.time())+.1)
        self.assertEqual(self.status(r)["state"],"timed_out")
        self.decide(r,"approved",success=False)
        r2=self.ask(command="restart expiry",timeout_seconds=2)
        state=self.ok(pt.TOOL,{"action":"session_status"})
        self.f.stop(self.p.proc)
        time.sleep(max(0,r2["expires_at"]-time.time())+.1)
        self.p.proc=self.f.start()
        # Inspect durable expiry before any MCP request or operator poll.
        stored=[x for s in self.stored()["sessions"] for x in s["human_requests"] if x["id"]==r2["id"]]
        self.assertEqual(len(stored),1)
        self.assertEqual(stored[0]["state"],"timed_out")
        self.p.session,self.p.binding=self.p.connect()
        self.turn+=1
        self.ok(pt.TOOL,{"action":"recover_session","cursor":state["recovery_cursor"],"confirm":True})
        self.assertEqual(self.status(r2)["state"],"timed_out")
        self.decide(r2,"denied",success=False)

    def test_corrupt_registry_is_not_replaced(self):
        p=self.p
        r=self.ask()
        file=self.registry()
        original=file.read_bytes()
        env=json.loads(original)
        payload=json.loads(env["payload"])
        payload["sessions"][0]["human_requests"][0]["state"]="approved"
        env["payload"]=json.dumps(payload)
        corrupted=json.dumps(env).encode()
        file.write_bytes(corrupted)
        self.deny(STATUS,{"id":r["id"]},"PROVIDER_SESSION_STORAGE_UNAVAILABLE")
        self.assertNotEqual(self.operator("list",success=False).returncode,0)
        self.assertEqual(file.read_bytes(),corrupted)
        self.f.stop(p.proc)
        bad=subprocess.run([pf.BIN,"http","--listen","127.0.0.1:0","--config",self.f.config],
                           env=dict(os.environ,HOME=str(self.f.base)),capture_output=True,timeout=5)
        self.assertNotEqual(bad.returncode,0)
        self.assertEqual(file.read_bytes(),corrupted)
        file.write_bytes(original)
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        rows=self.list_rows()
        self.assertEqual(rows[0]["request"]["state"],"pending")

    def crash_create(self,point,published):
        p=self.p
        state=self.ok(pt.TOOL,{"action":"session_status"})
        self.f.stop(p.proc)
        with patch.dict(os.environ,{"VEYL_TEST_HUMAN_REQUEST_CRASH":point}):
            p.proc=self.f.start()
        p.session,p.binding=p.connect()
        self.turn=2
        recovered=self.ok(pt.TOOL,{"action":"recover_session","cursor":state["recovery_cursor"],"confirm":True})
        msg=p.message(ASK,{"command":"inert crash","purpose":"test"},p.number+1)
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            p.send(msg,p.proof(msg,p.number+1,self.turn))
        self.assertEqual(p.proc.wait(timeout=6),-signal.SIGKILL)
        self.restart(recovered["recovery_cursor"],int(published))
        rows=self.list_rows()
        self.assertEqual(len(rows),int(published))
        if published:
            self.assertEqual(self.status(rows[0]["request"])["state"],"pending")
        self.assertFalse((self.f.workspace/"never-created").exists())

    def crash_decision(self,point,published):
        r=self.ask()
        args=self.decision_args(r,"approved")
        state=self.ok(pt.TOOL,{"action":"session_status"})
        result=self.operator(*args,env=dict(os.environ,VEYL_TEST_HUMAN_REQUEST_CRASH=point),success=False)
        self.assertEqual(result.returncode,-signal.SIGKILL)
        self.restart(state["recovery_cursor"])
        self.assertEqual(self.status(r)["state"],"approved" if published else "pending")
        if published:
            self.decide(r,"denied",success=False)
        else:
            self.decide(r,"denied")
            self.assertEqual(self.status(r)["state"],"denied")

    def test_crash_create_stage(self): self.crash_create("after_stage",False)
    def test_crash_create_publish(self): self.crash_create("after_publish",True)
    def test_crash_decision_stage(self): self.crash_decision("after_stage",False)
    def test_crash_decision_publish(self): self.crash_decision("after_publish",True)


if __name__=="__main__":
    if os.environ.get("VEYL_HUMAN_REQUEST_TEST_HOOK")!="1":
        for name in ("test_crash_create_stage","test_crash_create_publish","test_crash_decision_stage","test_crash_decision_publish"):
            delattr(HumanRequests,name)
    unittest.main(verbosity=2)
