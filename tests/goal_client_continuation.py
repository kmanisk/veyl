#!/usr/bin/env python3
"""API-key-free goal continuation via real MCP sessions and durable jobs."""
import json
import unittest

import durable_goals as dg
import product_features as pf


class ClientContinuation(unittest.TestCase):
    def setUp(self):
        self.fixture = dg.DurableGoals()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.call = self.fixture.call
        self.goal = self.call("goal_create", {
            "request_id": "client-continuation",
            "description": "Verify a disposable client-driven goal",
            "acceptance_criteria": [{"description": "Verified job output"}],
            "roadmap": [{"id": "build", "description": "Run and inspect job"}],
        })
        self.ref = {"goal_id": self.goal["id"]}
        self.handoff = {"completed_work": "Ran fixture", "outstanding_work": "Verify job",
                        "test_results": "Inspect receipt", "next_action": "Inspect output"}

    def test_atomic_update_restart_and_complete(self):
        first = self.call("goal_next", self.ref)
        self.assertEqual(first["client_continuation"]["status"], "continue")
        self.assertFalse(first["client_continuation"]["gateway_starts_client_turns"])
        job = self.call("task_run", {"argv": ["/usr/bin/printf", "verified"],
                                    "request_id": "client-fixture-job", "wait_seconds": 0})
        jid = job["job_id"]
        handoff = dict(self.handoff, jobs=[jid], commits=None, files=None)
        saved = self.call("goal_update", dict(self.ref, revision=first["revision"],
            state="running", active_task="build", jobs=[jid], handoff=handoff))
        self.assertEqual(saved["revision"], first["revision"]+1)
        self.assertEqual(len(saved["checkpoints"]), 1)
        self.assertEqual(saved["checkpoints"][0]["handoff"]["jobs"], [jid])
        self.call("goal_update", dict(self.ref, revision=first["revision"],
            handoff=handoff), fail=True)
        self.call("goal_update", dict(self.ref, revision=saved["revision"],
            progress="must not publish", handoff=dict(handoff, jobs=["a"*32])), fail=True)
        self.assertEqual(self.call("goal_get", self.ref)["revision"], saved["revision"])
        self.call("goal_next", self.ref, other=True, fail=True)
        f = self.fixture.f
        f.stop(self.fixture.gateway)
        self.fixture.gateway = f.start()
        self.fixture.session = f.connect()
        self.fixture.other = f.connect(pf.OTHER_TOKEN)
        resumed = self.call("goal_next", self.ref)
        self.assertEqual(resumed["revision"], saved["revision"])
        self.assertEqual(resumed["checkpoint"], saved["checkpoints"][0])
        self.assertEqual(resumed["acceptance_criteria"], saved["acceptance_criteria"])
        self.assertEqual(resumed["workspace"], str(f.workspace))
        self.call("job_wait", {"job_id": jid, "timeout_seconds": 5})
        logs = self.call("job_logs", {"job_id": jid})
        self.assertEqual(logs["stdout"], "verified")
        updated = self.call("goal_update", dict(self.ref, revision=resumed["revision"],
            roadmap=[{"id":"build","description":"Run and inspect job","completed":True}],
            acceptance_criteria=[{"description":"Verified job output","evidence":"Exit 0, verified stdout"}],
            handoff=dict(self.handoff, jobs=[jid], test_results="Exit 0, verified stdout")))
        self.assertEqual(updated["client_continuation"]["status"], "ready_to_complete")
        self.assertEqual(updated["job_receipts"][jid]["exit_code"], 0)
        self.assertEqual(self.call("goal_next", self.ref)["job_receipts"], updated["job_receipts"])
        final = self.call("goal_complete", dict(self.ref, revision=updated["revision"]))
        self.assertEqual(final["client_continuation"]["status"], "terminal")
        self.call("goal_update", dict(self.ref, revision=final["revision"], handoff=handoff), fail=True)

    def test_pause_blocker_review_and_read_only_observation(self):
        paused = self.call("goal_pause", dict(self.ref, revision=1))
        self.assertEqual(paused["client_continuation"]["status"], "paused")
        self.call("goal_update", dict(self.ref, revision=paused["revision"], state="running"), fail=True)
        resumed = self.call("goal_resume", dict(self.ref, revision=paused["revision"]))
        blocked = self.call("goal_update", dict(self.ref, revision=resumed["revision"],
            state="blocked", blockers=["Operator choice required"], handoff=self.handoff))
        before = self.call("goal_get", self.ref)
        for _ in range(3):
            self.assertEqual(self.call("goal_next", self.ref)["client_continuation"]["status"], "blocked")
        self.assertEqual(self.call("goal_get", self.ref), before)
        self.assertEqual(blocked["revision"], before["revision"])
        review = self.call("goal_create", {"request_id": "review-required", "description":"Require independent check",
            "require_review": True, "acceptance_criteria":[{"description":"Check","evidence":"Reported"}]})
        self.assertEqual(review["client_continuation"]["status"], "awaiting_review")
        self.call("goal_complete", {"goal_id":review["id"],"revision":review["revision"]}, fail=True)

    def test_atomic_handoff_requires_both_grants(self):
        f = self.fixture.f
        f.stop(self.fixture.gateway)
        config = json.loads(f.config.read_text())
        config["clients"][1]["tools"] = ["goal_create", "goal_get", "goal_update", "goal_next"]
        f.config.write_text(json.dumps(config))
        self.fixture.gateway = f.start()
        self.fixture.session = f.connect()
        self.fixture.other = f.connect(pf.OTHER_TOKEN)
        goal = self.call("goal_create", {"request_id":"restricted", "description":"Restricted principal",
            "acceptance_criteria":[{"description":"Check"}]}, other=True)
        ref = {"goal_id":goal["id"],"revision":goal["revision"]}
        self.call("goal_update", dict(ref, handoff=self.handoff), other=True, fail=True)
        self.assertEqual(self.call("goal_get", {"goal_id":goal["id"]}, other=True)["revision"], ref["revision"])
        self.assertEqual(self.call("goal_update", dict(ref, progress="Allowed"), other=True)["progress"], "Allowed")


if __name__ == "__main__":
    unittest.main(verbosity=2)
