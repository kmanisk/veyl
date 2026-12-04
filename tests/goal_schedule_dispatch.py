#!/usr/bin/env python3
"""Bounded due queue and schedule reader compatibility."""
import json
import os
from pathlib import Path
import shutil
import time
from types import SimpleNamespace
import unittest
import goal_schedule as gs
import provider_revocation_update as pru

class Dispatch(gs.ScheduleTests):
    def test_bounded_due_dispatch(self):
        f=self.f
        at=int(time.time())+2
        expired=f.create("expired")
        first=f.create("first")
        second=f.create("second")
        later=f.create("later")
        self.create(expired,at,grace=1)
        self.create(first,at+2)
        self.create(second,at+3)
        self.create(later,at+60)
        self.assertEqual(json.loads(self.call("due").stdout),[])
        self.assertEqual(json.loads(self.call("tick-next").stdout),{"state":"idle"})
        self.due(at+3)
        self.assertEqual([x["goal_id"] for x in json.loads(self.call("due").stdout)],[expired,first,second])
        self.call("tick-next")
        self.assertEqual(self.status(expired)["state"],"missed")
        self.assertFalse((f.workspace/"attempts").exists())
        self.call("tick-next")
        self.assertEqual(self.status(first)["state"],"finished")
        self.assertEqual(self.status(second)["state"],"pending")
        self.assertEqual((f.workspace/"attempts").read_text(),"1\n")
        self.call("tick-next")
        self.assertEqual(self.status(second)["state"],"finished")
        self.assertEqual(self.status(later)["state"],"pending")
        self.assertEqual((f.workspace/"attempts").read_text(),"1\n1\n")
        self.assertEqual(json.loads(self.call("tick-next").stdout),{"state":"idle"})

    def test_schedule_registry_requires_compatible_reader(self):
        f=self.f
        goal=f.create("fence")
        self.create(goal,int(time.time())+120)
        old=Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()
        new=gs.gr.BIN
        ru=pru.RevocationUpdate()
        ru.f=SimpleNamespace(base=f.home)
        ru.bin=f.home/".local/bin/veyl"
        ru.bin.parent.mkdir(parents=True,mode=0o700)
        shutil.copy2(new,ru.bin)
        for name in ("mcp-gateway","veyl-monitor"):
            (ru.bin.parent/name).symlink_to("veyl")
        old_bundle=ru.bundle("pre-schedule-reader",old)
        new_bundle=ru.bundle("schedule-reader",new)
        before=self.status(goal)
        for updater in (ru.bin,old_bundle/"veyl"):
            ru.assert_reader_refused(updater,old_bundle)
            ru.installed(new)
            self.assertEqual(self.status(goal),before)
        ru.success(ru.update(new_bundle/"veyl","--from-dir",new_bundle))
        ru.installed(new)
        self.assertEqual(self.status(goal),before)

if __name__=="__main__":
    suite=unittest.TestSuite(Dispatch(n) for n in ("test_bounded_due_dispatch","test_schedule_registry_requires_compatible_reader"))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
