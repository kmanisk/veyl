#!/usr/bin/env python3
"""Local one-shot schedule admission: immutable authority and no replay."""
import json
import os
import signal
import subprocess
import time
import unittest
import goal_runner as gr

class ScheduleTests(unittest.TestCase):
    def setUp(self):
        self.f = f = gr.GoalRunner()
        self.addCleanup(f.doCleanups)
        f.setUp()
        f.authorize()

    def call(self,*args,success=True):
        return self.f.cli("goal","schedule",*args,success=success)

    def create(self,goal,at,confirm=True,grace=60):
        args=["create",goal,"--runner",self.f.adapter,"--at",str(at),
              "--iterations","1","--seconds","10","--grace",str(grace)]
        if confirm: args.append("--confirm-schedule")
        return self.call(*args,success=confirm)

    def status(self,goal):
        return json.loads(self.call("get",goal).stdout)

    def due(self,at):
        time.sleep(max(0,at-time.time()+0.05))

    def test_due_occurrence_is_consumed_once(self):
        f=self.f
        goal=f.create("budget")
        at=int(time.time())+2
        self.create(goal,at,confirm=False)
        self.create(goal,at)
        self.assertEqual(self.status(goal)["state"],"pending")
        self.call("tick",goal)
        self.assertFalse((f.workspace/"attempts").exists())
        self.due(at)
        self.call("tick",goal)
        self.assertEqual(self.status(goal)["state"],"finished")
        self.assertEqual(f.get(goal)["state"],"paused")
        self.assertEqual((f.workspace/"attempts").read_text(),"1\n")
        self.call("tick",goal)
        self.assertEqual((f.workspace/"attempts").read_text(),"1\n")
        self.call("create",goal,"--runner",f.adapter,"--at",str(at+60),"--confirm-schedule",success=False)

    def test_cancel_and_stale_goal_are_inert(self):
        f=self.f
        at=int(time.time())+2
        cancelled=f.create("cancelled-fixture")
        stale=f.create("stale-fixture")
        self.create(cancelled,at)
        self.create(stale,at)
        self.call("cancel",cancelled,success=False)
        self.call("cancel",cancelled,"--confirm-cancel")
        f.cli("goal","pause",stale)
        self.due(at)
        self.call("tick",cancelled)
        self.call("tick",stale,success=False)
        self.assertEqual(self.status(cancelled)["state"],"cancelled")
        self.assertEqual(self.status(stale)["state"],"held")
        self.assertEqual(f.get(stale)["state"],"paused")
        self.assertFalse((f.workspace/"attempts").exists())

    def test_changed_runner_is_not_executed(self):
        f=self.f
        goal=f.create("changed-runner")
        at=int(time.time())+2
        self.create(goal,at)
        with f.adapter.open("a") as stream: stream.write("\n# changed\n")
        self.due(at)
        self.call("tick",goal,success=False)
        self.assertEqual(self.status(goal)["state"],"held")
        self.assertFalse((f.workspace/"attempts").exists())

    def test_missed_occurrence_is_never_replayed(self):
        f=self.f
        goal=f.create("missed-run")
        at=int(time.time())+1
        self.create(goal,at,grace=1)
        self.due(at+2)
        self.call("tick",goal)
        self.assertEqual(self.status(goal)["state"],"missed")
        self.assertFalse((f.workspace/"attempts").exists())

    def test_revoked_and_reapproved_grant_is_not_inherited(self):
        f=self.f
        goal=f.create("grant-changed")
        at=int(time.time())+2
        self.create(goal,at)
        f.cli("mode","standard","dev")
        f.authorize()
        self.due(at)
        self.call("tick",goal,success=False)
        self.assertEqual(self.status(goal)["state"],"held")
        self.assertFalse((f.workspace/"attempts").exists())
        self.assertEqual(f.get(goal)["state"],"pending")

    def test_concurrent_ticks_dispatch_at_most_once(self):
        f=self.f
        goal=f.create("concurrent")
        at=int(time.time())+2
        self.create(goal,at)
        self.due(at)
        args=[gr.BIN,"goal","schedule","tick",goal]
        with subprocess.Popen(args,env=f.env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True) as a:
            with subprocess.Popen(args,env=f.env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True) as b:
                a.communicate(timeout=20)
                b.communicate(timeout=20)
        self.assertIn(0,(a.returncode,b.returncode))
        self.assertEqual(self.status(goal)["state"],"finished")
        self.assertEqual((f.workspace/"attempts").read_text(),"1\n")

    @unittest.skipUnless(os.environ.get("VEYL_SCHEDULE_TEST_HOOK")=="1","requires test hooks")
    def test_crash_after_durable_claim_holds_occurrence(self):
        f=self.f
        goal=f.create("schedule-crash")
        at=int(time.time())+1
        self.create(goal,at)
        self.due(at)
        result=subprocess.run([gr.BIN,"goal","schedule","tick",goal],
            env=dict(f.env,VEYL_TEST_SCHEDULE_CRASH="claimed"),
            capture_output=True,text=True,timeout=15)
        self.assertEqual(result.returncode,-signal.SIGKILL,result.stderr)
        self.assertEqual(self.status(goal)["state"],"claimed")
        self.call("tick",goal,success=False)
        self.assertFalse((f.workspace/"attempts").exists())
        self.assertEqual(f.get(goal)["state"],"pending")

if __name__=="__main__":
    unittest.main(verbosity=2)
