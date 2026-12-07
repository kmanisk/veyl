#!/usr/bin/env python3
"""Real OAuth dispatch contention: stall a disposable audit ledger only after
authentication and before sending the already-sized JSON-RPC body.
No hooks, production files, external network, or scheduling-load assumptions.
"""
import fcntl
import http.client
import json
import os
from pathlib import Path
import select
import time
import unittest
import connection_code as code
from persistent_mode_switch import PersistentMode

class OAuthDeadline(PersistentMode):
    def setup_gateway(self, native=True):
        self.run_cli("init", "--root", str(self.workspace))
        root=self.home/".local/state/veyl"
        cfg=root/"clients.json"
        d=json.loads(cfg.read_text())
        d["admin_listen"]="127.0.0.1:0"
        d["workspace"]=str(self.workspace)
        d["default_mode"]="standard"
        d["oauth"]={"enabled":True,"state_dir":str(root/"oauth"),
                    "local_client":"veyl-oauth","workspace_jobs":True}
        d["tailscale_serve"]={"hostname":code.HOST,"mcp_https_port":443,"admin_https_port":9443}
        d["job_profiles"]={"short":{"executable":"/usr/bin/printf","args":["deadline-profile"],"timeout_seconds":4}}
        cfg.write_text(json.dumps(d))
        self.env["XDG_RUNTIME_DIR"]=f"/run/user/{os.getuid()}"
        self.start_gateway()
        cid,tokens=self.pair("deadline","a"*43)
        token=tokens["access_token"];session=self.session(token)
        if native:self.run_cli("mode","yolo",cid,"--confirm-native")
        self.audit_lock=Path(d["audit_log"]+".lock")
        self.assertTrue(self.audit_lock.is_file())
        return token,session

    def drain(self):
        fd=self.process.stderr.fileno()
        data=b""
        while select.select([fd],[],[],0)[0]:
            block=os.read(fd,8192)
            if not block:break
            data+=block
        return data

    def contended(self,token,session,name,args,hold=5.35):
        # Wait for the precise admission acknowledgement, then acquire the
        # fixture's audit lock before providing the last request bytes.
        self.drain()
        conn=http.client.HTTPConnection(self.mcp,timeout=18)
        body=json.dumps({"jsonrpc":"2.0","id":29,"method":"tools/call",
                         "params":{"name":name,"arguments":args}}).encode()
        try:
            start=time.monotonic()
            conn.putrequest("POST","/mcp",skip_host=True)
            for k,v in {"Host":code.HOST,"X-Forwarded-Proto":"https",
                        "X-Forwarded-For":"203.0.113.42","X-Forwarded-Host":code.HOST,
                        "Tailscale-Funnel-Request":"?1","Authorization":"Bearer "+token,
                        "Mcp-Session-Id":session,"Content-Type":"application/json",
                        "Content-Length":str(len(body))}.items():conn.putheader(k,v)
            conn.endheaders()
            fd=self.process.stderr.fileno()
            seen=b""
            until=start+3
            while b"MCP_HTTP_EVENT=auth.accepted" not in seen:
                self.assertLess(time.monotonic(),until,"No admission acknowledgement")
                if select.select([fd],[],[],.05)[0]:
                    seen+=os.read(fd,8192)
            with self.audit_lock.open("rb") as lock:
                fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
                conn.send(body)
                # Real dispatch blocks on the same ledger that production
                # contention slows. The initial five-second budget expires.
                time.sleep(max(0,start+hold-time.monotonic()))
                ready=bool(select.select([conn.sock],[],[],0)[0])
                fcntl.flock(lock,fcntl.LOCK_UN)
            reply=conn.getresponse()
            raw=reply.read()
            elapsed=time.monotonic()-start
            print("CONTENDED",name,"HTTP",reply.status,"elapsed",round(elapsed,3),flush=True)
            return reply.status,raw,elapsed,ready
        finally:conn.close()

    def test_native_run_command_receipt_under_contention(self):
        token,session=self.setup_gateway()
        key="oauth-contended-native"
        args={"command":"printf once >> once.txt; sleep 1","request_id":key,"timeout_seconds":12}
        status,raw,elapsed,ready=self.contended(token,session,"run_command",args)
        # Regardless of the response, recover by the original request ID.
        # Never re-execute a timed-out command to test its effects.
        end=time.monotonic()+6
        while True:
            result=self.call(token,session,"job_status",{"request_id":key})
            if not result["isError"]:
                job=json.loads(result["content"][0]["text"])
                if job["state"]=="completed":break
            self.assertLess(time.monotonic(),end,"Receipt not completed")
            time.sleep(.05)
        self.assertEqual((self.workspace/"once.txt").read_text(),"once")
        self.assertEqual(job["exit_code"],0)
        self.assertEqual(status,200,(status,raw))
        self.assertFalse(ready,"Response escaped before contended worker was released")
        self.assertGreater(elapsed,5)
        self.assertLess(elapsed,13)
        result=json.loads(raw)["result"];self.assertFalse(result["isError"],result)
        self.assertEqual(json.loads(result["content"][0]["text"])["job_id"],job["job_id"])

    def test_non_command_deadline_is_not_extended(self):
        token,session=self.setup_gateway()
        status,_,_,ready=self.contended(token,session,"system_info",{})
        self.assertTrue(ready)
        self.assertEqual(status,408)

    def test_native_exec_and_task_receipt_under_contention(self):
        token,session=self.setup_gateway()
        for name in ("exec_command","task_run"):
            with self.subTest(name=name):
                key="contended-"+name
                args={"command":"printf once >> "+name+".txt; sleep 1","request_id":key,"timeout_seconds":12}
                if name=="task_run":args["wait_seconds"]=2
                status,raw,elapsed,ready=self.contended(token,session,name,args)
                self.assertEqual(status,200,(status,raw))
                self.assertFalse(ready)
                self.assertLess(elapsed,10.5)
                reply=json.loads(raw)["result"];self.assertFalse(reply["isError"],reply)
                job=json.loads(reply["content"][0]["text"])
                self.assertEqual(job["exit_code"],0,job)
                self.assertEqual((self.workspace/(name+".txt")).read_text(),"once")
                self.assertEqual(self.result_json(token,session,"job_status",{"request_id":key})["job_id"],job["job_id"])

    def test_native_deadline_has_absolute_cap(self):
        token,session=self.setup_gateway()
        status,_,_,ready=self.contended(token,session,"run_command",{
            "command":"printf once >> capped.txt","request_id":"cap","timeout_seconds":12},hold=10.35)
        self.assertTrue(ready,"Command response deadline was renewed or unbounded")
        self.assertEqual(status,408)
        end=time.monotonic()+6
        while True:
            result=self.call(token,session,"job_status",{"request_id":"cap"})
            if not result["isError"]:
                job=json.loads(result["content"][0]["text"])
                if job["state"]=="completed":break
            self.assertLess(time.monotonic(),end,"No durable receipt after cap")
            time.sleep(.05)
        self.assertEqual((self.workspace/"capped.txt").read_text(),"once")

    def test_native_job_wait_under_contention(self):
        token,session=self.setup_gateway()
        job=self.result_json(token,session,"task_run",{"command":"sleep 20","request_id":"wait","wait_seconds":0,"timeout_seconds":25})
        try:
            status,raw,elapsed,ready=self.contended(token,session,"job_wait",{"job_id":job["job_id"],"timeout_seconds":2})
            self.assertEqual(status,200,(status,raw))
            self.assertFalse(ready)
            self.assertLess(elapsed,10.5)
            r=json.loads(raw)["result"];self.assertFalse(r["isError"],r)
            self.assertEqual(json.loads(r["content"][0]["text"])["job_id"],job["job_id"])
            self.assertEqual(json.loads(r["content"][0]["text"])["state"],"running")
        finally:self.result_json(token,session,"job_cancel",{"job_id":job["job_id"]})

    def test_standard_named_command_under_contention(self):
        token,session=self.setup_gateway(native=False)
        status,raw,elapsed,ready=self.contended(token,session,"run_command",{
            "profile":"short","request_id":"named-short"})
        self.assertEqual(status,200,(status,raw))
        self.assertFalse(ready)
        self.assertLess(elapsed,12.5)
        result=json.loads(raw)["result"];self.assertFalse(result["isError"],result)
        receipt=json.loads(result["content"][0]["text"])
        self.assertEqual(receipt["exit_code"],0)
        self.assertEqual(receipt["logs"]["stdout"],"deadline-profile")
        self.assertEqual(self.result_json(token,session,"job_status",{"request_id":"named-short"})["job_id"],receipt["job_id"])
        st2,_,_,r2=self.contended(token,session,"run_command",{"command":"true"},hold=5.6)
        self.assertTrue(r2)
        self.assertEqual(st2,408)

    def test_task_wait_still_capped(self):
        token,session=self.setup_gateway()
        result=self.call(token,session,"task_run",{"command":"true","wait_seconds":3})
        self.assertTrue(result["isError"])
        result=self.call(token,session,"job_wait",{"job_id":"0"*32,"timeout_seconds":3})
        self.assertTrue(result["isError"])
        args={"command":"sleep 8","request_id":"bounded-wait","timeout_seconds":12,"wait_seconds":2}
        start=time.monotonic()
        job=self.result_json(token,session,"task_run",args)
        self.assertLess(time.monotonic()-start,4)
        self.assertIn(job["state"],("running","starting"))
        self.result_json(token,session,"job_cancel",{"job_id":job["job_id"]})

if __name__=="__main__":
    names=[n for n in unittest.defaultTestLoader.getTestCaseNames(OAuthDeadline) if n.startswith("test_native_") or n.startswith("test_non_command_") or n.startswith("test_task_wait_") or n.startswith("test_standard_")]
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite(OAuthDeadline(n) for n in names)).wasSuccessful())
