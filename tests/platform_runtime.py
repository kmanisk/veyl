#!/usr/bin/env python3
"""Linux-only on-demand prerequisite inventory; real isolated denial controls."""
import json
import errno
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest

BIN = Path(os.environ["MCP_GATEWAY_BIN"]).resolve()


class Runtime(unittest.TestCase):
    def run_report(self, prefix=None):
        cmd = [str(BIN)] if prefix is None else prefix + ["/candidate"]
        p = subprocess.run(cmd + ["platform", "--runtime"], capture_output=True,
                           text=True, timeout=12)
        self.assertEqual(p.returncode, 0, p.stderr)
        result = json.loads(p.stdout)
        self.assertEqual(result["os"], "linux")
        self.assertEqual(result["arch"], "x86_64")
        self.assertEqual(result["authority"], "not_evaluated")
        self.assertTrue(result["linux_features"]["sandbox_jobs"])
        return result["runtime"]

    def namespace(self, *, proc=True, binaries=True, nested=True):
        cmd = ["/usr/bin/bwrap", "--unshare-user", "--unshare-pid",
               "--unshare-net", "--unshare-ipc", "--die-with-parent",
               "--new-session", "--cap-drop", "ALL", "--clearenv",
               "--ro-bind", "/usr/lib", "/usr/lib",
               "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib", "/lib64",
               "--ro-bind", str(BIN), "/candidate", "--dev", "/dev",
               "--tmpfs", "/tmp", "--chdir", "/tmp"]
        if proc:
            cmd += ["--proc", "/proc"]
        if binaries:
            cmd += ["--ro-bind", "/usr/bin", "/usr/bin"]
        if not nested:
            cmd += ["--disable-userns", "--assert-userns-disabled"]
        return cmd

    def test_host_prerequisites(self):
        r = self.run_report()
        for key in ("descriptor_resolution", "procfs", "pidfd", "sandbox"):
            self.assertEqual(r[key], "available", r)
        self.assertIn(r["systemd_user_manager"], ("available", "unavailable"))

    def test_missing_bubblewrap(self):
        cmd = self.namespace(binaries=False)
        r = self.run_report(cmd)
        self.assertEqual(r["sandbox"], "unavailable")
        self.assertEqual(r["systemd_user_manager"], "unavailable")
        p = subprocess.run(cmd + ["/candidate", "--job-sandbox-probe"],
                           capture_output=True, timeout=5)
        self.assertNotEqual(p.returncode, 0)

    def test_disabled_nested_user_namespace_and_bus(self):
        cmd = self.namespace(nested=False)
        r = self.run_report(cmd)
        self.assertEqual(r["procfs"], "available")
        self.assertEqual(r["sandbox"], "unavailable")
        self.assertEqual(r["systemd_user_manager"], "unavailable")
        p = subprocess.run(cmd + ["/candidate", "--job-sandbox-probe"],
                           capture_output=True, timeout=5)
        self.assertNotEqual(p.returncode, 0)

    def test_missing_procfs(self):
        cmd = self.namespace(proc=False)
        r = self.run_report(cmd)
        self.assertEqual(r["procfs"], "unavailable")
        self.assertEqual(r["sandbox"], "unavailable")
        p = subprocess.run(cmd + ["/candidate", "--job-sandbox-probe"],
                           capture_output=True, timeout=5)
        self.assertNotEqual(p.returncode, 0)

    def test_fake_procfs_is_not_accepted(self):
        cmd = self.namespace(proc=False) + ["--dir", "/proc/self/fd"]
        r = self.run_report(cmd)
        self.assertEqual(r["procfs"], "unavailable")
        self.assertEqual(r["sandbox"], "unavailable")
        p = subprocess.run(cmd + ["/candidate", "--job-sandbox-probe"],
                           capture_output=True, timeout=5)
        self.assertNotEqual(p.returncode, 0)

    def test_missing_openat2_denies_descriptor_worker(self):
        # A disposable seccomp filter denies only x86_64 openat2 (437).
        # The host kernel settings and other processes remain untouched.
        with tempfile.TemporaryFile() as f:
            for instruction in ((0x20, 0, 0, 0), (0x15, 0, 1, 437),
                                (0x06, 0, 0, 0x00050000 | errno.EPERM),
                                (0x06, 0, 0, 0x7fff0000)):
                f.write(struct.pack("=HBBI", *instruction))
            f.flush()
            cmd = self.namespace() + ["--seccomp", str(f.fileno()), "/candidate"]
            for args in (["platform", "--runtime"], ["--job-sandbox-probe"]):
                f.seek(0)
                p = subprocess.run(cmd + args, pass_fds=(f.fileno(),),
                                   capture_output=True, text=True, timeout=12)
                if args[0] == "platform":
                    self.assertEqual(p.returncode, 0, p.stderr)
                    r = json.loads(p.stdout)["runtime"]
                    self.assertEqual(r["descriptor_resolution"], "unavailable")
                    self.assertEqual(r["sandbox"], "unavailable")
                else:
                    self.assertNotEqual(p.returncode, 0)

    def test_installed_unit_with_missing_manager_is_unknown(self):
        # No real service or user manager socket is mounted.
        with tempfile.TemporaryDirectory() as directory:
            home = Path(directory)
            unit = home / ".config/systemd/user/mcp-gateway.service"
            unit.parent.mkdir(parents=True)
            unit.write_text("[Service]\nExecStart=/usr/bin/true\n")
            before = unit.read_bytes()
            cmd = self.namespace() + ["--bind", str(home), "/fixture",
                "--setenv", "HOME", "/fixture",
                "--setenv", "XDG_RUNTIME_DIR", "/fixture/no-bus", "/candidate"]
            p = subprocess.run(cmd + ["status", "--json"], capture_output=True,
                               text=True, timeout=12)
            self.assertNotEqual(p.returncode, 0)
            self.assertIn("User systemd", p.stderr)
            self.assertEqual(unit.read_bytes(), before)
            self.assertFalse((home / ".local/state/veyl").exists())

    def test_inherited_descriptor_denies_worker(self):
        with tempfile.TemporaryFile() as f:
            p = subprocess.run([BIN, "--job-sandbox-probe"], pass_fds=(f.fileno(),),
                               capture_output=True, timeout=5)
            self.assertNotEqual(p.returncode, 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)