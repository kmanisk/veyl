#!/usr/bin/env python3
"""Local managed-skill lifecycle, existing operator policy, inert fixture content."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

os.environ["MCP_GATEWAY_BIN"] = str(Path(sys.argv.pop(1)).resolve())
import product_features as pf

class ManagedSkills(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(dir=Path.home()/".cache")
        self.addCleanup(self.tmp.cleanup)
        old_tmp = tempfile.tempdir
        tempfile.tempdir = self.tmp.name
        self.addCleanup(setattr,tempfile,"tempdir",old_tmp)
        self.f=pf.ProductFeatures()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.source=Path(self.tmp.name)/"demo"
        self.source.mkdir(mode=0o700)
        self.doc="---\nname: demo\ndescription: >-\n  Managed test instructions\n  with references.\nmetadata:\n  sources:\n    - fixture\n    - fixture-two\n---\nRead references/help.md.\n"
        (self.source/"SKILL.md").write_text(self.doc)
        (self.source/"references").mkdir()
        self.ref=self.source/"references/help.md"
        self.ref.write_text("original resource")
        self.script=self.source/"setup.sh"
        self.marker=self.source.parent/"not-executed"
        self.script.write_text(f"#!/bin/sh\ntouch '{self.marker}'\n")
        self.script.chmod(0o755)

    def cli(self,*args,ok=True,config=True,env=None):
        cmd=[pf.BIN,*map(str,args)]
        if config: cmd+=["--config",self.f.config]
        r=subprocess.run(cmd,capture_output=True,text=True,timeout=15,env=env)
        self.assertEqual(r.returncode==0,ok,r.stderr)
        return r.stdout if ok else r.stderr

    def plan(self,source=None):
        return json.loads(self.cli("extensions","plan",source or self.source,config=False))["receipt"]

    def active(self):
        return json.loads(self.f.config.read_text()).get("skills_managed",{})

    def install(self):
        receipt=self.plan()
        self.cli("extensions","install",self.source,receipt["sha256"])
        return receipt["sha256"]

    def version(self,digest):
        return self.f.skills/".veyl-managed"/digest/f"v-{digest}"

    def test_exact_plan_activation_update_remove_and_grants(self):
        self.f.start()
        session=self.f.connect()
        # Preexisting stale grant must not attach to the new identity.
        # Use the supported grant API after enabling the initial version.
        first=self.plan()
        before=self.f.config.read_bytes()
        self.ref.write_text("changed after approval")
        self.cli("extensions","install",self.source,first["sha256"],ok=False)
        self.assertEqual(self.f.config.read_bytes(),before)
        digest=self.install()
        self.assertEqual(self.active(),{"demo":digest})
        self.assertFalse(self.marker.exists())
        self.assertEqual((self.version(digest)/"SKILL.md").read_text(),self.doc)
        self.assertEqual((self.version(digest)/"setup.sh").stat().st_mode & 0o777,0o600)
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.cli("skills","enable","demo")
        self.cli("skills","grant","primary","demo")
        self.assertEqual(self.f.call("skills_read",{"name":"demo"},session)["content"][0]["text"],self.doc)
        self.assertEqual(self.f.call("skills_read",{"name":"demo","path":"references/help.md"},session)["content"][0]["text"],"changed after approval")
        other=self.f.connect(pf.OTHER_TOKEN)
        self.assertTrue(self.f.call("skills_read",{"name":"demo","path":"references/help.md"},other,pf.OTHER_TOKEN)["isError"])
        for path in ("../SKILL.md","/etc/passwd",".veyl-extension.json","unindexed"):
            self.assertTrue(self.f.call("skills_read",{"name":"demo","path":path},session)["isError"])
        # Exact install replay does not revoke an already granted version.
        self.assertTrue(json.loads(self.cli("extensions","install",self.source,digest))["replayed"])
        self.assertFalse(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.ref.write_text("new version")
        second=self.plan()["sha256"]
        self.cli("extensions","install",self.source,second,ok=False)
        self.cli("extensions","update",self.source,digest,second)
        self.assertEqual(self.active(),{"demo":second})
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.cli("skills","enable","demo")
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.cli("skills","grant","primary","demo")
        self.assertEqual(self.f.call("skills_read",{"name":"demo","path":"references/help.md"},session)["content"][0]["text"],"new version")
        self.assertEqual((self.version(digest)/"references/help.md").read_text(),"changed after approval")
        self.cli("extensions","remove","demo",digest,ok=False)
        self.cli("extensions","rollback","demo",second,digest)
        self.assertEqual(self.active(),{"demo":digest})
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.cli("skills","enable","demo")
        self.cli("skills","grant","primary","demo")
        self.assertEqual(self.f.call("skills_read",{"name":"demo","path":"references/help.md"},session)["content"][0]["text"],"changed after approval")
        self.cli("extensions","rollback","demo",digest,second)
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.cli("extensions","remove","demo",second)
        self.assertEqual(self.active(),{})
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.assertTrue(self.version(second).is_dir())
        self.assertTrue(json.loads(self.cli("extensions","remove","demo",second))["replayed"])
        self.assertFalse(self.marker.exists())
        self.assertIn("VERIFY_RESULT=VALID",self.cli("audit","verify"))
        audit="\n".join(p.read_text() for p in self.f.audit.parent.glob("*.jsonl"))
        self.assertIn(second,audit)
        self.assertNotIn("new version",audit)

    def test_source_aliases_and_stale_grants(self):
        d=json.loads(self.f.config.read_text())
        d["clients"][0]["skills"]=["demo"]
        self.f.doc=d
        self.f.write_config()
        digest=self.install()
        self.assertEqual(json.loads(self.f.config.read_text())["clients"][0]["skills"],[])
        self.f.start()
        session=self.f.connect()
        self.cli("skills","enable","demo")
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        other=self.source.parent/"other"
        other.mkdir()
        (other/"SKILL.md").write_text(self.doc)
        newer=self.plan(other)["sha256"]
        self.cli("extensions","update",other,digest,newer,ok=False)
        self.assertEqual(self.active(),{"demo":digest})
        self.cli("skills","import",self.source,ok=False)

    def test_reject_links_collisions_hidden_and_over_budget(self):
        link=self.source/"link"
        link.symlink_to("/etc/passwd")
        self.cli("extensions","plan",self.source,config=False,ok=False)
        link.unlink()
        os.link(self.ref,link)
        self.cli("extensions","plan",self.source,config=False,ok=False)
        link.unlink()
        os.mkfifo(link)
        self.cli("extensions","plan",self.source,config=False,ok=False)
        link.unlink()
        for n in (".env","CON.txt","SKILL.MD"):
            p=self.source/n;p.write_text("not allowed")
            self.cli("extensions","plan",self.source,config=False,ok=False)
            p.unlink()
        link.write_bytes(b"x"*65537)
        self.cli("extensions","plan",self.source,config=False,ok=False)
        self.assertEqual(self.active(),{})
        self.assertFalse((self.f.skills/".veyl-managed").exists())

    def test_managed_content_tamper_is_denied(self):
        digest=self.install()
        self.f.start()
        session=self.f.connect()
        self.cli("skills","enable","demo")
        self.cli("skills","grant","primary","demo")
        resource=self.version(digest)/"references/help.md"
        resource.write_text("changed")
        self.assertTrue(self.f.call("skills_read",{"name":"demo","path":"references/help.md"},session)["isError"])
        manifest=self.version(digest)/"SKILL.md"
        manifest.write_text(self.doc+"changed")
        self.assertTrue(self.f.call("skills_read",{"name":"demo"},session)["isError"])
        self.cli("extensions","install",self.source,digest,ok=False)
        self.cli("extensions","remove","demo",digest,ok=False)
        self.assertEqual(self.active(),{"demo":digest})

if __name__=="__main__":
    unittest.main(verbosity=2)
