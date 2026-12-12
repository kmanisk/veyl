#!/usr/bin/env python3
"""An independently authenticated Standard mailbox for a live OAuth-owned goal."""
import fcntl
import hashlib
import json
import os
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
import unittest

from oauth_goal_review import OAuthReview


class OAuthWorkerOwner(OAuthReview):
    def restart(self, env=None, serve=False):
        policy = self.document()
        if not any(entry["id"] == self.reviewer for entry in policy["clients"]):
            policy["clients"].append({
                "id": self.reviewer, "root": str(self.workspace), "mode": "standard",
                "disabled": False, "token_sha256": hashlib.sha256(self.secret.encode()).hexdigest(),
                "expires_at_unix_seconds": 2_100_000_000, "tools": ["worker_inbox"],
            })
            self.cfg.write_text(json.dumps(policy))
        super().restart(env, serve)

    def offer(self, goal, ok=True):
        result = self.run_cli("goal", "worker", "offer", goal["id"], str(goal["revision"]),
                              self.reviewer, "Verify the bounded fixture", "--confirm-offer", ok=ok)
        return json.loads(result.stdout) if ok else result.stderr

    def test_worker_cannot_acquire_context_after_family_revocation(self):
        registered, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.tool_json(access, sid, "goal_create", {
            "request_id": "oauth-worker-owner", "description": "Fixture owner",
            "acceptance_criteria": [{"description": "Verify independent context"}],
        })
        worker = self.reviewer_session()
        init = self.review_call(worker, "worker_inbox", {"action": "discover"})
        self.assertEqual(init["entries"], [])
        offered = self.offer(goal)
        self.assertEqual(offered["worker"], self.reviewer)
        self.assertEqual(offered["sequence"], 1)
        claim = self.review_call(worker, "worker_inbox", {"action": "next"})
        self.assertEqual(claim["message"], "Verify the bounded fixture")
        self.assertIsNone(claim["operation"])
        fields = {"goal_id": goal["id"], "sequence": claim["sequence"], "claim": claim["claim"]}
        self.review_call(worker, "worker_inbox", {"action": "dispatch", **fields}, error=True)
        ack = self.review_call(worker, "worker_inbox", {"action": "ack", "result": "Verified", **fields})
        self.assertEqual(ack["phase"], "acknowledged")
        goal = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        follow_up = self.offer(goal)
        self.assertEqual(follow_up["sequence"], 2)
        self.run_cli("clients", "revoke", registered, "--yes")
        self.assertEqual(self.review_call(worker, "worker_inbox", {"action": "discover"})["entries"], [])
        self.assertEqual(self.review_call(worker, "worker_inbox", {"action": "next"})["status"], "empty")
        self.review_call(worker, "worker_inbox", {
            "action": "poll", "goal_id": goal["id"], "sequence": follow_up["sequence"],
        }, error=True)

    def test_local_cancellation_fences_claim_and_allows_follow_up_after_restart(self):
        _, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.tool_json(access, sid, "goal_create", {
            "request_id": "oauth-worker-cancellation", "description": "Fixture owner",
            "acceptance_criteria": [{"description": "Verify cancellation"}],
        })
        worker = self.reviewer_session()
        offered = self.offer(goal)
        claim = self.review_call(worker, "worker_inbox", {"action": "next"})
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        cancel = ["goal", "worker", "cancel", goal["id"]]
        seq = str(offered["sequence"])
        self.run_cli(*cancel, str(offered["revision"]), seq, "--confirm-cancel", ok=False)
        self.run_cli(*cancel, str(current["revision"]), seq, ok=False)
        saved = self.run_cli(*cancel, str(current["revision"]), seq, "--confirm-cancel")
        result = json.loads(saved.stdout)
        self.assertEqual(result["status"], "cancelled")
        self.assertEqual(result["revision"], current["revision"] + 1)
        self.process.terminate()
        self.assertEqual(self.process.wait(timeout=8), 0)
        self.restart(serve=True)
        worker = self.reviewer_session()
        fields = {"goal_id": goal["id"], "sequence": offered["sequence"]}
        self.assertEqual(self.review_call(worker, "worker_inbox", {"action": "next"})["status"], "empty")
        self.review_call(worker, "worker_inbox", {"action": "poll", **fields}, error=True)
        self.review_call(worker, "worker_inbox", {
            "action": "ack", **fields, "claim": claim["claim"], "result": "Late result",
        }, error=True)
        sid = self.session(access)
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.assertEqual(current["revision"], result["revision"])
        self.assertEqual(self.offer(current)["sequence"], offered["sequence"] + 1)

    def test_explicit_follow_up_preserves_worker_identity_and_survives_restart(self):
        _, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.tool_json(access, sid, "goal_create", {
            "request_id": "worker-followup", "description": "Fixture owner",
            "acceptance_criteria": [{"description": "Verify follow-up lineage"}],
        })
        worker = self.reviewer_session()
        offered = self.offer(goal)
        claim = self.review_call(worker, "worker_inbox", {"action": "next"})
        fields = {"goal_id": goal["id"], "sequence": claim["sequence"], "claim": claim["claim"]}
        self.review_call(worker, "worker_inbox", {"action": "ack", "result": "Verified", **fields})
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        args = ["goal", "worker", "offer", goal["id"], str(current["revision"]),
                self.reviewer, "Follow-up", "--confirm-offer", "--follow-up"]
        self.run_cli(*args, "0", ok=False)
        self.run_cli(*args, "99", ok=False)
        follow = json.loads(self.run_cli(*args, str(offered["sequence"])).stdout)
        self.assertEqual(follow["follow_up_of"], offered["sequence"])
        self.assertEqual(follow["sequence"], offered["sequence"] + 1)
        self.process.terminate()
        self.assertEqual(self.process.wait(timeout=8), 0)
        self.restart(serve=True)
        worker = self.reviewer_session()
        received = self.review_call(worker, "worker_inbox", {"action": "next"})
        self.assertEqual(received["follow_up_of"], offered["sequence"])
        self.assertEqual(received["message"], "Follow-up")
        self.assertNotEqual(received["claim"], claim["claim"])
        self.review_call(worker, "worker_inbox", {"action": "ack",
            "goal_id": goal["id"], "sequence": follow["sequence"],
            "claim": claim["claim"], "result": "Stale claim"}, error=True)
        self.assertEqual(self.review_call(worker, "worker_inbox", {"action": "ack",
            "goal_id": goal["id"], "sequence": follow["sequence"],
            "claim": received["claim"], "result": "Verified follow-up"})["phase"], "acknowledged")
        sid = self.session(access)
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.run_cli("goal", "worker", "offer", goal["id"], str(current["revision"]),
                     self.reviewer, "Stale predecessor", "--follow-up", str(offered["sequence"]),
                     "--confirm-offer", ok=False)

    def test_follow_up_refuses_rotated_worker_credential(self):
        _, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.tool_json(access, sid, "goal_create", {
            "request_id": "worker-followup-rotated", "description": "Fixture owner",
            "acceptance_criteria": [{"description": "Fence stale worker lineage"}],
        })
        worker = self.reviewer_session()
        offered = self.offer(goal)
        claim = self.review_call(worker, "worker_inbox", {"action": "next"})
        self.review_call(worker, "worker_inbox", {"action": "ack", "goal_id": goal["id"],
            "sequence": offered["sequence"], "claim": claim["claim"], "result": "Verified"})
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        # Change only the disposable static worker credential; preserve the owner.
        policy = self.document()
        self.secret = "f8" * 32
        entry = next(c for c in policy["clients"] if c["id"] == self.reviewer)
        entry["token_sha256"] = hashlib.sha256(self.secret.encode()).hexdigest()
        self.cfg.write_text(json.dumps(policy))
        fresh = self.reviewer_session()
        args = ["goal", "worker", "offer", goal["id"], str(current["revision"]),
                self.reviewer, "Follow-up", "--confirm-offer", "--follow-up",
                str(offered["sequence"])]
        denied = self.run_cli(*args, ok=False)
        self.assertIn("current credential", denied.stderr)
        self.assertEqual(self.review_call(fresh, "worker_inbox", {"action": "next"})["status"], "empty")
        after = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.assertEqual(after["revision"], current["revision"])
        # A new independent assignment is still allowed; no inherited lineage.
        independent = self.offer(after)
        self.assertEqual(independent["sequence"], offered["sequence"] + 1)
        received = self.review_call(fresh, "worker_inbox", {"action": "next"})
        self.assertNotIn("follow_up_of", received)
        self.assertNotEqual(received["claim"], claim["claim"])

    def test_worker_history_is_metadata_only_and_credential_bound(self):
        registered, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.tool_json(access, sid, "goal_create", {
            "request_id": "worker-history", "description": "Fixture owner",
            "acceptance_criteria": [{"description": "Verify bounded worker history"}],
        })
        worker = self.reviewer_session()
        query = {"action": "history", "goal_id": goal["id"]}
        empty = {"status": "history", "entries": []}
        self.assertEqual(self.review_call(worker, "worker_inbox", query), empty)
        self.assertEqual(self.review_call(worker, "worker_inbox",
            {**query, "goal_id": "0" * 32}), empty)
        self.review_call(worker, "worker_inbox", {**query, "sequence": 1}, error=True)
        offered = self.offer(goal)
        claim = self.review_call(worker, "worker_inbox", {"action": "next"})
        self.review_call(worker, "worker_inbox", {"action": "ack", "goal_id": goal["id"],
            "sequence": claim["sequence"], "claim": claim["claim"], "result": "Private report"})
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        args = ["goal", "worker", "offer", goal["id"], str(current["revision"]),
                self.reviewer, "Follow-up context", "--confirm-offer", "--follow-up",
                str(offered["sequence"])]
        follow = json.loads(self.run_cli(*args).stdout)
        self.assertEqual(self.review_call(worker, "worker_inbox", {"action": "discover"})["entries"],
            [{"goal_id": goal["id"], "sequence": follow["sequence"], "phase": "offered",
              "has_profile": False, "follow_up_of": offered["sequence"]}])
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.run_cli("goal", "worker", "cancel", goal["id"], str(current["revision"]),
                     str(follow["sequence"]), "--confirm-cancel")
        expected = {"status": "history", "entries": [
            {"goal_id": goal["id"], "sequence": offered["sequence"], "phase": "acknowledged",
             "has_profile": False},
            {"goal_id": goal["id"], "sequence": follow["sequence"], "phase": "cancelled",
             "has_profile": False, "follow_up_of": offered["sequence"]}]}
        before = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.assertEqual(self.review_call(worker, "worker_inbox", query), expected)
        self.assertEqual(self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})["revision"],
                         before["revision"])
        self.process.terminate()
        self.assertEqual(self.process.wait(timeout=8), 0)
        self.restart(serve=True)
        worker = self.reviewer_session()
        self.assertEqual(self.review_call(worker, "worker_inbox", query), expected)
        original = self.document()
        original_secret = self.secret
        rotated = json.loads(json.dumps(original))
        self.secret = "f8" * 32
        next(c for c in rotated["clients"] if c["id"] == self.reviewer)["token_sha256"] = (
            hashlib.sha256(self.secret.encode()).hexdigest())
        self.cfg.write_text(json.dumps(rotated))
        self.assertEqual(self.review_call(self.reviewer_session(), "worker_inbox", query), empty)
        self.cfg.write_text(json.dumps(original))
        self.secret = original_secret
        worker = self.reviewer_session()
        self.assertEqual(self.review_call(worker, "worker_inbox", query), expected)
        self.run_cli("clients", "revoke", registered, "--yes")
        self.assertEqual(self.review_call(worker, "worker_inbox", query), empty)

    def test_worker_history_survives_goal_pause_and_cancellation(self):
        registered, issued = self.fixture(nested=False)
        access = issued["access_token"]
        owner_session = self.session(access)
        worker_session = self.reviewer_session()
        goal = self.tool_json(access, owner_session, "goal_create", {
            "request_id": "worker-terminal-history", "description": "Terminal history fixture",
            "acceptance_criteria": [{"description": "Retain worker assignment history"}],
        })
        offer = self.offer(goal)
        claim = self.review_call(worker_session, "worker_inbox", {"action": "next"})
        self.assertEqual(claim["sequence"], offer["sequence"])
        expected = {"status": "history", "entries": [{
            "goal_id": goal["id"], "sequence": offer["sequence"],
            "phase": "cancelled", "has_profile": False,
        }]}
        current = self.tool_json(access, owner_session, "goal_get", {"goal_id": goal["id"]})
        for action, state in (("goal_pause", "paused"), ("goal_cancel", "cancelled")):
            current = self.tool_json(access, owner_session, action,
                                     {"goal_id": goal["id"], "revision": current["revision"]})
            self.assertEqual(current["state"], state)
            self.assertEqual(self.review_call(worker_session, "worker_inbox", {"action": "next"}),
                             {"status": "empty"})
            self.review_call(worker_session, "worker_inbox", {"action": "poll",
                "goal_id": goal["id"], "sequence": offer["sequence"]}, error=True)
            self.assertEqual(self.review_call(worker_session, "worker_inbox",
                {"action": "history", "goal_id": goal["id"]}), expected)
        self.process.terminate()
        self.assertEqual(self.process.wait(timeout=8), 0)
        self.restart(serve=True)
        worker_session = self.reviewer_session()
        query = {"action": "history", "goal_id": goal["id"]}
        self.assertEqual(self.review_call(worker_session, "worker_inbox", query), expected)
        self.run_cli("clients", "revoke", registered, "--yes")
        self.assertEqual(self.review_call(worker_session, "worker_inbox", query),
                         {"status": "history", "entries": []})

    def test_claim_and_local_cancel_race_preserves_the_winning_revision(self):
        _, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.tool_json(access, sid, "goal_create", {
            "request_id": "oauth-worker-cancel-race", "description": "Fixture owner",
            "acceptance_criteria": [{"description": "Verify that admission and cancellation serialize"}],
        })
        offer = self.offer(goal)
        worker = self.reviewer_session()
        start = Barrier(2, timeout=5)

        def claim():
            start.wait()
            return self.review_call(worker, "worker_inbox", {"action": "next"})

        with ThreadPoolExecutor(max_workers=1) as pool:
            future = pool.submit(claim)
            start.wait()
            result = subprocess.run(
                [self.BIN, "goal", "worker", "cancel", goal["id"], str(offer["revision"]),
                 str(offer["sequence"]), "--confirm-cancel"],
                env=self.env, capture_output=True, text=True, timeout=8,
            )
            delivered = future.result(timeout=8)
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.assertEqual(current["revision"], offer["revision"] + 1)
        if result.returncode == 0:
            self.assertEqual(json.loads(result.stdout)["status"], "cancelled")
            self.assertEqual(delivered["status"], "empty")
        else:
            self.assertIn("exact goal revision", result.stderr)
            self.assertEqual(delivered["phase"], "claimed")
            self.assertEqual(delivered["sequence"], offer["sequence"])
            self.assertEqual(self.review_call(worker, "worker_inbox", {"action": "next"}), delivered)

    def test_transient_goal_lock_contention_serializes_cancel_and_claim(self):
        registered, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goals_dir = self.cfg.parent / f".{self.cfg.name}.goals"
        worker = self.reviewer_session()
        goal = self.tool_json(access, sid, "goal_create", {
            "request_id": "oauth-worker-contention-rounds", "description": "Deterministic contention fixture",
            "acceptance_criteria": [{"description": "Serialize claim and cancellation across lock contention"}],
        })

        # Hold the goal-store directory lock transiently before releasing both
        # callers so CLI cancel and MCP worker_inbox both experience real
        # WouldBlock contention and serialize via open_goal_store rather than
        # failing with "State in use or lock unavailable".
        seen_cancel_win = False
        seen_claim_win = False
        for rnd in range(10):
            offer = self.offer(goal)
            start = Barrier(3, timeout=5)

            def hold_goals_lock():
                fd = os.open(goals_dir, os.O_RDONLY)
                try:
                    fcntl.flock(fd, fcntl.LOCK_EX)
                    start.wait()
                    time.sleep(0.08)
                finally:
                    fcntl.flock(fd, fcntl.LOCK_UN)
                    os.close(fd)

            def claim():
                start.wait()
                if rnd % 2 == 1:
                    time.sleep(0.01)
                return self.review_call(worker, "worker_inbox", {"action": "next"})

            with ThreadPoolExecutor(max_workers=2) as pool:
                lock_future = pool.submit(hold_goals_lock)
                claim_future = pool.submit(claim)
                start.wait()
                if rnd % 2 == 0:
                    time.sleep(0.01)
                result = subprocess.run(
                    [self.BIN, "goal", "worker", "cancel", goal["id"], str(offer["revision"]),
                     str(offer["sequence"]), "--confirm-cancel"],
                    env=self.env, capture_output=True, text=True, timeout=8,
                )
                lock_future.result(timeout=8)
                delivered = claim_future.result(timeout=8)

            self.assertNotIn("State in use or lock unavailable", result.stderr)
            goal = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
            self.assertEqual(goal["revision"], offer["revision"] + 1)
            if result.returncode == 0:
                seen_cancel_win = True
                self.assertEqual(json.loads(result.stdout)["status"], "cancelled")
                self.assertEqual(delivered["status"], "empty")
            else:
                seen_claim_win = True
                self.assertIn("exact goal revision", result.stderr)
                self.assertEqual(delivered["phase"], "claimed")
                self.assertEqual(delivered["sequence"], offer["sequence"])
                ack = self.review_call(worker, "worker_inbox", {
                    "action": "ack", "goal_id": goal["id"], "sequence": delivered["sequence"],
                    "claim": delivered["claim"], "result": f"Round {rnd} complete",
                })
                self.assertEqual(ack["phase"], "acknowledged")
                goal = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})

        self.assertTrue(seen_cancel_win and seen_claim_win, (seen_cancel_win, seen_claim_win))
        # Verify survival across restart and denial after credential revocation.
        final_offer = self.offer(goal)
        self.process.terminate()
        self.assertEqual(self.process.wait(timeout=8), 0)
        self.restart(serve=True)
        worker = self.reviewer_session()
        self.run_cli("clients", "revoke", registered, "--yes")
        self.assertEqual(self.review_call(worker, "worker_inbox", {"action": "next"})["status"], "empty")
        res = subprocess.run(
            [self.BIN, "goal", "worker", "cancel", goal["id"], str(final_offer["revision"]),
             str(final_offer["sequence"]), "--confirm-cancel"],
            env=self.env, capture_output=True, text=True, timeout=8,
        )
        self.assertEqual(res.returncode, 0, res.stderr)


if __name__ == "__main__":
    names = ("test_worker_history_is_metadata_only_and_credential_bound",
             "test_follow_up_refuses_rotated_worker_credential",
             "test_explicit_follow_up_preserves_worker_identity_and_survives_restart",
             "test_worker_cannot_acquire_context_after_family_revocation",
             "test_local_cancellation_fences_claim_and_allows_follow_up_after_restart",
             "test_claim_and_local_cancel_race_preserves_the_winning_revision",
             "test_worker_history_survives_goal_pause_and_cancellation",
             "test_transient_goal_lock_contention_serializes_cancel_and_claim")
    suite = unittest.TestSuite(map(OAuthWorkerOwner, names))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
