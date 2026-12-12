#!/usr/bin/env python3
"""Confined managed goal tests: real signed jobs, disposable Standard principals."""
import hashlib
import json
import os
import subprocess
import unittest
from pathlib import Path
from types import SimpleNamespace

import durable_goals as dg
import goal_supervisor as gs


class ConfinedGoal(unittest.TestCase):
    create = gs.GoalSupervisor.create
    get = gs.GoalSupervisor.get
    request = gs.GoalSupervisor.request
    wait_for = gs.GoalSupervisor.wait_for
    configure_review = gs.GoalSupervisor.configure_review

    def setUp(self):
        f = self.f = dg.product.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc.update(policy_version=4, job_state_dir=str(f.base / "jobs"),
                     job_profiles={"health": {"executable": "/usr/bin/true", "args": [], "timeout_seconds": 4}})
        tools = ["goal_" + name for name in ("create", "get", "list", "update",
                 "checkpoint", "next", "pause", "resume", "complete", "cancel")]
        f.doc["clients"][0].update(id="veyl-model-fixture", mode="standard",
            disabled=False, tools=tools + ["job_status", "job_logs", "job_wait", "job_cancel", "list_jobs"])
        f.doc["clients"][1].update(mode="standard", disabled=False, tools=tools)
        f.write_config()
        self.private = f.base / "outside-sentinel"
        self.private.write_text("private fixture")
        self.adapter = f.workspace / "managed-adapter"
        checks = f"""import os,socket
from pathlib import Path
assert not Path({str(self.private)!r}).exists()
assert not Path({str(f.config)!r}).exists()
assert not Path({str(f.base / 'jobs')!r}).exists()
assert not Path('/proc/{os.getpid()}').exists()
assert 'VEYL_TEST_TOKEN_CANARY' not in os.environ
assert 'HOME' not in os.environ
status=Path('/proc/self/status').read_text()
assert 'NoNewPrivs:\\t1' in status
assert 'CapEff:\\t0000000000000000' in status
try:
    socket.socket()
except PermissionError:
    pass
else:
    raise AssertionError('network access allowed')
"""
        self.adapter.write_text(gs.ADAPTER.replace("#!/usr/bin/python3\n",
            "#!/usr/bin/python3\n" + checks))
        self.adapter.chmod(0o700)
        self.digest = hashlib.sha256(self.adapter.read_bytes()).hexdigest()
        self.fixture = SimpleNamespace(gateway=f.start(), session=f.connect(),
                                      other=f.connect(dg.product.OTHER_TOKEN))
        self.headers = f.pair()

    def call(self, name, args, *, other=False, fail=False):
        result = self.f.call(name, args,
            self.fixture.other if other else self.fixture.session,
            dg.product.OTHER_TOKEN if other else dg.product.TOKEN)
        self.assertEqual(result["isError"], fail, result)
        return result if fail else json.loads(result["content"][0]["text"])

    def start(self, g, expected=200, **overrides):
        request = dict(confirm_native_runner=False, confirm_confined_runner=True)
        request.update(overrides)
        return gs.GoalSupervisor.start(self, g, expected, **request)

    def test_confined_two_turns_and_permission_negatives(self):
        goal = self.create("confined fixture")
        self.call("task_run", {"argv": ["/usr/bin/true"]}, fail=True)
        self.call("goal_get", {"goal_id":goal["id"]}, other=True, fail=True)
        self.start(goal, expected=409, confirm_native_runner=True)
        self.start(goal, expected=409, confirm_native_runner=True, confirm_confined_runner=False)
        self.start(goal, expected=409, runner="/usr/bin/true",
            runner_sha256=hashlib.sha256(Path("/usr/bin/true").read_bytes()).hexdigest())
        self.start(goal)
        self.wait_for(lambda: not self.request()["active"], seconds=15)
        final = self.get(goal)
        self.assertEqual(final["state"], "paused", final)
        self.assertEqual(final["execution"]["stop_reason"], "Independent review required", final)
        self.assertEqual((self.f.workspace / "managed-attempts").read_text(), "1\n2\n")
        self.assertEqual(len(final["job_receipts"]), 2)
        self.assertTrue(final["execution"]["budget"]["managed"]["confined"])
        for job in final["jobs"]:
            status = self.call("job_status", {"job_id":job})
            self.assertEqual(status["state"], "completed")
            self.assertEqual(status["exit_code"], 0)
            self.assertTrue(status["confined_goal"])
            self.assertEqual(status["execution_mode"], "standard")
            self.assertEqual(status["resource_ceilings"]["cpu_percent"], 100)
            self.call("job_status", {"job_id":job}, other=True, fail=True)
        self.assertEqual(self.private.read_text(), "private fixture")

    def test_hardlink_is_refused_before_adapter_runs(self):
        goal = self.create("confined alias rejection")
        os.link(self.private, self.f.workspace / "alias")
        self.start(goal, expected=409)
        self.assertFalse(self.request()["active"])
        self.assertFalse((self.f.workspace / "managed-attempts").exists())
        self.assertNotEqual(self.get(goal)["state"], "completed")
        self.assertEqual(self.private.read_text(), "private fixture")

    def test_confined_auto_review_and_restart(self):
        selection = self.configure_review(confined=True)
        # The adapter is part of the immutable reviewed Git snapshot.
        subprocess.run(["git", "-C", self.f.workspace, "add", "managed-adapter"], check=True)
        subprocess.run(["git", "-C", self.f.workspace, "-c", "user.name=Fixture",
            "-c", "user.email=fixture@example.invalid", "commit", "-qm", "adapter"], check=True)
        goal = self.create("restart confined and review")
        self.start(goal, auto_review=selection, resume_on_restart=True)
        attempts = self.f.workspace / "managed-attempts"
        self.wait_for(lambda: attempts.exists() and attempts.read_text() == "1\n")
        self.f.stop(self.fixture.gateway)
        self.fixture.gateway = self.f.start()
        self.fixture.session = self.f.connect()
        self.fixture.other = self.f.connect(dg.product.OTHER_TOKEN)
        self.headers = self.f.pair()
        self.wait_for(lambda: self.get(goal)["state"] == "completed", seconds=20)
        final = self.get(goal)
        self.assertEqual(attempts.read_text(), "1\n2\n")
        self.assertTrue(final["review"]["automatic"])
        self.assertEqual(final["review"]["reviewer"], "secondary")
        self.assertEqual(len(final["job_receipts"]), 2)

    def test_worker_revocation_without_gateway(self):
        goal = self.create("wait for offline revocation")
        self.start(goal)
        job = self.wait_for(lambda: (self.get(goal)["execution"].get("active") or {}).get("job_id"))
        attempts = self.f.workspace / "managed-attempts"
        self.wait_for(lambda: attempts.exists() and attempts.read_text() == "1\n")
        self.fixture.gateway.kill()
        self.fixture.gateway.wait(timeout=5)
        # Revoke the exact policy snapshot while no gateway can send cancel.
        config = json.loads(self.f.config.read_text())
        config["clients"][1]["disabled"] = True
        replacement = self.f.base / "clients.replacement"
        replacement.write_text(json.dumps(config))
        replacement.chmod(0o600)
        os.replace(replacement, self.f.config)
        receipt = self.f.base / "jobs" / job / "receipt.json"
        self.wait_for(lambda: json.loads(receipt.read_text())["state"] == "canceled", seconds=10)
        self.assertEqual(attempts.read_text(), "1\n")
        self.fixture.gateway = self.f.start()
        self.fixture.session = self.f.connect()
        self.headers = self.f.pair()
        # The restarted gateway verifies the signed receipt.
        self.assertEqual(self.call("job_status", {"job_id":job})["state"], "canceled")

    def test_policy_revocation_stops_active_confined_job(self):
        goal = self.create("wait for revocation")
        self.start(goal)
        attempts = self.f.workspace / "managed-attempts"
        self.wait_for(lambda: attempts.exists())
        # Atomic local policy update, with only disposable fixture clients.
        config = json.loads(self.f.config.read_text())
        config["clients"][0]["disabled"] = True
        replacement = self.f.base / "clients.replacement"
        replacement.write_text(json.dumps(config))
        replacement.chmod(0o600)
        os.replace(replacement, self.f.config)
        self.wait_for(lambda: not self.request()["active"], seconds=15)
        self.assertEqual(attempts.read_text(), "1\n")
        # Read the durable private fixture state without authenticating as revoked owner.
        saved = self.f.base / ".clients.json.goals"
        documents = list(saved.glob("*.json"))
        self.assertTrue(documents)
        # The active job must not have continued to another turn; its exact
        # terminal receipt will be checked by the owner after reauthorization.
        config["clients"][0]["disabled"] = False
        replacement.write_text(json.dumps(config))
        replacement.chmod(0o600)
        os.replace(replacement, self.f.config)
        self.f.stop(self.fixture.gateway)
        self.fixture.gateway = self.f.start()
        self.fixture.session = self.f.connect()
        self.headers = self.f.pair()
        final = self.get(goal)
        self.assertEqual(final["state"], "paused", final)
        self.assertEqual(len(final["execution"]["history"]), 1)
        self.assertEqual(self.call("job_status", {"job_id":final["jobs"][0]})["state"], "canceled")


if __name__ == "__main__":
    unittest.main(verbosity=2)
