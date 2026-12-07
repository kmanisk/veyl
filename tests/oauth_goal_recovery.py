#!/usr/bin/env python3
"""Local, explicitly reviewed cross-OAuth-family context recovery."""
import json
import os
import subprocess
import unittest
import connection_code as code
from persistent_mode_switch import PersistentMode

class FamilyRecovery(PersistentMode):
    def test_reviewed_recovery_never_transfers_authority(self):
        self.run_cli("init", "--root", str(self.workspace))
        root=self.home/".local/state/veyl"
        cfg=root/"clients.json"
        d=json.loads(cfg.read_text())
        d["admin_listen"]="127.0.0.1:0"
        d["workspace"]=str(self.workspace)
        d["default_mode"]="standard"
        d["oauth"]={"enabled":True,"state_dir":str(root/"oauth"),"local_client":"veyl-oauth","workspace_jobs":True}
        d["tailscale_serve"]={"hostname":code.HOST,"mcp_https_port":443,"admin_https_port":9443}
        d["job_profiles"]={"short":{"executable":"/usr/bin/printf","args":["canary"],"timeout_seconds":10}}
        cfg.write_text(json.dumps(d))
        self.env["XDG_RUNTIME_DIR"]=f"/run/user/{os.getuid()}"
        self.start_gateway()
        cid,tokens=self.pair("recovery","a"*43)
        a=tokens["access_token"];sa=self.session(a)
        self.run_cli("mode","yolo",cid,"--confirm-native")
        job=self.result_json(a,sa,"exec_command",{"command":"printf once >> recovered.txt","request_id":"once-recover","timeout_seconds":10})
        self.assertEqual(job["exit_code"],0)
        g=self.result_json(a,sa,"goal_create",{"request_id":"source-recovery","description":"Original reviewed context","require_review":True,"acceptance_criteria":[{"description":"Verify receipt"}],"roadmap":[{"id":"verify","description":"Verify"}]})
        gid={"goal_id":g["id"]}
        u=self.result_json(a,sa,"goal_update",dict(gid,revision=g["revision"],state="running",jobs=[job["job_id"]],progress="Reported prior work",findings=["Original finding"],evidence=["Old claimed evidence"],acceptance_criteria=[{"description":"Verify receipt","evidence":"Old receipt"}],roadmap=[{"id":"verify","description":"Verify","completed":True}]))
        source=self.result_json(a,sa,"goal_checkpoint",dict(gid,revision=u["revision"],handoff={"completed_work":"Executed once","outstanding_work":"Revalidate before continuation","test_results":"Reported exit zero","next_action":"Inspect evidence, never replay","jobs":[job["job_id"]]}))
        renewed=self.refresh(cid,tokens["refresh_token"])
        a=renewed["access_token"];sa=self.session(a)
        self.run_cli("down");self.assertEqual(self.process.wait(timeout=8),0)
        self.process,self.mcp,_,_=self.start_bg(*self.command)
        renewed=self.refresh(cid,renewed["refresh_token"])
        a=renewed["access_token"];sa=self.session(a)
        self.assertEqual(self.result_json(a,sa,"goal_get",gid),source)
        self.assertEqual(self.result_json(a,sa,"job_status",{"request_id":"once-recover"})["job_id"],job["job_id"])
        st,_,page=self.request("GET",self.authorize_path(cid,"b"*43,"new-family"))
        self.assertEqual(st,200)
        handle=self.short_code(page)
        approval=self.connect_terminal(handle,"--confirm-native")
        self.assertEqual(approval.returncode,0,approval.stderr)
        second=self.exchange(cid,self.finish(handle,"new-family"),"b"*43)
        b=second["access_token"];sb=self.session(b)
        self.assertTrue(self.call(b,sb,"goal_get",gid)["isError"])
        self.assertTrue(self.call(b,sb,"job_status",{"job_id":job["job_id"]})["isError"])
        target=self.result_json(b,sb,"goal_create",{"request_id":"destination","description":"Explicit recovery destination","acceptance_criteria":[{"description":"Review transfer"}]})
        self.assertNotEqual(source["owner"],target["owner"])
        def export(g):
            return json.loads(self.run_cli("goal","handoff",g["id"],"--config",str(cfg)).stdout)
        capsule=export(source)
        def recover(data,target_id=None,digest=None,confirm=True,ok=True):
            args=[str(self.BIN),"goal","handoff","recover","--target-goal",target_id or target["id"],"--expect-target",digest or export(target)["snapshot_sha256"],"--config",str(cfg)]
            if confirm:args.append("--confirm-recovery")
            result=subprocess.run(args,input=json.dumps(data),text=True,capture_output=True,env=self.env,timeout=10)
            self.assertEqual(result.returncode==0,ok,(result.stdout,result.stderr))
            if ok:return json.loads(result.stdout)
        initial_target=export(target)
        recover(capsule,confirm=False,ok=False)
        recover(capsule,digest="0"*64,ok=False)
        recover(capsule,target_id=source["id"],digest=capsule["snapshot_sha256"],ok=False)
        recover(dict(capsule,objective="tampered"),ok=False)
        recover(dict(capsule,snapshot_sha256="0"*64),ok=False)
        recover(capsule,target_id="0"*32,ok=False)
        # Stale destination digest is refused without changing source or destination.
        target=self.result_json(b,sb,"goal_update",{"goal_id":target["id"],"revision":target["revision"],"state":"running","progress":"Destination reviewed again"})
        recover(capsule,digest=initial_target["snapshot_sha256"],ok=False)
        self.assertNotIn(source["id"],json.dumps(self.result_json(b,sb,"goal_list",{})))
        self.assertEqual(self.result_json(a,sa,"goal_get",gid),source)
        target_before=target
        child=recover(capsule)
        self.assertNotEqual(child["id"],source["id"])
        self.assertEqual(child["owner"],target["owner"])
        self.assertEqual(child["workspace"],target["workspace"])
        self.assertEqual(child["handoff_from"],{"goal_id":source["id"],"revision":source["revision"],"snapshot_sha256":capsule["snapshot_sha256"]})
        self.assertEqual(child["state"],"pending")
        self.assertEqual(child["revision"],1)
        self.assertTrue(child["require_review"])
        self.assertFalse(child.get("review"))
        self.assertFalse(child.get("execution"))
        self.assertFalse(child.get("workers"))
        self.assertEqual(child["jobs"],[])
        self.assertEqual(child["evidence"],[])
        self.assertEqual(child["blockers"],[])
        self.assertTrue(all(not x["completed"] for x in child["roadmap"]))
        self.assertTrue(all(x.get("evidence") is None for x in child["acceptance_criteria"]))
        self.assertEqual(child["checkpoints"][0]["handoff"]["jobs"],[])
        self.assertEqual(child["checkpoints"][0]["handoff"]["completed_work"],"Executed once")
        self.assertEqual(child["progress"],source["progress"])
        self.assertEqual(recover(capsule),child)
        self.assertEqual(self.result_json(b,sb,"goal_get",{"goal_id":child["id"]}),child)
        self.assertEqual(self.result_json(a,sa,"goal_get",gid),source)
        self.assertEqual(self.result_json(b,sb,"goal_get",{"goal_id":target["id"]}),target_before)
        self.assertTrue(self.call(a,sa,"goal_get",{"goal_id":child["id"]})["isError"])
        self.assertTrue(self.call(b,sb,"goal_complete",{"goal_id":child["id"],"revision":1})["isError"])
        self.assertTrue(self.call(b,sb,"job_status",{"job_id":job["job_id"]})["isError"])
        self.assertTrue(self.call(b,sb,"job_logs",{"job_id":job["job_id"]})["isError"])
        self.assertEqual((self.workspace/"recovered.txt").read_text(),"once")
        # Exact source snapshot required on every invocation, including retries.
        source=self.result_json(a,sa,"goal_update",dict(gid,revision=source["revision"],progress="New source revision"))
        recover(capsule,ok=False)
        capsule=export(source)
        self.run_cli("clients","revoke",cid,"--yes")
        recover(capsule,ok=False)
        print("REVIEWED_CONTEXT_RECOVERY_PASS; NO_AUTHORITY_TRANSFER; STALE_AND_REVOKED_DENIAL; SINGLE_EXECUTION",flush=True)

if __name__=="__main__":
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite([FamilyRecovery("test_reviewed_recovery_never_transfers_authority")])).wasSuccessful())
