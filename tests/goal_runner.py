#!/usr/bin/env python3
"""Black-box goal controller and signed-job runs using a local test adapter."""
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time
import unittest

BIN = Path(os.environ["MCP_GATEWAY_BIN"]).resolve()

ADAPTER = """#!/usr/bin/python3
import json, pathlib, sys, time
context = json.loads(''.join(sys.argv[1:]))
iteration = context['iteration']
with pathlib.Path('attempts').open('a') as stream: stream.write(str(iteration) + '\\n')
objective = context['objective']
plan = [
    {'id': 'fix', 'description': 'Correct the failed implementation', 'completed': False},
    {'id': 'verify', 'description': 'Verify the real fixture', 'completed': False},
]
if objective == 'wait': time.sleep(30)
if objective == 'recover':
    time.sleep(3)
    iteration = 3
if objective == 'fail':
    print('synthetic failed verification', file=sys.stderr)
    sys.exit(1)
if objective == 'stagnant':
    print(json.dumps({'progress': 'No observable change'}))
    sys.exit(0)
if objective == 'budget' or iteration == 1:
    print(json.dumps({'progress': 'Initialized roadmap', 'roadmap': plan}))
elif iteration == 2:
    print('test failed; expected repaired bytes', file=sys.stderr)
    sys.exit(1)
else:
    pathlib.Path('result').write_text('corrected')
    assert pathlib.Path('result').read_text() == 'corrected'
    for item in plan: item['completed'] = True
    criteria = context['acceptance_criteria']
    criteria[0]['evidence'] = 'File contains corrected after reading it back'
    print(json.dumps({'progress': 'Corrected and verified', 'roadmap': plan, 'acceptance_criteria': criteria,
        'checkpoint': {'completed_work':'corrected fixture','outstanding_work':'none',
            'test_results':'file read verified','next_action':'complete'}}))
"""


class GoalRunner(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory(prefix="veyl-goal-runner-")
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)
        self.home = self.root / "home"
        self.home.mkdir(mode=0o700)
        self.workspace = self.root / "workspace"
        self.workspace.mkdir(mode=0o700)
        self.env = dict(os.environ, HOME=str(self.home), XDG_RUNTIME_DIR=str(self.root / "no-manager"))
        self.adapter = self.root / "adapter"
        self.adapter.write_text(ADAPTER)
        self.adapter.chmod(0o700)
        self.cli("init", "--root", self.workspace)

    def cli(self, *args, success=True, timeout=25):
        result = subprocess.run([BIN, *args], env=self.env, capture_output=True, text=True, timeout=timeout)
        self.assertEqual(result.returncode == 0, success, (args, result.stdout, result.stderr))
        return result

    def create(self, objective):
        result = self.cli("goal", "create", objective, "--criterion", "Verify the expected fixture")
        return json.loads(result.stdout)["id"]

    def get(self, goal):
        return json.loads(self.cli("goal", "get", goal).stdout)

    def authorize(self):
        self.cli("mode", "yolo", "dev", "--yes")

    def args(self, goal, action="run"):
        return ["goal", action, goal, "--runner", self.adapter, "--confirm-runner"]

    def launch(self, goal):
        process = subprocess.Popen([BIN, *self.args(goal)], env=self.env,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        def cleanup():
            if process.poll() is None:
                process.kill()
                process.communicate(timeout=5)
            for handle in (process.stdout, process.stderr):
                handle.close()
        self.addCleanup(cleanup)
        deadline = time.monotonic() + 7
        while time.monotonic() < deadline:
            if process.poll() is not None:
                self.fail(process.communicate()[1])
            result = subprocess.run([BIN, "goal", "get", goal], env=self.env, capture_output=True, text=True)
            if result.returncode == 0:
                active = json.loads(result.stdout).get("execution", {}).get("active")
                if active and active["job_id"] and (self.workspace / "attempts").exists():
                    return process, active["job_id"]
            time.sleep(.08)
        self.fail("Expected an attached durable job")

    def test_01_correction_and_completion_require_explicit_runner_and_yolo(self):
        goal = self.create("correct")
        self.assertEqual(goal, self.create("correct"))
        self.assertIn("confirm-runner", self.cli("goal", "run", goal, "--runner", self.adapter, success=False).stderr)
        self.assertIn("static YOLO", self.cli(*self.args(goal), success=False).stderr)
        self.assertFalse((self.workspace / "attempts").exists())
        self.authorize()
        result = json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(result["state"], "completed")
        self.assertEqual([x["outcome"] for x in result["execution"]["history"]], ["progress", "failed", "completed"])
        self.assertEqual(len(set(result["jobs"])), 3)
        self.assertEqual((self.workspace / "attempts").read_text().splitlines(), ["1", "2", "3"])
        self.assertEqual(result["checkpoints"][-1]["handoff"]["test_results"], "file read verified")
        self.assertEqual(result["acceptance_criteria"][0]["evidence"], "File contains corrected after reading it back")
        self.assertEqual(self.get(goal), result)

    def test_02_limits_and_explicit_retry(self):
        self.authorize()
        goal = self.create("budget")
        outcome = json.loads(self.cli(*self.args(goal), "--iterations", "1").stdout)
        self.assertEqual(outcome["state"], "paused")
        self.assertIn("budget", outcome["execution"]["stop_reason"])
        self.assertEqual(json.loads(self.cli(*self.args(goal)).stdout), outcome)
        second = json.loads(self.cli(*self.args(goal, "retry"), "--iterations", "1").stdout)
        self.assertEqual([t["number"] for t in second["execution"]["history"]], [1, 2])
        goal = self.create("fail")
        outcome = json.loads(self.cli(*self.args(goal), "--retries", "1").stdout)
        self.assertEqual(len(outcome["jobs"]), 2)
        self.assertIn("retry budget", outcome["execution"]["stop_reason"])
        goal = self.create("stagnant")
        outcome = json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(len(outcome["jobs"]), 3)
        self.assertIn("no verifiable progress", outcome["execution"]["stop_reason"])

    def test_deadline_stops_the_active_turn(self):
        self.authorize()
        goal = self.create("wait")
        started = time.monotonic()
        outcome = json.loads(self.cli(*self.args(goal), "--seconds", "2").stdout)
        self.assertLess(time.monotonic() - started, 12)
        self.assertEqual(outcome["state"], "paused")
        self.assertEqual(len(outcome["jobs"]), 1)
        self.assertEqual(outcome["execution"]["history"][-1]["outcome"], "timed_out")
        self.assertIn("time limit", outcome["execution"]["stop_reason"])
        self.assertEqual(self.get(goal), outcome)

    def test_03_restart_reconciles_without_a_duplicate_launch(self):
        self.authorize()
        goal = self.create("recover")
        process, job = self.launch(goal)
        self.assertIn("already owns", self.cli(*self.args(goal), success=False).stderr)
        process.send_signal(signal.SIGKILL)
        process.communicate(timeout=5)
        result = json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(result["state"], "completed")
        self.assertEqual(result["jobs"], [job], result)
        self.assertEqual((self.workspace / "attempts").read_text(), "1\n")

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_continuation_crash_before_dispatch_and_uncertain_hold(self):
        self.authorize()
        for phase in ("prepared", "claimed", "dispatching"):
            with self.subTest(phase=phase):
                goal = self.create("budget-" + phase)
                crashed = subprocess.run([BIN, *self.args(goal), "--iterations", "1"],
                    env=dict(self.env, VEYL_TEST_CONTINUATION_CRASH=phase),
                    capture_output=True, text=True, timeout=12)
                self.assertEqual(crashed.returncode, -9, crashed.stderr)
                active = self.get(goal)["execution"]["active"]
                self.assertEqual(active["continuation"]["phase"], phase)
                key = active["continuation"]["request_id"]
                self.assertFalse((self.workspace / "attempts").exists())
                if phase == "dispatching":
                    self.cli(*self.args(goal), success=False)
                    held = self.get(goal)["execution"]["active"]["continuation"]
                    self.assertEqual(held["phase"], "uncertain")
                    self.assertEqual(held["request_id"], key)
                    self.cli(*self.args(goal, "retry"), success=False)
                    self.cli(*self.args(goal), success=False)
                    self.assertEqual(self.get(goal)["execution"]["active"]["continuation"], held)
                    current = self.get(goal)
                    args = ("goal", "abandon-continuation", goal,
                            "--revision", str(current["revision"]),
                            "--generation", str(held["generation"]))
                    self.cli(*args, success=False)
                    self.cli("goal", "abandon-continuation", goal, "--revision",
                             str(current["revision"] - 1), "--generation",
                             str(held["generation"]), "--confirm-abandon", success=False)
                    abandoned = json.loads(self.cli(*args, "--confirm-abandon").stdout)
                    self.assertEqual(abandoned["state"], "paused")
                    self.assertIsNone(abandoned["execution"]["active"])
                    self.assertEqual(abandoned["execution"]["history"][-1]["continuation"], held)
                    self.assertEqual(json.loads(self.cli(*self.args(goal)).stdout), abandoned)
                else:
                    result = json.loads(self.cli(*self.args(goal)).stdout)
                    self.assertEqual(result["state"], "paused")
                    self.assertEqual(result["execution"]["history"][-1]["continuation"]["phase"], "cancelled")
                self.assertFalse((self.workspace / "attempts").exists())

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_continuation_crash_after_launch_before_attach(self):
        self.authorize()
        goal = self.create("recover")
        crashed = subprocess.run([BIN, *self.args(goal)],
            env=dict(self.env, VEYL_TEST_CONTINUATION_CRASH="launched"),
            capture_output=True, text=True, timeout=12)
        self.assertEqual(crashed.returncode, -9, crashed.stderr)
        active = self.get(goal)["execution"]["active"]
        self.assertIsNone(active["job_id"])
        self.assertEqual(active["continuation"]["phase"], "dispatching")
        result = json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(result["state"], "completed")
        self.assertEqual(len(result["jobs"]), 1)
        self.assertEqual(result["execution"]["history"][-1]["continuation"]["phase"], "confirmed")
        self.assertEqual((self.workspace / "attempts").read_text(), "1\n")

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_continuation_receipt_survives_retention(self):
        self.authorize()
        config = self.home / ".local/state/veyl/clients.json"
        settings = json.loads(config.read_text())
        settings["clients"][0]["job_retention_count"] = 1
        config.write_text(json.dumps(settings))
        goal = self.create("recover")
        crashed = subprocess.run([BIN, *self.args(goal)],
            env=dict(self.env, VEYL_TEST_CONTINUATION_CRASH="before_confirm"),
            capture_output=True, text=True, timeout=12)
        self.assertEqual(crashed.returncode, -9, crashed.stderr)
        original = self.get(goal)["execution"]["active"]["job_id"]
        for index in range(2):
            other = self.create("budget-" + str(index))
            self.cli(*self.args(other), "--iterations", "1")
        final = json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(final["state"], "completed")
        self.assertEqual(final["jobs"], [original])
        self.assertEqual(len((self.workspace / "attempts").read_text().splitlines()), 3)

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_continuation_crash_before_confirm(self):
        self.authorize()
        goal = self.create("recover")
        crashed = subprocess.run([BIN, *self.args(goal)],
            env=dict(self.env, VEYL_TEST_CONTINUATION_CRASH="before_confirm"),
            capture_output=True, text=True, timeout=12)
        self.assertEqual(crashed.returncode, -9, crashed.stderr)
        active = self.get(goal)["execution"]["active"]
        self.assertIsNotNone(active["job_id"])
        self.assertEqual(active["continuation"]["phase"], "dispatching")
        result = json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(result["state"], "completed")
        self.assertEqual(result["jobs"], [active["job_id"]])
        self.assertEqual(result["execution"]["history"][-1]["continuation"]["phase"], "confirmed")
        self.assertEqual((self.workspace / "attempts").read_text(), "1\n")

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_continuation_crash_after_confirm_keeps_history_and_releases_pin(self):
        self.authorize()
        goal = self.create("recover")
        crashed = subprocess.run([BIN, *self.args(goal)],
            env=dict(self.env, VEYL_TEST_CONTINUATION_CRASH="after_confirm"),
            capture_output=True, text=True, timeout=12)
        self.assertEqual(crashed.returncode, -9, crashed.stderr)
        final = self.get(goal)
        self.assertEqual(final["state"], "completed")
        self.assertIsNone(final["execution"]["active"])
        config = json.loads((self.home / ".local/state/veyl/clients.json").read_text())
        receipt = Path(config["job_state_dir"]) / final["jobs"][0] / "receipt.json"
        self.assertTrue(json.loads(receipt.read_text())["goal_pending"])
        self.cli(*self.args(goal), success=False)
        self.assertFalse(json.loads(receipt.read_text()).get("goal_pending", False))
        self.assertEqual(self.get(goal), final)
        self.assertEqual((self.workspace / "attempts").read_text(), "1\n")

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_signed_stdout_substitution_holds_without_replay(self):
        self.authorize()
        goal=self.create("recover")
        crashed=subprocess.run([BIN,*self.args(goal)],
            env=dict(self.env,VEYL_TEST_CONTINUATION_CRASH="before_confirm"),
            capture_output=True,text=True,timeout=12)
        self.assertEqual(crashed.returncode,-9,crashed.stderr)
        active=self.get(goal)["execution"]["active"]
        config=json.loads((self.home/".local/state/veyl/clients.json").read_text())
        log=Path(config["job_state_dir"])/active["job_id"]/"stdout.log"
        original=log.read_bytes()
        log.write_bytes(b"{}"+b" "*(len(original)-2))
        try:
            self.cli(*self.args(goal),success=False)
            self.assertEqual(self.get(goal)["execution"]["active"]["continuation"]["phase"],"uncertain")
            self.assertEqual((self.workspace/"attempts").read_text(),"1\n")
        finally:
            log.write_bytes(original)
        final=json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(final["state"],"completed")
        self.assertEqual(final["jobs"],[active["job_id"]])
        self.assertEqual((self.workspace/"attempts").read_text(),"1\n")

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_pause_and_cancel_win_before_dispatch(self):
        self.authorize()
        for action, expected in (("pause", "paused"), ("cancel", "cancelled")):
            with self.subTest(action=action):
                goal = self.create("fence-" + action)
                process = subprocess.Popen([BIN, *self.args(goal)],
                    env=dict(self.env, VEYL_TEST_CONTINUATION_STOP="claimed"),
                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                try:
                    deadline = time.monotonic() + 5
                    while time.monotonic() < deadline and process.poll() is None:
                        status = Path(f"/proc/{process.pid}/status")
                        if status.exists() and "\nState:\tT" in status.read_text():
                            break
                        time.sleep(.02)
                    else:
                        self.fail("Expected test controller stopped at Claimed")
                    active = self.get(goal)["execution"]["active"]
                    self.assertEqual(active["continuation"]["phase"], "claimed")
                    self.assertIn("already owns", self.cli(*self.args(goal), success=False).stderr)
                    self.assertEqual(json.loads(self.cli("goal", action, goal).stdout)["state"], expected)
                    process.send_signal(signal.SIGCONT)
                    _, error = process.communicate(timeout=5)
                    self.assertNotEqual(process.returncode, 0)
                    self.assertIn("fence", error.lower())
                    final = json.loads(self.cli(*self.args(goal)).stdout)
                    self.assertEqual(final["state"], expected)
                    self.assertEqual(final["jobs"], [])
                    self.assertEqual(final["execution"]["history"][-1]["continuation"]["phase"], "cancelled")
                    self.assertFalse((self.workspace / "attempts").exists())
                finally:
                    if process.poll() is None:
                        process.kill()
                    process.communicate(timeout=5)

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_dispatch_fence_excludes_lifecycle_mutation_until_receipt(self):
        self.authorize()
        goal = self.create("wait")
        process = subprocess.Popen([BIN, *self.args(goal)],
            env=dict(self.env, VEYL_TEST_CONTINUATION_STOP="dispatching"),
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline and process.poll() is None:
                status = Path(f"/proc/{process.pid}/status")
                if status.exists() and "\nState:\tT" in status.read_text():
                    break
                time.sleep(.02)
            else:
                self.fail("Expected test controller stopped with dispatch fence")
            self.assertIn("State in use", self.cli("goal", "pause", goal, success=False).stderr)
            self.assertFalse((self.workspace / "attempts").exists())
            process.send_signal(signal.SIGCONT)
            deadline = time.monotonic() + 7
            while time.monotonic() < deadline:
                observed = subprocess.run([BIN, "goal", "get", goal], env=self.env,
                                          capture_output=True, text=True, timeout=5)
                if observed.returncode == 0:
                    active = json.loads(observed.stdout)["execution"]["active"]
                    if active and active["job_id"] and (self.workspace / "attempts").exists():
                        break
                time.sleep(.05)
            else:
                self.fail("Expected signed job receipt after admission")
            self.assertEqual(json.loads(self.cli("goal", "cancel", goal).stdout)["state"], "cancelled")
            output, error = process.communicate(timeout=12)
            self.assertEqual(process.returncode, 0, error)
            self.assertEqual(json.loads(output)["state"], "cancelled")
            self.assertEqual((self.workspace / "attempts").read_text(), "1\n")
        finally:
            if process.poll() is None:
                process.kill()
            process.communicate(timeout=5)

    def test_04_detached_pause_retry_and_cancel(self):
        self.authorize()
        goal = self.create("wait")
        process, job = self.launch(goal)
        process.kill()
        process.communicate(timeout=5)
        paused = json.loads(self.cli("goal", "pause", goal).stdout)
        self.assertEqual(paused["state"], "paused")
        self.assertEqual(paused["jobs"], [job])
        reconciled = json.loads(self.cli(*self.args(goal)).stdout)
        self.assertEqual(reconciled["execution"]["history"][-1]["outcome"], "paused")
        self.assertEqual((self.workspace / "attempts").read_text(), "1\n")
        self.cli("goal", "resume", goal)
        resumed, next_job = self.launch(goal)
        self.assertNotEqual(job, next_job)
        self.assertEqual(json.loads(self.cli("goal", "cancel", goal).stdout)["state"], "cancelled")
        output, error = resumed.communicate(timeout=12)
        self.assertEqual(resumed.returncode, 0, error)
        self.assertEqual(json.loads(output)["execution"]["history"][-1]["outcome"], "cancelled")


if __name__ == "__main__":
    unittest.main(verbosity=2)
