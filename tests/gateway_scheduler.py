"""Run the real shared gateway scheduler in disposable fixtures."""
import json
import subprocess
import time
import unittest
import goal_supervisor as gs
import product_features as pf

class GatewayScheduler(gs.GoalSupervisor):
    def cli(self,*args,ok=True):
        r=subprocess.run([pf.BIN,*args,"--config",self.f.config],
            env=dict(__import__("os").environ,HOME=str(self.f.base)),
            text=True,capture_output=True,timeout=8)
        self.assertEqual(r.returncode==0,ok,r.stderr)
        return json.loads(r.stdout) if ok and r.stdout.strip() else r.stderr

    def schedule(self,g,at,grace=30):
        return self.cli("goal","schedule","create",g["id"],"--runner",str(self.adapter),
            "--at",str(at),"--iterations","1","--seconds","5","--grace",str(grace),"--confirm-schedule")

    def state(self,g):
        r=subprocess.run([pf.BIN,"goal","schedule","get",g["id"],"--config",self.f.config],
            capture_output=True,text=True,timeout=5)
        if r.returncode:
            return None
        return json.loads(r.stdout)["state"]

    def test_gateway_earlier_deadline_restart_and_single_waiter(self):
        self.assertFalse(self.request()["scheduler_active"])
        later=self.create("later fixture")
        early=self.create("earlier fixture")
        self.schedule(later,int(time.time())+40)
        enabled=self.request({"operation":"enable_scheduler","confirm":True})
        self.assertTrue(enabled["scheduler_active"],enabled)
        self.assertTrue(enabled["scheduler_enabled"],enabled)
        self.cli("goal","schedule","wait-next",ok=False)
        self.schedule(early,int(time.time())+2)
        self.wait_for(lambda:self.state(early)=="finished",seconds=12)
        self.assertEqual(self.state(later),"pending")
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n")
        self.restart()
        self.wait_for(lambda:self.request()["scheduler_active"],seconds=6)
        self.cli("goal","schedule","cancel",later["id"],"--confirm-cancel")
        self.assertEqual(self.state(later),"cancelled")
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n")
        self.assertEqual(len(self.get(early)["jobs"]),1)

    def test_gateway_disable_scheduler_fences_due_occurrence(self):
        g=self.create("disabled fixture")
        self.request({"operation":"enable_scheduler","confirm":True})
        self.schedule(g,int(time.time())+3)
        disabled=self.request({"operation":"disable","confirm":True})
        self.assertTrue(disabled["disabled"])
        time.sleep(3.4)
        self.assertEqual(self.state(g),"pending")
        self.assertFalse((self.f.workspace/"managed-attempts").exists())
        self.request({"operation":"enable","confirm":True})
        self.wait_for(lambda:self.state(g)=="finished",seconds=10)
        self.assertEqual((self.f.workspace/"managed-attempts").read_text(),"1\n")

if __name__=="__main__":
    unittest.main(defaultTest=["GatewayScheduler.test_gateway_earlier_deadline_restart_and_single_waiter",
                                "GatewayScheduler.test_gateway_disable_scheduler_fences_due_occurrence"],verbosity=2)
