#!/usr/bin/env python3
"""Pinned Git source, provenance, cleanup and adversarial boundary fixtures."""
import json
import os
from pathlib import Path
import subprocess
import unittest

import managed_skill_lifecycle as fixture

class RepositoryLifecycle(unittest.TestCase):
    def setUp(self):
        self.f=fixture.ManagedSkills()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.repo=self.f.source.parent/"repo"
        self.repo.mkdir(mode=0o700)
        self.skill=self.repo/"skills"/"demo"
        self.skill.mkdir(parents=True)
        (self.skill/"SKILL.md").write_text(self.f.doc)
        (self.skill/"references").mkdir()
        self.ref=self.skill/"references/help.md"
        self.ref.write_text("committed resource")
        self.script=self.skill/"setup.sh"
        self.script.write_text(f"#!/bin/sh\ntouch '{self.f.marker}'\n")
        self.script.chmod(0o755)
        other=self.repo/"skills/other"
        other.mkdir()
        (other/"SKILL.md").write_text("---\nname: other\ndescription: Other skill\n---\nOther\n")
        self.git("init","-q")
        self.first=self.commit()
        hooks=self.repo/".git/hooks"
        for name in ("pre-commit","post-checkout","post-merge"):
            h=hooks/name
            h.write_text(f"#!/bin/sh\ntouch '{self.f.marker}'\n")
            h.chmod(0o755)
    def git(self,*args):
        env=dict(PATH="/usr/bin",HOME=str(self.f.source.parent),GIT_CONFIG_NOSYSTEM="1",
                 GIT_CONFIG_GLOBAL="/dev/null",GIT_CONFIG_SYSTEM="/dev/null")
        return subprocess.check_output(["/usr/bin/git","-C",str(self.repo),
              "-c","user.name=Fixture","-c","user.email=fixture@example.invalid",
              "-c","core.hooksPath=/dev/null",*args],env=env,text=True,timeout=10).strip()
    def commit(self):
        self.git("add","-A")
        self.git("commit","-qm","fixture")
        return self.git("rev-parse","HEAD")
    def inspect(self,commit):
        return json.loads(self.f.cli("extensions","git-inspect",self.repo,commit,config=False))
    def plan(self,commit,archive,folder="skills/demo"):
        return json.loads(self.f.cli("extensions","git-plan",self.repo,commit,archive,folder,config=False))["receipt"]
    def test_pinned_commit_selective_install_and_update(self):
        self.ref.write_text("UNCOMMITTED_CANARY")
        preview=self.inspect(self.first)
        self.assertEqual([s["folder"] for s in preview["skills"]],["skills/demo","skills/other"])
        self.assertEqual(preview["commit"],self.first)
        self.assertTrue(preview["read_only"])
        a=preview["archive_sha256"]
        self.f.cli("extensions","git-plan",self.repo,self.first,"0"*64,"skills/demo",ok=False,config=False)
        r=self.plan(self.first,a);one=r["sha256"]
        self.assertEqual(r["provenance"],dict(kind="git",repository=str(self.repo),commit=self.first,archive_sha256=a,folder="skills/demo"))
        self.f.cli("extensions","git-install",self.repo,self.first,a,"skills/demo",one)
        self.assertEqual(self.f.active(),{"demo":one})
        self.assertEqual((self.f.version(one)/"references/help.md").read_text(),"committed resource")
        self.assertEqual((self.f.version(one)/"setup.sh").stat().st_mode&0o777,0o600)
        self.assertFalse(self.f.marker.exists())
        self.ref.write_text("new commit")
        second=self.commit()
        b=self.inspect(second)["archive_sha256"]
        two=self.plan(second,b)["sha256"]
        diff=json.loads(self.f.cli("extensions","git-diff","demo",one,self.repo,second,b,"skills/demo"))
        self.assertEqual(diff["new_sha256"],two)
        self.assertEqual([(c["path"],c["change"]) for c in diff["changes"]],[("references/help.md","modified")])

        self.f.cli("extensions","git-update",self.repo,second,b,"skills/demo",one,two)
        self.assertEqual(self.f.active(),{"demo":two})
        self.assertEqual((self.f.version(two)/"references/help.md").read_text(),"new commit")
        self.f.cli("extensions","purge","demo",two,ok=False)
        self.f.cli("extensions","purge","other",one,ok=False)
        self.f.cli("extensions","purge","demo",one)
        self.assertFalse(self.f.version(one).parent.exists())
        self.assertEqual(self.f.active(),{"demo":two})
        self.f.cli("extensions","remove","demo",two)
        self.f.cli("extensions","purge","demo",two)
        self.assertEqual(self.f.active(),{})
        self.assertFalse(self.f.version(two).parent.exists())
        self.assertFalse(self.f.marker.exists())
        self.assertIn("VERIFY_RESULT=VALID",self.f.cli("audit","verify"))
    def test_invalid_source_and_link_archive_refused(self):
        self.f.cli("extensions","git-inspect",self.repo,"HEAD",config=False,ok=False)
        self.f.cli("extensions","github-inspect","https://127.0.0.1/a/b",self.first,config=False,ok=False)
        (self.skill/"escape").symlink_to("/etc/passwd")
        commit=self.commit()
        self.f.cli("extensions","git-inspect",self.repo,commit,config=False,ok=False)
        alias=self.repo.parent/"alias"
        alias.symlink_to(self.repo)
        self.f.cli("extensions","git-inspect",alias,self.first,config=False,ok=False)
        self.assertEqual(self.f.active(),{})
        self.assertFalse(self.f.marker.exists())
    def test_cleanup_rejects_unsafe_entries_and_active_digest(self):
        active=self.f.install()
        store=self.f.f.skills/".veyl-managed"
        stage=store/f".stage-{active}"
        stage.mkdir(mode=0o700)
        (stage/"partial").write_text("fixture")
        self.f.cli("extensions","discard-stage",active,ok=False)
        self.f.cli("extensions","purge","demo",active,ok=False)
        self.assertTrue((stage/"partial").exists())
        self.f.cli("extensions","remove","demo",active)
        outside=self.repo.parent/"outside"
        outside.write_text("outside untouched")
        link=stage/"escape"
        link.symlink_to(outside)
        self.f.cli("extensions","discard-stage",active,ok=False)
        self.assertTrue((stage/"partial").exists())
        link.unlink()
        os.link(outside,link)
        self.f.cli("extensions","discard-stage",active,ok=False)
        link.unlink()
        os.mkfifo(link)
        self.f.cli("extensions","discard-stage",active,ok=False)
        link.unlink()
        self.f.cli("extensions","discard-stage",active)
        self.assertFalse(stage.exists())
        self.assertTrue(self.f.version(active).exists())
        self.assertEqual(outside.read_text(),"outside untouched")
        self.f.cli("extensions","purge","demo",active)
        self.assertFalse(self.f.version(active).parent.exists())
        self.assertEqual(outside.read_text(),"outside untouched")
        self.assertIn("VERIFY_RESULT=VALID",self.f.cli("audit","verify"))

if __name__=="__main__":
    unittest.main(verbosity=2)
