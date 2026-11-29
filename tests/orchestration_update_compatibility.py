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

    def update(self,*args,binary=None,crash=None,fail_replace=False):
        # Do not query or stop the real systemd manager or connect to its listener.
        env = dict(self.env)
        if crash:
            env["VEYL_TEST_UPDATE_CRASH"] = crash
        if fail_replace:
            env["VEYL_TEST_UPDATE_REPLACE_FAILURE"] = "1"
        return subprocess.run(["/usr/bin/bwrap","--unshare-net","--unshare-pid","--die-with-parent",
            "--ro-bind","/","/","--bind",str(self.base),str(self.base),"--tmpfs","/run",
            "--proc","/proc","--dev","/dev","--",str(binary or self.bin),"update",*map(str,args)],
            env=env,capture_output=True,text=True,timeout=70)

    def assert_update_ok(self, result):
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))

    def assert_crashed(self, result, phase):
        self.assertIn(result.returncode, (-9, 137), (phase, result.stdout, result.stderr))
        journal = self.home / ".veyl-update-backups/active.json"
        self.assertTrue(journal.is_file(), phase)

    def test_released_state_upgrades_and_retains_ordinary_goal(self):
        shutil.copy2(BASELINE, self.bin)
        self.assert_update_ok(self.update("--from-dir", self.bundle))
        goal = json.loads(self.cli("goal", "create", "existing", "--criterion", "original").stdout)
        root = self.home / ".local/state/veyl"
        files = [root / "clients.json", root / ".clients.json.goals/goals.json"]
        before = [p.read_bytes() for p in files]
        self.assert_update_ok(self.update("--from-dir", self.newbundle, binary=self.newbundle/"veyl"))
        self.assertEqual(digest(self.bin), digest(CANDIDATE))
        self.assertEqual(json.loads(self.cli("goal", "get", goal["id"]).stdout), goal)
        self.assertEqual([p.read_bytes() for p in files], before)

    @unittest.skipUnless(os.environ.get("VEYL_UPDATE_CRASH_TEST") == "1", "requires updater test hooks")
    def test_journal_boundaries_recover_with_compatible_state5(self):
        self.assert_update_ok(self.update("--from-dir", self.newbundle))
        self.cli("goal", "create", "gated", "--criterion", "fixture", "--require-review")
        root = self.home / ".local/state/veyl"
        policy = root / "clients.json"
        goals = root / ".clients.json.goals/goals.json"
        before = (policy.read_bytes(), goals.read_bytes())
        journal = self.home / ".veyl-update-backups/active.json"
        for phase in ("staging", "replacing", "veyl", "mcp-gateway", "veyl-monitor",
                      "installed_before_clear", "automatic_rolling_back",
                      "automatic_before_clear", "manual_rolling_back",
                      "manual_restored_file", "manual_before_clear", "forward_replacing",
                      "forward_published_file", "forward_before_clear"):
            with self.subTest(phase=phase):
                if phase.startswith(("manual_", "forward_")):
                    first = self.update("--from-dir", self.newbundle, crash="veyl")
                    self.assert_crashed(first, "veyl")
                    args = ("--recover",) if phase.startswith("manual_") else ("--recover-forward", self.newbundle)
                else:
                    args = ("--from-dir", self.newbundle)
                crashed = self.update(*args, crash=phase, fail_replace=phase.startswith("automatic_"))
                self.assert_crashed(crashed, phase)
                if phase == "staging":
                    self.assert_update_ok(self.update("--recover"))
                elif phase.startswith("forward_") or phase == "installed_before_clear":
                    self.assert_update_ok(self.update("--recover-forward", self.newbundle))
                else:
                    self.assert_update_ok(self.update("--recover"))
                self.assertFalse(journal.exists(), phase)
                self.assertEqual((policy.read_bytes(), goals.read_bytes()), before, phase)
                self.assertEqual(digest(self.bin), digest(CANDIDATE), phase)
                for alias in ("mcp-gateway", "veyl-monitor"):
                    self.assertEqual((self.bin.parent / alias).readlink(), Path("veyl"), phase)
                print(f"JOURNAL_CRASH_RECOVERED={phase}", flush=True)

    @unittest.skipUnless(os.environ.get("VEYL_UPDATE_CRASH_TEST") == "1", "requires updater test hooks")
    def test_automatic_rollback_restores_legacy_before_floor_is_raised(self):
        shutil.copy2(BASELINE, self.bin)
        self.assert_update_ok(self.update("--from-dir", self.bundle))
        compatible = self.newbundle / "veyl"
        result = self.update("--from-dir", self.newbundle, binary=compatible, fail_replace=True)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("previous binaries restored", result.stderr)
        self.assertEqual(digest(self.bin), digest(BASELINE))
        root = self.home / ".veyl-update-backups"
        self.assertFalse((root / "active.json").exists())
        self.assertEqual((root / "persistent-format").read_text(), "veyl-linux-state-4")

    @unittest.skipUnless(os.environ.get("VEYL_UPDATE_CRASH_TEST") == "1", "requires updater test hooks")
    def test_interrupted_upgrade_refuses_old_readers_after_floor(self):
        shutil.copy2(BASELINE, self.bin)
        self.assert_update_ok(self.update("--from-dir", self.bundle))
        compatible = self.newbundle / "veyl"
        interrupted = self.update("--from-dir", self.newbundle, binary=compatible,
                                  crash="installed_before_clear")
        self.assert_crashed(interrupted, "installed_before_clear")
        after = self.self_fingerprint()
        for args, reason in [
            (("--recover",), "Rollback executable cannot read the current persistent state"),
            (("--recover-forward", self.bundle), "Forward recovery executable cannot read"),
        ]:
            with self.subTest(command=args[0]):
                rejected = self.update(*args)
                self.assertNotEqual(rejected.returncode, 0, rejected.stdout)
                self.assertIn(reason, rejected.stderr)
                self.assertEqual(self.self_fingerprint(), after)
        self.assert_update_ok(self.update("--recover-forward", self.newbundle))
        self.assertEqual(digest(self.bin), digest(CANDIDATE))

    def self_fingerprint(self):
        root = self.home / ".local/state/veyl"
        paths = [root / "clients.json", self.home / ".veyl-update-backups/active.json",
                 self.home / ".veyl-update-backups/persistent-format", self.bin]
        return [digest(path) for path in paths]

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
