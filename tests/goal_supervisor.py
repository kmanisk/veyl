#!/usr/bin/env python3
"""Real gateway-managed bounded goal runner, disposable state only."""
import fcntl
import hashlib
import http.client
import json
import os
import shlex
import signal
import subprocess
import time
import unittest

import durable_goals as dg


ADAPTER = """#!/usr/bin/python3
import json,pathlib,sys,time
ctx=json.loads(''.join(sys.argv[1:]))
with pathlib.Path('managed-attempts').open('a') as f:
    f.write(str(ctx['iteration'])+'\\n')
if ctx['objective'].startswith('ask') and ctx['iteration']==1:
    print(json.dumps({'progress':'Need operator input','human_request':{'question':'Choose fixture value'}}))
elif ctx['objective'].startswith('ask'):
    assert ctx['human_request']['answer']=='Use verified fixture'
    print(json.dumps({'progress':'Operator answer received','roadmap':[{'id':'one','description':'Answer applied','completed':True}],
      'acceptance_criteria':[dict(ctx['acceptance_criteria'][0],evidence='Observed answer')]}))
elif ctx['objective'].startswith('blocked'):
    print(json.dumps({'progress':'Approval needed','blockers':['Operator authorization required']}))
elif ctx['objective'].startswith('wait'):
    time.sleep(30)
elif ctx['objective'].startswith('fail once') and ctx['iteration']==1:
    sys.exit(1)
elif ctx['iteration']==1 or ctx['objective'].startswith('fail once') and ctx['iteration']==2:
    if ctx['objective'].startswith('restart'):
        time.sleep(2)
    print(json.dumps({'progress':'First result','roadmap':[
        {'id':'one','description':'First task','completed':True},
        {'id':'two','description':'Second task','completed':False}]}))
else:
    criteria=ctx['acceptance_criteria']
    criteria[0]['evidence']='Reported by runner, not independent proof'
    plan=ctx['roadmap']
    for task in plan: task['completed']=True
    print(json.dumps({'progress':'Second result','roadmap':plan,'acceptance_criteria':criteria}))
"""


class GoalSupervisor(unittest.TestCase):
    def setUp(self):
        self.fixture = dg.DurableGoals()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.f = self.fixture.f
        self.headers = self.f.pair()
        self.adapter = self.f.base / "managed-adapter"
        self.adapter.write_text(ADAPTER)
        self.adapter.chmod(0o700)
        self.digest = hashlib.sha256(self.adapter.read_bytes()).hexdigest()

    def call(self, *args, **kw):
        return self.fixture.call(*args, **kw)

    def create(self, description, review=True):
        return self.call("goal_create", {"description":description, "request_id":description,
            "require_review":review, "acceptance_criteria":[{"description":"Independent checks pass"}]})

    def get(self, g):
        return self.call("goal_get", {"goal_id":g["id"]})

    def request(self, body=None, expected=200, headers=None):
        status, _, data=self.f.request(self.f.admin,"GET" if body is None else "POST",
            "/api/dashboard/goal-autonomy",body,**(self.headers if headers is None else headers))
        self.assertEqual(status,expected,data)
        return json.loads(data) if status in (200,409) else None

    def start(self,g,expected=200,**overrides):
        request={"goal_id":g["id"],"revision":g["revision"],"runner":str(self.adapter),
            "runner_sha256":self.digest,"iterations":4,"seconds":60,"retries":1,
            "recover":False,"confirm_native_runner":True}
        request.update(overrides)
        return self.request({"operation":"recover" if request["recover"] else "start",
                             "request":request},expected)

    def wait_for(self, predicate, seconds=10):
        until=time.monotonic()+seconds
        while time.monotonic()<until:
            try:
                value=predicate()
                if value: return value
            except AssertionError:
                pass
            time.sleep(.05)
        self.fail("Managed condition did not become true")

    def test_admitted_goal_runs_without_client_turns_and_requires_review(self):
        g=self.create("two turns")
        self.request(expected=401,headers={})
        self.start(g,expected=409,runner_sha256="0"*64)
        self.start(g,expected=409,revision=g["revision"]+1)
        self.start(g,expected=409,confirm_native_runner=False)
        self.start(self.create("no review",False),expected=409)
        self.assertFalse((self.f.workspace/"managed-attempts").exists())
        admission=self.start(g)
        self.assertEqual(admission["status"],"admitted")
        # No MCP calls during execution: wait only for the independent worker
        # file to contain two attempts, then inspect the signed goal history.
        attempts=self.f.workspace/"managed-attempts"
        self.wait_for(lambda: attempts.exists() and attempts.read_text()=="1\n2\n")
        self.wait_for(lambda: not self.request()["active"])
        final=self.get(g)
        self.assertEqual(final["state"],"paused",final)
        self.assertEqual(final["execution"]["stop_reason"],"Independent review required")
        self.assertEqual(len(set(final["jobs"])),2)
        self.assertEqual(len(final["execution"]["history"]),2)
        self.call("goal_complete",{"goal_id":g["id"],"revision":final["revision"]},fail=True)

    def test_operator_answer_resumes_exact_generation(self):
        g=self.create("ask operator")
        admission=self.start(g,resume_on_restart=True)
        self.wait_for(lambda:not self.request()["active"])
        held=self.get(g)
        self.assertEqual(held["state"],"blocked",held)
        question=held["execution"]["human_request"]
        self.assertEqual(question["question"],"Choose fixture value")
        self.assertIsNone(question["answer"])
        self.assertEqual(len(held["job_receipts"]),1)
        self.call("goal_update",{"goal_id":g["id"],"revision":held["revision"],"blockers":[]},fail=True)
        self.start(held,recover=True,expected=409)
        self.start(held,recover=True,answer={"request_id":"0"*32,"text":"Use verified fixture"},expected=409)
        self.restart()
        self.assertEqual(self.get(g)["execution"]["human_request"],question)
        self.assertFalse(self.request()["active"])
        resumed=self.start(held,recover=True,answer={"request_id":question["id"],"text":"Use verified fixture"})
        self.assertEqual(resumed["generation"],admission["generation"])
        self.wait_for(lambda:not self.request()["active"])
        final=self.get(g)
        self.assertEqual(final["state"],"paused",final)
        self.assertEqual(final["execution"]["stop_reason"],"Independent review required")
        self.assertEqual(final["execution"]["budget"]["through"],held["execution"]["budget"]["through"])
        self.assertEqual(final["execution"]["budget"]["deadline"],held["execution"]["budget"]["deadline"])
        self.assertEqual(final["execution"]["human_request"]["answer"],"Use verified fixture")
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n2\n")
        self.assertEqual(len(final["job_receipts"]),2)
        self.start(final,recover=True,answer={"request_id":question["id"],"text":"Replay"},expected=409)

    def test_answer_after_disable_requires_explicit_new_budget(self):
        g=self.create("ask revoked budget")
        old=self.start(g)
        self.wait_for(lambda:not self.request()["active"])
        held=self.get(g)
        request_id=held["execution"]["human_request"]["id"]
        answer={"request_id":request_id,"text":"Use verified fixture"}
        self.request({"operation":"disable","confirm":True})
        self.request({"operation":"enable","confirm":True})
        self.start(held,recover=True,answer=answer,expected=409)
        self.assertIsNone(self.get(g)["execution"]["human_request"]["answer"])
        fresh=self.start(held,answer=answer)
        self.assertNotEqual(old["generation"],fresh["generation"])
        self.wait_for(lambda:not self.request()["active"])
        final=self.get(g)
        self.assertEqual(final["state"],"paused")
        self.assertEqual(final["execution"]["stop_reason"],"Independent review required")
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n2\n")

    def configure_review(self, confined=False, crash=None):
        f=self.f
        fixture=self.fixture
        f.stop(fixture.gateway)
        config=json.loads(f.config.read_text())
        config["clients"][1]["tools"]=["review_run","job_wait","job_logs","job_status","list_jobs"]
        config["job_profiles"]["check"]={
            "executable":"/usr/bin/cat","args":["expected.txt"],"timeout_seconds":4}
        if confined:
            private = f.base / "review-private"
            private.write_text("disposable private sentinel")
            command = (
                'test -z "${VEYL_REVIEW_FIXTURE_SECRET+x}" && '
                'test ! -e ' + shlex.quote(str(private)) + ' && '
                'test ! -e /proc/' + str(os.getpid()) + ' && '
                '! (printf changed > expected.txt) 2>/dev/null && '
                'exec /usr/bin/cat expected.txt'
            )
            config["job_profiles"]["check"].update(executable="/usr/bin/bash", args=["-c",command])
        f.config.write_text(json.dumps(config))
        (f.workspace/"expected.txt").write_text("fixture verified\n")
        (f.workspace/".gitignore").write_text("managed-attempts\n")
        subprocess.run(["git","init","-q",str(f.workspace)],check=True,timeout=5)
        subprocess.run(["git","-C",str(f.workspace),"add","expected.txt",".gitignore"],check=True,timeout=5)
        subprocess.run(["git","-C",str(f.workspace),"-c","user.name=Fixture",
            "-c","user.email=fixture@example.invalid","commit","-qm","fixture"],check=True,timeout=5)
        child_env = {"VEYL_REVIEW_FIXTURE_SECRET":"fixture secret"}
        if crash:
            child_env["VEYL_TEST_AUTOMATIC_REVIEW_CRASH"] = crash
        previous = {key: os.environ.get(key) for key in child_env}
        os.environ.update(child_env)
        try:
            fixture.gateway=f.start()
        finally:
            for key, value in previous.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value
        fixture.session=f.connect()
        fixture.other=f.connect(dg.product.OTHER_TOKEN)
        self.headers=f.pair()
        return {"reviewer":"secondary","profile":"check",
                "stdout_sha256":hashlib.sha256(b"fixture verified\n").hexdigest()}

    def test_managed_goal_signed_review_completes(self):
        self.configure_review()
        f=self.f
        g=self.create("managed verified goal")
        self.start(g)
        self.wait_for(lambda:not self.request()["active"])
        ready=self.get(g)
        self.assertEqual(ready["state"],"paused")
        self.assertEqual(ready["execution"]["stop_reason"],"Independent review required")
        self.call("goal_complete",{"goal_id":g["id"],"revision":ready["revision"]},fail=True)
        def review(*args,success=True):
            result=subprocess.run([dg.product.BIN,"goal","review",*map(str,args),
                "--config",f.config],capture_output=True,text=True,timeout=15)
            self.assertEqual(result.returncode==0,success,result.stderr)
            return json.loads(result.stdout) if success else None
        digest=hashlib.sha256(b"fixture verified\n").hexdigest()
        plan=review("prepare",g["id"],ready["revision"],"secondary","check",digest,"--confirm-review")
        review("accept",g["id"],plan["revision"],"--confirm-review",success=False)
        job=self.call("review_run",{"goal_id":g["id"],"request_id":plan["review"]["request_id"]},other=True)
        self.call("job_wait",{"job_id":job["job_id"],"timeout_seconds":5},other=True)
        rev=self.get(g)["revision"]
        final=review("accept",g["id"],rev,"--confirm-review")
        self.assertEqual(final["state"],"completed")
        self.assertEqual(final["review"]["proof"]["job_id"],job["job_id"])
        self.assertEqual(len(final["review"]["proof"]["receipt_sha256"]),64)

    def test_review_cannot_complete_until_link_has_authenticated_terminal_evidence(self):
        selection = self.configure_review()
        f = self.f
        goal = self.create("link requires evidence at review")
        job = self.call("task_run", {"argv": ["/usr/bin/sleep", "30"],
            "request_id": "job-pending-at-review", "wait_seconds": 0, "timeout_seconds": 35})
        job_id = job["job_id"]
        goal = self.call("goal_update", {"goal_id": goal["id"], "revision": goal["revision"],
            "jobs": [job_id]})
        self.start(goal)
        self.wait_for(lambda: not self.request()["active"])
        ready = self.get(goal)
        self.assertNotIn(job_id, ready["job_receipts"])

        def review(*args):
            return subprocess.run([dg.product.BIN, "goal", "review", *map(str, args),
                "--confirm-review", "--config", f.config], capture_output=True, text=True,
                timeout=15)

        prepared = review("prepare", goal["id"], ready["revision"], selection["reviewer"],
                          selection["profile"], selection["stdout_sha256"])
        self.assertEqual(prepared.returncode, 0, prepared.stderr)
        plan = json.loads(prepared.stdout)
        check = self.call("review_run", {"goal_id": goal["id"],
            "request_id": plan["review"]["request_id"]}, other=True)
        self.call("job_wait", {"job_id": check["job_id"], "timeout_seconds": 5}, other=True)
        before = self.get(goal)
        rejected = review("accept", goal["id"], before["revision"])
        self.assertNotEqual(rejected.returncode, 0, rejected.stdout)
        self.assertIn("authenticated terminal receipts", rejected.stderr)
        held = self.get(goal)
        self.assertEqual((held["state"], held["revision"], held["review"]),
                         ("paused", before["revision"], before["review"]))
        self.assertNotIn(job_id, held["job_receipts"])

        self.call("job_cancel", {"job_id": job_id})
        self.call("job_wait", {"job_id": job_id, "timeout_seconds": 5})
        accepted = review("accept", goal["id"], before["revision"])
        self.assertEqual(accepted.returncode, 0, accepted.stderr)
        final = json.loads(accepted.stdout)
        self.assertEqual(final["state"], "completed")
        self.assertEqual(final["review"]["proof"]["job_id"], check["job_id"])
        self.assertEqual(final["job_receipts"][job_id]["state"], "canceled")

    def test_local_runner_holds_completion_without_replaying_verified_turns(self):
        goal = self.create("link requires evidence at local completion", review=False)
        job = self.call("task_run", {"argv": ["/usr/bin/sleep", "30"],
            "request_id": "job-pending-at-local-completion", "wait_seconds": 0,
            "timeout_seconds": 35})
        job_id = job["job_id"]
        goal = self.call("goal_update", {"goal_id": goal["id"], "revision": goal["revision"],
            "jobs": [job_id]})
        result = subprocess.run([dg.product.BIN, "goal", "run", goal["id"],
            "--runner", self.adapter, "--confirm-runner", "--config", self.f.config],
            capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode, 0, result.stderr)
        held = self.get(goal)
        self.assertEqual(held["state"], "paused", held["execution"])
        self.assertIn("authenticated terminal receipts", held["execution"]["stop_reason"])
        self.assertNotIn(job_id, held["job_receipts"])
        self.assertEqual(len(held["execution"]["history"]), 2)
        self.assertIsNone(held["execution"]["active"])

        self.call("job_cancel", {"job_id": job_id})
        self.call("job_wait", {"job_id": job_id, "timeout_seconds": 5})
        resumed = self.call("goal_resume", {"goal_id": goal["id"], "revision": held["revision"]})
        finished = self.call("goal_complete", {"goal_id": goal["id"], "revision": resumed["revision"]})
        self.assertEqual(finished["state"], "completed")
        self.assertEqual(finished["job_receipts"][job_id]["state"], "canceled")
        self.assertEqual(len(finished["job_receipts"]), 3)
        self.assertEqual((self.f.workspace / "managed-attempts").read_text(), "1\n2\n")

    def test_automatic_review_uses_only_distinct_confined_reviewer(self):
        selection = self.configure_review(confined=True)
        g = self.create("automatic check")
        self.start(g, expected=409, auto_review=dict(selection, reviewer="primary"))
        self.start(g, expected=409, auto_review=dict(selection, profile="nonexistent"))
        self.assertFalse((self.f.workspace / "managed-attempts").exists())
        self.start(g, auto_review=selection)
        self.wait_for(lambda: not self.request()["active"], seconds=15)
        final = self.get(g)
        self.assertEqual(final["state"], "completed", final)
        self.assertTrue(final["review"]["automatic"])
        self.assertEqual(final["review"]["reviewer"], "secondary")
        proof = final["review"]["proof"]["job_id"]
        self.call("job_status", {"job_id":proof}, fail=True)
        self.assertEqual(self.call("job_status", {"job_id":proof}, other=True)["state"], "completed")
        self.assertEqual((self.f.workspace / "expected.txt").read_text(), "fixture verified\n")

    def test_automatic_review_completes_when_linked_job_settles(self):
        self.complete_automatic_review_with_pending_link(crash=False)

    def test_automatic_review_recovers_pending_link_after_gateway_sigkill(self):
        self.complete_automatic_review_with_pending_link(crash=True)

    def complete_automatic_review_with_pending_link(self, *, crash):
        selection = self.configure_review()
        goal = self.create("automatic check with pending evidence")
        job = self.call("task_run", {"argv": ["/usr/bin/sleep", "30"],
            "request_id": "pending-automatic-review", "wait_seconds": 0, "timeout_seconds": 35})
        job_id = job["job_id"]
        goal = self.call("goal_update", {"goal_id": goal["id"], "revision": goal["revision"],
            "jobs": [job_id]})
        admission = self.start(goal, auto_review=selection, resume_on_restart=crash)

        def completed_review_job():
            for path in (self.f.base / "jobs").glob("*/receipt.json"):
                receipt = json.loads(path.read_text())
                if receipt["client_id"] == "secondary" and receipt["state"] == "completed":
                    return path.parent.name
            return None

        review_job_id = self.wait_for(completed_review_job)
        held = self.get(goal)
        self.assertEqual(held["state"], "paused")
        self.assertNotIn(job_id, held["job_receipts"])
        self.assertTrue(self.request()["active"])
        if crash:
            self.restart(crash=True)
            self.wait_for(lambda: goal["id"] in self.request()["active"])
            current_generation = self.get(goal)["execution"]["budget"]["managed"]["generation"]
            self.assertEqual(current_generation, admission["generation"])
        self.call("job_cancel", {"job_id": job_id})
        self.call("job_wait", {"job_id": job_id, "timeout_seconds": 5})
        self.wait_for(lambda: not self.request()["active"])
        final = self.get(goal)
        self.assertEqual(final["state"], "completed", final["review"])
        self.assertEqual(final["review"]["proof"]["job_id"], review_job_id)
        self.assertEqual(final["job_receipts"][job_id]["state"], "canceled")
        self.assertEqual((self.f.workspace / "managed-attempts").read_text(), "1\n2\n")

    def test_automatic_review_refuses_success_with_wrong_stdout(self):
        selection = self.configure_review()
        g = self.create("automatic wrong digest")
        self.start(g, auto_review=dict(selection, stdout_sha256="0" * 64))
        self.wait_for(lambda: not self.request()["active"], seconds=15)
        held = self.get(g)
        self.assertEqual(held["state"], "paused", held)
        self.assertTrue(held["review"]["dispatching"])
        self.assertIsNone(held["review"]["proof"])
        request = {"goal_id":g["id"],"request_id":held["review"]["request_id"]}
        self.call("review_run", request, fail=True)
        self.call("review_run", request, other=True, fail=True)
        self.start(held, recover=True)
        self.wait_for(lambda: not self.request()["active"], seconds=15)
        self.assertEqual(self.get(g)["review"], held["review"])

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_automatic_review_restart_reconciles_signed_receipt(self):
        selection = self.configure_review(crash="before_accept")
        g = self.create("automatic restart with receipt")
        self.start(g, auto_review=selection, resume_on_restart=True)
        self.assertEqual(self.fixture.gateway.wait(timeout=15), -9)
        self.restart(crash=True)
        final = self.wait_for(lambda: self.get(g) if self.get(g)["state"] == "completed" else None,
                              seconds=15)
        self.assertTrue(final["review"]["automatic"])
        self.assertEqual((self.f.workspace / "managed-attempts").read_text(), "1\n2\n")

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST") == "1",
                         "requires dedicated test-hooks binary")
    def test_automatic_review_restart_never_replays_ambiguous_dispatch(self):
        selection = self.configure_review(crash="dispatching")
        g = self.create("automatic ambiguous dispatch")
        self.start(g, auto_review=selection, resume_on_restart=True)
        self.assertEqual(self.fixture.gateway.wait(timeout=15), -9)
        self.restart(crash=True)
        held = self.get(g)
        self.assertEqual(held["state"], "paused", held)
        self.assertTrue(held["review"]["dispatching"])
        self.assertIsNone(held["review"]["proof"])
        self.wait_for(lambda: not self.request()["active"])
        self.assertEqual(self.get(g)["revision"], held["revision"])

    def test_reported_blocker_parks_without_second_turn(self):
        g=self.create("blocked approval fixture")
        self.start(g)
        self.wait_for(lambda:not self.request()["active"])
        blocked=self.get(g)
        self.assertEqual(blocked["state"],"blocked",blocked)
        self.assertEqual(blocked["blockers"],["Operator authorization required"])
        self.assertEqual(len(blocked["jobs"]),1)
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n")
        self.start(blocked,expected=409)

    def restart(self, crash=False):
        f = self.fixture
        if crash:
            if f.gateway.poll() is None:
                f.gateway.send_signal(signal.SIGKILL)
            f.gateway.wait(timeout=5)
        else:
            f.f.stop(f.gateway)
        f.gateway = f.f.start()
        f.session = f.f.connect()
        f.other = f.f.connect(dg.product.OTHER_TOKEN)
        self.headers = self.f.pair()

    def test_restart_reconciles_same_signed_turn_and_continues(self):
        g=self.create("restart after first dispatch")
        admission=self.start(g,resume_on_restart=True)
        original=self.wait_for(lambda: (self.get(g).get("execution",{}).get("active") or {}).get("job_id"))
        # This test is specifically a crash after worker initialization.
        # Attachment alone only proves admission, not a running worker.
        attempts=self.f.workspace/"managed-attempts"
        self.wait_for(lambda: attempts.exists() and attempts.read_text()=="1\n")
        self.restart(crash=True)
        self.wait_for(lambda:not self.request()["active"], seconds=15)
        final=self.get(g)
        self.assertEqual(final["state"],"paused",final)
        self.assertEqual(final["execution"]["stop_reason"],"Independent review required")
        self.assertEqual(final["jobs"][0],original)
        self.assertEqual(len(set(final["jobs"])),2)
        self.assertEqual(final["execution"]["budget"]["managed"]["generation"],admission["generation"])
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n2\n")

    def test_retries_are_bounded_and_backed_off(self):
        g=self.create("fail once then progress")
        start=time.monotonic()
        self.start(g)
        self.wait_for(lambda:not self.request()["active"],seconds=15)
        final=self.get(g)
        self.assertEqual(final["state"],"paused",final)
        self.assertEqual([t["outcome"] for t in final["execution"]["history"]],
                         ["failed","progress","progress"])
        self.assertGreaterEqual(time.monotonic()-start,1)
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n2\n3\n")

    def test_global_disable_wakes_controller_and_prevents_more_turns(self):
        g=self.create("wait for disable")
        self.start(g)
        # The active record may be null before the first admission.
        current=self.wait_for(lambda: (self.get(g).get("execution",{}).get("active") or {}).get("job_id"))
        self.assertTrue(current)
        self.assertEqual(self.get(g)["live_state"],"running")
        self.start(self.get(g),expected=409)
        second=self.create("wait second controller")
        self.start(second)
        self.wait_for(lambda: (self.get(second).get("execution",{}).get("active") or {}).get("job_id"))
        self.start(self.create("third controller"),expected=409)
        self.assertEqual(len(self.request()["active"]),2)
        self.request({"operation":"disable","confirm":True})
        self.wait_for(lambda:not self.request()["active"])
        final=self.get(g)
        self.assertEqual(final["state"],"paused")
        self.assertEqual(len(final["jobs"]),1)
        self.assertEqual(self.get(second)["state"],"paused")
        self.assertTrue(self.request()["disabled"])
        new=self.create("new goal")
        self.start(new,expected=409)
        self.restart()
        self.assertTrue(self.request()["disabled"])
        self.start(new,expected=409)
        self.request({"operation":"enable","confirm":True})
        self.assertFalse(self.request()["disabled"])

    @unittest.skipUnless(os.environ.get("VEYL_CONTINUATION_CRASH_TEST")=="1",
                         "requires dedicated test-hooks binary")
    def test_gateway_crash_boundaries(self):
        f=self.fixture
        attempts=self.f.workspace/"managed-attempts"
        for phase in ("prepared","claimed","dispatching","launched","before_confirm","after_confirm"):
            with self.subTest(phase=phase):
                if attempts.exists():
                    attempts.unlink()
                f.f.stop(f.gateway)
                os.environ["VEYL_TEST_CONTINUATION_CRASH"]=phase
                try:
                    f.gateway=f.f.start()
                finally:
                    os.environ.pop("VEYL_TEST_CONTINUATION_CRASH",None)
                f.session=f.f.connect()
                f.other=f.f.connect(dg.product.OTHER_TOKEN)
                self.headers=self.f.pair()
                g=self.create("crash "+phase)
                try:
                    self.start(g,resume_on_restart=True)
                except (http.client.RemoteDisconnected, ConnectionResetError, BrokenPipeError):
                    # A crash may precede the HTTP admission response.
                    pass
                self.assertEqual(f.gateway.wait(timeout=8),-9)
                if phase=="after_confirm":
                    self.assertEqual(attempts.read_text(),"1\n")
                f.gateway=f.f.start()
                f.session=f.f.connect()
                f.other=f.f.connect(dg.product.OTHER_TOKEN)
                self.headers=self.f.pair()
                self.wait_for(lambda:not self.request()["active"],seconds=15)
                final=self.get(g)
                if phase in ("prepared","claimed"):
                    self.assertEqual(final["state"],"paused",final)
                    self.assertFalse(attempts.exists())
                    self.assertEqual(final["execution"]["history"][-1]["continuation"]["phase"],"cancelled")
                elif phase=="dispatching":
                    self.assertEqual(final["execution"]["active"]["continuation"]["phase"],"uncertain")
                    self.assertFalse(attempts.exists())
                    self.assertEqual(final["live_state"],"stalled")
                    # Park the uncertain record so later startup scans do not
                    # spend a recovery slot on it; no replay or abandonment.
                    self.call("goal_pause",{"goal_id":g["id"],"revision":final["revision"]})
                elif phase=="launched" and final["live_state"]=="stalled":
                    # The scope launcher can lose /proc/<dead gateway>/exe
                    # before a worker has initialized. An interrupted signed
                    # receipt is not a successful turn or authority to replay.
                    active=final["execution"]["active"]
                    self.assertEqual(active["continuation"]["phase"],"uncertain")
                    self.assertEqual(len(final["jobs"]),1)
                    self.assertEqual(active["job_id"],final["jobs"][0])
                    status=self.call("job_status",{"job_id":active["job_id"]})
                    self.assertEqual(status["state"],"interrupted")
                    self.assertFalse(attempts.exists())
                    self.start(final,recover=True)
                    self.wait_for(lambda:not self.request()["active"])
                    held=self.get(g)
                    self.assertEqual(held["execution"]["active"],active)
                    self.assertEqual(held["jobs"],final["jobs"])
                    self.assertFalse(attempts.exists())
                    self.call("goal_pause",{"goal_id":g["id"],"revision":held["revision"]})
                else:
                    self.assertEqual(final["state"],"paused",final)
                    self.assertEqual(final["execution"]["stop_reason"],"Independent review required")
                    self.assertEqual(len(final["jobs"]),2)
                    self.assertEqual(len(set(final["jobs"])),2)
                    self.assertEqual([t["outcome"] for t in final["execution"]["history"]],["progress","progress"])
                    self.assertEqual(attempts.read_text(),"1\n2\n")
                    for jid in final["jobs"]:
                        st=self.call("job_status",{"job_id":jid})
                        self.assertEqual(st["state"],"completed",st)
                        self.assertEqual(st["exit_code"],0,st)

    def test_transient_policy_lock_during_native_spawn_preserves_two_jobs(self):
        attempts=self.f.workspace/"managed-attempts"
        g=self.create("transient policy lock during spawn")
        stop=False
        errors=[]
        def pulse_policy_lock():
            while not stop:
                try:
                    fd=os.open(self.f.config,os.O_RDONLY)
                    try:
                        fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB)
                        time.sleep(0.06)
                    except BlockingIOError:
                        pass
                    finally:
                        try:
                            fcntl.flock(fd,fcntl.LOCK_UN)
                        except OSError:
                            pass
                        os.close(fd)
                except Exception as exc:
                    errors.append(repr(exc))
                time.sleep(0.03)
        import threading
        worker=threading.Thread(target=pulse_policy_lock,daemon=True)
        worker.start()
        try:
            self.start(g)
            self.wait_for(lambda:not self.request()["active"],seconds=20)
        finally:
            stop=True
            worker.join(timeout=2)
        self.assertEqual(errors,[])
        final=self.get(g)
        self.assertEqual(final["state"],"paused",final)
        self.assertEqual(final["execution"]["stop_reason"],"Independent review required")
        self.assertEqual(len(final["jobs"]),2,final)
        self.assertEqual([t["outcome"] for t in final["execution"]["history"]],["progress","progress"])
        self.assertEqual(attempts.read_text(),"1\n2\n")

if __name__=="__main__":
    unittest.main(verbosity=2)
