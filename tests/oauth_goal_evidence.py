#!/usr/bin/env python3
"""The original OAuth retention regression, with captured receipt evidence."""
import hashlib
import json
import threading
import time
import unittest

from oauth_production_failures_repro import OAuthProductionFailuresRepro


class OAuthGoalEvidence(OAuthProductionFailuresRepro):
    def test_link_survives_ordinary_receipt_eviction(self):
        proc, mcp, admin, authority = self.start_gateway()
        def drain():
            while proc.stderr.read(4096):
                pass
        thread=threading.Thread(target=drain,daemon=True)
        thread.start()
        _, tokens=self.authorize(mcp,admin,authority,"https://"+authority,"yolo")
        token=tokens["access_token"]
        sid=self.connect(mcp,authority,token)
        def call(name,args):
            return json.loads(self.tool(mcp,authority,token,sid,name,args))
        goal=call("goal_create",{"description":"Retain receipt proof","request_id":"receipt-capture",
            "acceptance_criteria":[{"description":"Authenticated receipt survives"}]})
        first=call("exec_command",{"argv":["/usr/bin/printf","fixture"],"timeout_seconds":5,"request_id":"receipt-0"})
        self.assertEqual(first["exit_code"],0)
        job=first["job_id"]
        receipt=self.config.parent/"jobs"/job/"receipt.json"
        expected=hashlib.sha256(receipt.read_bytes()).hexdigest()
        linked=call("goal_update",{"goal_id":goal["id"],"revision":goal["revision"],"state":"running","jobs":[job]})
        proof=linked["job_receipts"][job]
        self.assertEqual(proof["receipt_sha256"],expected)
        self.assertEqual(proof["stdout_sha256"],hashlib.sha256(b"fixture").hexdigest())
        # Retention orders by creation second and ID, not insertion order.
        # Make the original receipt strictly older than every churn receipt.
        time.sleep(1.1)
        for i in range(1,35):
            result=call("exec_command",{"argv":["/usr/bin/printf","new"],"timeout_seconds":5,"request_id":f"receipt-{i}"})
            self.assertEqual(result["exit_code"],0)
        self.assertFalse(receipt.exists())
        current=call("goal_get",{"goal_id":goal["id"]})
        self.assertEqual(current["job_receipts"][job],proof)
        self.run_cli("down")
        self.assertEqual(proc.wait(timeout=8),0)
        thread.join(2)

if __name__=="__main__":
    suite=unittest.TestSuite([OAuthGoalEvidence("test_link_survives_ordinary_receipt_eviction")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
