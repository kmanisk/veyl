#!/usr/bin/env python3
"""Authenticated dashboard offers and worker-acquired tasks, using real MCP."""
import http.client
import json
import unittest
import durable_goals as dg
import product_features as product

class DashboardWorker(unittest.TestCase):
    def setUp(self):
        self.fixture=dg.DurableGoals()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.f=self.fixture.f
        self.f.stop(self.fixture.gateway)
        config=json.loads(self.f.config.read_text())
        config["clients"][1]["tools"].append("worker_inbox")
        self.f.config.write_text(json.dumps(config))
        self.fixture.gateway=self.f.start()
        self.fixture.session=self.f.connect()
        self.fixture.other=self.f.connect(product.OTHER_TOKEN)
        self.goal=self.fixture.call("goal_create",{"request_id":"worker-dashboard","description":"Worker dashboard fixture",
            "acceptance_criteria":[{"description":"Verify worker"}]})
        self.headers=self.f.pair()
        self.path="/api/dashboard/goal-worker"

    def get(self,headers=None):
        return self.f.request(self.f.admin,"GET",self.path+"?goal_id="+self.goal["id"],
            **(self.headers if headers is None else headers))

    def post(self,headers=None,**values):
        return self.f.request(self.f.admin,"POST",self.path,
            {"action":"offer","goal_id":self.goal["id"],"revision":self.goal["revision"],
             "worker":"secondary","message":"Verify independent fixture","profile":None,"confirm":True,**values},
             **(self.headers if headers is None else headers))

    def test_follow_up_dashboard_requires_acknowledged_predecessor(self):
        status, _, body = self.post()
        self.assertEqual(status, 200, body)
        offer = json.loads(body)
        sequence = offer["sequence"]
        self.assertNotEqual(self.post(revision=offer["revision"], follow_up_of=sequence)[0], 200)
        claim = self.fixture.call("worker_inbox", {"action": "next"}, other=True)
        self.fixture.call("worker_inbox", {"action": "ack", "goal_id": self.goal["id"],
            "sequence": sequence, "claim": claim["claim"], "result": "Verified"}, other=True)
        current = json.loads(self.get()[2])
        self.assertNotEqual(self.post(revision=current["revision"], follow_up_of=0)[0], 200)
        self.assertNotEqual(self.post(revision=current["revision"], follow_up_of=sequence,
            confirm=False)[0], 200)
        status, _, body = self.post(revision=current["revision"], follow_up_of=sequence)
        self.assertEqual(status, 200, body)
        follow = json.loads(body)
        self.assertEqual(follow["follow_up_of"], sequence)
        self.assertEqual(follow["sequence"], sequence + 1)
        view = json.loads(self.get()[2])
        self.assertEqual(view["offers"][0]["follow_up_of"], sequence)
        next_claim = self.fixture.call("worker_inbox", {"action": "next"}, other=True)
        self.assertEqual(next_claim["follow_up_of"], sequence)
        self.assertNotEqual(next_claim["claim"], claim["claim"])

    def test_local_confirmed_offer_and_worker_next(self):
        self.assertEqual(self.get({})[0],401)
        status,_,body=self.get()
        self.assertEqual(status,200,body)
        view=json.loads(body)
        self.assertEqual(view["workers"],[{"id":"secondary"}])
        self.assertEqual(view["capacity"],3)
        self.assertTrue(view["available"])
        csrf={k:v for k,v in self.headers.items() if k.lower()!="x-csrf-token"}
        self.assertEqual(self.post(headers=csrf)[0],403)
        self.assertEqual(self.post(headers=dict(self.headers,Origin="https://foreign.invalid"))[0],403)
        for values in ({"confirm":False},{"revision":0},{"worker":"primary"},{"worker":"missing"},{"profile":"missing"},{"command":"echo unsafe"},{"action":"dispatch"}):
            self.assertNotEqual(self.post(**values)[0],200)
        self.assertEqual(self.fixture.call("worker_inbox",{"action":"discover"},other=True)["entries"],[])
        raw=json.dumps({"action":"offer","goal_id":self.goal["id"],"revision":self.goal["revision"],
            "worker":"secondary","message":"Check","confirm":False})[:-1]+',"confirm":true}'
        conn=http.client.HTTPConnection("127.0.0.1",self.f.admin,timeout=6)
        try:
            conn.request("POST",self.path,raw,{**self.headers,"Content-Type":"application/json"})
            r=conn.getresponse()
            self.assertEqual(r.status,400,r.read())
        finally:
            conn.close()
        status,_,body=self.post()
        self.assertEqual(status,200,body)
        offer=json.loads(body)
        self.assertEqual(offer["worker"],"secondary")
        self.assertNotEqual(self.post()[0],200)
        self.assertEqual(json.loads(self.get()[2])["workers"],[])
        self.assertEqual(self.fixture.call("worker_inbox",{"action":"discover"},other=True)["entries"],
            [{"goal_id":self.goal["id"],"sequence":offer["sequence"],"phase":"offered","has_profile":False}])
        claim=self.fixture.call("worker_inbox",{"action":"next"},other=True)
        self.assertEqual(claim["message"],"Verify independent fixture")
        self.assertEqual(claim["phase"],"claimed")
        self.fixture.call("worker_inbox",{"action":"next"},fail=True)
        self.assertEqual(self.fixture.call("worker_inbox",{"action":"next"},other=True),claim)
        self.fixture.call("worker_inbox",{"action":"dispatch","goal_id":claim["goal_id"],"sequence":claim["sequence"],"claim":claim["claim"]},other=True,fail=True)
        ack=self.fixture.call("worker_inbox",{"action":"ack","goal_id":claim["goal_id"],"sequence":claim["sequence"],"claim":claim["claim"],"result":"Verified context"},other=True)
        self.assertEqual(ack["phase"],"acknowledged")
        self.assertEqual(self.fixture.call("worker_inbox",{"action":"next"},other=True)["status"],"empty")
        self.assertEqual(json.loads(self.get()[2])["workers"],[{"id":"secondary"}])

    def test_local_dashboard_can_cancel_offer_without_disclosing_context(self):
        status, _, body = self.post()
        self.assertEqual(status, 200, body)
        offer = json.loads(body)
        view = json.loads(self.get()[2])
        self.assertEqual(view["offers"], [{
            "sequence": offer["sequence"], "worker": "secondary", "phase": "offered",
        }])
        request = dict(action="cancel", goal_id=self.goal["id"], revision=view["revision"],
                       sequence=offer["sequence"], confirm=True)
        csrf = {key: value for key, value in self.headers.items() if key.lower() != "x-csrf-token"}
        def cancel(headers, data=request):
            return self.f.request(self.f.admin, "POST", self.path, data, **headers)

        self.assertEqual(cancel(csrf)[0], 403)
        self.assertEqual(cancel(dict(self.headers, Origin="https://foreign.invalid"))[0], 403)
        self.assertEqual(cancel(self.headers, dict(request, confirm=False))[0], 409)
        status, _, body = cancel(self.headers)
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body)["status"], "cancelled")
        self.assertEqual(json.loads(self.get()[2])["offers"][0]["phase"], "cancelled")
        self.assertEqual(self.fixture.call("worker_inbox", {"action": "next"}, other=True)["status"],
                         "empty")

if __name__=="__main__":
    unittest.main(verbosity=2)
