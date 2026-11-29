#!/usr/bin/env python3
"""Disposable real Standard worker jobs; restart, stale grant and isolation checks."""
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
import unittest
import product_features as product
import durable_goals as durable

class ScopedWorkers(durable.DurableGoals):
    def test_three_scoped_workers_restart_and_fence(self):
        f=self.f
        f.stop(self.gateway)
        config=json.loads(f.config.read_text())
        tokens=[product.OTHER_TOKEN,"34"*32,"56"*32]
        ids=["secondary","worker-two","worker-three"]
        tools=["worker_inbox","job_status","job_logs","job_wait","list_jobs","job_cancel"]
        secondary=config["clients"][1]
        secondary["tools"]=tools
        for id,token in zip(ids[1:],tokens[1:]):
            config["clients"].append(dict(secondary,id=id,token_sha256=hashlib.sha256(token.encode()).hexdigest()))
        config["job_profiles"]["worker"]={"executable":"/usr/bin/python3","args":["-c",
            "import pathlib,time; p=pathlib.Path('worker.txt'); assert p.read_text()=='original'; assert not pathlib.Path('.git').exists(); time.sleep(6); p.write_text('worker result'); print(p.read_text())"],
            "timeout_seconds":20,"cpu_percent":50,"memory_bytes":67108864,"max_output_bytes":4096}
        f.config.write_text(json.dumps(config))
        (f.workspace/"worker.txt").write_text("original")
        subprocess.run(["git","init","-q",str(f.workspace)],check=True,timeout=5)
        subprocess.run(["git","-C",str(f.workspace),"add","worker.txt"],check=True,timeout=5)
        subprocess.run(["git","-C",str(f.workspace),"-c","user.name=Fixture","-c","user.email=fixture@example.invalid","commit","-qm","fixture"],check=True,timeout=5)
        self.gateway=f.start()
        self.session=f.connect()
        sessions=[f.connect(t) for t in tokens]
        def call(i,name,args,fail=False):
            result=f.call(name,args,sessions[i],tokens[i])
            self.assertEqual(result["isError"],fail,result)
            return result if fail else json.loads(result["content"][0]["text"])
        goal=self.call("goal_create",{"request_id":"real-workers","description":"Three isolated jobs",
            "acceptance_criteria":[{"description":"All worker receipts","evidence":"operator reported"}]})
        gid=goal["id"]
        offers=[]
        for worker in ids:
            rev=self.call("goal_get",{"goal_id":gid})["revision"]
            result=subprocess.run([product.BIN,"goal","worker","offer",gid,str(rev),worker,"check",
                "--profile","worker","--confirm-offer","--config",f.config],capture_output=True,text=True,timeout=15)
            self.assertEqual(result.returncode,0,result.stderr)
            offers.append(json.loads(result.stdout))
        claims=[]
        for i,offer in enumerate(offers):
            args={"goal_id":gid,"sequence":offer["sequence"],"action":"poll"}
            claim=call(i,"worker_inbox",args)
            call((i+1)%3,"worker_inbox",args,fail=True)
            claims.append(dict(args,action="dispatch",claim=claim["claim"]))
        call(0,"job_start",{"profile":"worker"},fail=True)
        call(0,"worker_inbox",dict(claims[0],claim="0"*32),fail=True)
        # Serialize the short admission operations, while all workloads run in parallel.
        jobs=[call(i,"worker_inbox",claims[i]) for i in range(3)]
        self.assertEqual(len({j["job_id"] for j in jobs}),3)
        self.assertEqual(call(0,"worker_inbox",claims[0])["job_id"],jobs[0]["job_id"])
        # Mid-run means all three have actually spawned, not merely persisted
        # Starting receipts. A crash before spawn may legitimately interrupt.
        deadline=time.monotonic()+5
        while time.monotonic()<deadline:
            states=[call(i,"worker_inbox",claims[i])["state"] for i in range(3)]
            if states==["running"]*3: break
            self.assertTrue(all(s in ("starting","queued","running") for s in states),states)
            time.sleep(.1)
        else:
            self.fail(f"Three concurrent jobs never reached running: {states}")
        self.gateway.kill()
        self.gateway.wait(timeout=5)
        self.gateway=f.start()
        self.session=f.connect()
        sessions[:]=[f.connect(t) for t in tokens]
        for i,job in enumerate(jobs):
            status=call(i,"worker_inbox",claims[i])
            self.assertEqual(status["job_id"],job["job_id"])
            deadline=time.monotonic()+25
            while time.monotonic()<deadline:
                status=call(i,"worker_inbox",claims[i])
                if status["state"] not in ("starting","queued","running"):
                    break
                time.sleep(.1)
            self.assertEqual(status["state"],"completed",status)
            self.assertEqual(status["exit_code"],0,status)
            self.assertEqual(status["worktree_cleaned"],True)
            self.assertEqual(status["resource_ceilings"]["memory_bytes"],67108864)
            self.assertEqual(call(i,"job_logs",{"job_id":job["job_id"]})["stdout"],"worker result\n")
            ack=dict(claims[i],action="ack",result="verified worker output")
            result=call(i,"worker_inbox",ack)
            self.assertEqual(result["proof"]["job_id"],job["job_id"])
            self.assertEqual(call(i,"worker_inbox",ack),result)
            call(i,"worker_inbox",claims[i],fail=True)
        self.assertEqual((f.workspace/"worker.txt").read_text(),"original")
        final=self.call("goal_get",{"goal_id":gid})
        done=self.call("goal_complete",{"goal_id":gid,"revision":final["revision"]})
        self.assertEqual(done["state"],"completed")

if __name__=="__main__":
    unittest.main(argv=[__import__("sys").argv[0],"ScopedWorkers.test_three_scoped_workers_restart_and_fence"],verbosity=2)
