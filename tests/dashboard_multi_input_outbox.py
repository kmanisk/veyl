#!/usr/bin/env python3
"""Real gateway and native messaging checks for ordered operator inputs."""
import json
import unittest

import dashboard_input_outbox as single
from goal_browser_bridge import uid


class MultiInputOutbox(single.InputOutbox):
    def change_item(self, kind, expected=200, **fields):
        view = self.view()
        arguments = {
            "conversation": view["conversation"],
            "revision": view["revision"],
            "goal_revision": view["goal_revision"],
            "change": {"kind": kind, **fields},
            "confirm": True,
        }
        status, _, raw = self.post("outbox", **arguments)
        self.assertEqual(status, expected, raw)
        return json.loads(raw)

    def acknowledge(self, dispatch):
        self.assertEqual(self.fixture.native("check", id=dispatch["id"])["status"], "authorized")
        self.fixture.user, self.fixture.assistant = uid(), uid()
        self.assertEqual(self.fixture.native("ack", id=dispatch["id"],
                                             user=self.fixture.user)["status"], "acknowledged")

    def test_ordered_inputs_survive_restart_and_old_checkpoints(self):
        self.arm(self.goal, self.fixture.conv)
        self.change_item("append", text="First queued text")
        self.change_item("append", text="Second queued text")
        self.change_item("append", text="Third queued text")
        self.change_item("append", expected=409, text="Exceeds remaining turns")
        self.assertEqual(self.view()["pending_count"], 3)
        self.restart_fixture()
        first = self.fixture.claim()
        self.assertEqual(first["status"], "dispatch", first)
        self.assertTrue(first["prompt"].endswith("First queued text"))
        self.assertNotIn("Second queued text", first["prompt"])
        self.assertEqual(self.view()["pending_count"], 2)
        self.change_item("cancel_at", expected=409, index=0)
        self.assertEqual(self.fixture.native("check", id=first["id"])["status"], "authorized")
        self.fixture.f.gateway.kill()
        self.assertEqual(self.fixture.f.gateway.wait(timeout=5), -9)
        self.restart_fixture()
        self.assertEqual(self.fixture.native("recovery")["prompt"], first["prompt"])
        self.assertEqual(self.fixture.claim()["status"], "uncertain")
        self.fixture.user, self.fixture.assistant = uid(), uid()
        self.assertEqual(self.fixture.native("ack", id=first["id"],
                                             user=self.fixture.user)["status"], "acknowledged")
        self.fixture.fresh()
        self.assertEqual(self.fixture.claim()["status"], "outbox_stale")
        self.assertEqual(self.view()["pending_count"], 2)
        self.change_item("cancel_at", index=1)
        self.change_item("revalidate")
        second = self.fixture.claim()
        self.assertEqual(second["status"], "dispatch", second)
        self.assertTrue(second["prompt"].endswith("Second queued text"))
        self.assertNotIn("First queued text", second["prompt"])
        self.assertNotIn("Third queued text", second["prompt"])
        self.acknowledge(second)
        self.assertEqual(self.view()["pending_count"], 0)

    def test_queue_replacement_leaves_trailing_input_visible(self):
        self.arm(self.goal, self.fixture.conv)
        original = self.change_item("append", text="Old first input")
        self.change_item("append", text="Trailing input")
        self.change(text="Replacement", revision=original["revision"], expected=409)
        self.change(text="Replacement")
        self.assertEqual(self.view()["pending_count"], 2)
        self.change(kind="cancel")
        pending = self.view()
        self.assertEqual(pending["pending_count"], 1)
        self.assertEqual(pending["phase"], "queued")
        first = self.fixture.claim()
        self.assertTrue(first["prompt"].endswith("Trailing input"))
        self.assertNotIn("Old first input", first["prompt"])
        self.assertNotIn("Replacement", first["prompt"])
        self.acknowledge(first)


if __name__ == "__main__":
    unittest.main(defaultTest=[
        "MultiInputOutbox.test_ordered_inputs_survive_restart_and_old_checkpoints",
        "MultiInputOutbox.test_queue_replacement_leaves_trailing_input_visible",
    ], verbosity=2)
