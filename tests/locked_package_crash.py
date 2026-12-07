#!/usr/bin/env python3
"""Reviewed npm/PyPI transaction kill/recovery; only disposable state."""
import json
import os
import subprocess
import time
import unittest
import product_features as pf
from locked_packages import LockedPackages

class ReviewedCrash(unittest.TestCase):
    def fixture(self):
        f=LockedPackages()
        f.setUp()
        self.addCleanup(f.doCleanups)
        return f

    def kill(self,f,args,stage):
        marker=f.f.base/("crash-"+stage)
        env=dict(os.environ,VEYL_TEST_UPSTREAM_POLICY_PHASE=stage,VEYL_TEST_UPSTREAM_POLICY_MARKER=str(marker))
        with subprocess.Popen([pf.BIN,"extensions","package",*map(str,args),"--config",f.f.config],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as child:
            try:
                deadline=time.monotonic()+10
                while not marker.exists() or marker.read_text()!=stage:
                    self.assertIsNone(child.poll(),"installer exited before crash hook")
                    self.assertLess(time.monotonic(),deadline,stage)
                    time.sleep(.01)
                busy=subprocess.run([pf.BIN,"marketplace","recover","--config",f.f.config],capture_output=True,timeout=5)
                self.assertNotEqual(busy.returncode,0)
            finally:
                if child.poll() is None:child.kill()
                child.communicate(timeout=5)
        self.assertEqual(child.returncode,-9)
        self.assertEqual(json.loads(f.f.cli("marketplace","recover"))["recovered"],["review-npm"])
        self.assertFalse((f.f.base/".clients.json.policy-pending").exists())
        self.assertFalse(list((f.f.base/"upstream-installs").glob(".journal-*")))
        self.assertFalse(list((f.f.base/"upstream-staging").iterdir()))
        self.assertIn("VERIFY_RESULT=VALID",f.f.cli("audit","verify"))

    def test_fresh_install_before_and_after_commit(self):
        for phase in ("before_publish","after_publish","after_commit"):
            with self.subTest(phase=phase):
                f=self.fixture();lock,_=f.npm_lock("1.0.0");p=f.plan(lock)
                self.kill(f,["install",lock,p["lock_sha256"]],phase)
                server=f.server("review-npm")
                if phase=="after_commit":
                    self.assertFalse(server["enabled"])
                    self.assertEqual(server["bundle_sha256"],p["bundle_sha256"])
                    f.f.start();s=f.f.connect();f.call("review-npm",s)
                    f.approve("review-npm");f.call("review-npm",s);f.grant("review-npm");f.call("review-npm",s,"npm-1.0.0")
                else:
                    self.assertIsNone(server)
                    self.assertFalse((f.f.base/"upstream-bundles/review-npm").exists())
                f.doCleanups()

    def test_update_before_and_after_commit(self):
        for phase in ("after_backup","after_publish","after_commit"):
            with self.subTest(phase=phase):
                f=self.fixture();lock,dep=f.npm_lock("1.0.0");old=f.plan(lock)
                f.cli("install",lock,old["lock_sha256"])
                f.approve("review-npm");f.grant("review-npm")
                lock2,_=f.npm_lock("2.0.0",dep);new=f.plan(lock2)
                self.kill(f,["update",lock2,new["lock_sha256"],old["lock_sha256"]],phase)
                server=f.server("review-npm");committed=phase=="after_commit"
                self.assertEqual(server["bundle_sha256"],(new if committed else old)["bundle_sha256"])
                f.f.start();s=f.f.connect()
                if committed:
                    self.assertFalse(server["enabled"]);f.call("review-npm",s);f.approve("review-npm")
                # Never silently restore removed grants on crash rollback.
                if phase!="after_backup":f.call("review-npm",s)
                f.grant("review-npm")
                f.call("review-npm",s,"npm-2.0.0" if committed else "npm-1.0.0")
                f.doCleanups()

if __name__=="__main__":unittest.main(verbosity=2)
