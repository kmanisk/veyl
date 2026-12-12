#!/usr/bin/env python3
"""Real native delivery claims, local input confirmation, fencing and recovery."""
import json
import unittest
from dashboard_event_replay import EventReplay
from goal_browser_bridge import uid

class InputOutbox(EventReplay):
    def view(self):
        code,_,body=self.get()
        self.assertEqual(code,200,body)
        return json.loads(body)["outbox"]
    def change(self,kind="queue",text="Explicit fixture input",expected=200,**overrides):
        view=self.view()
        change={"kind":kind}
        if kind=="queue":change["text"]=text
        args={"conversation":view["conversation"],"revision":view["revision"],
              "goal_revision":view["goal_revision"],"change":change,"confirm":True}
        args.update(overrides)
        code,_,body=self.post("outbox",**args)
        self.assertEqual(code,expected,body)
        return json.loads(body)
    def test_queue_reserved_once_and_exact_restart_recovery(self):
        self.arm(self.goal,self.fixture.conv)
        view=self.view()
        self.assertEqual(view["phase"],"empty")
        self.change(confirm=False,expected=409)
        self.change(text="x"*2049,expected=409)
        self.change(conversation=uid(),expected=409)
        self.change(text="fixture input\nSecond line")
        self.change(revision=view["revision"],expected=409)
        self.assertEqual(self.view()["phase"],"queued")
        self.assertEqual(self.fixture.native("status")["remaining"],3)
        self.restart_fixture()
        self.assertEqual(self.view()["phase"],"queued")
        first=self.fixture.claim()
        self.assertEqual(first["status"],"dispatch",first)
        self.assertTrue(first["prompt"].endswith("fixture input\nSecond line"))
        self.assertEqual(first["remaining"],2)
        self.assertEqual(self.view()["phase"],"reserved")
        self.change(kind="cancel",expected=409)
        self.assertEqual(self.fixture.claim()["status"],"uncertain")
        self.assertEqual(self.fixture.native("check",id=first["id"])["status"],"authorized")
        self.restart_fixture()
        recover=self.fixture.native("recovery")
        self.assertEqual(recover["prompt"],first["prompt"])
        self.assertEqual(recover["id"],first["id"])
        self.assertEqual(self.fixture.native("check",id=first["id"])["status"],"denied")
        self.fixture.user,self.fixture.assistant=uid(),uid()
        self.assertEqual(self.fixture.native("ack",id=first["id"],user=self.fixture.user)["status"],"acknowledged")
        self.assertEqual(self.view()["phase"],"delivered")
        self.fixture.fresh()
        second=self.fixture.claim()
        self.assertEqual(second["status"],"dispatch",second)
        self.assertNotIn("fixture input",second["prompt"])
        self.assertEqual(second["remaining"],1)
        self.assertEqual(self.view()["phase"],"empty")

    def test_stale_revision_cancellation_and_rearm_fence(self):
        self.arm(self.goal,self.fixture.conv)
        queued=self.change()
        self.fixture.fresh()
        self.assertEqual(self.view()["phase"],"stale")
        first=self.fixture.claim()
        self.assertEqual(first["status"],"outbox_stale",first)
        self.assertEqual(first["remaining"],3)
        self.change(kind="cancel")
        self.assertEqual(self.view()["phase"],"empty")
        self.change()
        old=self.view()
        self.toggle("stop")
        self.arm(self.goal,self.fixture.conv)
        self.assertEqual(self.view()["phase"],"empty")
        self.change(revision=old["revision"],expected=409)
        self.assertNotEqual(self.view()["revision"],old["revision"])
        fresh=self.fixture.claim()
        self.assertEqual(fresh["status"],"dispatch",fresh)
        self.assertNotIn("Explicit fixture input",fresh["prompt"])

    def test_stale_empty_snapshot_after_ordinary_delivery(self):
        self.arm(self.goal,self.fixture.conv)
        before=self.view()
        first=self.fixture.claim()
        self.assertEqual(first["status"],"dispatch")
        self.assertEqual(self.fixture.native("check",id=first["id"])["status"],"authorized")
        self.assertEqual(self.fixture.native("ack",id=first["id"],user=uid())["status"],"acknowledged")
        self.change(revision=before["revision"],expected=409)

if __name__=="__main__":
    unittest.main(defaultTest=[
        "InputOutbox.test_queue_reserved_once_and_exact_restart_recovery",
        "InputOutbox.test_stale_revision_cancellation_and_rearm_fence",
        "InputOutbox.test_stale_empty_snapshot_after_ordinary_delivery"],verbosity=2)
