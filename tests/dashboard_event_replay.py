#!/usr/bin/env python3
"""Actual local read-only, bounded browser event cursor replay."""
import hashlib
import json
import unittest
from dashboard_goal_browser import DashboardBrowser
import goal_browser_bridge as bridge

class EventReplay(DashboardBrowser):
    def page(self,goal=None,after="0",limit=16,headers=None,extra=""):
        query=f"?view=events&goal_id={goal or self.goal}&after={after}&limit={limit}"+extra
        return self.f.request(self.f.admin,"GET",self.path+query,
                              **(self.headers if headers is None else headers))
    def read(self,**fields):
        code,_,body=self.page(**fields)
        self.assertEqual(code,200,body)
        result=json.loads(body)
        self.assertEqual(result["goal_id"],fields.get("goal") or self.goal)
        return result
    def arm(self,goal,conversation):
        code,_,body=self.post("arm",goal_id=goal,conversation=conversation,turns=3,
            seconds=600,compact_every=None,confirm=True)
        self.assertEqual(code,200,body)
    def toggle(self,action):
        code,_,body=self.post(action,confirm=True)
        self.assertEqual(code,200,body)
    def restart_fixture(self):
        self.fixture.f.f.stop(self.fixture.f.gateway)
        self.fixture.f.gateway=self.fixture.f.f.start()
        self.fixture.f.session=self.fixture.f.f.connect()
        self.headers=self.f.pair()

    def test_read_only_exact_cursor_and_goal_scope_survive_restart(self):
        self.assertEqual(self.page(headers={})[0],401)
        empty=self.read()
        self.assertEqual(empty,{"goal_id":self.goal,"events":[],"next_after":"0",
            "high_watermark":"0","retained_from":None,"history_gap":False,"has_more":False})
        for fields in ({"after":"x"},{"after":"00"},{"after":"18446744073709551616"},
                       {"after":"1"},{"limit":0},{"limit":33},{"extra":"&after=0"},
                       {"extra":"&unknown=1"},{"goal":"f"*32}):
            self.assertIn(self.page(**fields)[0],(400,409),fields)
        self.arm(self.goal,self.fixture.conv)
        other=self.fixture.f.call("goal_create",{"request_id":"event-other",
            "description":"Other goal","acceptance_criteria":[{"description":"Verify"}],
            "roadmap":[{"id":"task","description":"Other"}]})["id"]
        self.arm(other,bridge.uid())
        self.toggle("pause")
        self.toggle("resume")
        path=self.f.config.parent/("."+self.f.config.name+".goals")/"browser.json"
        digest=hashlib.sha256(path.read_bytes()).hexdigest()
        first=self.read(limit=1)
        self.assertEqual(first["events"][0]["kind"],"enrolled")
        self.assertTrue(first["has_more"])
        cursor=first["next_after"]
        self.assertEqual(first["events"][0]["sequence"],cursor)
        second=self.read(after=cursor,limit=1)
        self.assertEqual(second["events"][0]["kind"],"paused")
        self.assertTrue(second["has_more"])
        self.assertGreater(int(second["next_after"]),int(cursor)+1)
        third=self.read(after=second["next_after"],limit=1)
        self.assertEqual(third["events"][0]["kind"],"resumed")
        self.assertFalse(third["has_more"])
        self.assertEqual(third["next_after"],third["high_watermark"])
        self.assertEqual(self.read(after=third["next_after"])["events"],[])
        other_page=self.read(goal=other)
        self.assertEqual(len(other_page["events"]),1)
        self.assertEqual(other_page["events"][0]["goal"],other)
        self.assertEqual(other_page["next_after"],third["high_watermark"])
        for row in first["events"]+second["events"]+third["events"]+other_page["events"]:
            self.assertEqual(set(row),{"sequence","at","goal","kind","phase","remaining","paused",
                                       "stopped","generation_held"})
        self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(),digest)
        self.restart_fixture()
        self.assertEqual(self.read(after=third["next_after"])["events"],[])
        self.toggle("pause")
        new=self.read(after=third["next_after"])
        self.assertEqual([e["kind"] for e in new["events"]],["paused"])
        self.assertGreater(int(new["next_after"]),int(third["next_after"]))

    def test_retention_gap_and_bounded_pages(self):
        self.arm(self.goal,self.fixture.conv)
        for _ in range(65):
            self.toggle("pause")
            self.toggle("resume")
        page=self.read(limit=32)
        self.assertTrue(page["history_gap"])
        self.assertGreater(int(page["retained_from"]),1)
        self.assertEqual(len(page["events"]),32)
        rows=list(page["events"])
        while page["has_more"]:
            page=self.read(after=page["next_after"],limit=32)
            self.assertFalse(page["history_gap"])
            rows.extend(page["events"])
            self.assertLessEqual(len(rows),128)
        self.assertEqual(len(rows),128)
        sequences=[int(row["sequence"]) for row in rows]
        self.assertEqual(sequences,list(range(sequences[0],sequences[0]+128)))
        self.assertEqual(page["next_after"],page["high_watermark"])

if __name__=="__main__":
    unittest.main(defaultTest=[
        "EventReplay.test_read_only_exact_cursor_and_goal_scope_survive_restart",
        "EventReplay.test_retention_gap_and_bounded_pages"],verbosity=2)
