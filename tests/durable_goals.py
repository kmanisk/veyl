#!/usr/bin/env python3
"""Durable goals exercise real MCP permissions, restart, and operator routes."""

import base64
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import time
import unittest

import product_features as product


class DurableGoals(unittest.TestCase):
    def setUp(self):
        self.f = f = product.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc.update(policy_version=4, job_state_dir=str(f.base / "jobs"), job_profiles={
            "health": {"executable": "/usr/bin/true", "args": [], "timeout_seconds": 4},
        })
        tools = ["goal_" + name for name in ("create", "get", "list", "update", "checkpoint",
                                              "next", "pause", "resume", "complete", "cancel")]
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False, tools=tools)
        f.write_config()
        subprocess.run([product.BIN, "mode", "yolo", "primary", "--confirm-native", "--config", f.config],
                       capture_output=True, check=True, timeout=5)
        self.gateway = f.start()
        self.session = f.connect()
        self.other = f.connect(product.OTHER_TOKEN)

    def call(self, name, args, *, other=False, fail=False):
        result = self.f.call(name, args, self.other if other else self.session,
                             product.OTHER_TOKEN if other else product.TOKEN)
        self.assertEqual(result["isError"], fail, result)
        return result if fail else json.loads(result["content"][0]["text"])

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_http_pause_fences_local_runner_dispatch(self):
        f = self.f
        adapter = f.base / "fence-adapter"
        adapter.write_text("#!/usr/bin/python3\nfrom pathlib import Path\nPath('unexpected-launch').touch()\nprint('{\"progress\":\"ran\"}')\n")
        adapter.chmod(0o700)
        source = self.call("goal_create", {"request_id": "http-fence",
            "description": "HTTP pause competes with local dispatch",
            "acceptance_criteria": [{"description": "No post-pause launch"}]})
        args = [product.BIN, "goal", "run", source["id"], "--runner", adapter,
                "--confirm-runner", "--config", f.config]
        env = dict(os.environ, HOME=str(f.base),
                   XDG_RUNTIME_DIR=str(f.base / "no-manager"),
                   VEYL_TEST_CONTINUATION_STOP="claimed")
        process = subprocess.Popen(args, env=env, stdout=subprocess.PIPE,
                                   stderr=subprocess.PIPE, text=True)
        try:
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline and process.poll() is None:
                status = Path(f"/proc/{process.pid}/status")
                if status.exists() and "\nState:\tT" in status.read_text():
                    break
                time.sleep(.02)
            else:
                self.fail("Expected stopped controller")
            current = self.call("goal_get", {"goal_id": source["id"]})
            self.assertEqual(current["execution"]["active"]["continuation"]["phase"], "claimed")
            request = {"goal_id": source["id"], "revision": current["revision"]}
            self.call("goal_pause", request, other=True, fail=True)
            self.assertEqual(self.call("goal_pause", request)["state"], "paused")
            process.send_signal(signal.SIGCONT)
            _, error = process.communicate(timeout=5)
            self.assertNotEqual(process.returncode, 0)
            self.assertIn("fence", error.lower())
            result = subprocess.run(args, env=dict(env, VEYL_TEST_CONTINUATION_STOP=""),
                                    text=True, capture_output=True, timeout=8, check=True)
            final = json.loads(result.stdout)
            self.assertEqual(final["state"], "paused")
            self.assertEqual(final["jobs"], [])
            self.assertFalse((f.workspace / "unexpected-launch").exists())
        finally:
            if process.poll() is None:
                process.kill()
            process.communicate(timeout=5)

    def test_opt_in_head_tail_preserves_prefix_cursors(self):
        args = {"argv": ["/usr/bin/python3", "-c",
                         "import os; os.write(1, bytes(range(20))); os.write(2, b'abc')"],
                "head_tail": True, "max_output_bytes": 10, "wait_seconds": 0,
                "request_id": "bounded-tail"}
        job = self.call("task_run", args)["job_id"]
        self.call("job_wait", {"job_id": job, "timeout_seconds": 5})
        head = self.call("job_logs", {"job_id": job, "encoding": "base64", "stdout_offset": 0,
                                    "stderr_offset": 0, "max_bytes": 20})
        self.assertEqual(base64.b64decode(head["stdout_base64"]), bytes(range(5)))
        self.assertEqual(head["next_stdout_offset"], 5)
        self.assertEqual(base64.b64decode(head["stderr_base64"]), b"abc")
        tail = self.call("job_logs", {"job_id": job, "tail": True, "encoding": "base64"})
        self.assertEqual(base64.b64decode(tail["stdout_base64"]), bytes(range(15, 20)))
        self.assertEqual(tail["stdout_omitted_bytes"], 10)
        self.assertEqual(tail["stdout_observed_bytes"], 20)
        self.assertEqual(tail["stdout_source_offset"], 15)
        self.assertEqual(tail["stderr_omitted_bytes"], 0)
        self.assertEqual(tail["stderr_base64"], "")
        self.assertEqual(self.call("task_run", args)["job_id"], job)
        self.call("task_run", dict(args, head_tail=False), fail=True)
        self.call("job_logs", {"job_id": job, "tail": True, "offset": 1}, fail=True)
        self.call("job_logs", {"job_id": job, "tail": True}, other=True, fail=True)
        legacy = self.call("task_run", dict(args, head_tail=False, request_id="prefix-only"))["job_id"]
        self.call("job_wait", {"job_id": legacy, "timeout_seconds": 5})
        prefix = self.call("job_logs", {"job_id": legacy, "encoding": "base64", "max_bytes": 20})
        self.assertEqual(base64.b64decode(prefix["stdout_base64"]), bytes(range(10)))
        self.call("job_logs", {"job_id": legacy, "tail": True}, fail=True)

    def test_independent_review_requires_signed_check_and_operator(self):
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
        request = {"goal_id": gid, "revision": goal["revision"]}
        self.call("goal_complete", request, fail=True)
        digest = hashlib.sha256(b"fixture verified\n").hexdigest()
        def review(*args, success=True):
            result = subprocess.run([product.BIN, "goal", "review", *map(str,args),
                                     "--config", f.config], capture_output=True, text=True, timeout=15)
            self.assertEqual(result.returncode == 0, success, result.stderr)
            return json.loads(result.stdout) if success else result
        review("prepare", gid, goal["revision"], "secondary", "check", digest, success=False)
        review("prepare", gid, goal["revision"], "primary", "check", digest, "--confirm-review", success=False)
        wrong = review("prepare", gid, goal["revision"], "secondary", "check", "0"*64, "--confirm-review")
        wrong_job = self.call("review_run", {"goal_id":gid,"request_id":wrong["review"]["request_id"]}, other=True)
        self.call("job_wait", {"job_id":wrong_job["job_id"],"timeout_seconds":5}, other=True)
        wrong_rev=self.call("goal_get",{"goal_id":gid})["revision"]
        review("accept", gid, wrong_rev, "--confirm-review", success=False)
        plan = review("prepare", gid, wrong_rev, "secondary", "check", digest, "--confirm-review")
        self.assertEqual(plan["state"], "paused")
        rev = plan["revision"]
        review("accept", gid, rev, "--confirm-review", success=False)
        self.call("goal_complete", {"goal_id": gid, "revision": rev}, fail=True)
        self.call("job_start", {"profile":"check","request_id":plan["review"]["request_id"]},other=True,fail=True)
        # Change the source after preparation; the job must still see the
        # original committed bytes in its private read-only snapshot.
        (f.workspace/"expected.txt").write_text("changed after preparation\n")
        job = self.call("review_run", {"goal_id":gid, "request_id": plan["review"]["request_id"]}, other=True)
        self.assertEqual(self.call("review_run",{"goal_id":gid,"request_id":plan["review"]["request_id"]},other=True)["job_id"],job["job_id"])
        self.call("job_wait", {"job_id": job["job_id"], "timeout_seconds": 5}, other=True)
        self.assertEqual(self.call("job_logs",{"job_id":job["job_id"]},other=True)["stdout"],"fixture verified\n")
        (f.workspace/"expected.txt").write_text("fixture verified\n")
        rev=self.call("goal_get",{"goal_id":gid})["revision"]
        review("accept", gid, rev - 1, "--confirm-review", success=False)
        (f.workspace / "untracked.txt").write_text("dirty")
        review("accept", gid, rev, "--confirm-review", success=False)
        (f.workspace / "untracked.txt").unlink()
        log = Path(config["job_state_dir"]) / job["job_id"] / "stdout.log"
        original = log.read_bytes()
        log.write_bytes(b"forged")
        review("accept", gid, rev, "--confirm-review", success=False)
        log.write_bytes(original)
        review("accept", gid, rev, success=False)
        final = review("accept", gid, rev, "--confirm-review")
        self.assertEqual(final["state"], "completed")
        self.assertEqual(final["review"]["proof"]["job_id"], job["job_id"])
        self.assertEqual(len(final["review"]["proof"]["receipt_sha256"]), 64)

    def test_bounded_worker_inbox_and_read_batch(self):
        f = self.f
        f.stop(self.gateway)
        config = json.loads(f.config.read_text())
        secondary = config["clients"][1]
        secondary["tools"].extend(["worker_inbox", "batch_read", "read_file"])
        f.config.write_text(json.dumps(config))
        (f.workspace / "worker.txt").write_text("worker fixture")
        self.gateway = f.start()
        self.session = f.connect()
        self.other = f.connect(product.OTHER_TOKEN)
        goal = self.call("goal_create", {"request_id":"worker-inbox", "description":"Delegate context",
            "acceptance_criteria":[{"description":"Review","evidence":"reported"}]})
        gid = goal["id"]
        def offer(worker, revision, *, confirm=True, success=True):
            args = [product.BIN, "goal", "worker", "offer", gid, str(revision), worker, "Check worker fixture"]
            if confirm:
                args.append("--confirm-offer")
            result = subprocess.run([*args,"--config",f.config],capture_output=True,text=True,timeout=5)
            self.assertEqual(result.returncode == 0, success, result.stderr)
            return json.loads(result.stdout) if success else result
        offer("secondary", goal["revision"], confirm=False, success=False)
        offer("primary", goal["revision"], success=False)
        self.assertEqual(self.call("worker_inbox", {"action":"discover"}, other=True)["entries"],[])
        self.assertEqual(self.call("worker_inbox", {"action":"next"}, other=True)["status"],"empty")
        self.call("worker_inbox", {"action":"discover"}, fail=True)
        first = offer("secondary", goal["revision"])
        offered=self.call("goal_get", {"goal_id":gid})
        entries=self.call("worker_inbox", {"action":"discover"}, other=True)
        self.assertEqual(entries["entries"],[{"goal_id":gid,"sequence":first["sequence"],"phase":"offered","has_profile":False}])
        self.assertFalse(entries["more"])
        self.assertEqual(self.call("goal_get", {"goal_id":gid}),offered)
        self.call("worker_inbox", {"action":"next","goal_id":gid}, other=True, fail=True)
        offer("secondary", first["revision"], success=False)
        poll = {"action":"poll","goal_id":gid,"sequence":first["sequence"]}
        self.call("worker_inbox", poll, fail=True)
        self.call("worker_inbox", dict(poll, sequence=999), other=True, fail=True)
        self.call("worker_inbox", dict(poll, action="ack", claim="0"*32, result="guess"), other=True, fail=True)
        claim = self.call("worker_inbox", {"action":"next"}, other=True)
        self.assertEqual(claim["phase"], "claimed")
        self.assertEqual(claim["goal_id"],gid)
        self.assertEqual(claim["sequence"],first["sequence"])
        self.assertEqual(self.call("worker_inbox", {"action":"next"}, other=True),claim)
        self.assertEqual(self.call("worker_inbox", poll, other=True),claim)
        f.stop(self.gateway)
        self.gateway = f.start()
        self.session = f.connect()
        self.other = f.connect(product.OTHER_TOKEN)
        self.assertEqual(self.call("worker_inbox", poll, other=True), claim)
        self.assertEqual(self.call("worker_inbox", {"action":"next"}, other=True),claim)
        current = self.call("goal_get", {"goal_id":gid})
        self.call("goal_complete", {"goal_id":gid,"revision":current["revision"]}, fail=True)
        ack = dict(poll, action="ack", claim=claim["claim"], result="reviewed context")
        self.assertEqual(self.call("worker_inbox", ack, other=True)["phase"], "acknowledged")
        self.call("worker_inbox", ack, other=True)
        self.call("worker_inbox", dict(ack, result="changed"), other=True, fail=True)
        self.assertEqual(self.call("worker_inbox", {"action":"next"}, other=True)["status"],"empty")
        current = self.call("goal_get", {"goal_id":gid})
        second = offer("secondary", current["revision"])
        self.assertGreater(second["sequence"], first["sequence"])
        self.call("worker_inbox", dict(ack,sequence=second["sequence"]), other=True, fail=True)
        second_poll = dict(poll, sequence=second["sequence"])
        self.call("worker_inbox", second_poll, other=True)
        current = self.call("goal_get", {"goal_id":gid})
        self.call("goal_pause", {"goal_id":gid,"revision":current["revision"]})
        self.call("worker_inbox", second_poll, other=True, fail=True)
        self.assertEqual(self.call("worker_inbox", {"action":"discover"}, other=True)["entries"],[])
        self.assertEqual(self.call("worker_inbox", {"action":"next"}, other=True)["status"],"empty")
        # A batch grant never grants the individual read operation.
        calls = [{"name":"read_file","arguments":{"path":"worker.txt"}}]
        self.call("batch_read", {"calls":calls}, fail=True)
        batch = self.call("batch_read", {"calls":calls * 2}, other=True)
        self.assertEqual(batch["returned"], 2)
        self.assertEqual(batch["results"][0]["result"]["content"][0]["text"], "worker fixture")
        denied = self.call("batch_read", {"calls":[*calls,{"name":"goal_get","arguments":{"goal_id":gid}}]},
                           other=True, fail=True)
        self.assertEqual(json.loads(denied["content"][0]["text"])["stop_reason"], "child_error")
        self.call("batch_read", {"calls":[{"name":"task_run","arguments":{"argv":["/usr/bin/true"]}}]},
                  other=True, fail=True)
        self.call("batch_read", {"calls":[{"name":"batch_read","arguments":{"calls":calls}}]},
                  other=True, fail=True)
        self.call("batch_read", {"calls":calls * 9}, other=True, fail=True)
        self.call("goal_resume", {"goal_id":gid,"revision":self.call("goal_get",{"goal_id":gid})["revision"]})
        third = offer("secondary", self.call("goal_get",{"goal_id":gid})["revision"])
        third_poll = dict(poll, sequence=third["sequence"])
        self.call("worker_inbox", third_poll, other=True)
        f.stop(self.gateway)
        config = json.loads(f.config.read_text())
        rotated = "bc" * 32
        config["clients"][1]["token_sha256"] = hashlib.sha256(rotated.encode()).hexdigest()
        config["clients"][1]["tools"].remove("read_file")
        f.config.write_text(json.dumps(config))
        self.gateway = f.start()
        self.session = f.connect()
        rotated_session = f.connect(rotated)
        denied = f.call("worker_inbox", third_poll, rotated_session, rotated)
        self.assertTrue(denied["isError"])
        denied = f.call("batch_read", {"calls":calls}, rotated_session, rotated)
        self.assertTrue(denied["isError"])
        self.assertEqual(json.loads(denied["content"][0]["text"])["stop_reason"], "child_error")

    def test_goal_progress_and_cross_session_handoff(self):
        f = self.f
        create = {"request_id": "prepare", "description": "Verify durable goals",
                  "acceptance_criteria": [{"description": "Observe job output"}],
                  "roadmap": [{"id": "verify", "description": "Verify",
                               "subtasks": [{"id": "build", "description": "Run command"}]}]}
        first = self.call("goal_create", create)
        gid = {"goal_id": first["id"]}
        self.assertEqual(self.call("goal_create", create)["id"], first["id"])
        self.call("goal_create", dict(create, description="Different"), fail=True)
        self.call("goal_get", gid, other=True, fail=True)
        self.assertEqual(self.call("goal_list", {}, other=True)["goals"], [])
        self.assertEqual(self.call("goal_next", gid)["task"]["id"], "build")
        self.call("goal_complete", dict(gid, revision=1), fail=True)
        self.call("goal_update", dict(gid, revision=1, jobs=["a" * 32]), fail=True)
        job = self.call("exec_command", {"command": "printf verified", "timeout_seconds": 5})
        second = self.call("goal_update", dict(gid, revision=1, state="running", active_task="build",
                                               jobs=[job["job_id"]], decisions=["Reuse runner"]))
        self.call("goal_update", dict(gid, revision=1, progress="stale"), fail=True)
        handoff = {"completed_work": "Command ran", "outstanding_work": "Record evidence",
                   "test_results": "Exit 0", "next_action": "Read linked job logs", "jobs": [job["job_id"]]}
        third = self.call("goal_checkpoint", dict(gid, revision=second["revision"], handoff=handoff))
        headers = f.pair()
        status, _, body = f.request(f.admin, "GET", "/api/dashboard/goals?" +
                                    f"goal_id={first['id']}&job_id={job['job_id']}", **headers)
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body)["stdout"], "verified")
        status, _, body = f.request(f.admin, "POST", "/api/dashboard/goals",
                                    dict(gid, action="pause", revision=third["revision"]), **headers)
        self.assertEqual(status, 200, body)
        self.assertIsNone(self.call("goal_next", gid)["task"])
        f.stop(self.gateway)
        self.gateway = f.start()
        self.session = f.connect()
        next_step = self.call("goal_next", gid)
        self.assertEqual(next_step["checkpoint"]["handoff"], dict(handoff, files=[], commits=[]))
        self.assertEqual(next_step["state"], "paused")
        resumed = self.call("goal_resume", dict(gid, revision=next_step["revision"]))
        complete = self.call("goal_update", dict(gid, revision=resumed["revision"], active_task="",
            roadmap=[{"id": "verify", "description": "Verify", "completed": True}],
            acceptance_criteria=[{"description": "Observe job output", "evidence": "Job exit 0 and stdout verified"}]))
        final = self.call("goal_complete", dict(gid, revision=complete["revision"]))
        self.assertEqual(final["state"], "completed")
        self.assertIsNotNone(final["completed_at"])
        token = f.cli("dashboard", "pair")
        monitor = subprocess.run([product.BIN, "monitor", "--listen", f"127.0.0.1:{f.admin}",
                                  "--view", "goals"], input=token, capture_output=True, text=True, timeout=8)
        self.assertEqual(monitor.returncode, 0, monitor.stderr)
        self.assertIn(first["id"], monitor.stdout)
        cli = json.loads(f.cli("goal", "get", first["id"]))
        self.assertEqual(cli["revision"], final["revision"])

    def test_completed_active_task_clears_implicitly(self):
        goal = self.call("goal_create", {"request_id":"completion-pointer",
            "description":"Active task completion", "acceptance_criteria":[{"description":"Verify"}],
            "roadmap":[{"id":"parent","description":"Parent",
                        "subtasks":[{"id":"child","description":"Child"}]}]})
        gid = {"goal_id":goal["id"]}
        active = self.call("goal_update", dict(gid, revision=1, state="running", active_task="child"))
        finished = [{"id":"parent","description":"Parent","completed":True,
                     "subtasks":[{"id":"child","description":"Child","completed":True}]}]
        self.call("goal_update", dict(gid, revision=active["revision"], roadmap=finished,
                                      active_task="child"), fail=True)
        changed = self.call("goal_update", dict(gid, revision=active["revision"], roadmap=finished,
             acceptance_criteria=[{"description":"Verify","evidence":"Fixture completion"}]))
        self.assertIsNone(changed["active_task"])
        final = self.call("goal_complete", dict(gid, revision=changed["revision"]))
        self.assertEqual(final["state"], "completed")

    def test_provider_neutral_handoff_snapshot(self):
        f = self.f
        created = self.call("goal_create", {
            "request_id": "portable-handoff", "description": "Continue after context rotation",
            "acceptance_criteria": [{"description": "Verify the original task"}],
            "roadmap": [{"id": "verify", "description": "Verify"}]})
        gid = created["id"]
        def export(*args, ok=True):
            p = subprocess.run([product.BIN, "goal", "handoff", gid, "--config", f.config, *args],
                               capture_output=True, text=True, timeout=5)
            self.assertEqual(p.returncode == 0, ok, p.stderr)
            return json.loads(p.stdout) if ok else p.stderr
        first = export("--client", "primary")
        self.assertEqual(first["schema"], "veyl-goal-handoff-v1")
        self.assertTrue(first["context_only"])
        self.assertEqual(first["revision"], 1)
        self.assertEqual(first["objective"], created["description"])
        self.assertEqual(first["acceptance_criteria"], created["acceptance_criteria"])
        self.assertEqual(export("--expect", first["snapshot_sha256"]), first)
        export("--expect", "f" * 64, ok=False)
        self.assertIn("Goal unavailable", export("--client", "secondary", ok=False))
        export("--client", "unknown", ok=False)
        saved = self.call("goal_checkpoint", {"goal_id": gid, "revision": 1,
            "handoff": {"completed_work": "Recorded objective", "outstanding_work": "Verify",
                        "test_results": "Not run", "next_action": "Run fixture"}})
        self.assertIn("stale", export("--expect", first["snapshot_sha256"], ok=False))
        latest = export()
        self.assertEqual(latest["revision"], saved["revision"])
        self.assertEqual(latest["latest_checkpoint"]["handoff"]["next_action"], "Run fixture")
        self.assertNotEqual(latest["snapshot_sha256"], first["snapshot_sha256"])
        f.stop(self.gateway)
        self.gateway = f.start()
        self.session = f.connect()
        self.assertEqual(export("--expect", latest["snapshot_sha256"]), latest)
        self.assertEqual(self.call("goal_get", {"goal_id": gid})["revision"], saved["revision"])

    def test_handoff_import_is_linked_pending_and_idempotent(self):
        f = self.f
        original = self.call("goal_create", {
            "request_id": "handoff-import-source",
            "description": "Continue verified project context",
            "acceptance_criteria": [{"description": "Review actual evidence", "evidence": "reported"}],
            "roadmap": [{"id": "review", "description": "Review", "completed": True}]})
        capsule = f.cli("goal", "handoff", original["id"], "--client", "primary")
        def import_capsule(raw, *flags, ok=True):
            result = subprocess.run(
                [product.BIN, "goal", "handoff", "import", "--config", f.config, *flags],
                input=raw, text=True, capture_output=True, timeout=5)
            self.assertEqual(result.returncode == 0, ok, result.stderr)
            return json.loads(result.stdout) if ok else result.stderr
        flags = ("--client", "primary", "--confirm-import")
        import_capsule(capsule, "--client", "primary", ok=False)
        import_capsule(capsule, "--client", "secondary", "--confirm-import", ok=False)
        import_capsule(capsule[:-8], *flags, ok=False)
        import_capsule(" " * 53000, *flags, ok=False)
        changed = json.loads(capsule)
        changed["objective"] = "Tampered"
        import_capsule(json.dumps(changed), *flags, ok=False)
        duplicate = '{"objective":"shadowed",' + capsule.lstrip()[1:]
        import_capsule(duplicate, *flags, ok=False)
        changed = json.loads(capsule)
        changed["unexpected"] = True
        import_capsule(json.dumps(changed), *flags, ok=False)
        self.assertEqual(self.call("goal_get", {"goal_id": original["id"]}), original)
        imported = import_capsule(capsule, *flags)
        self.assertNotEqual(imported["id"], original["id"])
        self.assertEqual(imported["revision"], 1)
        self.assertEqual(imported["state"], "pending")
        self.assertEqual(imported["handoff_from"]["goal_id"], original["id"])
        self.assertEqual(imported["handoff_from"]["revision"], original["revision"])
        self.assertEqual(imported["handoff_from"]["snapshot_sha256"], json.loads(capsule)["snapshot_sha256"])
        self.assertIsNone(imported["acceptance_criteria"][0]["evidence"])
        self.assertFalse(imported["roadmap"][0]["completed"])
        self.assertEqual(imported["jobs"], [])
        self.assertEqual(imported["evidence"], [])
        self.assertEqual(import_capsule(capsule, *flags), imported)
        self.assertEqual(self.call("goal_get", {"goal_id": original["id"]}), original)
        self.call("goal_get", {"goal_id": imported["id"]}, other=True, fail=True)
        self.call("goal_complete", {"goal_id": imported["id"], "revision": 1}, fail=True)
        f.stop(self.gateway)
        self.gateway = f.start()
        self.session = f.connect()
        self.assertEqual(import_capsule(capsule, *flags), imported)
        self.call("goal_update", {"goal_id": original["id"], "revision": original["revision"],
                                  "progress": "Source advanced"})
        import_capsule(capsule, *flags, ok=False)

    @unittest.skipUnless(os.environ.get("VEYL_GOAL_CRASH_TEST") == "1",
                         "requires a dedicated test-hooks build")
    def test_handoff_import_crash_atomicity(self):
        f = self.f
        for stage, committed in (("staged", False), ("published", True)):
            with self.subTest(stage=stage):
                source = self.call("goal_create", {
                    "request_id": "handoff-crash-" + stage,
                    "description": "Preserve source during handoff crash",
                    "acceptance_criteria": [{"description": "Verify atomicity"}]})
                capsule = f.cli("goal", "handoff", source["id"], "--client", "primary")
                args = [product.BIN, "goal", "handoff", "import", "--config", f.config,
                        "--client", "primary", "--confirm-import"]
                interrupted = subprocess.run(args, input=capsule, text=True, capture_output=True,
                    timeout=5, env=dict(os.environ, VEYL_TEST_GOAL_CRASH=stage))
                self.assertEqual(interrupted.returncode, -9, interrupted.stderr)
                self.assertEqual(self.call("goal_get", {"goal_id": source["id"]}), source)
                def children():
                    return [g for g in self.call("goal_list", {})["goals"]
                            if g["id"] != source["id"] and
                            self.call("goal_get", {"goal_id": g["id"]}).get(
                                "handoff_from", {}).get("goal_id") == source["id"]]
                self.assertEqual(len(children()), int(committed))
                recovered = subprocess.run(args, input=capsule, text=True, capture_output=True,
                                           timeout=5, check=True)
                self.assertEqual(len(children()), 1)
                self.assertEqual(children()[0]["id"], json.loads(recovered.stdout)["id"])
                self.assertEqual(self.call("goal_get", {"goal_id": source["id"]}), source)

    def test_handoff_expired_client_and_blocked_source(self):
        f = self.f
        source = self.call("goal_create", {
            "request_id": "expired-and-blocked",
            "description": "Recheck reported blockers",
            "acceptance_criteria": [{"description": "Verify"}]}, other=True)
        source = self.call("goal_update", {
            "goal_id": source["id"], "revision": source["revision"],
            "state": "blocked", "blockers": ["Old environment unavailable"]}, other=True)
        capsule = f.cli("goal", "handoff", source["id"], "--client", "secondary")
        args = [product.BIN, "goal", "handoff", "import", "--config", f.config,
                "--client", "secondary", "--confirm-import"]
        f.stop(self.gateway)
        config = json.loads(f.config.read_text())
        entry = next(c for c in config["clients"] if c["id"] == "secondary")
        expiry = entry["expires_at_unix_seconds"]
        entry["expires_at_unix_seconds"] = 1
        f.config.write_text(json.dumps(config))
        denied = subprocess.run([product.BIN, "goal", "handoff", source["id"],
            "--client", "secondary", "--config", f.config], capture_output=True, timeout=5)
        self.assertNotEqual(denied.returncode, 0)
        denied = subprocess.run(args, input=capsule, text=True, capture_output=True, timeout=5)
        self.assertNotEqual(denied.returncode, 0)
        entry["expires_at_unix_seconds"] = expiry
        f.config.write_text(json.dumps(config))
        imported = json.loads(subprocess.run(args, input=capsule, text=True,
            capture_output=True, timeout=5, check=True).stdout)
        self.assertEqual(imported["state"], "pending")
        self.assertEqual(imported["blockers"], [])
        self.assertEqual(json.loads(f.cli("goal", "get", source["id"])), source)
        resumed = json.loads(f.cli("goal", "resume", imported["id"], "--client", "secondary"))
        self.assertEqual(resumed["state"], "running")

    def test_corrupt_and_interrupted_storage(self):
        args = {"request_id": "corruption", "description": "Protect interrupted goal state",
                "acceptance_criteria": [{"description": "Check corruption detection"}]}
        goal = self.call("goal_create", args)
        path = self.f.config.parent / ("." + self.f.config.name + ".goals") / "goals.json"
        before = path.read_text()
        (path.parent / ".stage-interrupted").write_text("partial")
        self.assertEqual(self.call("goal_get", {"goal_id": goal["id"]})["revision"], 1)
        path.write_text('{"version":1,"version":1,"goals":{}}')
        self.call("goal_create", args, fail=True)
        self.assertIn('"version":1,"version":1', path.read_text())
        path.write_text(before)
        cancelled = self.call("goal_cancel", {"goal_id": goal["id"], "revision": 1})
        self.assertEqual(cancelled["state"], "cancelled")

    def test_long_native_job_survives_gateway_restart(self):
        args = {"command": "printf ready; sleep 900", "wait_seconds": 0, "request_id": "long-build"}
        started = self.call("task_run", args)
        jid = {"job_id": started["job_id"]}
        until = time.monotonic() + 6
        while "ready" not in self.call("job_logs", jid)["stdout"]:
            self.assertLess(time.monotonic(), until)
            time.sleep(.05)
        self.f.stop(self.gateway)
        self.gateway = self.f.start()
        self.session = self.f.connect()
        replay = self.call("task_run", args)
        self.assertEqual(replay["job_id"], started["job_id"])
        self.assertTrue(replay["idempotent_replay"])
        status = self.call("job_cancel", jid)
        self.assertEqual(status["state"], "canceled", status)


if __name__ == "__main__":
    unittest.main()
