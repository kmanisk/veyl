#!/usr/bin/env python3
"""Real gateway-managed bounded goal runner, disposable state only."""
import hashlib
import http.client
import json
import os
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
if ctx['objective'].startswith('blocked'):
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

    def test_managed_goal_signed_review_completes(self):
        f=self.f
        fixture=self.fixture
        f.stop(fixture.gateway)
        config=json.loads(f.config.read_text())
        config["clients"][1]["tools"]=["review_run","job_wait","job_logs","job_status","list_jobs"]
        config["job_profiles"]["check"]={
            "executable":"/usr/bin/cat","args":["expected.txt"],"timeout_seconds":4}
        f.config.write_text(json.dumps(config))
        (f.workspace/"expected.txt").write_text("fixture verified\n")
        (f.workspace/".gitignore").write_text("managed-attempts\n")
        subprocess.run(["git","init","-q",str(f.workspace)],check=True,timeout=5)
        subprocess.run(["git","-C",str(f.workspace),"add","expected.txt",".gitignore"],check=True,timeout=5)
        subprocess.run(["git","-C",str(f.workspace),"-c","user.name=Fixture",
            "-c","user.email=fixture@example.invalid","commit","-qm","fixture"],check=True,timeout=5)
        fixture.gateway=f.start()
        fixture.session=f.connect()
        fixture.other=f.connect(dg.product.OTHER_TOKEN)
        self.headers=f.pair()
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
                    self.assertEqual(len(set(final["jobs"])),2)
                    self.assertEqual(attempts.read_text(),"1\n2\n")

if __name__=="__main__":
    unittest.main(verbosity=2)
