#!/usr/bin/env python3
"""Coherent metadata from the actual durable goal/browser/worker/job ledgers."""
import hashlib
import json
import unittest

from dashboard_event_replay import EventReplay
from dashboard_worker import DashboardWorker
from goal_supervisor import GoalSupervisor
import product_features as product

class Summary:
    def inspect(self, goal, headers=None, extra="", expected=200):
        code,_,body=self.f.request(self.f.admin,"GET",
            "/api/dashboard/goal-session?goal_id="+goal+extra,
            **(self.headers if headers is None else headers))
        self.assertEqual(code,expected,body)
        if code!=200:return None
        view=json.loads(body)
        self.assertEqual(set(view),{"goal_id","revision","state","created_at","updated_at",
            "checkpoints","linked_jobs","native","workers","browser"})
        self.assertEqual(view["goal_id"],goal)
        self.assertIsInstance(view["revision"],str)
        # No nested arbitrary task, transcript or proof payloads.
        forbidden={"claim","binding","policy","request_id","request_digest",
            "receipt_binding","receipt_sha256","stdout_sha256","stderr_sha256",
            "tag","message","result","detail","description","question","answer",
            "conversation","ticket","checkpoint","handoff","workspace","owner"}
        def keys(node):
            if isinstance(node,dict):
                for k,v in node.items():
                    self.assertNotIn(k,forbidden)
                    keys(v)
            elif isinstance(node,list):
                for v in node:keys(v)
        keys(view)
        return view

class BrowserSummary(Summary,EventReplay):
    def test_browser_projection_is_scoped_read_only_and_restart_safe(self):
        self.inspect(self.goal,headers={},expected=401)
        self.inspect(self.goal,extra="&goal_id="+self.goal,expected=400)
        self.inspect("f"*32,expected=409)
        self.inspect(self.goal,headers=dict(self.headers,**{"X-Forwarded-For":"127.0.0.1"}),expected=403)
        empty=self.inspect(self.goal)
        self.assertIsNone(empty["browser"]["current"])
        self.assertEqual(empty["native"]["recent"],[])
        self.assertEqual(empty["workers"]["recent"],[])
        self.arm(self.goal,self.fixture.conv)
        self.toggle("pause")
        other=self.fixture.f.call("goal_create",{"request_id":"summary-other",
            "description":"Other goal","acceptance_criteria":[{"description":"Verify"}],
            "roadmap":[{"id":"task","description":"Other"}]})["id"]
        self.arm(other,"aaaaaaaa-1234-4234-8234-bbbbbbbbbbbb")
        # The coherent read must not rewrite either ledger.
        state=self.f.config.parent/("."+self.f.config.name+".goals")
        def snapshot():
            return {p.name:hashlib.sha256(p.read_bytes()).hexdigest()
                for p in state.glob("*.json")}
        before=snapshot()
        view=self.inspect(self.goal)
        self.assertEqual(view["browser"]["current"]["status"],"paused")
        self.assertFalse(view["browser"]["current"]["generation_held"])
        self.assertEqual([row["kind"] for row in view["browser"]["events"]["events"]],
                         ["enrolled","paused"])
        self.assertTrue(all(row["goal"]==self.goal for row in view["browser"]["events"]["events"]))
        self.assertEqual(len(self.inspect(other)["browser"]["events"]["events"]),1)
        self.assertEqual(snapshot(),before)
        self.restart_fixture()
        self.assertEqual(self.inspect(self.goal),view)

class WorkerSummary(Summary,DashboardWorker):
    def test_retained_worker_history_excludes_claim_and_result(self):
        id=self.goal["id"]
        code,_,body=self.post(message="private-task-fixture")
        self.assertEqual(code,200,body)
        offered=json.loads(body)
        claim=self.fixture.call("worker_inbox",{"action":"next"},other=True)
        self.fixture.call("worker_inbox",{"action":"ack","goal_id":id,
            "sequence":offered["sequence"],"claim":claim["claim"],"result":"private-result-fixture"},other=True)
        view=self.inspect(id)
        self.assertEqual(view["workers"]["recent"],[{"sequence":str(offered["sequence"]),
            "worker":"secondary","phase":"acknowledged","follow_up_of":None,
            "has_profile":False,"has_retained_proof":False}])
        self.assertEqual(view["workers"]["active"],0)
        self.assertNotIn("private-task-fixture",json.dumps(view))
        self.assertNotIn("private-result-fixture",json.dumps(view))
        self.f.stop(self.fixture.gateway)
        self.fixture.gateway=self.f.start()
        self.fixture.session=self.f.connect()
        self.fixture.other=self.f.connect(product.OTHER_TOKEN)
        self.headers=self.f.pair()
        self.assertEqual(self.inspect(id),view)

class NativeSummary(Summary,GoalSupervisor):
    def test_native_iterations_linked_receipts_and_checkpoint_metadata(self):
        goal=self.create("two session turns")
        self.start(goal)
        self.wait_for(lambda:not self.request()["active"])
        final=self.get(goal)
        self.assertEqual(len(final["execution"]["history"]),2)
        self.call("goal_checkpoint",{"goal_id":goal["id"],"revision":final["revision"],
            "handoff":{"completed_work":"private-work-text","outstanding_work":"review",
            "test_results":"two native turns","next_action":"check",
            "jobs":final["jobs"]}})
        view=self.inspect(goal["id"])
        self.assertTrue(view["native"]["managed"])
        self.assertIsNone(view["native"]["active"])
        self.assertEqual(view["native"]["total"],2)
        self.assertEqual([row["number"] for row in view["native"]["recent"]],[2,1])
        self.assertEqual(view["linked_jobs"]["total"],2)
        self.assertTrue(all(row["has_retained_receipt"] for row in view["linked_jobs"]["recent"]))
        self.assertEqual(set(row["job_id"] for row in view["native"]["recent"]),set(final["jobs"]))
        self.assertGreaterEqual(view["checkpoints"]["total"],1)
        self.assertNotIn("private-work-text",json.dumps(view))
        self.restart()
        self.assertEqual(self.inspect(goal["id"]),view)

if __name__=="__main__":
    unittest.main(defaultTest=[
        "BrowserSummary.test_browser_projection_is_scoped_read_only_and_restart_safe",
        "WorkerSummary.test_retained_worker_history_excludes_claim_and_result",
        "NativeSummary.test_native_iterations_linked_receipts_and_checkpoint_metadata"],verbosity=2)
