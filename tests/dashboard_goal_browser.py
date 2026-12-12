#!/usr/bin/env python3
"""Local authenticated dashboard uses the actual Rust browser ledger."""
from concurrent.futures import ThreadPoolExecutor
import json
import hashlib
import http.client
import os
from pathlib import Path
import signal
import subprocess
import time
import unittest
import goal_browser_bridge as bridge


class DashboardBrowser(unittest.TestCase):
    def setUp(self):
        self.fixture = bridge.BrowserBridge()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.f = self.fixture.f.f
        self.goal = self.fixture.goal["id"]
        self.headers = self.f.pair()
        self.path = "/api/dashboard/goal-browser"

    def get(self, headers=None):
        return self.f.request(self.f.admin, "GET", self.path+"?goal_id="+self.goal,
                              **(self.headers if headers is None else headers))

    def post(self, action, headers=None, **values):
        return self.f.request(self.f.admin, "POST", self.path,
                              {"action":action,"goal_id":self.goal,**values},
                              **(self.headers if headers is None else headers))

    def schedule_cli(self, *args):
        return subprocess.check_output(
            [bridge.pf.BIN, "goal", "schedule", *args, "--config", self.f.config],
            env={**os.environ, "HOME": str(self.f.base)}, text=True, timeout=18)

    def test_local_operator_prepare_and_stop(self):
        self.assertEqual(self.get({})[0],401)
        self.assertEqual(json.loads(self.get()[2])["status"],"not_armed")
        args = dict(turns=2,seconds=600,compact_every=1,confirm=True)
        csrf = {k:v for k,v in self.headers.items() if k.lower()!="x-csrf-token"}
        self.assertEqual(self.post("prepare",headers=csrf,**args)[0],403)
        self.assertEqual(self.post("prepare",headers=dict(self.headers,Origin="https://invalid.example"),**args)[0],403)
        self.assertNotEqual(self.post("prepare",**dict(args,confirm=False))[0],200)
        self.assertNotEqual(self.post("prepare",**dict(args,turns=33))[0],200)
        self.assertNotEqual(self.post("prepare",**dict(args,config="/tmp/untrusted"))[0],200)
        self.assertNotEqual(self.post("launch",**args)[0],200)
        self.assertEqual(json.loads(self.get()[2])["status"],"not_armed")
        status,_,body=self.post("prepare",**args)
        self.assertEqual(status,200,body)
        prepared=json.loads(body)
        self.assertEqual(prepared["status"],"prepared")
        view=json.loads(self.get()[2])
        self.assertEqual(view["ticket"],prepared["ticket"])
        self.assertEqual(view["remaining"],2)
        self.assertNotIn("policy",view)
        self.assertNotIn("delivery",view)
        self.assertNotEqual(self.post("prepare",**args)[0],200)
        self.assertEqual(self.fixture.native("status",conversation=view["ticket"])["status"],"prepared")
        self.assertNotEqual(self.post("stop",confirm=False)[0],200)
        self.assertEqual(self.post("stop",confirm=True)[0],200)
        self.assertEqual(json.loads(self.get()[2])["status"],"stopped")
        self.assertEqual(self.fixture.native("launch",conversation=view["ticket"])["status"],"goal_not_actionable")

    def test_local_schedule_inspection_and_fenced_cancellation(self):
        path = "/api/dashboard/goal-schedule"
        query = f"{path}?goal_id={self.goal}"

        def inspect(headers=None):
            return self.f.request(self.f.admin, "GET", query,
                                  **(self.headers if headers is None else headers))

        def cancel(token, confirm=True, headers=None):
            return self.f.request(self.f.admin, "POST", path,
                                  {"action": "cancel", "goal_id": self.goal,
                                   "expected": token, "confirm": confirm},
                                  **(self.headers if headers is None else headers))

        self.assertEqual(inspect({})[0], 401)
        status, _, body = inspect()
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body), {"scheduled": False})
        runner = self.f.base / "scheduled-runner"
        runner.write_text("#!/bin/sh\nexit 0\n")
        runner.chmod(0o700)
        at = str(int(time.time()) + 120)
        self.schedule_cli("create", self.goal, "--runner", runner, "--at", at,
                          "--confirm-schedule")
        view = json.loads(inspect()[2])
        self.assertEqual((view["state"], view["at"]), ("pending", int(at)))
        self.assertNotIn(str(runner), str(view))
        self.assertNotIn("owner", view)
        self.assertEqual(cancel("0" * 64)[0], 409)
        self.assertEqual(cancel(view["token"], confirm=False)[0], 409)
        self.assertEqual(cancel(view["token"], headers={})[0], 403)
        self.assertEqual(cancel(view["token"], headers={"Origin": self.headers["Origin"]})[0], 401)
        no_csrf = {key: value for key, value in self.headers.items() if key.lower() != "x-csrf-token"}
        self.assertEqual(cancel(view["token"], headers=no_csrf)[0], 403)
        self.assertEqual(json.loads(inspect()[2])["state"], "pending")
        with ThreadPoolExecutor(max_workers=2) as pool:
            replies = list(pool.map(cancel, (view["token"], view["token"])))
        self.assertEqual(sorted(reply[0] for reply in replies), [200, 409], replies)
        stopped = next(reply for reply in replies if reply[0] == 200)
        self.assertEqual(stopped[0], 200, stopped[2])
        self.assertEqual(json.loads(stopped[2])["state"], "cancelled")
        self.assertEqual(cancel(view["token"])[0], 409)
        stored = json.loads(self.schedule_cli("get", self.goal))
        self.assertEqual(stored["state"], "cancelled")
        self.assertEqual(self.fixture.f.call("goal_get", {"goal_id": self.goal})["jobs"], [])

    def test_prior_occurrence_token_cannot_cancel_the_rearmed_series(self):
        path = "/api/dashboard/goal-schedule"
        query = f"{path}?goal_id={self.goal}"

        def inspect():
            status, _, body = self.f.request(self.f.admin, "GET", query, **self.headers)
            self.assertEqual(status, 200, body)
            return json.loads(body)

        def cancel(token):
            return self.f.request(self.f.admin, "POST", path,
                                  {"action": "cancel", "goal_id": self.goal,
                                   "expected": token, "confirm": True}, **self.headers)

        runner = self.f.base / "scheduled-adapter"
        runner.write_text("#!/bin/sh\nprintf '%s' '{\"progress\":\"Fixture ran\"}'\n")
        runner.chmod(0o700)
        at = int(time.time()) + 2
        self.schedule_cli("create", self.goal, "--runner", runner, "--at", str(at),
                          "--count", "2", "--every", "12", "--grace", "7",
                          "--missed", "skip", "--confirm-schedule")
        original = inspect()
        time.sleep(max(0, at - time.time()) + .05)
        self.schedule_cli("tick", self.goal)
        current = inspect()
        self.assertEqual((current["at"], current["recurrence"]["remaining"]), (at + 12, 1))
        self.assertEqual(cancel(original["token"])[0], 409)
        self.assertEqual(inspect()["state"], "pending")
        self.assertEqual(cancel(current["token"])[0], 200)

    def scheduled_fixture(self):
        runner = self.f.base / "schedule-stop-adapter"
        marker = self.f.workspace / "schedule-ran"
        runner.write_text("#!/bin/sh\n: > schedule-ran\nprintf '%s' '{\"progress\":\"Fixture ran\"}'\n")
        runner.chmod(0o700)
        at = int(time.time()) + 2
        self.schedule_cli("create", self.goal, "--runner", runner, "--at", str(at),
                          "--grace", "45", "--confirm-schedule")
        return at, marker

    def run_tick(self, *args):
        return subprocess.run(
            [bridge.pf.BIN, "goal", "schedule", *args, "--config", self.f.config],
            env={**os.environ, "HOME": str(self.f.base)},
            capture_output=True, text=True, timeout=18)

    def test_global_stop_holds_both_timer_paths_across_gateway_crash(self):
        at, marker = self.scheduled_fixture()
        self.fixture.autonomy("disable")
        self.fixture.f.gateway.kill()
        self.assertEqual(self.fixture.f.gateway.wait(timeout=8), -signal.SIGKILL)
        self.fixture.f.gateway = self.f.start()
        self.fixture.f.session = self.f.connect()
        time.sleep(max(0, at - time.time()) + .05)
        for args in (("tick-next",), ("tick", self.goal)):
            result = self.run_tick(*args)
            self.assertNotEqual(result.returncode, 0, result.stdout)
            self.assertIn("Autonomy disabled", result.stderr)
            self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "pending")
            self.assertEqual(self.fixture.f.call("goal_get", {"goal_id": self.goal})["jobs"], [])
            self.assertFalse(marker.exists())
        self.fixture.autonomy("enable")
        self.schedule_cli("tick-next")
        self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "finished")
        self.assertTrue(marker.is_file())

    def set_autonomy(self, operation):
        status, _, body = self.f.request(self.f.admin, "POST", "/api/dashboard/goal-autonomy",
            {"operation": operation, "confirm": True}, **self.headers)
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body)["disabled"], operation == "disable")

    def spawn_deadline_waiter(self):
        command = [bridge.pf.BIN, "goal", "schedule", "wait-next", "--config", self.f.config]
        process = subprocess.Popen(command, env={**os.environ, "HOME": str(self.f.base)},
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

        def cleanup():
            if process.poll() is None:
                process.kill()
            process.communicate(timeout=5)

        self.addCleanup(cleanup)
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline and process.poll() is None:
            directory = Path(f"/proc/{process.pid}/fd")
            try:
                targets = {os.readlink(fd) for fd in directory.iterdir()}
            except FileNotFoundError:
                continue
            if "anon_inode:[timerfd]" in targets and "anon_inode:inotify" in targets:
                return process
            time.sleep(.01)
        if process.poll() is not None:
            self.fail(f"Expected a timerfd and inotify waiter, got {process.communicate(timeout=1)}")
        self.fail("Expected a timerfd and inotify waiter")

    def test_wait_next_rearms_for_earlier_approved_occurrence(self):
        runner = self.f.base / "deadline-adapter"
        runner.write_text("#!/bin/sh\nprintf '%s' '{\"progress\":\"Fixture ran\"}'\n")
        runner.chmod(0o700)
        late = int(time.time()) + 30
        self.schedule_cli("create", self.goal, "--runner", runner, "--at", str(late),
                          "--confirm-schedule")
        process = self.spawn_deadline_waiter()
        early = self.fixture.f.call("goal_create", {
            "request_id": "earlier-deadline", "description": "Earlier schedule fixture",
            "acceptance_criteria": [{"description": "Check fixture"}]})["id"]
        at = int(time.time()) + 2
        self.schedule_cli("create", early, "--runner", runner, "--at", str(at),
                          "--confirm-schedule")
        self.assertEqual(json.loads(self.schedule_cli("get", early))["state"], "pending")
        stdout, stderr = process.communicate(timeout=12)
        self.assertEqual(process.returncode, 0, stderr)
        self.assertEqual(json.loads(stdout)["id"], early)
        self.assertEqual(json.loads(self.schedule_cli("get", early))["state"], "finished")
        self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "pending")
        self.assertEqual(len(self.fixture.f.call("goal_get", {"goal_id": early})["jobs"]), 1)

    def test_wait_next_sigkill_before_due_preserves_claim_and_stop_fence(self):
        runner = self.f.base / "deadline-stop-adapter"
        runner.write_text("#!/bin/sh\n: > deadline-ran\nprintf '%s' '{\"progress\":\"Fixture ran\"}'\n")
        runner.chmod(0o700)
        marker = self.f.workspace / "deadline-ran"
        at = int(time.time()) + 6
        self.schedule_cli("create", self.goal, "--runner", runner, "--at", str(at),
                          "--grace", "45", "--confirm-schedule")
        process = self.spawn_deadline_waiter()
        duplicate = self.run_tick("wait-next")
        self.assertNotEqual(duplicate.returncode, 0, duplicate.stdout)
        self.assertIn("Another schedule waiter", duplicate.stderr)
        process.kill()
        self.assertEqual(process.wait(timeout=5), -signal.SIGKILL)
        self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "pending")
        self.assertFalse(marker.exists())
        process = self.spawn_deadline_waiter()
        self.set_autonomy("disable")
        stdout, stderr = process.communicate(timeout=5)
        self.assertNotEqual(process.returncode, 0, stdout)
        self.assertIn("Autonomy disabled", stderr)
        self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "pending")
        self.assertFalse(marker.exists())
        self.set_autonomy("enable")
        self.schedule_cli("wait-next")
        self.assertTrue(marker.is_file())
        self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "finished")
        self.assertEqual(json.loads(self.schedule_cli("wait-next")), {"state": "idle"})
        self.assertEqual(len(self.fixture.f.call("goal_get", {"goal_id": self.goal})["jobs"]), 1)

    def test_wait_next_exits_idle_when_last_schedule_is_cancelled(self):
        runner = self.f.base / "deadline-cancel-adapter"
        runner.write_text("#!/bin/sh\nexit 1\n")
        runner.chmod(0o700)
        self.schedule_cli("create", self.goal, "--runner", runner,
                          "--at", str(int(time.time()) + 30), "--confirm-schedule")
        waiter = self.spawn_deadline_waiter()
        self.schedule_cli("cancel", self.goal, "--confirm-cancel")
        stdout, stderr = waiter.communicate(timeout=5)
        self.assertEqual(waiter.returncode, 0, stderr)
        self.assertEqual(json.loads(stdout), {"state": "idle"})
        self.assertEqual(self.fixture.f.call("goal_get", {"goal_id": self.goal})["jobs"], [])

    def test_invalid_autonomy_record_cannot_admit_a_due_schedule(self):
        at, marker = self.scheduled_fixture()
        self.fixture.autonomy("enable")
        settings = self.f.config.parent / f".{self.f.config.name}.goals" / "autonomy.json"
        settings.write_text('{"enabled":true,"epoch":"broken","version":1}')
        time.sleep(max(0, at - time.time()) + .05)
        result = self.run_tick("tick-next")
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("autonomy", result.stderr.lower())
        self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "pending")
        self.assertFalse(marker.exists())

    def assert_scheduled_job_stops(self, stop, diagnostic):
        runner = self.f.base / "schedule-long-adapter"
        started = self.f.workspace / "schedule-job-started"
        finished = self.f.workspace / "schedule-job-finished"
        runner.write_text("#!/bin/sh\n: > schedule-job-started\n/usr/bin/sleep 12\n: > schedule-job-finished\n")
        runner.chmod(0o700)
        at = int(time.time()) + 2
        self.schedule_cli("create", self.goal, "--runner", runner, "--at", str(at),
                          "--grace", "45", "--iterations", "2", "--confirm-schedule")
        time.sleep(max(0, at - time.time()) + .05)
        command = [bridge.pf.BIN, "goal", "schedule", "tick", self.goal,
                   "--config", self.f.config]
        env = {**os.environ, "HOME": str(self.f.base)}
        with subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              text=True) as process:
            try:
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline and process.poll() is None:
                    if started.is_file():
                        break
                    time.sleep(.02)
                self.assertTrue(started.is_file())
                watch_registered = False
                deadline = time.monotonic() + 1.1
                while time.monotonic() < deadline and process.poll() is None:
                    fds = Path(f"/proc/{process.pid}/fd")
                    for fd in fds.iterdir():
                        try:
                            if os.readlink(fd) == "anon_inode:inotify":
                                info = fds.parent / "fdinfo" / fd.name
                                watch_registered = info.read_text().count("inotify wd:") >= 3
                                if watch_registered:
                                    break
                        except FileNotFoundError:
                            continue
                    if watch_registered:
                        break
                    time.sleep(.02)
                stop()
                stdout, stderr = process.communicate(timeout=8)
                self.assertTrue(watch_registered, "scheduled controller did not arm the shared receipt watch")
                self.assertNotEqual(process.returncode, 0, stdout)
                self.assertIn(diagnostic, stderr)
                self.assertFalse(finished.exists())
                goal = self.fixture.f.call("goal_get", {"goal_id": self.goal})
                self.assertEqual(goal["state"], "paused")
                self.assertEqual(len(goal["jobs"]), 1)
                self.assertEqual(goal["execution"]["history"][-1]["outcome"], "paused")
                self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "held")
            finally:
                if process.poll() is None:
                    process.kill()
                process.communicate(timeout=5)

    def test_global_stop_cancels_the_admitted_job_and_holds_the_schedule(self):
        self.assert_scheduled_job_stops(lambda: self.set_autonomy("disable"),
                                        "Scheduled autonomy disabled or changed")

    def test_corrupted_autonomy_record_stops_admitted_scheduled_job(self):
        self.set_autonomy("enable")

        def corrupt():
            directory = self.f.config.parent / f".{self.f.config.name}.goals"
            replacement = directory / "fixture.invalid"
            replacement.write_text('{"enabled":true,"epoch":"broken","version":1}')
            replacement.chmod(0o600)
            replacement.replace(directory / "autonomy.json")

        self.assert_scheduled_job_stops(corrupt, "Scheduled autonomy settings unavailable")

    def test_killed_scheduled_controller_retains_existing_job_without_replay(self):
        runner = self.f.base / "schedule-crash-adapter"
        marker = self.f.workspace / "schedule-executions"
        runner.write_text("#!/bin/sh\nprintf 'one\\n' >> schedule-executions\n/usr/bin/sleep 3\nprintf '%s' '{\"progress\":\"Fixture ran\"}'\n")
        runner.chmod(0o700)
        at = int(time.time()) + 2
        self.schedule_cli("create", self.goal, "--runner", runner, "--at", str(at),
                          "--grace", "45", "--confirm-schedule")
        time.sleep(max(0, at - time.time()) + .05)
        command = [bridge.pf.BIN, "goal", "schedule", "tick", self.goal,
                   "--config", self.f.config]
        env = {**os.environ, "HOME": str(self.f.base)}
        with subprocess.Popen(command, env=env,
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as process:
            try:
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline and process.poll() is None and not marker.is_file():
                    time.sleep(.02)
                self.assertTrue(marker.is_file())
                process.kill()
                self.assertEqual(process.wait(timeout=5), -signal.SIGKILL)
                self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "claimed")
                retry = self.run_tick("tick", self.goal)
                self.assertNotEqual(retry.returncode, 0, retry.stdout)
                self.assertIn("automatic replay refused", retry.stderr)
                result = subprocess.run(
                    [bridge.pf.BIN, "goal", "run", self.goal, "--runner", runner,
                     "--confirm-runner", "--config", self.f.config],
                    env=env, capture_output=True, text=True, timeout=15, check=True)
                goal = json.loads(result.stdout)
                self.assertEqual(len(goal["jobs"]), 1)
                self.assertEqual(goal["execution"]["history"][-1]["outcome"], "progress")
                self.assertEqual(marker.read_text(), "one\n")
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait(timeout=5)

    def test_explicit_foreground_run_is_separate_from_automatic_schedule_admission(self):
        self.set_autonomy("disable")
        _, marker = self.scheduled_fixture()
        runner = self.f.base / "schedule-stop-adapter"
        result = subprocess.run(
            [bridge.pf.BIN, "goal", "run", self.goal, "--runner", runner, "--confirm-runner",
             "--iterations", "1", "--config", self.f.config],
            env={**os.environ, "HOME": str(self.f.base)}, capture_output=True,
            text=True, timeout=18, check=True)
        self.assertTrue(marker.is_file())
        self.assertEqual(len(json.loads(result.stdout)["jobs"]), 1)
        self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "pending")

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_reenabled_epoch_does_not_admit_previously_claimed_dispatch(self):
        at, marker = self.scheduled_fixture()
        time.sleep(max(0, at - time.time()) + .05)
        command = [bridge.pf.BIN, "goal", "schedule", "tick", self.goal,
                   "--config", self.f.config]
        env = {**os.environ, "HOME": str(self.f.base), "VEYL_TEST_CONTINUATION_STOP": "claimed"}
        process = subprocess.Popen(command, env=env,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            deadline = time.monotonic() + 6
            while time.monotonic() < deadline and process.poll() is None:
                with open(f"/proc/{process.pid}/status") as status:
                    if "\nState:\tT" in status.read():
                        break
                time.sleep(.02)
            else:
                self.fail("Expected stopped controller at the claimed boundary")
            view = self.fixture.f.call("goal_get", {"goal_id": self.goal})
            self.assertEqual(view["execution"]["active"]["continuation"]["phase"], "claimed")
            self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "claimed")
            self.set_autonomy("disable")
            self.set_autonomy("enable")
            process.send_signal(signal.SIGCONT)
            stdout, stderr = process.communicate(timeout=8)
            self.assertNotEqual(process.returncode, 0, stdout)
            self.assertIn("autonomy", stderr.lower())
            self.assertFalse(marker.exists())
            paused = self.fixture.f.call("goal_get", {"goal_id": self.goal})
            self.assertEqual(paused["jobs"], [])
            self.assertEqual(paused["state"], "paused")
            self.assertIn("autonomy", paused["execution"]["stop_reason"].lower())
            self.assertEqual(json.loads(self.schedule_cli("get", self.goal))["state"], "held")
            retry = self.run_tick("tick", self.goal)
            self.assertNotEqual(retry.returncode, 0, retry.stdout)
            self.assertFalse(marker.exists())
        finally:
            if process.poll() is None:
                process.kill()
            process.communicate(timeout=5)

    def test_project_overview_is_local_bounded_and_groups_exact_scopes(self):
        scope_a, scope_b = "g-p-"+"a"*32, "g-p-"+"b"*32
        path = self.path + "?view=organization"
        def overview(headers=None):
            return self.f.request(self.f.admin,"GET",path,
                **(self.headers if headers is None else headers))
        self.assertEqual(overview({})[0],401)
        self.assertEqual(json.loads(overview()[2]),{"projects":[]})
        def enroll(goal, conv, scope, group=None):
            url = "https://chatgpt.com/"+("g/"+scope+"/" if scope else "")+"c/"+conv
            result=self.post("arm",goal_id=goal,conversation=url,turns=2,seconds=600,
                             compact_every=None,confirm=True)
            self.assertEqual(result[0],200,result[2])
            if group:
                result=self.post("organize",goal_id=goal,conversation=conv,project_scope=scope,
                    revision=0,change={"kind":"move","group":group},confirm=True)
                self.assertEqual(result[0],200,result[2])
        def create(tag):
            return self.fixture.f.call("goal_create",{
                "request_id":"overview-"+tag,"description":"Fixture "+tag,
                "acceptance_criteria":[{"description":"Check fixture"}],
                "roadmap":[{"id":"task","description":"Do work"}]})["id"]
        a,b,c,d,e=self.goal,create("a2"),create("a3"),create("b1"),create("standard")
        enroll(a,self.fixture.conv,scope_a,"Research")
        enroll(b,bridge.uid(),scope_a,"Research")
        enroll(c,bridge.uid(),scope_a)
        enroll(d,bridge.uid(),scope_b,"Research")
        enroll(e,bridge.uid(),None)
        self.assertEqual(self.post("stop",goal_id=d,confirm=True)[0],200)
        code,_,body=overview()
        self.assertEqual(code,200,body)
        result=json.loads(body)
        projects=result["projects"]
        self.assertEqual([p["project_scope"] for p in projects],[scope_a,scope_b])
        self.assertEqual([g["group"] for g in projects[0]["groups"]],[None,"Research"])
        self.assertEqual([g["group"] for g in projects[1]["groups"]],["Research"])
        self.assertEqual([r["goal_id"] for r in projects[0]["groups"][0]["chats"]],[c])
        self.assertEqual({r["goal_id"] for r in projects[0]["groups"][1]["chats"]},{a,b})
        self.assertEqual(projects[1]["groups"][0]["chats"],[
            {"goal_id":d,"description":"Fixture b1","status":"stopped"}])
        self.assertNotIn(e,body if isinstance(body,str) else body.decode())
        for p in projects:
            for g in p["groups"]:
                for row in g["chats"]:
                    self.assertEqual(set(row),{"goal_id","description","status"})
        # Read-only projection must not modify enrollment records.
        before=self.fixture.cli("status")
        self.assertEqual(json.loads(overview()[2]),result)
        self.assertEqual(self.fixture.cli("status"),before)

    def test_related_folders_use_current_owner_approvals_and_survive_restart(self):
        scope = "g-p-" + "a" * 32
        approved = self.f.base / "approved-related"
        unapproved = self.f.base / "unapproved"
        approved.mkdir()
        unapproved.mkdir()
        self.f.stop(self.fixture.f.gateway)
        self.f.cli("mode", "standard", "primary")
        cfg = json.loads(self.f.config.read_text())
        cfg["clients"][0]["extra_roots"] = [str(approved)]
        self.f.config.write_text(json.dumps(cfg))
        self.fixture.f.gateway = self.f.start()
        self.fixture.f.session = self.f.connect()
        self.headers = self.f.pair()
        armed = self.post("arm", conversation=f"https://chatgpt.com/g/{scope}/c/{self.fixture.conv}",
                          turns=2, seconds=600, compact_every=None, confirm=True)
        self.assertEqual(armed[0], 200, armed[2])
        url = f"{self.path}?related_folders={scope}"

        def read(headers=None):
            return self.f.request(self.f.admin, "GET", url,
                                  **(self.headers if headers is None else headers))

        def save(token, paths, confirm=True):
            return self.f.request(self.f.admin, "POST", self.path,
                                  {"action": "update_related_folders", "project_scope": scope,
                                   "expected": token, "folders": paths, "confirm": confirm},
                                  **self.headers)

        self.assertEqual(read({})[0], 401)
        status, _, body = read()
        self.assertEqual(status, 200, body)
        before = json.loads(body)
        self.assertEqual(before["available"], [str(approved)])
        self.assertEqual(before["folders"], [])
        self.assertEqual(save(before["token"], [str(unapproved)])[0], 409)
        self.assertEqual(save(before["token"], [str(approved)], confirm=False)[0], 409)
        self.assertEqual(save(before["token"], [str(approved), str(approved)])[0], 409)
        config_before = self.f.config.read_bytes()
        self.assertEqual(save(before["token"], [str(approved)])[0], 200)
        self.assertEqual(self.f.config.read_bytes(), config_before)
        self.assertEqual(save(before["token"], [])[0], 409)

        self.fixture.f.gateway.send_signal(signal.SIGKILL)
        self.assertEqual(self.fixture.f.gateway.wait(timeout=5), -signal.SIGKILL)
        self.fixture.f.gateway = self.f.start()
        self.fixture.f.other = self.f.connect(bridge.pf.OTHER_TOKEN)
        self.headers = self.f.pair()
        persisted = json.loads(read()[2])
        self.assertEqual(persisted["folders"], [{"path": str(approved), "available": True}])
        approved.rename(approved.with_name("original-related"))
        approved.mkdir()
        replaced = json.loads(read()[2])
        self.assertEqual(replaced["folders"], [{"path": str(approved), "available": False}])
        self.assertEqual(save(persisted["token"], [])[0], 409)
        self.assertEqual(save(replaced["token"], [])[0], 200)
        cleared = json.loads(read()[2])
        self.assertEqual(cleared["folders"], [])
        self.assertEqual(save(cleared["token"], [str(approved)])[0], 200)
        cfg["clients"][0]["extra_roots"] = []
        self.f.config.write_text(json.dumps(cfg))
        revoked = json.loads(read()[2])
        self.assertEqual(revoked["available"], [])
        self.assertEqual(revoked["folders"], [{"path": str(approved), "available": False}])

        other = self.fixture.f.call("goal_create",
            {"request_id": "foreign-project-owner", "description": "Different owner",
             "acceptance_criteria": [{"description": "Check owner boundary"}]}, other=True)
        mixed = self.post("arm", goal_id=other["id"],
                          conversation=f"https://chatgpt.com/g/{scope}/c/{bridge.uid()}",
                          turns=2, seconds=600, compact_every=None, confirm=True)
        self.assertEqual(mixed[0], 200, mixed[2])
        self.assertEqual(read()[0], 409)

    def test_group_catalog_create_rename_delete_restart_and_stale_requests(self):
        scope = "g-p-"+"a"*32
        other_scope = "g-p-"+"b"*32
        conv = self.fixture.conv
        other = self.fixture.f.call("goal_create",{
            "request_id":"catalog-other","description":"Other project",
            "acceptance_criteria":[{"description":"Check fixture"}],
            "roadmap":[{"id":"task","description":"Do work"}]})["id"]
        other_conv = bridge.uid()
        for goal, chat, project in ((self.goal,conv,scope),(other,other_conv,other_scope)):
            result=self.post("arm",goal_id=goal,conversation="https://chatgpt.com/g/"+project+"/c/"+chat,
                turns=2,seconds=600,compact_every=None,confirm=True)
            self.assertEqual(result[0],200,result[2])
        def project(project_scope=scope):
            code,_,body=self.f.request(self.f.admin,"GET",self.path+"?view=organization",**self.headers)
            self.assertEqual(code,200,body)
            return next(p for p in json.loads(body)["projects"] if p["project_scope"]==project_scope)
        def change(operation, token=None, project_scope=scope, confirm=True, headers=None):
            return self.f.request(self.f.admin,"POST",self.path,
                {"action":"group_catalog","project_scope":project_scope,
                 "expected":project(project_scope)["catalog_token"] if token is None else token,
                 "change":operation,"confirm":confirm},**(self.headers if headers is None else headers))
        def assignment():
            return json.loads(self.get()[2])["organization"]
        def move(name,revision=None,goal=None,chat=None,project_scope=scope):
            return self.post("organize",goal_id=goal or self.goal,conversation=chat or conv,
                project_scope=project_scope,revision=assignment()["revision"] if revision is None else revision,
                change={"kind":"move","group":name},confirm=True)
        create={"kind":"create","name":"Research"}
        old_token=project()["catalog_token"]
        self.assertEqual(change(create,confirm=False)[0],409)
        # The POST origin/CSRF admission can reject before authentication.
        self.assertIn(change(create,headers={})[0],(401,403))
        self.assertEqual(project()["catalog_token"],old_token)
        csrf={k:v for k,v in self.headers.items() if k.lower()!="x-csrf-token"}
        self.assertEqual(change(create,headers=csrf)[0],403)
        self.assertEqual(change(create,token=old_token)[0],200)
        self.assertEqual(change(create,token=old_token)[0],409)
        self.assertEqual(change(create)[0],409)
        self.assertEqual(project()["groups"][-1],{"group":"Research","chats":[]})
        self.assertEqual(change(create,project_scope=other_scope)[0],200)
        self.assertEqual(move("Research",goal=other,chat=other_conv,project_scope=other_scope,revision=0)[0],200)
        before_membership=project()["catalog_token"]
        self.assertEqual(move("Research")[0],200)
        self.assertEqual(change({"kind":"rename","group":"Research","name":"Planning"},token=before_membership)[0],409)
        stale=assignment()["revision"]
        membership_token=project()["catalog_token"]
        before=self.fixture.cli("status",conv)
        # A token observed before a chat move must not rename the new state.
        self.assertEqual(change({"kind":"create","name":"Other"},token=old_token)[0],409)
        self.assertEqual(change({"kind":"rename","group":"Research","name":"Planning"},token=membership_token)[0],200)
        self.assertEqual(assignment()["group"],"Planning")
        self.assertGreater(assignment()["revision"],stale)
        self.assertEqual(move("Research",revision=stale)[0],409)
        self.assertEqual(project(other_scope)["groups"][0]["group"],"Research")
        self.assertEqual(change({"kind":"create","name":"Empty"})[0],200)
        self.assertEqual(change({"kind":"rename","group":"Planning","name":"Empty"})[0],409)
        self.assertEqual(change({"kind":"delete","group":"Planning"})[0],200)
        self.assertIsNone(assignment()["group"])
        self.assertFalse(assignment()["undo_available"])
        after=self.fixture.cli("status",conv)
        for value in (before,after):
            value.pop("organization")
        self.assertEqual(before,after)
        self.fixture.f.f.stop(self.fixture.f.gateway)
        self.fixture.f.gateway=self.fixture.f.f.start()
        self.fixture.f.session=self.fixture.f.f.connect()
        self.headers=self.f.pair()
        self.assertEqual(project()["groups"][-1],{"group":"Empty","chats":[]})
        self.assertEqual(project(other_scope)["groups"][0]["group"],"Research")
        self.assertEqual(change({"kind":"delete","group":"Empty"})[0],200)
        self.assertEqual([g["group"] for g in project()["groups"]],[None])
        # An explicit empty group persists after a member leaves. Deleting
        # it must also invalidate that member's one-step undo reference.
        self.assertEqual(change({"kind":"create","name":"Old"})[0],200)
        self.assertEqual(move("Old")[0],200)
        self.assertEqual(move("New")[0],200)
        self.assertTrue(assignment()["undo_available"])
        prior=assignment()["revision"]
        self.assertEqual(change({"kind":"delete","group":"Old"})[0],200)
        self.assertEqual(assignment()["group"],"New")
        self.assertGreater(assignment()["revision"],prior)
        self.assertFalse(assignment()["undo_available"])
        self.assertEqual(self.post("organize",conversation=conv,project_scope=scope,
            revision=assignment()["revision"],change={"kind":"undo"},confirm=True)[0],409)
        for i in range(16):
            self.assertEqual(change({"kind":"create","name":"Group "+str(i)})[0],200)
        self.assertEqual(change({"kind":"create","name":"Overflow"})[0],409)
        self.assertEqual(len(project()["groups"]),17)

    def test_local_project_group_moves_undo_and_restart(self):
        f = self.fixture
        scope = "g-p-"+"a"*32
        args = dict(turns=3, seconds=600, compact_every=1, confirm=True)
        self.assertEqual(self.post("arm", conversation="https://chatgpt.com/g/"+scope+"-fixture/c/"+f.conv, **args)[0], 200)
        def view():
            return json.loads(self.get()[2])
        def organize(revision, change, **overrides):
            payload = dict(conversation=f.conv, project_scope=scope, revision=revision,
                           change=change, confirm=True)
            return self.post("organize", **dict(payload, **overrides))
        initial = view()
        self.assertEqual(initial["organization"], {"revision":0, "group":None, "undo_available":False})
        before = f.cli("status", f.conv)
        move = {"kind":"move","group":"Research"}
        for kwargs in ({"confirm":False},{"conversation":bridge.uid()},{"project_scope":"g-p-"+"b"*32},{"revision":1}):
            payload=dict(revision=0,change=move,**{})
            payload.update(kwargs)
            self.assertNotEqual(organize(**payload)[0],200)
        for invalid in (""," ","A"*61,"bad\nname"):
            self.assertNotEqual(organize(0,{"kind":"move","group":invalid})[0],200)
        self.assertEqual(f.cli("status",f.conv),before)
        csrf = {k:v for k,v in self.headers.items() if k.lower()!="x-csrf-token"}
        self.assertEqual(self.post("organize",headers=csrf,conversation=f.conv,project_scope=scope,
            revision=0,change=move,confirm=True)[0],403)
        self.assertEqual(organize(0,move)[0],200)
        first = view()
        self.assertEqual(first["organization"],{"revision":1,"group":"Research","undo_available":True})
        self.assertNotEqual(organize(0,{"kind":"move","group":"Other"})[0],200)
        self.assertEqual(organize(1,{"kind":"move","group":"Implementation"})[0],200)
        self.assertEqual(view()["organization"],{"revision":2,"group":"Implementation","undo_available":True})
        f.f.f.stop(f.f.gateway);f.f.gateway=f.f.f.start()
        f.f.session=f.f.f.connect()
        self.headers=self.f.pair()
        self.assertEqual(view()["organization"],{"revision":2,"group":"Implementation","undo_available":True})
        self.assertEqual(organize(2,{"kind":"undo"})[0],200)
        self.assertEqual(view()["organization"],{"revision":3,"group":"Research","undo_available":False})
        self.assertNotEqual(organize(3,{"kind":"undo"})[0],200)
        self.assertEqual(organize(3,{"kind":"clear"})[0],200)
        self.assertEqual(view()["organization"],{"revision":4,"group":None,"undo_available":True})
        self.assertEqual(organize(4,{"kind":"undo"})[0],200)
        self.assertEqual(view()["organization"],{"revision":5,"group":"Research","undo_available":False})
        after = f.cli("status",f.conv)
        self.assertNotIn("organization",before)
        after.pop("organization")
        self.assertEqual(before,after)
        self.assertNotIn("organization",f.native("status"))
        # Same project rotation preserves membership, but the old
        # conversation cannot mutate the rotated enrollment.
        first_claim=f.claim(project_scope=scope)
        self.assertEqual(first_claim["status"],"dispatch")
        self.assertEqual(f.native("check",id=first_claim["id"])["status"],"authorized")
        f.user,f.assistant=bridge.uid(),bridge.uid()
        self.assertEqual(f.native("ack",id=first_claim["id"],user=f.user)["status"],"acknowledged")
        self.assertEqual(f.native("settled",user=f.user,assistant=f.assistant,project_scope=scope)["status"],"settled")
        f.fresh()
        rotation=f.claim(fresh_chat_authorized=True,project_scope=scope)
        self.assertEqual(rotation["status"],"bootstrap_dispatch")
        self.assertNotEqual(organize(5,{"kind":"clear"})[0],200)
        dst,user=bridge.uid(),bridge.uid()
        self.assertEqual(f.native("bootstrap_check",id=rotation["id"])["status"],"authorized")
        self.assertEqual(f.native("bootstrap_ack",id=rotation["id"],destination=dst,user=user,project_scope=scope)["status"],"acknowledged")
        self.assertEqual(view()["organization"],{"revision":5,"group":"Research","undo_available":False})
        self.assertNotEqual(organize(5,{"kind":"clear"})[0],200)
        self.assertEqual(organize(5,{"kind":"clear"},conversation=dst)[0],200)

    def test_local_project_group_rearm_fences_stale_view(self):
        f = self.fixture
        scope = "g-p-" + "a"*32
        arm = dict(conversation="https://chatgpt.com/g/"+scope+"/c/"+f.conv,
                   turns=2, seconds=600, compact_every=None, confirm=True)
        self.assertEqual(self.post("arm", **arm)[0], 200)
        payload = dict(conversation=f.conv, project_scope=scope, confirm=True,
                       change={"kind":"move","group":"Old group"})
        self.assertEqual(self.post("organize", revision=0, **payload)[0], 200)
        self.assertEqual(self.post("stop", confirm=True)[0], 200)
        self.assertEqual(self.post("arm", **arm)[0], 200)
        current = json.loads(self.get()[2])["organization"]
        self.assertEqual(current, {"revision":2,"group":None,"undo_available":False})
        for stale in (0,1):
            self.assertNotEqual(self.post("organize", revision=stale, **payload)[0], 200)
        self.assertEqual(json.loads(self.get()[2])["organization"],current)
        self.assertEqual(self.post("organize", revision=2, **payload)[0],200)

    def test_rotation_recovery_preserves_budget_scope_and_held_slot(self):
        f=self.fixture
        code,_,body=self.f.request(self.f.admin,"POST",self.path,
            {"action":"set_generation_limit","generation_limit":1,"confirm":True},**self.headers)
        self.assertEqual(code,200,body)
        scope="g-p-"+"a"*32
        code,_,body=self.post("arm",conversation="https://chatgpt.com/g/"+scope+"-fixture/c/"+f.conv,
                              turns=3,seconds=600,compact_every=1,confirm=True)
        self.assertEqual(code,200,body)
        first=f.claim(project_scope=scope)
        self.assertEqual(first["status"],"dispatch")
        self.assertEqual(f.native("check",id=first["id"])["status"],"authorized")
        f.user,f.assistant=bridge.uid(),bridge.uid()
        self.assertEqual(f.native("ack",id=first["id"],user=f.user)["status"],"acknowledged")
        self.assertEqual(f.native("settled",user=f.user,assistant=f.assistant,project_scope=scope)["status"],"settled")
        f.fresh()
        rotation=f.claim(fresh_chat_authorized=True,project_scope=scope)
        self.assertEqual(rotation["status"],"bootstrap_dispatch")
        dst,user=bridge.uid(),bridge.uid()
        proof=dict(conversation=dst,goal=self.goal,id=rotation["id"],user=user,
                   prompt_digest=hashlib.sha256(rotation["prompt"].encode()).hexdigest(),project_scope=scope)
        self.assertFalse(f.native("rotation_recover",**proof)["ok"])
        self.assertEqual(f.native("bootstrap_check",id=rotation["id"])["status"],"authorized")
        before=f.cli("status",f.conv)
        self.assertTrue(json.loads(self.get()[2])["recovery"]["rotation_recovery_available"])
        for wrong in ({"goal":"b"*32},{"id":"b"*32},{"prompt_digest":"b"*64},
                      {"project_scope":"g-p-"+"b"*32},{"project_scope":None},
                      {"conversation":f.conv},{"user":"invalid"}):
            self.assertFalse(f.native("rotation_recover",**dict(proof,**wrong))["ok"])
            self.assertEqual(f.cli("status",f.conv),before)
        result=f.native("rotation_recover",**proof)
        self.assertEqual(result["status"],"rotation_recovered")
        self.assertTrue(result["paused"])
        self.assertTrue(result["generation_held"])
        self.assertEqual(result["remaining"],1)
        self.assertEqual(f.native("status")["status"],"goal_moved")
        after=f.cli("status",dst)
        self.assertEqual(after["delivery"]["phase"],"bootstrap_delivered")
        self.assertEqual(after["deadline"],before["deadline"])
        self.assertEqual(after["project_scope"],scope)
        self.assertFalse(f.native("rotation_recover",**proof)["ok"])
        self.assertEqual(f.cli("status",dst),after)
        self.assertEqual(f.native("bootstrap_ack",id=rotation["id"],destination=dst,user=user,project_scope=scope)["status"],"acknowledged")
        self.assertEqual(f.cli("status",dst),after)
        view=json.loads(self.get()[2])["recovery"]
        self.assertEqual(view["timeline"][-1]["kind"],"rotation_recovered")
        self.assertFalse(view["rotation_recovery_available"])
        self.assertEqual(f.native("settled",conversation=dst,user=user,assistant=bridge.uid(),project_scope=scope)["status"],"settled")
        self.assertEqual(f.native("status",conversation=dst)["status"],"paused")

    def test_park_reasons_are_durable_bounded_diagnostic_only(self):
        f=self.fixture
        f.arm("2")
        before=f.cli("status")
        self.assertFalse(f.native("park",reason="arbitrary secret text")["ok"])
        self.assertEqual(f.native("park",reason="waiting_checkpoint")["status"],"park_recorded")
        self.assertEqual(f.native("park",reason="waiting_checkpoint")["status"],"park_recorded")
        view=json.loads(self.get()[2])["recovery"]
        self.assertEqual(view["last_reported_park"],"waiting_checkpoint")
        self.assertEqual([e["kind"] for e in view["timeline"]],["enrolled","parked"])
        self.assertEqual(f.cli("status"),before)
        f.f.f.stop(f.f.gateway);f.f.gateway=f.f.f.start()
        f.f.session=f.f.f.connect();f.f.other=f.f.f.connect(bridge.pf.OTHER_TOKEN)
        self.headers=self.f.pair()
        self.assertEqual(json.loads(self.get()[2])["recovery"]["timeline"],view["timeline"])
        self.assertEqual(json.loads(self.get()[2])["recovery"]["last_reported_park"],"waiting_checkpoint")
        self.assertEqual(f.claim()["status"],"dispatch")
        self.assertIsNone(json.loads(self.get()[2])["recovery"]["last_reported_park"])

    def test_recovery_timeline_rollover_and_missing_receipt(self):
        f=self.fixture
        f.arm("3")
        def view():
            status,_,body=self.get()
            self.assertEqual(status,200,body)
            return json.loads(body)["recovery"]
        self.assertEqual([e["kind"] for e in view()["timeline"]],["enrolled"])
        self.assertEqual(f.native("recovery")["status"],"no_recoverable_receipt")
        first=f.claim()
        self.assertEqual(view()["reason"],"reserved_not_authorized")
        self.assertEqual(f.native("recovery")["status"],"no_recoverable_receipt")
        self.assertEqual(f.native("check",id=first["id"])["status"],"authorized")
        self.assertEqual(view()["reason"],"receipt_missing")
        before=f.cli("status")
        plan=f.native("recovery")
        self.assertEqual(plan["prompt"],first["prompt"])
        self.assertEqual(plan["id"],first["id"])
        self.assertEqual(f.cli("status"),before)
        receipt=dict(id=first["id"],previous=f.user,assistant=f.assistant,user=bridge.uid())
        for invalid in ({"id":"a"*32},{"previous":bridge.uid()},{"assistant":bridge.uid()},
                        {"user":f.user},{"project_scope":"g-p-"+"a"*32}):
            self.assertFalse(f.native("recover_ack",**dict(receipt,**invalid))["ok"])
            self.assertEqual(f.cli("status"),before)
        self.assertEqual(f.native("recover_ack",**receipt)["status"],"receipt_recovered")
        recovered=f.cli("status")
        self.assertEqual(recovered["remaining"],2)
        self.assertTrue(recovered["paused"])
        self.assertEqual(recovered["delivery"]["phase"],"delivered")
        self.assertEqual(recovered["delivery"]["user"],receipt["user"])
        self.assertFalse(f.native("recover_ack",**receipt)["ok"])
        self.assertEqual(f.native("recovery")["status"],"no_recoverable_receipt")
        self.assertEqual(f.cli("status"),recovered)
        for _ in range(66):
            self.assertEqual(f.native("resume")["status"],"armed")
            self.assertTrue(f.native("pause")["paused"])
        state=view()
        self.assertEqual(len(state["timeline"]),128)
        self.assertTrue(state["history_truncated"])
        self.assertEqual(state["timeline"][-1]["kind"],"paused")
        self.assertEqual(f.cli("status"),recovered)
        self.assertEqual([e["sequence"] for e in state["timeline"]],sorted({e["sequence"] for e in state["timeline"]}))
        forbidden={"id","prompt","policy","assistant","user","checkpoint","conversation"}
        self.assertTrue(all(not forbidden.intersection(e) for e in state["timeline"]))
        f.f.f.stop(f.f.gateway);f.f.gateway=f.f.f.start()
        f.f.session=f.f.f.connect();f.f.other=f.f.f.connect(bridge.pf.OTHER_TOKEN)
        self.headers=self.f.pair()
        self.assertEqual(view()["timeline"],state["timeline"])
        self.assertEqual(f.cli("status"),recovered)
        self.assertEqual(self.post("stop",confirm=True)[0],200)
        self.assertEqual(view()["timeline"][-1]["kind"],"stopped")

    def test_generation_queue_fifo_restart_transfer_and_exact_settlement(self):
        f=self.fixture
        def capacity():
            code,_,body=self.f.request(self.f.admin,"GET",self.path,**self.headers)
            self.assertEqual(code,200,body)
            return json.loads(body)
        def limit(n,confirm=True):
            return self.f.request(self.f.admin,"POST",self.path,
                {"action":"set_generation_limit","generation_limit":n,"confirm":confirm},**self.headers)
        self.assertEqual(capacity()["generation_limit"],0)
        self.assertEqual(limit(1,False)[0],409)
        self.assertEqual(limit(9)[0],409)
        self.assertEqual(limit(1)[0],200)
        f.arm("2")
        goal2=f.f.call("goal_create",{"request_id":"queue-prepared","description":"Queued fresh chat",
            "acceptance_criteria":[{"description":"Verify"}]})
        ticket=f.cli("prepare",goal2["id"],"--turns","2","--seconds","600","--confirm")["ticket"]
        goal3=f.f.call("goal_create",{"request_id":"queue-existing","description":"Queued existing chat",
            "acceptance_criteria":[{"description":"Verify"}]})
        other=bridge.uid()
        f.cli("arm",goal3["id"],other,"--turns","2","--seconds","600","--confirm")
        first=f.claim()
        self.assertTrue(first["generation_held"])
        self.assertEqual(first["remaining"],1)
        self.assertEqual(f.native("check",id=first["id"])["status"],"authorized")
        delivered_user=bridge.uid()
        self.assertEqual(f.native("ack",id=first["id"],user=delivered_user)["status"],"acknowledged")
        def next_claim():
            return f.native("claim",conversation=other,user=other_user,assistant=other_assistant)
        other_user,other_assistant=bridge.uid(),bridge.uid()
        queued=f.native("launch",conversation=ticket)
        self.assertEqual((queued["status"],queued["queue_position"],queued["remaining"]),("generation_queued",1,2))
        queued=next_claim()
        self.assertEqual((queued["status"],queued["queue_position"],queued["remaining"]),("generation_queued",2,2))
        self.assertNotIn("prompt",queued)
        self.assertEqual(capacity()["generations_held"],1)
        self.assertEqual(capacity()["generations_waiting"],2)
        self.assertEqual(limit(0)[0],409)
        self.assertEqual(self.post("release_generation",confirm=True)[0],409)
        f.f.f.stop(f.f.gateway);f.f.gateway=f.f.f.start()
        f.f.session=f.f.f.connect();f.f.other=f.f.f.connect(bridge.pf.OTHER_TOKEN)
        self.headers=self.f.pair()
        self.assertEqual(f.native("pause")["generation_held"],True)
        self.assertEqual(f.native("stop")["generation_held"],True)
        for wrong in ({"user":bridge.uid(),"assistant":bridge.uid()},{"user":delivered_user,"assistant":f.assistant},
                      {"user":delivered_user,"assistant":bridge.uid(),"project_scope":"g-p-"+"a"*32}):
            self.assertFalse(f.native("settled",**wrong)["ok"])
        self.assertEqual(next_claim()["status"],"generation_queued")
        self.assertEqual(f.native("settled",user=delivered_user,assistant=bridge.uid())["status"],"settled")
        self.assertEqual(next_claim()["status"],"generation_queued","later waiter cannot jump FIFO")
        boot=f.native("launch",conversation=ticket)
        self.assertEqual(boot["status"],"bootstrap_dispatch")
        self.assertTrue(boot["generation_held"])
        self.assertEqual(boot["remaining"],1)
        self.assertEqual(f.native("bootstrap_check",conversation=ticket,id=boot["id"])["status"],"authorized")
        destination,user=bridge.uid(),bridge.uid()
        receipt=f.native("bootstrap_ack",conversation=ticket,id=boot["id"],destination=destination,user=user)
        self.assertTrue(receipt["generation_held"])
        self.assertEqual(next_claim()["status"],"generation_queued")
        self.assertEqual(f.native("settled",conversation=destination,user=user,assistant=bridge.uid())["status"],"settled")
        last=next_claim()
        self.assertEqual(last["status"],"dispatch")
        self.assertTrue(last["generation_held"])
        self.assertEqual(last["remaining"],1)
        self.assertTrue(f.native("stop",conversation=other)["generation_held"])
        self.assertEqual(self.post("release_generation",goal_id=goal3["id"],confirm=False)[0],409)
        self.assertEqual(self.post("release_generation",goal_id=goal3["id"],confirm=True)[0],200)
        self.assertEqual(capacity()["generations_held"],0)
        self.assertEqual(f.native("check",conversation=other,id=last["id"])["status"],"denied")
        self.assertEqual(limit(0)[0],200)
        self.assertEqual(limit(1)[0],409,"untracked historical deliveries require review")

    def test_active_capacity_pause_resume_and_prepared_queue(self):
        def cap_get():
            status,_,body=self.f.request(self.f.admin,"GET",self.path,**self.headers)
            self.assertEqual(status,200,body)
            return json.loads(body)
        def cap_set(n,confirm=True,headers=None):
            return self.f.request(self.f.admin,"POST",self.path,
                {"action":"set_capacity","active_limit":n,"confirm":confirm},
                **(self.headers if headers is None else headers))
        self.assertEqual(cap_get()["active_limit"],8)
        self.assertEqual(cap_set(1,False)[0],409)
        self.assertEqual(cap_set(0)[0],409)
        self.assertEqual(cap_set(9)[0],409)
        csrf={k:v for k,v in self.headers.items() if k.lower()!="x-csrf-token"}
        self.assertEqual(cap_set(1,headers=csrf)[0],403)
        self.assertEqual(cap_set(1)[0],200)
        self.assertEqual(cap_get()["active_limit"],1)
        self.fixture.arm("3")
        self.assertEqual(cap_get()["active"],1)
        other=self.fixture.f.call("goal_create",{"request_id":"pause-capacity-second","description":"Second fixture goal",
            "acceptance_criteria":[{"description":"Check"}]})
        status,_,body=self.post("prepare",goal_id=other["id"],turns=2,seconds=600,compact_every=None,confirm=True)
        self.assertEqual(status,409,body)
        before=self.fixture.cli("status",self.fixture.conv)
        self.assertEqual(self.post("pause",confirm=False)[0],409)
        self.assertEqual(self.post("pause",confirm=True)[0],200)
        paused=self.fixture.cli("status",self.fixture.conv)
        self.assertEqual(paused,dict(before,paused=True))
        self.assertEqual(self.fixture.claim()["status"],"paused")
        self.assertEqual(self.fixture.cli("status",self.fixture.conv),paused)
        self.assertEqual(cap_get()["active"],0)
        status,_,body=self.post("prepare",goal_id=other["id"],turns=2,seconds=600,compact_every=None,confirm=True)
        self.assertEqual(status,200,body)
        ticket=json.loads(body)["ticket"]
        self.assertEqual(cap_get()["active"],1)
        self.assertEqual(self.fixture.native("resume")["status"],"active_limit_reached")
        self.assertEqual(self.fixture.cli("status",self.fixture.conv),paused)
        self.assertEqual(self.post("pause",goal_id=other["id"],confirm=True)[0],200)
        self.assertEqual(self.fixture.native("launch",conversation=ticket)["status"],"paused")
        self.assertEqual(self.post("resume",confirm=True)[0],200)
        self.assertEqual(self.fixture.cli("status",self.fixture.conv),before)
        self.assertEqual(cap_get()["active"],1)
        self.assertEqual(self.fixture.claim()["status"],"dispatch")
        self.assertEqual(self.post("pause",confirm=True)[0],200)
        reserved=self.fixture.cli("status",self.fixture.conv)
        self.assertTrue(reserved["paused"])
        self.assertEqual(self.fixture.native("check",id=reserved["delivery"]["id"])["status"],"denied")
        self.assertEqual(self.fixture.native("resume")["status"],"uncertain")
        self.assertEqual(self.fixture.cli("status",self.fixture.conv),reserved)
        self.assertEqual(self.post("stop",confirm=True)[0],200)
        self.assertEqual(self.fixture.native("resume")["status"],"stopped")

    def test_duplicate_confirmation_rejected_before_reservation(self):
        raw='{"action":"prepare","goal_id":"'+self.goal+'","turns":2,"seconds":600,"confirm":false,"confirm":true}'
        conn=http.client.HTTPConnection("127.0.0.1",self.f.admin,timeout=6)
        try:
            conn.request("POST",self.path,raw,{**self.headers,"Content-Type":"application/json"})
            response=conn.getresponse()
            self.assertEqual(response.status,400,response.read())
        finally:
            conn.close()
        self.assertEqual(json.loads(self.get()[2])["status"],"not_armed")

    def test_project_enrollment_never_rotates_outside_project(self):
        url="https://chatgpt.com/g/g-p-example/c/"+self.fixture.conv
        args=dict(turns=2,seconds=600,compact_every=1,confirm=True,conversation=url)
        self.assertNotEqual(self.post("arm",**args)[0],200)
        args["compact_every"]=None
        for bad in [url+"?x=1",url+"#fragment",url.replace("chatgpt.com","chatgpt.com.evil.invalid"),url.replace("g-p-example","g-")]:
            self.assertNotEqual(self.post("arm",**dict(args,conversation=bad))[0],200)
        self.assertEqual(json.loads(self.get()[2])["status"],"not_armed")
        status,_,body=self.post("arm",**args)
        self.assertEqual(status,200,body)
        self.assertEqual(json.loads(self.get()[2])["conversation"],self.fixture.conv)
        self.assertEqual(self.fixture.claim()["status"],"dispatch")

    def test_canonical_project_rotation_requires_exact_scope(self):
        scope="g-p-"+"a"*32
        args=dict(turns=3,seconds=600,compact_every=1,confirm=True,
                  conversation="https://chatgpt.com/g/"+scope+"-fixture/c/"+self.fixture.conv)
        code,_,body=self.post("arm",**args)
        self.assertEqual(code,200,body)
        self.assertEqual(json.loads(self.get()[2])["project_scope"],scope)
        before=self.fixture.cli("status")
        for foreign in ({}, {"project_scope":"g-p-"+"b"*32}):
            self.assertEqual(self.fixture.claim(**foreign)["status"],"project_scope_changed")
            self.assertEqual(self.fixture.cli("status"),before)
        first=self.fixture.claim(project_scope=scope)
        self.assertEqual(first["status"],"dispatch")
        self.assertEqual(self.fixture.native("check",id=first["id"])["status"],"authorized")
        self.fixture.user,self.fixture.assistant=bridge.uid(),bridge.uid()
        self.fixture.native("ack",id=first["id"],user=self.fixture.user)
        self.fixture.fresh()
        rotation=self.fixture.claim(project_scope=scope,fresh_chat_authorized=True)
        self.assertEqual(rotation["status"],"bootstrap_dispatch")
        self.assertEqual(rotation["project_scope"],scope)
        self.assertEqual(self.fixture.native("bootstrap_check",id=rotation["id"])["status"],"authorized")
        dst,user=bridge.uid(),bridge.uid()
        before=self.fixture.cli("status")
        for foreign in ({}, {"project_scope":"g-p-"+"b"*32}):
            self.assertFalse(self.fixture.native("bootstrap_ack",id=rotation["id"],destination=dst,user=user,**foreign)["ok"])
            self.assertEqual(self.fixture.cli("status"),before)
        for _ in range(2):
            self.assertEqual(self.fixture.native("bootstrap_ack",id=rotation["id"],destination=dst,user=user,project_scope=scope)["status"],"acknowledged")
        self.assertFalse(self.fixture.native("bootstrap_ack",id=rotation["id"],destination=dst,user=user)["ok"])
        self.assertEqual(self.fixture.cli("status",dst)["project_scope"],scope)

    def test_dashboard_arm_and_native_claim_share_ledger(self):
        args=dict(turns=2,seconds=600,compact_every=None,confirm=True,conversation=self.fixture.conv)
        status,_,body=self.post("arm",**args)
        self.assertEqual(status,200,body)
        self.assertEqual(self.fixture.claim()["status"],"dispatch")
        view=json.loads(self.get()[2])
        self.assertEqual(view["status"],"uncertain")
        self.assertEqual(view["remaining"],1)
        self.assertEqual(self.post("stop",confirm=True)[0],200)
        self.assertNotEqual(self.post("arm",**args)[0],200)


if __name__=="__main__":
    unittest.main(verbosity=2)
