#!/usr/bin/env python3
"""Paired local chronology over existing durable session records."""
import hashlib
import json
import unittest

from dashboard_event_replay import EventReplay
from goal_supervisor import GoalSupervisor


class DashboardTimeline(EventReplay):
    def timeline(self, *, headers=None, goal=None, expected=200):
        code, _, raw = self.f.request(self.f.admin, "GET",
            "/api/dashboard/goal-session/timeline?goal_id=" + (goal or self.goal),
            **(self.headers if headers is None else headers))
        self.assertEqual(code, expected, raw)
        return json.loads(raw) if expected == 200 else None

    def test_chronology_is_bounded_scoped_and_stable_after_restart(self):
        self.timeline(headers={}, expected=401)
        self.timeline(headers=self.headers | {"X-Forwarded-For": "127.0.0.1"}, expected=403)
        self.timeline(goal="e" * 32, expected=409)
        goal_ref = {"goal_id": self.goal}
        goal = self.fixture.f.call("goal_get", goal_ref)
        self.fixture.f.call("goal_checkpoint", goal_ref | {"revision": goal["revision"],
            "handoff": {"completed_work": "private-fixture-material",
                "outstanding_work": "Review", "test_results": "Observed", "next_action": "Review"}})
        self.arm(self.goal, self.fixture.conv)
        self.toggle("pause")
        self.toggle("resume")
        view = self.timeline()
        self.assertEqual(view["goal_id"], self.goal)
        self.assertEqual([r["at"] for r in view["events"]],
                         sorted(r["at"] for r in view["events"]))
        self.assertEqual([r["kind"] for r in view["events"] if r["source"] == "browser"],
                         ["enrolled", "paused", "resumed"])
        self.assertEqual([r["source"] for r in view["events"]].count("checkpoint"), 1)
        self.assertNotIn("private-fixture-material", json.dumps(view))
        self.assertNotIn(self.fixture.conv, json.dumps(view))
        for _ in range(16):
            self.toggle("pause")
            self.toggle("resume")
        view = self.timeline()
        self.assertEqual(len(view["events"]), 32)
        self.assertTrue(view["older_retained"])
        self.assertEqual(view["events"][-1]["kind"], "resumed")
        state = self.f.config.parent / ("." + self.f.config.name + ".goals")
        hashes = {row.name: hashlib.sha256(row.read_bytes()).hexdigest() for row in state.glob("*.json")}
        self.assertEqual(self.timeline(), view)
        self.assertEqual({row.name: hashlib.sha256(row.read_bytes()).hexdigest()
                          for row in state.glob("*.json")}, hashes)
        self.restart_fixture()
        self.assertEqual(self.timeline(), view)


class NativeTimeline(GoalSupervisor):
    def test_native_timeline_preserves_start_and_end_provenance(self):
        goal = self.create("Native chronology")
        self.start(goal)
        self.wait_for(lambda: not self.request()["active"])
        final = self.get(goal)
        code, _, raw = self.f.request(self.f.admin, "GET",
            "/api/dashboard/goal-session/timeline?goal_id=" + goal["id"], **self.headers)
        self.assertEqual(code, 200, raw)
        view = json.loads(raw)
        observed = [row for row in view["events"] if row["source"] == "native"]
        expected = []
        for row in final["execution"]["history"]:
            sequence = 2 * row["number"]
            expected.extend([
                {"at": row["started_at"], "source": "native", "sequence": str(sequence - 1),
                 "kind": "iteration_started"},
                {"at": row["ended_at"], "source": "native", "sequence": str(sequence),
                 "kind": "iteration_finished"},
            ])
        self.assertEqual(len(expected), 4)
        self.assertEqual(observed, sorted(expected, key=lambda row: (row["at"], int(row["sequence"]))))


if __name__ == "__main__":
    unittest.main(defaultTest=[
        "DashboardTimeline.test_chronology_is_bounded_scoped_and_stable_after_restart",
        "NativeTimeline.test_native_timeline_preserves_start_and_end_provenance",
    ], verbosity=2)
