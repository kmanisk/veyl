#!/usr/bin/env python3
"""Explicit visible-turn capture through native messaging and the paired dashboard."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import struct
import subprocess
from threading import Barrier
import unittest

from goal_browser_bridge import BrowserBridge, uid
from product_features import BIN


class VisibleTranscript(unittest.TestCase):
    def setUp(self):
        self.bridge = BrowserBridge()
        self.bridge.setUp()
        self.addCleanup(self.bridge.doCleanups)
        self.fixture = self.bridge.f.f
        self.path = "/api/dashboard/goal-session/transcript?goal_id=" + self.bridge.goal["id"]
        self.turn = {
            "user": self.bridge.user, "assistant": self.bridge.assistant,
            "user_text": "  scope λ and whitespace\n", "assistant_text": "<b>literal output</b>\n",
        }

    def capture(self, **fields):
        return self.bridge.native("capture_transcript", turn=self.turn, **fields)

    def read(self, headers, expected=200):
        code, _, body = self.fixture.request(self.fixture.admin, "GET", self.path, **headers)
        self.assertEqual(code, expected, body)
        return json.loads(body) if expected == 200 else None

    def test_explicit_capture_conflict_scope_and_restart(self):
        self.bridge.arm()
        self.assertFalse(self.capture().get("saved", False))
        self.bridge.native("pause")
        self.assertFalse(self.capture(conversation=uid())["ok"])
        self.assertFalse(self.capture(project_scope="g-p-wrong")["ok"])
        headers = self.fixture.pair()
        self.read({}, expected=401)
        self.assertEqual(self.read(headers)["turns"], [])
        first = self.capture()
        self.assertTrue(first["saved"], first)
        self.assertTrue(self.capture()["duplicate"])
        self.turn["assistant_text"] = "Different content for the same provider turn"
        self.assertFalse(self.capture()["ok"])
        self.turn["assistant"] = uid()
        self.turn["assistant_text"] = "x" * 1537
        self.assertFalse(self.capture()["ok"])
        before = self.read(headers)
        self.assertEqual(len(before["turns"]), 1)
        row = before["turns"][0]
        self.assertEqual(row["user_text"], "  scope λ and whitespace\n")
        self.assertEqual(row["assistant_text"], "<b>literal output</b>\n")
        self.assertEqual(row["sequence"], first["sequence"])
        self.assertEqual(row["source"], "chatgpt_visible_turn")

        self.bridge.f.gateway.kill()
        self.assertLess(self.bridge.f.gateway.wait(timeout=8), 0)
        self.bridge.f.gateway = self.fixture.start()
        headers = self.fixture.pair()
        self.assertEqual(self.read(headers), before)
        code, _, body = self.fixture.request(self.fixture.admin, "POST", self.path,
            {"confirm": True, "sequence": "0"}, **headers)
        self.assertEqual(code, 409, body)
        code, _, body = self.fixture.request(self.fixture.admin, "POST", self.path,
            {"confirm": True, "sequence": first["sequence"]}, **headers)
        self.assertEqual(code, 200, body)
        self.assertEqual(self.read(headers)["turns"], [])

    def test_concurrent_duplicates_and_bounded_retention(self):
        self.bridge.arm()
        self.bridge.native("pause")
        barrier = Barrier(2)
        def publish(_):
            barrier.wait(timeout=3)
            return self.capture()
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(publish, range(2)))
        self.assertEqual(sum(row["saved"] and not row["duplicate"] for row in results), 1)
        self.assertEqual(results[0]["sequence"], results[1]["sequence"])
        for _ in range(15):
            self.turn["assistant"] = uid()
            self.assertTrue(self.capture()["saved"])
        self.turn["assistant"] = uid()
        self.assertFalse(self.capture()["ok"])
        self.assertEqual(len(self.read(self.fixture.pair())["turns"]), 16)

    def test_exchange_identity_is_explicit_and_bound_to_visible_text(self):
        self.bridge.arm()
        self.bridge.native("pause")
        key = uid()
        self.turn["turn_key"] = key
        self.assertFalse(self.capture()["ok"])
        self.turn.pop("assistant")
        self.assertFalse(self.capture()["ok"])
        self.turn.pop("user")
        result = self.capture()
        self.assertTrue(result["saved"])
        self.assertTrue(self.capture()["duplicate"])
        row = self.read(self.fixture.pair())["turns"][0]
        self.assertEqual(row["provider_identity"], "turn_key")
        self.assertEqual(row["provider_reference"], key)
        self.turn["user_text"] = "Revised text with the same provider key"
        self.assertFalse(self.capture()["ok"])

    def test_expiry_and_corrupt_transcript_fail_closed(self):
        self.bridge.arm()
        self.bridge.native("pause")
        before = self.capture()
        self.assertTrue(before["saved"])
        headers = self.fixture.pair()
        config = self.fixture.config
        store = config.parent / ("." + config.name + ".goals") / "transcripts.json"
        prior = json.loads(store.read_text())
        prior["rows"][0]["captured_at"] -= 7 * 24 * 60 * 60
        store.write_text(json.dumps(prior, sort_keys=True, separators=(",", ":"), ensure_ascii=False))
        self.assertEqual(self.read(headers)["turns"], [])
        new = self.capture()
        self.assertTrue(new["saved"])
        self.assertFalse(new["duplicate"])
        self.assertGreater(int(new["sequence"]), int(before["sequence"]))
        self.assertEqual(len(json.loads(store.read_text())["rows"]), 1)
        store.write_text('{"rows":[],"sequence":"wrong type"}')
        self.read(headers, expected=409)
        self.assertFalse(self.capture()["ok"])
        self.assertEqual(store.read_text(), '{"rows":[],"sequence":"wrong type"}')

    def test_atomic_capture_boundary_kills_and_replays(self):
        self.bridge.arm()
        self.bridge.native("pause")
        headers = self.fixture.pair()
        config = self.fixture.config
        stage = config.parent / ("." + config.name + ".goals") / ".transcripts-stage"
        for boundary, published in [("staged", False), ("published", True)]:
            with self.subTest(boundary=boundary):
                self.turn["assistant"] = uid()
                message = json.dumps({
                    "action": "capture_transcript", "conversation": self.bridge.conv,
                    "turn": self.turn,
                }).encode()
                before = len(self.read(headers)["turns"])
                process = subprocess.run(
                    [BIN, "goal", "browser", "native", "--config", config],
                    input=struct.pack("<I", len(message)) + message,
                    capture_output=True, timeout=8,
                    env={**os.environ, "VEYL_TEST_TRANSCRIPT_CRASH": boundary},
                )
                self.assertEqual(process.returncode, -9, process.stdout + process.stderr)
                self.assertEqual(len(self.read(headers)["turns"]), before + int(published))
                self.assertEqual(stage.exists(), not published)
                result = self.capture()
                self.assertEqual(result["duplicate"], published)
                self.assertEqual(len(self.read(headers)["turns"]), before + 1)
                self.assertFalse(stage.exists())


if __name__ == "__main__":
    names = [
        "test_explicit_capture_conflict_scope_and_restart",
        "test_concurrent_duplicates_and_bounded_retention",
        "test_exchange_identity_is_explicit_and_bound_to_visible_text",
        "test_expiry_and_corrupt_transcript_fail_closed",
    ]
    if os.environ.get("VEYL_TRANSCRIPT_CRASH_TEST") == "1":
        names.append("test_atomic_capture_boundary_kills_and_replays")
    suite = unittest.TestSuite(VisibleTranscript(name) for name in names)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
