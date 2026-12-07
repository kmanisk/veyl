#!/usr/bin/env python3
"""Real process-death tests for managed skills, test-hooks candidate only."""
import json
import os
from pathlib import Path
import subprocess
import time
import unittest

# The imported fixture module consumes the required positional binary argument.
import managed_skill_lifecycle as fixture

class CrashRecovery(unittest.TestCase):
    def fixture(self):
        f=fixture.ManagedSkills()
        f.setUp()
        self.addCleanup(f.doCleanups)
        return f

    def run_crash(self,f,args,phase):
        marker=f.source.parent/("crash-"+phase)
        env=dict(os.environ,VEYL_TEST_UPSTREAM_POLICY_PHASE=phase,
                 VEYL_TEST_UPSTREAM_POLICY_MARKER=str(marker))
        p=subprocess.Popen([fixture.pf.BIN,*map(str,args),"--config",f.f.config],
                           stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
        try:
            deadline=time.monotonic()+10
            while p.poll() is None and time.monotonic()<deadline:
                if marker.exists() and marker.read_text()==phase:
                    break
                time.sleep(.02)
            self.assertTrue(marker.is_file(),p.poll())
            self.assertEqual(marker.read_text(),phase)
            p.kill()
            p.communicate(timeout=5)
            self.assertEqual(p.returncode,-9)
        finally:
            if p.poll() is None:
                p.kill()
                p.communicate(timeout=5)

    def test_install_crash_before_publish_source_gone(self):
        f=self.fixture()
        f.f.start()
        session=f.f.connect()
        digest=f.plan()["sha256"]
        args=["extensions","install",f.source,digest]
        self.run_crash(f,args,"before_publish")
        self.assertEqual(f.active(),{})
        self.assertTrue(f.version(digest).is_dir())
        f.source.rename(f.source.parent/"moved-source")
        f.cli(*args)
        self.assertEqual(f.active(),{"demo":digest})
        self.assertTrue(f.f.call("skills_read",{"name":"demo"},session)["isError"])
        f.cli("skills","enable","demo")
        f.cli("skills","grant","primary","demo")
        self.assertEqual(f.f.call("skills_read",{"name":"demo"},session)["content"][0]["text"],f.doc)
        self.assertIn("VERIFY_RESULT=VALID",f.cli("audit","verify"))

    def test_update_crash_after_publish_source_changed(self):
        f=self.fixture()
        first=f.install()
        f.f.start()
        session=f.f.connect()
        f.cli("skills","enable","demo")
        f.cli("skills","grant","primary","demo")
        f.ref.write_text("approved update")
        second=f.plan()["sha256"]
        args=["extensions","update",f.source,first,second]
        self.run_crash(f,args,"after_publish")
        self.assertEqual(f.active(),{"demo":second})
        f.ref.write_text("UNAPPROVED_CANARY")
        f.cli("skills","enable","demo",ok=False)
        f.cli(*args)
        self.assertTrue(f.f.call("skills_read",{"name":"demo"},session)["isError"])
        f.cli("skills","enable","demo")
        f.cli("skills","grant","primary","demo")
        self.assertEqual(f.f.call("skills_read",{"name":"demo","path":"references/help.md"},session)["content"][0]["text"],"approved update")
        self.assertEqual(f.ref.read_text(),"UNAPPROVED_CANARY")
        self.assertIn("VERIFY_RESULT=VALID",f.cli("audit","verify"))

    def test_purge_crash_quarantine_and_explicit_recovery(self):
        f=self.fixture()
        digest=f.install()
        f.cli("extensions","remove","demo",digest)
        self.run_crash(f,["extensions","purge","demo",digest],"after_quarantine")
        self.assertEqual(f.active(),{})
        self.assertFalse(f.version(digest).parent.exists())
        quarantine=f.f.skills/".veyl-managed"/f".purge-{digest}"
        self.assertTrue(quarantine.is_dir())
        self.assertEqual((quarantine/f"v-{digest}"/"SKILL.md").read_text(),f.doc)
        f.cli("extensions","discard-purge",digest)
        self.assertFalse(quarantine.exists())
        self.assertIn("VERIFY_RESULT=VALID",f.cli("audit","verify"))

    def test_downgrade_and_restore_crash_recovery(self):
        f=self.fixture()
        digest=f.install()
        plan=json.loads(f.cli("extensions","downgrade-plan"))
        args=["extensions","downgrade",plan["sha256"]]
        self.run_crash(f,args,"after_publish")
        self.assertNotIn("skills_managed",json.loads(f.f.config.read_text()))
        f.cli(*args)
        args=["extensions","restore-policy",plan["sha256"]]
        self.run_crash(f,args,"before_publish")
        self.assertEqual(f.active(),{})
        f.cli(*args)
        self.assertEqual(f.active(),{"demo":digest})
        self.assertIn("demo",json.loads(f.f.config.read_text())["skills_disabled"])
        self.assertIn("VERIFY_RESULT=VALID",f.cli("audit","verify"))

if __name__=="__main__":
    unittest.main(verbosity=2)
