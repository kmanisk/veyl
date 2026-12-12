#!/usr/bin/env python3
"""Real local family catalog and reusable Standard worker routing."""
import hashlib
import json
import unittest
from dashboard_worker import DashboardWorker
import product_features as product

class WorkerFamilies(DashboardWorker):
    def current(self,goal):
        return json.loads(self.f.request(self.f.admin,"GET",
            self.path+"?goal_id="+goal["id"],**self.headers)[2])

    def send(self,goal,action,headers=None,**fields):
        return self.f.request(self.f.admin,"POST",self.path,
            {"action":action,"goal_id":goal["id"],"confirm":True,**fields},
            **(self.headers if headers is None else headers))

    def change(self,goal,kind,name,expected=None,**fields):
        revision=self.current(goal)["families"]["revision"] if expected is None else expected
        return self.send(goal,"family_change",catalog_revision=revision,
                         change={"kind":kind,"name":name,**fields})

    def routed(self,goal,expected=None,**fields):
        state=self.current(goal)
        return self.send(goal,"family_offer",family="Review",
            catalog_revision=state["families"]["revision"] if expected is None else expected,
            revision=state["revision"],message="Independent fixture",profile=None,**fields)

    def restart_fixture(self, token=product.OTHER_TOKEN):
        self.f.stop(self.fixture.gateway)
        self.fixture.gateway=self.f.start()
        self.fixture.session=self.f.connect()
        self.fixture.other=self.f.connect(token)
        self.headers=self.f.pair()

    def test_distinct_members_and_explicit_rebind_after_rotation(self):
        third_token="d8"*32
        self.f.stop(self.fixture.gateway)
        config=json.loads(self.f.config.read_text())
        third=dict(config["clients"][1],id="third",
                   token_sha256=hashlib.sha256(third_token.encode()).hexdigest())
        config["clients"].append(third)
        self.f.config.write_text(json.dumps(config))
        self.restart_fixture()
        third_session=self.f.connect(third_token)
        a=self.goal
        b=self.fixture.call("goal_create",{"request_id":"family-second",
            "description":"Second family task","acceptance_criteria":[{"description":"Verify"}]})
        c=self.fixture.call("goal_create",{"request_id":"family-third",
            "description":"Third family task","acceptance_criteria":[{"description":"Verify"}]})
        self.assertEqual(self.change(a,"set","Review",members=["secondary","third"],limit=2)[0],200)
        # Same workspace but a distinct owner is outside this family.
        other=self.fixture.call("goal_create",{"request_id":"other-family-owner",
            "description":"Other owner","acceptance_criteria":[{"description":"Verify"}]},other=True)
        self.assertEqual(self.current(other)["families"]["entries"],[])
        self.assertEqual(self.routed(other)[0],409)
        self.assertEqual(self.send(other,"offer",revision=other["revision"],worker="third",
                                   message="Cross-owner bypass",profile=None)[0],409)
        code,_,body=self.routed(a)
        self.assertEqual(code,200,body)
        first=json.loads(body)
        self.assertEqual(first["worker"],"secondary")
        code,_,body=self.routed(b)
        self.assertEqual(code,200,body)
        second=json.loads(body)
        self.assertEqual(second["worker"],"third")
        self.assertEqual(self.routed(c)[0],409)
        claim=self.fixture.call("worker_inbox",{"action":"next"},other=True)
        self.assertEqual(claim["goal_id"],a["id"])
        other_result=self.f.call("worker_inbox",{"action":"next"},third_session,third_token)
        self.assertFalse(other_result["isError"],other_result)
        other_claim=json.loads(other_result["content"][0]["text"])
        self.assertEqual(other_claim["goal_id"],b["id"])
        # An independently authenticated third principal cannot claim
        # the secondary principal's assignment or token.
        denied=self.f.call("worker_inbox",{"action":"ack","goal_id":a["id"],
            "sequence":first["sequence"],"claim":claim["claim"],"result":"Wrong worker"},
            third_session,third_token)
        self.assertTrue(denied["isError"],denied)
        self.assertEqual(self.send(a,"cancel",revision=self.current(a)["revision"],sequence=first["sequence"])[0],200)
        self.assertEqual(self.send(b,"cancel",revision=self.current(b)["revision"],sequence=second["sequence"])[0],200)
        self.f.stop(self.fixture.gateway)
        rotated="f7"*32
        config=json.loads(self.f.config.read_text())
        next(row for row in config["clients"] if row["id"]=="secondary")["token_sha256"]=hashlib.sha256(rotated.encode()).hexdigest()
        self.f.config.write_text(json.dumps(config))
        self.restart_fixture(rotated)
        # Existing family metadata does not silently adopt new credentials.
        self.assertEqual(self.current(c)["families"]["entries"][0]["available"],1)
        self.assertEqual(self.send(c,"offer",revision=c["revision"],worker="secondary",
                        message="No silent rebind",profile=None)[0],409)
        old_revision=self.current(c)["families"]["revision"]
        self.assertEqual(self.change(c,"set","Review",members=["secondary","third"],limit=2)[0],200)
        self.assertEqual(self.routed(c,expected=old_revision)[0],409)
        self.assertEqual(self.current(c)["families"]["entries"][0]["available"],2)
        code,_,body=self.routed(c)
        self.assertEqual(code,200,body)
        self.assertEqual(json.loads(body)["worker"],"secondary")
        # DurableGoals.call hard-codes OTHER_TOKEN, so exercise the rotated
        # credential through the transport with its actual new bearer.
        result=self.f.call("worker_inbox",{"action":"next"},self.fixture.other,rotated)
        self.assertFalse(result["isError"],result)
        new_claim=json.loads(result["content"][0]["text"])
        self.assertEqual(new_claim["goal_id"],c["id"])

    def test_reusable_family_capacity_and_restart(self):
        a=self.goal
        b=self.fixture.call("goal_create",{"request_id":"family-next-goal",
            "description":"Next goal","acceptance_criteria":[{"description":"Verify"}]})
        before=self.current(a)
        rev=before["families"]["revision"]
        self.assertEqual(before["families"]["entries"],[])
        change={"kind":"set","name":"Review","members":["secondary"],"limit":1}
        self.assertIn(self.send(a,"family_change",headers={},catalog_revision=rev,change=change)[0],(401,403))
        self.assertEqual(self.send(a,"family_change",catalog_revision=rev,change=change,confirm=False)[0],409)
        self.assertEqual(self.change(a,"set","Review",members=["primary"],limit=1)[0],409)
        self.assertEqual(self.change(a,"set","Review",members=["secondary","secondary"],limit=2)[0],409)
        self.assertEqual(self.change(a,"set","Review",members=["secondary"],limit=2)[0],409)
        self.assertEqual(self.change(a,"set","Review",members=["secondary"],limit=1)[0],200)
        self.assertEqual(self.change(a,"set","Other",members=["secondary"],limit=1)[0],409)
        self.assertEqual(self.routed(a,expected=rev)[0],409)
        result=self.current(a)["families"]
        self.assertEqual(result["entries"],[{"name":"Review","limit":1,"active":0,
                                             "available":1,"members":["secondary"]}])
        code,_,body=self.routed(a)
        self.assertEqual(code,200,body)
        offer=json.loads(body)
        self.assertEqual(offer["worker"],"secondary")
        self.assertEqual(self.current(b)["families"]["entries"][0]["available"],0)
        self.assertEqual(self.routed(b)[0],409)
        self.assertEqual(self.send(b,"offer",revision=b["revision"],worker="secondary",
                                   message="No bypass",profile=None)[0],409)
        self.assertEqual(self.change(b,"remove","Review")[0],409)
        claim=self.fixture.call("worker_inbox",{"action":"next"},other=True)
        self.assertEqual(claim["goal_id"],a["id"])
        self.fixture.call("worker_inbox",{"action":"ack","goal_id":a["id"],"sequence":offer["sequence"],
                          "claim":claim["claim"],"result":"Verified"},other=True)
        self.f.stop(self.fixture.gateway)
        self.fixture.gateway=self.f.start()
        self.fixture.session=self.f.connect()
        self.fixture.other=self.f.connect(product.OTHER_TOKEN)
        self.headers=self.f.pair()
        self.assertEqual(self.current(b)["families"]["entries"][0]["available"],1)
        code,_,body=self.routed(b)
        self.assertEqual(code,200,body)
        second=json.loads(body)
        claim=self.fixture.call("worker_inbox",{"action":"next"},other=True)
        self.assertEqual(claim["goal_id"],b["id"])
        self.assertEqual(self.send(b,"cancel",revision=self.current(b)["revision"],sequence=second["sequence"])[0],200)
        self.assertEqual(self.change(a,"remove","Review")[0],200)
        self.assertEqual(self.current(b)["families"]["entries"],[])
        self.assertEqual(self.routed(b)[0],409)

if __name__=="__main__":
    unittest.main(defaultTest=[
        "WorkerFamilies.test_reusable_family_capacity_and_restart",
        "WorkerFamilies.test_distinct_members_and_explicit_rebind_after_rotation",
    ],verbosity=2)
