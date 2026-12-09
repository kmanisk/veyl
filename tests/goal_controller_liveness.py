#!/usr/bin/env python3
"""Controller observations must not mutate or resurrect stored goals."""
import json
import os
from pathlib import Path
import signal
import subprocess
import unittest

import goal_runner as gr


class ControllerLiveness(unittest.TestCase):
    def setUp(self):
        f = self.f = gr.GoalRunner()
        f.setUp()
        self.addCleanup(f.doCleanups)
        self.store = f.home / ".local/state/veyl/.clients.json.goals"

    def update(self, goal):
        r = subprocess.run([gr.BIN, "goal", "update"], env=self.f.env,
                           input=json.dumps({"goal_id": goal, "revision": 1,
                                             "state": "running"}),
                           text=True, capture_output=True, timeout=10, check=True)
        return json.loads(r.stdout)

    def views(self, goal):
        f = self.f
        result = json.loads(f.cli("goal", "list").stdout)
        return [f.get(goal), json.loads(f.cli("goal", "next", goal).stdout),
                next(x for x in result["goals"] if x["id"] == goal)]

    def test_manual_goal_has_no_managed_controller_and_read_is_inert(self):
        f = self.f
        goal = f.create("manual")
        updated = self.update(goal)
        self.assertEqual(updated["live_state"], "stalled")
        before = (self.store / "goals.json").read_bytes()
        lock = self.store / f"runner-{goal}.lock"
        self.assertFalse(lock.exists())
        for view in self.views(goal):
            self.assertEqual(view["state"], "running")
            self.assertEqual(view["live_state"], "stalled")
            self.assertIsNone(view["controller"])
            self.assertEqual(view["revision"], updated["revision"])
        self.assertEqual((self.store / "goals.json").read_bytes(), before)
        self.assertFalse(lock.exists())
        # A transient observation must not alter the handoff capsule digest.
        cap = json.loads(f.cli("goal", "handoff", goal).stdout)
        self.assertEqual(cap["goal_id"], goal)
        self.assertEqual(json.loads(f.cli("goal", "handoff", goal).stdout), cap)
        # Fail closed for an unsafe lock: do not claim it is held or follow it.
        lock.symlink_to(f.adapter)
        self.assertEqual(f.get(goal)["live_state"], "unknown")
        lock.unlink()
        self.assertEqual(json.loads(f.cli("goal", "park", goal).stdout)["state"], "paused")
        resumed = json.loads(f.cli("goal", "resume", goal).stdout)
        self.assertEqual(resumed["state"], "running")
        self.assertEqual(resumed["live_state"], "stalled")

    def test_controller_crash_is_visible_without_revision_change_or_replay(self):
        f = self.f
        f.authorize()
        goal = f.create("recover")
        proc, job = f.launch(goal)
        before = f.get(goal)
        self.assertEqual(before["live_state"], "running")
        self.assertEqual(before["controller"]["generation"],
                         before["execution"]["active"]["continuation"]["generation"])
        self.assertEqual(before["controller"]["deadline"], before["execution"]["budget"]["deadline"])
        self.assertIn("already owns", f.cli(*f.args(goal), success=False).stderr)
        proc.send_signal(signal.SIGKILL)
        proc.communicate(timeout=5)
        for view in self.views(goal):
            self.assertEqual(view["revision"], before["revision"])
            self.assertEqual(view["live_state"], "stalled")
            self.assertIsNone(view["controller"])
            self.assertIn("reconcile", view["continuation_hint"])
        final = json.loads(f.cli(*f.args(goal)).stdout)
        self.assertEqual(final["state"], "completed")
        self.assertEqual(final["jobs"], [job])
        self.assertEqual((f.workspace / "attempts").read_text(), "1\n")


if __name__ == "__main__":
    unittest.main(verbosity=2)
