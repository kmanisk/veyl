#!/usr/bin/env python3
"""Prove a valid static durable-command wait fits inside the HTTP response budget.
Only disposable local sessions and synthetic workspace writes are used.
"""
import http.client
import fcntl
import json
import socket
import time
import unittest
import product_features as pf
import dynamic_jobs

class RequestDeadline(unittest.TestCase):
    def setUp(self):
        self.fixture=dynamic_jobs.DynamicJobs()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.f=self.fixture.f

    def rpc(self,tool,args,token=pf.TOKEN,session=None):
        conn=http.client.HTTPConnection("127.0.0.1",self.f.mcp,timeout=28)
        try:
            conn.request("POST","/mcp",json.dumps({"jsonrpc":"2.0","id":17,"method":"tools/call","params":{"name":tool,"arguments":args}}),
                         {"Content-Type":"application/json","Authorization":"Bearer "+token,
                          "Mcp-Session-Id":session or self.fixture.session})
            r=conn.getresponse()
            return r.status,r.read()
        finally:conn.close()

    def test_static_task_receipt_survives_five_second_boundary(self):
        args={"command":"printf once >> deadline.txt; sleep 6; printf done","timeout_seconds":10,"wait_seconds":9,"request_id":"deadline-task"}
        start=time.monotonic()
        status,body=self.rpc("task_run",args)
        elapsed=time.monotonic()-start
        # Recover the actual admitted receipt even if the old HTTP handler
        # has already dropped its response. Never launch the command again.
        result=self.fixture.call("job_status",{"request_id":"deadline-task"})
        self.assertEqual(self.fixture.end(result["job_id"])["exit_code"],0)
        self.assertEqual((self.f.workspace/"deadline.txt").read_text(),"once")
        self.assertEqual(status,200,(status,round(elapsed,3),body))
        reply=json.loads(body)["result"]
        self.assertFalse(reply["isError"],reply)
        receipt=json.loads(reply["content"][0]["text"])
        self.assertEqual(receipt["job_id"],result["job_id"])
        self.assertEqual(receipt["exit_code"],0)
        self.assertGreaterEqual(elapsed,5.5)
        self.assertLess(elapsed,15)

    def test_static_exec_command_receives_completed_receipt(self):
        args={"command":"sleep 6; printf exec-ok","timeout_seconds":10,"request_id":"deadline-exec"}
        start=time.monotonic()
        status,body=self.rpc("exec_command",args)
        self.assertEqual(status,200,(status,body))
        reply=json.loads(body)["result"]
        self.assertFalse(reply["isError"],reply)
        receipt=json.loads(reply["content"][0]["text"])
        self.assertEqual(receipt["exit_code"],0)
        self.assertEqual(receipt["stdout"],"exec-ok")
        self.assertGreaterEqual(time.monotonic()-start,5.5)

    def test_static_job_wait_explicit_and_default(self):
        def launch(key, seconds):
            status, body = self.rpc("task_run", {
                "command": f"sleep {seconds}", "timeout_seconds": 20,
                "wait_seconds": 0, "request_id": key})
            self.assertEqual(status, 200, body)
            result = json.loads(body)["result"]
            self.assertFalse(result["isError"], result)
            return json.loads(result["content"][0]["text"])["job_id"]
        def wait(job, extra):
            start = time.monotonic()
            status, body = self.rpc("job_wait", {"job_id": job, **extra})
            elapsed = time.monotonic() - start
            self.assertEqual(status, 200, (status, elapsed, body))
            result = json.loads(body)["result"]
            self.assertFalse(result["isError"], result)
            receipt = json.loads(result["content"][0]["text"])
            self.assertEqual(receipt["job_id"], job)
            return receipt, elapsed
        job = launch("deadline-jw-eight", 10)
        receipt, elapsed = wait(job, {"timeout_seconds": 0})
        self.assertLess(elapsed, 2)
        self.assertIn(receipt["state"], ("starting", "running"))
        receipt, elapsed = wait(job, {"timeout_seconds": 8})
        self.assertGreaterEqual(elapsed, 7.5)
        self.assertLess(elapsed, 12)
        self.assertEqual(receipt["state"], "running")
        self.assertEqual(self.fixture.end(job)["exit_code"], 0)
        job = launch("deadline-jw-default", 6)
        receipt, elapsed = wait(job, {})
        self.assertGreaterEqual(elapsed, 5.5)
        self.assertLess(elapsed, 12)
        self.assertEqual(receipt["exit_code"], 0)

    def test_incomplete_body_retains_deadline_and_fixed_metadata(self):
        # Authenticate a synthetic session but deliberately never finish its
        # body. The ordinary request deadline must remain five seconds.
        canary="deadline-body-private-canary"
        with socket.create_connection(("127.0.0.1",self.f.mcp),timeout=8) as conn:
            conn.sendall((f"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{self.f.mcp}\r\n"
                f"Authorization: Bearer {pf.TOKEN}\r\nMcp-Session-Id: {self.fixture.session}\r\n"
                f"Content-Type: application/json\r\nContent-Length: 1024\r\nConnection: close\r\n\r\n{canary}").encode())
            start=time.monotonic()
            data=conn.recv(4096)
            status=int(data.split(b"\r\n",1)[0].split()[1])
            self.assertIn(status,(400,408),data)
            self.assertGreaterEqual(time.monotonic()-start,4.5)
            self.assertLess(time.monotonic()-start,7)
        log=(self.f.base/"gateway.log").read_text()
        if status==408:
            self.assertIn("MCP_HTTP_DEADLINE budget_seconds=5 tracked_tool_call=false",log)
        self.assertNotIn(canary,log)
        self.assertNotIn(pf.TOKEN,log)

    def test_busy_policy_timeout_metadata_and_recovery(self):
        # Simulate an operator holding the policy lock in this disposable
        # gateway. Do not change production locks or policy.
        lock=self.f.config.parent/("."+self.f.config.name+".policy-lock")
        with lock.open("rb") as f:
            fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
            start=time.monotonic()
            status,body=self.rpc("job_status",{"request_id":"deadline-lock-canary"})
            self.assertEqual(status,408,body)
            self.assertGreaterEqual(time.monotonic()-start,4.5)
            self.assertLess(time.monotonic()-start,7)
        until=time.monotonic()+2
        log=(self.f.base/"gateway.log").read_text()
        while "MCP_HTTP_DEADLINE budget_seconds=5 tracked_tool_call=false" not in log and time.monotonic()<until:
            time.sleep(.02)
            log=(self.f.base/"gateway.log").read_text()
        self.assertIn("MCP_HTTP_DEADLINE budget_seconds=5 tracked_tool_call=false",log)
        self.assertNotIn("deadline-lock-canary",log)
        self.assertNotIn(pf.TOKEN,log)
        status,body=self.rpc("job_status",{"request_id":"not-an-existing-job"})
        self.assertEqual(status,200,body)
        self.assertTrue(json.loads(body)["result"]["isError"])

    def test_invalid_or_unauthorized_request_does_not_gain_wait(self):
        start=time.monotonic()
        status,body=self.rpc("task_run",{"command":"sleep 20","wait_seconds":999},token="invalid")
        self.assertEqual(status,401,body)
        self.assertLess(time.monotonic()-start,5)
        start=time.monotonic()
        status,body=self.rpc("task_run",{"command":"sleep 20","wait_seconds":999})
        self.assertEqual(status,200,body)
        self.assertTrue(json.loads(body)["result"]["isError"])
        self.assertLess(time.monotonic()-start,5)

if __name__=="__main__":unittest.main(verbosity=2)
