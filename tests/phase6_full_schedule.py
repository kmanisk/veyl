#!/usr/bin/env python3
"""Recurring schedule integration using disposable real goal jobs."""
import json
import os
import signal
import subprocess
import time
import unittest

import goal_schedule as gs


class Recurrence(unittest.TestCase):
    setUp = gs.ScheduleTests.setUp
    call = gs.ScheduleTests.call
    status = gs.ScheduleTests.status
    due = gs.ScheduleTests.due

    def create_series(self, goal, at, interval=10, count=2, grace=8):
        self.call("create", goal, "--runner", self.f.adapter, "--at", str(at),
                  "--every", str(interval), "--count", str(count), "--missed", "skip",
                  "--grace", str(grace), "--iterations", "1", "--seconds", "10",
                  "--confirm-schedule")

    def test_two_distinct_occurrences_and_concurrent_ticks(self):
        goal = self.f.create("recurring fixture")
        at = int(time.time()) + 2
        self.create_series(goal, at)
        self.due(at)
        args = [gs.gr.BIN, "goal", "schedule", "tick", goal]
        with subprocess.Popen(args, env=self.f.env, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, text=True) as a:
            with subprocess.Popen(args, env=self.f.env, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, text=True) as b:
                replies = [process.communicate(timeout=20)[0] for process in (a, b)]
        occurrences = [value for reply in replies if reply
                       if "id" in (value := json.loads(reply))]
        self.assertEqual(len(occurrences), 1)
        first = occurrences[0]
        self.assertEqual(self.status(goal)["at"], at + 10)
        self.due(at + 10)
        second = json.loads(self.call("tick-next").stdout)
        self.assertEqual(len({first["id"], second["id"], goal}), 3)
        self.assertEqual(self.f.get(goal)["state"], "pending")
        self.assertEqual(self.status(goal)["state"], "finished")
        self.call("tick", goal)
        self.assertEqual((self.f.workspace / "attempts").read_text(), "1\n1\n")

    def test_skip_missed_and_cancel_future(self):
        goal = self.f.create("skip fixture")
        at = int(time.time()) + 1
        self.create_series(goal, at, interval=4, count=3, grace=1)
        self.due(at + 2)
        self.call("tick", goal)
        self.assertEqual(self.status(goal)["at"], at + 4)
        self.assertFalse((self.f.workspace / "attempts").exists())
        self.call("cancel", goal, "--confirm-cancel")
        self.due(at + 4)
        self.call("tick", goal)
        self.assertEqual(self.status(goal)["state"], "cancelled")
        self.assertFalse((self.f.workspace / "attempts").exists())

    def test_reapproved_authority_holds_series(self):
        goal = self.f.create("revoked fixture")
        at = int(time.time()) + 2
        self.create_series(goal, at)
        self.f.cli("mode", "standard", "dev")
        self.f.authorize()
        self.due(at)
        self.call("tick", goal, success=False)
        self.assertEqual(self.status(goal)["state"], "held")
        self.assertFalse((self.f.workspace / "attempts").exists())

    @unittest.skipUnless(os.environ.get("VEYL_SCHEDULE_TEST_HOOK") == "1", "requires test hooks")
    def test_crashes_before_and_after_goal_publication_and_dispatch(self):
        for boundary in ("claimed", "created", "dispatched"):
            with self.subTest(boundary=boundary):
                goal = self.f.create(boundary)
                at = int(time.time()) + 1
                self.create_series(goal, at)
                self.due(at)
                stopped = subprocess.run(
                    [gs.gr.BIN, "goal", "schedule", "tick", goal],
                    env=dict(self.f.env, VEYL_TEST_SCHEDULE_CRASH=boundary),
                    capture_output=True, timeout=20)
                self.assertEqual(stopped.returncode, -signal.SIGKILL, stopped.stderr)
                claim = self.status(goal)
                self.assertEqual(claim["state"], "claimed")
                self.assertRegex(claim["recurrence"]["occurrence"], r"^[0-9a-f]{32}$")
                self.call("tick", goal, success=False)
                self.assertEqual(self.status(goal), claim)
                attempts = self.f.workspace / "attempts"
                if boundary == "dispatched":
                    self.assertEqual(attempts.read_text(), "1\n")
                else:
                    self.assertFalse(attempts.exists())


if __name__ == "__main__":
    unittest.main(verbosity=2)
