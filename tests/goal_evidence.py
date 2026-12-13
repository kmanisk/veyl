#!/usr/bin/env python3
"""Owner-bound evidence and retention against disposable real gateway state."""
import hashlib
import json
import time
import unittest

import durable_goals as dg


class GoalEvidence(unittest.TestCase):
    def setUp(self):
        self.fixture=dg.DurableGoals()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.f=self.fixture.f
        self.f.stop(self.fixture.gateway)
        config=json.loads(self.f.config.read_text())
        config["clients"][0]["job_retention_count"]=1
        self.f.config.write_text(json.dumps(config))
        self.fixture.gateway=self.f.start()
        self.fixture.session=self.f.connect()
        self.fixture.other=self.f.connect(dg.product.OTHER_TOKEN)
        self.jobs=self.f.base/"jobs"

    def call(self,*args,**kw):
        return self.fixture.call(*args,**kw)

    def create(self,name):
        return self.call("goal_create",{"description":name,"request_id":name,
            "acceptance_criteria":[{"description":"Verify signed receipt"}]})

    def update(self,g,**fields):
        return self.call("goal_update",dict(goal_id=g["id"],revision=g["revision"],**fields))

    def job(self,request,argv,wait=True):
        result=self.call("task_run",{"argv":argv,"request_id":request,"wait_seconds":0,"timeout_seconds":10})
        job=result["job_id"]
        if wait:
            self.call("job_wait",{"job_id":job,"timeout_seconds":5})
        return job

    def churn(self,prefix):
        for n in range(4):
            self.job(f"{prefix}-{n}",["/usr/bin/printf",str(n)])

    def test_terminal_receipt_survives_eviction_as_authenticated_metadata(self):
        g=self.create("capture terminal")
        job=self.job("terminal",["/usr/bin/printf","fixture"])
        receipt=self.jobs/job/"receipt.json"
        expected=hashlib.sha256(receipt.read_bytes()).hexdigest()
        captured=self.update(g,jobs=[job])
        proof=captured["job_receipts"][job]
        self.assertEqual(proof["receipt_sha256"],expected)
        self.assertEqual(proof["state"],"completed")
        self.assertEqual(proof["exit_code"],0)
        self.assertEqual(proof["stdout_sha256"],hashlib.sha256(b"fixture").hexdigest())
        self.assertEqual(len(proof["tag"]),64)
        # Retention sorts by creation second, then job ID. Make the original
        # strictly older than every churn job, as in the OAuth fixture.
        time.sleep(1.1)
        self.churn("terminal-churn")
        self.assertFalse(receipt.exists())
        after=self.update(captured,progress="Receipt captured before ordinary eviction",
            acceptance_criteria=[{"description":"Verify signed receipt","evidence":"Authenticated result"}])
        self.assertEqual(after["job_receipts"][job],proof)
        finished = self.call("goal_complete", {"goal_id": g["id"], "revision": after["revision"]})
        self.assertEqual(finished["state"], "completed")
        self.assertEqual(finished["job_receipts"][job], proof)
        self.call("goal_get",{"goal_id":g["id"]},other=True,fail=True)

    def test_tampered_capture_is_refused_but_stop_remains_available(self):
        g=self.create("tamper proof")
        job=self.job("tamper",["/usr/bin/printf","original"])
        captured=self.update(g,jobs=[job],state="running")
        state=self.f.config.parent/("."+self.f.config.name+".goals")/"goals.json"
        data=json.loads(state.read_text())
        data["goals"][g["id"]]["job_receipts"][job]["tag"]="0"*64
        state.write_text(json.dumps(data,sort_keys=True,separators=(",",":")))
        self.call("goal_get",{"goal_id":g["id"]},fail=True)
        self.call("goal_update",{"goal_id":g["id"],"revision":captured["revision"],"progress":"forged"},fail=True)
        paused=self.call("goal_pause",{"goal_id":g["id"],"revision":captured["revision"]})
        self.assertEqual(paused["state"],"paused")
        self.assertEqual(paused["revision"],captured["revision"]+1)

    def test_active_link_pins_until_capture_then_releases(self):
        g=self.create("capture active")
        job=self.job("active",["/usr/bin/python3","-c","import time;time.sleep(1.5);print('done')"],False)
        receipt=self.jobs/job/"receipt.json"
        linked=self.update(g,jobs=[job])
        self.assertNotIn(job,linked.get("job_receipts",{}))
        self.assertEqual(json.loads(receipt.read_text())["linked_goals"],[g["id"]])
        self.call("job_wait",{"job_id":job,"timeout_seconds":5})
        self.churn("pinned-churn")
        self.assertTrue(receipt.exists())
        self.assertEqual(json.loads(receipt.read_text())["linked_goals"],[g["id"]])
        expected=hashlib.sha256(receipt.read_bytes()).hexdigest()
        captured=self.update(linked,progress="Capture finished job")
        self.assertEqual(captured["job_receipts"][job]["receipt_sha256"],expected)
        self.assertFalse(json.loads(receipt.read_text()).get("linked_goals"))
        self.churn("released-churn")
        self.assertFalse(receipt.exists())
        self.assertEqual(self.call("goal_get",{"goal_id":g["id"]})["job_receipts"],captured["job_receipts"])

    def pending_completion(self, name):
        goal = self.create(name)
        job = self.job(name, ["/usr/bin/sleep", "3"], wait=False)
        goal = self.update(goal, jobs=[job], state="running",
            acceptance_criteria=[{"description": "Verify signed receipt", "evidence": "Claimed done"}])
        self.assertNotIn(job, goal.get("job_receipts", {}))
        return goal, job

    def assert_completion_held(self, goal, job):
        args = {"goal_id": goal["id"], "revision": goal["revision"]}
        response = self.call("goal_complete", args, fail=True)
        self.assertIn("authenticated terminal receipts", response["content"][0]["text"])
        observed = self.call("goal_get", {"goal_id": goal["id"]})
        self.assertEqual((observed["revision"], observed["state"]), (goal["revision"], "running"))
        self.assertEqual(observed["jobs"], [job])
        return args

    def test_active_link_holds_completion_until_signed_terminal_receipt(self):
        goal, job = self.pending_completion("active-completion")
        args = self.assert_completion_held(goal, job)
        self.call("job_wait", {"job_id": job, "timeout_seconds": 5})
        result = self.call("goal_complete", args)
        self.assertEqual(result["state"], "completed")
        self.assertEqual(result["job_receipts"][job]["state"], "completed")

    def test_missing_link_holds_completion_without_discarding_evidence(self):
        goal, job = self.pending_completion("missing-completion")
        self.call("job_wait", {"job_id": job, "timeout_seconds": 5})
        original = self.jobs / job
        preserved = self.f.base / "preserved-job-receipt"
        original.rename(preserved)
        try:
            args = self.assert_completion_held(goal, job)
        finally:
            preserved.rename(original)
        result = self.call("goal_complete", args)
        self.assertEqual(result["state"], "completed")
        self.assertEqual(result["job_receipts"][job]["exit_code"], 0)

if __name__=="__main__":
    unittest.main(verbosity=2)
