#!/usr/bin/env python3
"""Core reliability regression: use only disposable localhost fixtures.
Pass --baseline to reproduce the original native long-argument failure.
"""
import http.client
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import unittest

import product_features as product
from dynamic_jobs import DynamicJobs
from global_authorization import GlobalAuthorization

BASELINE = "--baseline" in sys.argv
if BASELINE:
    sys.argv.remove("--baseline")


class CoreReliability(unittest.TestCase):
    def setUp(self):
        self.f = f = DynamicJobs()
        f.setUp()
        self.addCleanup(f.doCleanups)

    def result(self, name, args, *, other=False, fail=False):
        r = self.f.f.call(name, args, self.f.other if other else self.f.session,
                          product.OTHER_TOKEN if other else product.TOKEN)
        self.assertEqual(r["isError"], fail, r)
        return json.loads(r["content"][0]["text"])

    def test_request_recovery_after_lost_response(self):
        f = self.f.f
        # Simulate a lost response. The actual transport sends the request
        # and closes without reading; recover only via the signed owner key.
        args = {"command":"printf once >> counted.txt; sleep 3", "timeout_seconds":6,
                "request_id":"lost-reply"}
        payload = {"jsonrpc":"2.0","id":11,"method":"tools/call",
                   "params":{"name":"exec_command","arguments":args}}
        conn = http.client.HTTPConnection("127.0.0.1", f.mcp, timeout=4)
        try:
            conn.request("POST","/mcp",json.dumps(payload),{
                "Content-Type":"application/json","Authorization":"Bearer "+product.TOKEN,
                "Mcp-Session-Id":self.f.session})
            # Establish execution before losing the response. Disconnecting
            # before admission is a separate legitimate no-effect outcome.
            deadline = time.monotonic()+4
            while not (f.workspace/"counted.txt").exists():
                self.assertLess(time.monotonic(),deadline,"Fixture never executed")
                time.sleep(.02)
            self.assertEqual((f.workspace/"counted.txt").read_text(),"once")
        finally:
            conn.close()
        # A missing receipt is never treated as authority to re-execute.
        deadline = time.monotonic()+8
        while True:
            raw=f.call("job_status",{"request_id":"lost-reply"},self.f.session)
            if not raw["isError"]:
                recovered=json.loads(raw["content"][0]["text"])
                break
            self.assertLess(time.monotonic(),deadline,raw)
            time.sleep(.05)
        self.assertEqual(recovered["request_id"],"lost-reply")
        job=recovered["job_id"]
        self.assertEqual(self.f.end(job)["exit_code"],0)
        self.assertEqual((f.workspace/"counted.txt").read_text(),"once")
        self.f.session=f.connect()
        self.assertEqual(self.result("job_status",{"request_id":"lost-reply"})["job_id"],job)
        missing=self.result("job_status",{"request_id":"lost-reply"},other=True,fail=True)
        absent=self.result("job_status",{"request_id":"missing"},fail=True)
        self.assertEqual(missing["category"],"not_found")
        self.assertEqual(missing["job_id"],None)
        self.assertEqual(missing["execution_state"],"unknown")
        self.assertEqual(missing["message"],absent["message"])
        r=self.result("exec_command",args)
        self.assertTrue(r["idempotent_replay"])
        self.assertEqual(r["job_id"],job)
        self.assertEqual((f.workspace/"counted.txt").read_text(),"once")
        conflict=self.result("exec_command",dict(args,command="printf different >> counted.txt"),fail=True)
        self.assertEqual(conflict["category"],"invalid_input")
        self.assertEqual((f.workspace/"counted.txt").read_text(),"once")
        self.assertTrue(f.call("job_status",{"job_id":job,"request_id":"lost-reply"},self.f.session)["isError"])

    def test_expired_request_receipt_is_unknown(self):
        f = self.f.f
        f.doc["clients"][0]["job_retention_count"] = 1
        f.write_config()
        key = "expired-request"
        first = self.result("task_run", {"command": "printf once >> expired-effect.txt",
                                          "request_id": key, "wait_seconds": 3})
        self.assertEqual(first["exit_code"], 0)
        self.assertEqual(self.result("job_status", {"request_id": key})["job_id"], first["job_id"])
        time.sleep(1.1)  # Distinct receipt timestamps for deterministic retention.
        for _ in range(2):
            self.assertEqual(self.result("task_run", {"command": "true", "wait_seconds": 3})["exit_code"], 0)
        missing = self.result("job_status", {"request_id": key}, fail=True)
        self.assertEqual(missing["category"], "not_found")
        self.assertEqual(missing["execution_state"], "unknown")
        self.assertIsNone(missing["job_id"])
        self.assertEqual((f.workspace / "expired-effect.txt").read_bytes(), b"once")


class OAuthCoreReliability(GlobalAuthorization):
    def test_native_long_script(self):
        self.env["VEYL_YOLO_NATIVE_SUDO"]="1"
        self.env["VEYL_OAUTH_HTTP_TRACE"]="1"
        self.prep(initial_mode="yolo",workspace_jobs=True)
        _,issued=self.pair("core reliability fixture")
        access=issued["access_token"]
        sid=self.session(access)
        # User-mode Python, real multiline editing, no privilege escalation.
        script = "# "+"x"*4096+"\nfrom pathlib import Path\nPath('long-script.txt').write_text('verified')\nprint('LONG_OK')"
        args={"argv":["/usr/bin/python3","-c",script],"cwd":str(self.workspace),
              "timeout_seconds":25,"request_id":"long-native"}
        r=self.call(access,sid,"run_command",args)
        if BASELINE:
            self.assertTrue(r["isError"],r)
            self.assertIn("unavailable or uncertain",r["content"][0]["text"])
            self.assertFalse((self.workspace/"long-script.txt").exists())
            print("BASELINE_REPRODUCED 4096-byte inline script rejected with generic error",flush=True)
            return
        self.assertFalse(r["isError"],r)
        result=json.loads(r["content"][0]["text"])
        self.assertEqual(result["request_id"],"long-native")
        job=result["job_id"]
        deadline=time.monotonic()+8
        while True:
            receipt=self.tool_json(access,sid,"job_status",{"request_id":"long-native"})
            if receipt["state"] not in ("starting","running","uncertain"):break
            self.assertLess(time.monotonic(),deadline,receipt)
            time.sleep(.05)
        self.assertEqual(receipt["job_id"],job)
        self.assertEqual(receipt["exit_code"],0)
        self.assertEqual((self.workspace/"long-script.txt").read_text(),"verified")
        self.assertIn("LONG_OK",self.tool_json(access,sid,"job_logs",{"job_id":job})["stdout"])
        # Oversized command must fail before effect, with no raw script echoed.
        oversized=self.call(access,sid,"exec_command",{
            "argv":["/usr/bin/true","SECRET_CANARY_"+"x"*16384],"request_id":"oversized"})
        self.assertTrue(oversized["isError"],oversized)
        text=oversized["content"][0]["text"]
        err=json.loads(text)
        self.assertEqual(err["stage"],"validation")
        self.assertEqual(err["execution_state"],"not_started_by_this_attempt")
        self.assertEqual(err["category"],"invalid_input")
        self.assertIn("16384",err["detail"])
        self.assertEqual(err["request_id"],"oversized")
        self.assertIsNone(err["job_id"])
        self.assertNotIn("SECRET_CANARY_",text)
        # Owner scoped lookup after transport reconnection.
        sid=self.session(access)
        self.assertEqual(self.tool_json(access,sid,"job_status",{"request_id":"long-native"})["job_id"],job)
        # Bounded opt-in correlation header and repeated lightweight reads.
        code,headers,_=self.request("GET","/.well-known/oauth-authorization-server")
        self.assertEqual(code,200)
        self.assertTrue(any(k.lower()=="x-veyl-request-id" and v.isdecimal() for k,v in headers.items()),headers)
        created=self.tool_json(access,sid,"goal_create",{"description":"Repeated goal reads",
            "request_id":"core-read-probe","acceptance_criteria":[{"description":"Correct receipt"}]})
        for _ in range(20):
            self.assertEqual(self.tool_json(access,sid,"goal_get",{"goal_id":created["id"]})["revision"],1)


class SkillDiagnostics(unittest.TestCase):
    def test_scopes_do_not_implicitly_import(self):
        f=product.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc["clients"][0]["tools"] += ["list_skills"]
        f.write_config()
        f.start()
        sid=f.connect()
        def read(tool):
            r=f.call(tool,{},sid)
            self.assertFalse(r["isError"],r)
            return json.loads(r["content"][0]["text"])
        data=read("skills_list")
        self.assertEqual(data["skills"],[])
        self.assertEqual(data["discovery"]["scope"],"granted_operator_catalog")
        self.assertEqual(data["discovery"]["granted_count"],0)
        p=f.workspace/".agents"/"skills"/"fixture"
        p.mkdir(parents=True)
        (p/"SKILL.md").write_text("---\nname: fixture\ndescription: Fixture instructions\n---\nTest instructions.\n")
        data=read("list_skills")
        self.assertEqual([s["name"] for s in data["skills"]],["fixture"])
        self.assertEqual(data["discovery"]["workspace"],str(f.workspace))
        self.assertEqual(data["discovery"]["directories"][0]["accepted_count"],1)
        self.assertEqual(read("skills_list")["skills"],[])


if __name__=="__main__":
    cases=[OAuthCoreReliability("test_native_long_script")]
    if not BASELINE:
        cases += [CoreReliability("test_request_recovery_after_lost_response"),
                  CoreReliability("test_expired_request_receipt_is_unknown"),
                  SkillDiagnostics("test_scopes_do_not_implicitly_import")]
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite(cases)).wasSuccessful())
