"""Isolated, real gateway and operator retention regressions."""
import concurrent.futures
import hashlib
import json
import os
import signal
import subprocess
import time
import unittest

import durable_goals
import product_features as product


class Retention(unittest.TestCase):
    setUp = durable_goals.DurableGoals.setUp
    call = durable_goals.DurableGoals.call

    @property
    def path(self):
        return self.f.config.parent / ("." + self.f.config.name + ".goals") / "goals.json"

    def registry(self):
        return json.loads(self.path.read_bytes())

    def args(self, key):
        return dict(request_id=key, description="Retention " + key,
                    acceptance_criteria=[dict(description="Keep evidence")])

    def cancel(self, key):
        g = self.call("goal_create", self.args(key))
        return self.call("goal_cancel", dict(goal_id=g["id"], revision=g["revision"]))

    def seed(self, terminal=True):
        g = self.cancel("original") if terminal else self.call("goal_create", self.args("original"))
        data = self.registry()
        for i in range(127):
            key = f"{i:032x}"
            data["goals"][key] = dict(data["goals"][g["id"]], id=key, updated_at=g["updated_at"] + i + 1, completed_at=g["updated_at"] + i + 1 if terminal else None)
        self.path.write_text(json.dumps(data, sort_keys=True, separators=(",", ":")))
        return g

    def cleanup(self, stage=None):
        env = os.environ.copy()
        if stage:
            env["VEYL_TEST_GOAL_CRASH"] = stage
        return subprocess.run([product.BIN, "goal", "cleanup", "--config", self.f.config],
                              env=env, capture_output=True, timeout=20)

    def test_capacity_and_replay(self):
        old = self.seed()
        self.call("goal_create", self.args("new"))
        self.assertEqual(len(self.registry()["goals"]), 9)
        self.assertNotIn(old["id"], self.registry()["goals"])
        self.assertEqual(self.call("goal_create", self.args("original"))["id"], old["id"])
        self.call("goal_create", dict(self.args("original"), description="changed"), fail=True)
        self.call("goal_get", dict(goal_id=old["id"]), other=True, fail=True)
        self.assertEqual(self.call("goal_get", dict(goal_id=old["id"]))["state"], "cancelled")
        self.assertEqual(len(self.registry()["goals"]), 9)

    def test_dashboard_and_schedule_dependency(self):
        f = self.f
        goal = self.call("goal_create", self.args("scheduled"))
        gid = goal["id"]
        runner = f.base / "runner"
        runner.write_text('#!/usr/bin/python3\nprint("{}")\n')
        runner.chmod(0o700)
        f.cli("goal", "schedule", "create", gid, "--at", str(int(time.time()) + 600),
              "--runner", str(runner), "--confirm-schedule")
        cancelled = self.call("goal_cancel", dict(goal_id=gid, revision=goal["revision"]))
        self.newer(cancelled, 1)
        self.assertEqual(json.loads(self.cleanup().stdout)["archived"], 2)
        self.assertIn(gid, self.registry()["goals"])
        status, _, body = f.request(f.admin, "GET", "/api/dashboard/goals", **f.pair())
        self.assertEqual(status, 200)
        self.assertEqual(json.loads(body)["retention"], dict(capacity=128, keep=8, used=9, terminal=9))
        self.assertNotIn("retention", self.call("goal_list", {}, other=True))

    def test_handoff_and_archive_conflict(self):
        old = self.seed()
        capsule = self.f.cli("goal", "handoff", old["id"], "--client", "primary")
        args = [product.BIN, "goal", "handoff", "import", "--config", self.f.config,
                "--client", "primary", "--confirm-import"]
        def submit():
            return json.loads(subprocess.check_output(args, input=capsule, text=True, timeout=10))
        child = submit()
        self.assertEqual(child["handoff_from"]["goal_id"], old["id"])
        self.assertNotIn(old["id"], self.registry()["goals"])
        self.assertEqual(submit()["id"], child["id"])
        self.assertEqual(len(self.registry()["goals"]), 9)

    def test_archive_conflict_fails_closed(self):
        old = self.seed()
        before = self.path.read_bytes()
        archive = self.path.parent / ("archive-" + old["id"] + ".json")
        archive.write_bytes(b"{}")
        archive.chmod(0o600)
        self.assertNotEqual(self.cleanup().returncode, 0)
        self.assertEqual(self.path.read_bytes(), before)
        self.assertEqual(archive.read_bytes(), b"{}")

    def newer(self, goal, start):
        data = self.registry()
        for i in range(start, start + 10):
            key = f"{i:032x}"
            data["goals"][key] = dict(data["goals"][goal["id"]], id=key,
                review=None, require_review=False, execution={}, state="cancelled", jobs=[], job_receipts={},
                updated_at=goal["updated_at"] + i, completed_at=goal["updated_at"] + i)
        self.path.write_text(json.dumps(data, sort_keys=True, separators=(",", ":")))

    def test_stop_survives_unrelated_archive_conflict(self):
        active = self.call("goal_create", self.args("active"))
        old = self.cancel("stale")
        self.newer(old, 1)
        conflict = self.path.parent / ("archive-" + old["id"] + ".json")
        conflict.write_bytes(b"{}")
        conflict.chmod(0o600)
        self.assertNotEqual(self.cleanup().returncode, 0)
        for tool, rev, state in [("goal_pause", 1, "paused"), ("goal_cancel", 2, "cancelled")]:
            result = self.call(tool, dict(goal_id=active["id"], revision=rev))
            self.assertEqual(result["state"], state)
            self.assertEqual(self.registry()["goals"][active["id"]]["state"], state)
            self.assertIn(old["id"], self.registry()["goals"])
        self.assertEqual(conflict.read_bytes(), b"{}")

    @unittest.skipUnless(os.getenv("VEYL_GOAL_CRASH_TEST") == "1", "requires hooks")
    def test_real_linked_pin_after_cancel_crash(self):
        g = self.call("goal_create", self.args("linked"))
        gid = g["id"]
        job = self.call("task_run", dict(argv=["/usr/bin/sleep", "2"], request_id="sleep",
            wait_seconds=0, timeout_seconds=10))["job_id"]
        receipt = self.f.base / "jobs" / job / "receipt.json"
        linked = self.call("goal_update", dict(goal_id=gid, revision=1, jobs=[job]))
        self.assertEqual(json.loads(receipt.read_bytes())["linked_goals"], [gid])
        self.call("job_wait", dict(job_id=job, timeout_seconds=5))
        result = subprocess.run([product.BIN, "goal", "cancel", gid, str(linked["revision"]),
            "--config", self.f.config], capture_output=True, timeout=15,
            env=dict(os.environ, VEYL_TEST_GOAL_CRASH="published"))
        self.assertEqual(result.returncode, -signal.SIGKILL, result.stderr)
        self.assertEqual(json.loads(receipt.read_bytes())["linked_goals"], [gid])
        goal = self.registry()["goals"][gid]
        self.assertEqual(goal["state"], "cancelled")
        self.newer(goal, 1)
        clean = self.cleanup()
        self.assertEqual(clean.returncode, 0, clean.stderr)
        self.assertNotIn(gid, self.registry()["goals"])
        self.assertNotIn("linked_goals", json.loads(receipt.read_bytes()))
        self.assertEqual(self.call("goal_get", dict(goal_id=gid))["jobs"], [job])

    def test_admission_reclaims_last_terminal(self):
        self.seed(False)
        data = self.registry()["goals"]
        old = next(iter(data))
        self.call("goal_cancel", dict(goal_id=old, revision=data.pop(old)["revision"]))
        fresh = self.call("goal_create", self.args("last"))
        after = self.registry()["goals"]
        self.assertEqual(len(after), 128)
        self.assertNotIn(old, after)
        after.pop(fresh["id"])
        self.assertEqual(data, after)

    def test_completed_cycles(self):
        for i in range(15):
            args = self.args(str(i))
            args["acceptance_criteria"][0]["evidence"] = "verified"
            args["roadmap"] = [dict(id="test", description="test", completed=True)]
            g = self.call("goal_create", args)
            self.call("goal_complete", dict(goal_id=g["id"], revision=g["revision"]))
            self.assertIn(g["id"], self.registry()["goals"])
        self.assertEqual(len(self.registry()["goals"]), 8)

    @unittest.skipUnless(os.getenv("VEYL_GOAL_CRASH_TEST") == "1", "requires hooks")
    def test_crash_then_retry(self):
        g = self.call("goal_create", self.args("retry"))
        gid = g["id"]
        failed = self.call("goal_update", dict(goal_id=gid, revision=1, state="failed"))
        self.newer(failed, 1)
        self.assertEqual(self.cleanup("archive").returncode, -signal.SIGKILL)
        previous = (self.path.parent / f"archive-{gid}.json").read_bytes()
        runner = self.f.base / "runner"
        runner.write_text('#!/usr/bin/python3\nprint(\'{"progress":"ok"}\')\n')
        runner.chmod(0o700)
        self.f.cli("goal", "retry", gid, "--runner", str(runner), "--confirm-runner", "--iterations", "1")
        current = self.call("goal_get", dict(goal_id=gid))
        cancelled = self.call("goal_cancel", dict(goal_id=gid, revision=current["revision"]))
        self.newer(cancelled, 11)
        result = self.cleanup()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.path.parent / f"archive-{gid}-r2.json").read_bytes(), previous)
        self.assertNotIn(gid, self.registry()["goals"])
        self.assertEqual(self.call("goal_create", self.args("retry"))["state"], "cancelled")
        self.call("goal_create", self.args("recovered"))

    @unittest.skipUnless(os.getenv("VEYL_GOAL_CRASH_TEST") == "1", "requires hooks")
    def test_review_pin_before_archival(self):
        f = self.f
        f.stop(self.gateway)
        # Preserve the already approved primary mode instead of rewriting its grant.
        config = json.loads(f.config.read_text())
        config["clients"][1]["tools"] = ["review_run","job_wait","job_logs","job_status","list_jobs"]
        config["job_profiles"]["check"] = {
            "executable": "/usr/bin/cat", "args": ["expected.txt"], "timeout_seconds": 4}
        f.config.write_text(json.dumps(config))
        (f.workspace / "expected.txt").write_text("fixture verified\n")
        subprocess.run(["git", "init", "-q", str(f.workspace)], check=True, timeout=5)
        subprocess.run(["git", "-C", str(f.workspace), "add", "expected.txt"], check=True, timeout=5)
        subprocess.run(["git", "-C", str(f.workspace), "-c", "user.name=Fixture",
                        "-c", "user.email=fixture@example.invalid", "commit", "-qm", "fixture"],
                       check=True, timeout=5)
        self.gateway = f.start()
        self.session = f.connect()
        self.other = f.connect(product.OTHER_TOKEN)
        goal = self.call("goal_create", {"request_id": "evidence-gate", "description": "Verified goal",
            "require_review": True, "acceptance_criteria": [{"description": "Check fixture", "evidence": "reported"}],
            "roadmap": [{"id": "check", "description": "Check fixture", "completed": True}]})
        gid = goal["id"]
        gid = goal["id"]
        digest = hashlib.sha256(b"fixture verified\n").hexdigest()
        plan = json.loads(f.cli("goal", "review", "prepare", gid, "1", "secondary", "check",
                                digest, "--confirm-review"))
        job = self.call("review_run", dict(goal_id=gid, request_id=plan["review"]["request_id"]), other=True)
        self.call("job_wait", dict(job_id=job["job_id"], timeout_seconds=5), other=True)
        rev = self.call("goal_get", dict(goal_id=gid))["revision"]
        result = subprocess.run([product.BIN, "goal", "review", "accept", gid, str(rev),
            "--confirm-review", "--config", f.config], capture_output=True, timeout=15,
            env=dict(os.environ, VEYL_TEST_SCOPED_PIN_CRASH="review"))
        self.assertEqual(result.returncode, -signal.SIGKILL, result.stderr)
        receipt = f.base / "jobs" / job["job_id"] / "receipt.json"
        self.assertTrue(json.loads(receipt.read_bytes())["goal_pending"])
        completed = self.call("goal_get", dict(goal_id=gid))
        self.newer(completed, 1)
        result = self.cleanup()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn(gid, self.registry()["goals"])
        f.stop(self.gateway)
        self.gateway = f.start()
        self.session = f.connect()
        self.assertNotIn("goal_pending", json.loads(receipt.read_bytes()))
        self.assertEqual(self.call("goal_get", dict(goal_id=gid))["review"], completed["review"])

    def test_active_full(self):
        self.seed(False)
        before = self.path.read_bytes()
        audit = self.f.audit.read_bytes()
        result = subprocess.run([product.BIN, "goal", "create", "No slot", "--criterion", "Check",
            "--client", "primary", "--config", self.f.config], capture_output=True, timeout=15)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"Goal storage is full", result.stderr)
        self.assertNotIn(b"requires verification", result.stderr)
        self.assertEqual(self.f.audit.read_bytes(), audit)
        self.call("goal_create", self.args("no-space"), fail=True)
        self.assertEqual(self.cleanup().returncode, 0)
        self.assertEqual(self.path.read_bytes(), before)

    def test_concurrent_and_cycles(self):
        self.seed()
        with concurrent.futures.ThreadPoolExecutor(3) as pool:
            results = list(pool.map(lambda _: self.cleanup(), range(3)))
        self.assertTrue(any(r.returncode == 0 for r in results))
        self.assertEqual(len(self.registry()["goals"]), 8)
        for i in range(16):
            self.cancel(str(i))
            self.assertEqual(len(self.registry()["goals"]), 8)
        before = self.path.read_bytes()
        self.assertEqual(self.cleanup().returncode, 0)
        self.assertEqual(self.path.read_bytes(), before)

    @unittest.skipUnless(os.getenv("VEYL_GOAL_CRASH_TEST") == "1", "requires hooks")
    def test_crash(self):
        old = self.seed()
        for stage in ("archive", "staged", "published"):
            result = self.cleanup(stage)
            self.assertEqual(result.returncode, -signal.SIGKILL, result.stderr)
            self.assertEqual(len(self.registry()["goals"]), 8 if stage == "published" else 128)
        self.assertEqual(self.cleanup().returncode, 0)
        self.assertEqual(self.call("goal_create", self.args("original"))["id"], old["id"])


if __name__ == "__main__":
    unittest.main()
