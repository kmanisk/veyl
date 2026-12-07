#!/usr/bin/env python3
"""Managed skill diff and compatibility with the unchanged published v1.2.0."""
import json
import os
from pathlib import Path
import hashlib
import subprocess
import unittest
import managed_skill_lifecycle as fixture

class Compatibility(unittest.TestCase):
    def setUp(self):
        self.f=fixture.ManagedSkills()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)

    def test_diff_and_reverse_migration(self):
        f=self.f
        first=f.install()
        f.f.start()
        s=f.f.connect()
        f.cli("skills","enable","demo")
        f.cli("skills","grant","primary","demo")
        f.ref.write_text("new resource")
        f.script.unlink()
        (f.source/"added.md").write_text("added")
        before=f.f.config.read_bytes()
        diff=json.loads(f.cli("extensions","diff","demo",first,f.source))
        second=f.plan()["sha256"]
        self.assertEqual(diff["new_sha256"],second)
        self.assertEqual({c["path"]:c["change"] for c in diff["changes"]},
                         {"added.md":"added","references/help.md":"modified","setup.sh":"removed"})
        self.assertEqual(f.f.config.read_bytes(),before)
        f.cli("extensions","update",f.source,first,second)
        retained=json.loads(f.cli("extensions","diff-retained","demo",first,second))
        self.assertEqual(diff["changes"],retained["changes"])
        f.cli("skills","enable","demo")
        f.cli("skills","grant","primary","demo")
        plan=json.loads(f.cli("extensions","downgrade-plan"))
        self.assertEqual(plan["managed"],{"demo":second})
        f.cli("extensions","downgrade","0"*64,ok=False)
        f.cli("extensions","downgrade",plan["sha256"])
        self.assertNotIn("skills_managed",json.loads(f.f.config.read_text()))
        self.assertTrue(f.f.call("skills_read",{"name":"demo"},s)["isError"])
        self.assertTrue(f.version(second).is_dir())
        # Compatibility is against the immutable published v1.2.0 artifact,
        # never whichever executable happens to be installed in production.
        old=Path(os.environ.get("VEYL_V120_BASELINE_BIN", str(Path.home()/".local/share/veyl-development/artifacts/release-1.2.0/veyl"))).resolve()
        self.assertEqual(hashlib.sha256(old.read_bytes()).hexdigest(),
                         "3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3")
        r=subprocess.run([old,"skills","list","--config",f.f.config],capture_output=True,text=True,timeout=10)
        self.assertEqual(r.returncode,0,r.stderr)
        self.assertNotIn('"name":"demo"',r.stdout.replace(" ",""))
        f.cli("extensions","restore-policy",plan["sha256"])
        self.assertEqual(f.active(),{"demo":second})
        self.assertTrue(f.f.call("skills_read",{"name":"demo"},s)["isError"])
        f.cli("skills","enable","demo")
        self.assertTrue(f.f.call("skills_read",{"name":"demo"},s)["isError"])
        f.cli("skills","grant","primary","demo")
        self.assertEqual(f.f.call("skills_read",{"name":"demo","path":"references/help.md"},s)["content"][0]["text"],"new resource")
        f.cli("extensions","restore-policy",plan["sha256"],ok=False)
        self.assertIn("VERIFY_RESULT=VALID",f.cli("audit","verify"))

    def test_migration_refuses_changed_record_and_legacy_collision(self):
        f=self.f
        first=f.install()
        plan=json.loads(f.cli("extensions","downgrade-plan"))
        f.cli("extensions","downgrade",plan["sha256"])
        record=f.f.skills/f".veyl-downgrade-{plan['sha256']}.json"
        original=record.read_bytes()
        record.write_text("{}")
        f.cli("extensions","restore-policy",plan["sha256"],ok=False)
        self.assertEqual(f.active(),{})
        record.write_bytes(original)
        legacy=f.f.skills/"demo"
        legacy.mkdir(mode=0o700)
        (legacy/"SKILL.md").write_text(f.doc)
        f.cli("extensions","restore-policy",plan["sha256"],ok=False)
        self.assertEqual(f.active(),{})
        self.assertTrue((legacy/"SKILL.md").exists())
        (legacy/"SKILL.md").unlink()
        legacy.rmdir()
        f.cli("extensions","restore-policy",plan["sha256"])
        self.assertEqual(f.active(),{"demo":first})

if __name__=="__main__":
    unittest.main(verbosity=2)
