#!/usr/bin/env python3
"""Real binary downgrade regression, disposable HOME and private network namespace."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

CANDIDATE=Path(os.environ["MCP_GATEWAY_BIN"]).resolve()
BASELINE=Path(os.environ["VEYL_RELEASE_BASELINE"]).resolve()
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

class Compatibility(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory(prefix="veyl-update-compat-")
        self.addCleanup(tmp.cleanup)
        self.base=Path(tmp.name)
        self.home=self.base/"home"
        self.home.mkdir(mode=0o700)
        self.workspace=self.base/"workspace"
        self.workspace.mkdir(mode=0o700)
        self.bin=self.home/".local/bin/veyl"
        self.bin.parent.mkdir(parents=True,mode=0o700)
        self.bundle=self.base/"old-bundle"
        self.bundle.mkdir(mode=0o700)
        shutil.copy2(BASELINE,self.bundle/"veyl")
        (self.bundle/"SHA256SUMS").write_text(digest(BASELINE)+"  veyl\n")
        self.newbundle=self.base/"new-bundle"
        self.newbundle.mkdir(mode=0o700)
        shutil.copy2(CANDIDATE,self.newbundle/"veyl")
        (self.newbundle/"SHA256SUMS").write_text(digest(CANDIDATE)+"  veyl\n")
        shutil.copy2(CANDIDATE,self.bin)
        self.env=dict(os.environ,HOME=str(self.home),XDG_RUNTIME_DIR=str(self.base/"no-manager"),
                      DBUS_SESSION_BUS_ADDRESS="unix:path="+str(self.base/"no-bus"))
        self.cli("init","--root",self.workspace)

    def cli(self,*args,binary=None,success=True):
        r=subprocess.run([binary or self.bin,*map(str,args)],env=self.env,capture_output=True,text=True,timeout=25)
        self.assertEqual(r.returncode==0,success,(args,r.stdout,r.stderr))
        return r

    def update(self,*args,binary=None):
        # Do not query or stop the real systemd manager or connect to its listener.
        return subprocess.run(["/usr/bin/bwrap","--unshare-net","--unshare-pid","--die-with-parent",
            "--ro-bind","/","/","--bind",str(self.base),str(self.base),"--tmpfs","/run",
            "--proc","/proc","--dev","/dev","--",str(binary or self.bin),"update",*map(str,args)],
            env=self.env,capture_output=True,text=True,timeout=70)

    def test_same_version_downgrade_with_extended_registry_is_rejected(self):
        ordinary=json.loads(self.cli("goal","create","ordinary","--criterion","fixture").stdout)
        gated=json.loads(self.cli("goal","create","gated","--criterion","fixture","--require-review").stdout)
        registry=self.home/".local/state/veyl/.clients.json.goals/goals.json"
        original=registry.read_bytes()
        installed=self.bin.read_bytes()
        failed=self.update("--from-dir",self.bundle)
        self.assertNotEqual(failed.returncode,0,failed.stdout)
        self.assertIn("cannot read the current persistent state",failed.stderr)
        self.assertEqual(self.bin.read_bytes(),installed)
        self.assertEqual(registry.read_bytes(),original)
        for goal in (ordinary,gated):
            self.assertEqual(json.loads(self.cli("goal","get",goal["id"]).stdout),goal)
        # Positive control: exact new-format bundle must reinstall successfully.
        good=self.update("--from-dir",self.newbundle)
        self.assertEqual(good.returncode,0,(good.stdout,good.stderr))
        self.assertEqual(registry.read_bytes(),original)
        marker=self.home/".veyl-update-backups/persistent-format"
        self.assertEqual(marker.read_text(),"veyl-linux-state-5")
        # Repeated downgrade remains blocked after the format floor is durable.
        failed=self.update("--from-dir",self.bundle)
        self.assertNotEqual(failed.returncode,0,failed.stdout)
        self.assertIn("cannot read the current persistent state",failed.stderr)
        self.assertEqual(self.bin.read_bytes(),installed)
        self.assertEqual(registry.read_bytes(),original)

if __name__=="__main__":unittest.main(verbosity=2)
