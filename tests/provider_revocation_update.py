#!/usr/bin/env python3
"""Exercise the real updater and revocation crash boundaries in disposable homes."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import unittest

import provider_revocation as pr


class RevocationUpdate(unittest.TestCase):
    revoke_args = pr.Revocation.revoke_args
    registry = pr.Revocation.registry

    def setUp(self):
        pr.Revocation.setUp(self)
        self.candidate = pr.pt.pf.BIN
        self.published = Path(os.environ["VEYL_RELEASE_BASELINE"]).resolve()
        self.bin = self.f.base / ".local/bin/veyl"
        self.bin.parent.mkdir(parents=True, mode=0o700)
        self.root = self.f.base / ".veyl-update-backups"
        self.floor = self.root / "persistent-format"
        self.journal = self.root / "active.json"
        self.status = self.t.signed(pr.pt.TOOL, {"action": "session_status"})
        self.old = self.bundle("published", self.published)
        self.new = self.bundle("candidate", self.candidate)

    def bundle(self, name, binary):
        bundle = self.f.base / name
        bundle.mkdir(mode=0o700)
        shutil.copy2(binary, bundle / "veyl")
        digest = hashlib.sha256(binary.read_bytes()).hexdigest()
        (bundle / "SHA256SUMS").write_text(f"{digest}  veyl\n")
        return bundle

    def update(self, binary, *args, crash=None):
        env = dict(os.environ, HOME=str(self.f.base),
                   XDG_RUNTIME_DIR=str(self.f.base / "no-manager"),
                   DBUS_SESSION_BUS_ADDRESS="unix:path=" + str(self.f.base / "no-bus"))
        if crash:
            env["VEYL_TEST_UPDATE_CRASH"] = crash
        return subprocess.run(
            ["/usr/bin/bwrap", "--unshare-net", "--unshare-pid", "--die-with-parent",
             "--ro-bind", "/", "/", "--bind", self.f.base, self.f.base, "--tmpfs", "/run",
             "--proc", "/proc", "--dev", "/dev", "--", binary, "update", *args],
            env=env, capture_output=True, text=True, timeout=55,
        )

    def revoke(self, crash=None):
        env = dict(os.environ, HOME=str(self.f.base))
        if crash:
            env["VEYL_TEST_PROVIDER_SESSION_CRASH"] = crash
        return subprocess.run(
            [self.candidate, "provider-sessions", *self.revoke_args(self.status),
             "--confirm", "--config", self.f.config],
            env=env, capture_output=True, text=True, timeout=10,
        )

    def success(self, result):
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))

    def refused(self, result, message):
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(message, result.stderr)

    @staticmethod
    def binary_version(binary):
        name, version = subprocess.check_output(
            [binary, "--version"], text=True, timeout=5
        ).strip().split()
        assert name == "veyl", (binary, name)
        return version

    def assert_reader_refused(self, updater, bundle):
        # The updater's own version gate is checked before the state floor.
        # An old updater staging its own version MUST reach the state floor.
        same_version = self.binary_version(updater) == self.binary_version(bundle / "veyl")
        message = ("persistent state" if same_version else
                   "Staged binary identity, version mismatch or downgrade refused")
        result = self.update(updater, "--from-dir", bundle)
        self.refused(result, message)
        return result

    def installed(self, binary):
        self.assertEqual(self.bin.read_bytes(), binary.read_bytes())
        for name in ("mcp-gateway", "veyl-monitor"):
            self.assertEqual((self.bin.parent / name).readlink(), Path("veyl"))

    def assert_revoked_after_restart(self):
        self.f.stop(self.t.proc)
        self.t.proc = self.f.start()
        session, binding = self.t.connect()
        msg = self.t.message(pr.pt.TOOL, {"action": "recover_session",
                                          "cursor": self.status["recovery_cursor"], "confirm": True})
        result = self.t.send(msg, self.t.proof(msg, 2, 2, binding=binding), session)
        self.t.denied(result, "SESSION_REVOKED")
        self.assertEqual(self.t.a.read_bytes(), b"before a")

    def test_revoke_fences_same_version_downgrade_in_both_updaters(self):
        shutil.copy2(self.published, self.bin)
        self.success(self.update(self.old / "veyl", "--from-dir", self.old))
        self.installed(self.published)
        self.success(self.update(self.new / "veyl", "--from-dir", self.new))
        self.installed(self.candidate)
        # Preserve the historical same-version pre-floor positive control.
        # For a new release, reject a downgrade even before revocation.
        if self.binary_version(self.bin) == self.binary_version(self.old / "veyl"):
            self.success(self.update(self.bin, "--from-dir", self.old))
            self.installed(self.published)
            self.success(self.update(self.new / "veyl", "--from-dir", self.new))
        else:
            before_version_refusal = self.registry()
            self.refused(self.update(self.bin, "--from-dir", self.old),
                         "Staged binary identity, version mismatch or downgrade refused")
            self.installed(self.candidate)
            self.assertEqual(self.registry(), before_version_refusal)
            self.assertFalse(self.journal.exists())
        self.success(self.revoke())
        before = self.registry()
        for updater in (self.bin, self.old / "veyl"):
            with self.subTest(updater=updater):
                self.assert_reader_refused(updater, self.old)
                self.installed(self.candidate)
                self.assertEqual(self.registry(), before)
                self.assertFalse(self.journal.exists())
        saved_floor = self.floor.read_bytes()
        self.success(self.update(self.new / "veyl", "--from-dir", self.new))
        self.assertEqual(self.floor.read_bytes(), saved_floor)
        self.assertEqual(self.registry(), before)
        self.assert_revoked_after_restart()

    def test_revocation_waits_for_update_and_rejects_pending_journal(self):
        shutil.copy2(self.candidate, self.bin)
        before = self.registry()
        lock = self.f.base / ".veyl-update.lock"
        with open(lock, "xb", opener=lambda path, flags: os.open(path, flags, 0o600)) as stream:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
            self.refused(self.revoke(), "Another update is in progress")
            self.assertFalse(self.floor.exists())
            self.assertEqual(self.registry(), before)
        if os.environ.get("VEYL_REVOCATION_CRASH") == "1":
            result = self.update(self.new / "veyl", "--from-dir", self.new, crash="staging")
            self.assertIn(result.returncode, (-signal.SIGKILL, 137), result.stderr)
            journal = self.journal.read_bytes()
            self.refused(self.revoke(), "Interrupted update")
            self.assertEqual(self.journal.read_bytes(), journal)
            self.assertEqual(self.registry(), before)
            self.success(self.update(self.new / "veyl", "--recover"))
            self.assertFalse(self.journal.exists())
        self.success(self.revoke())
        self.assert_revoked_after_restart()

    @unittest.skipUnless(os.environ.get("VEYL_REVOCATION_CRASH") == "1", "requires test hooks")
    def test_sigkill_after_floor_leaves_conservative_fence_and_retry(self):
        before = self.registry()
        result = self.revoke("revocation_after_floor")
        self.assertEqual(result.returncode, -signal.SIGKILL, result.stderr)
        self.assertEqual(self.registry(), before)
        self.assertTrue(self.floor.is_file())
        shutil.copy2(self.candidate, self.bin)
        self.refused(self.update(self.old / "veyl", "--from-dir", self.old), "persistent state")
        self.success(self.revoke())
        self.assert_revoked_after_restart()

    @unittest.skipUnless(os.environ.get("VEYL_REVOCATION_CRASH") == "1", "requires test hooks")
    def test_sigkill_after_stage_preserves_original_registry_and_format_fence(self):
        before = self.registry()
        result = self.revoke("after_stage")
        self.assertEqual(result.returncode, -signal.SIGKILL, result.stderr)
        self.assertEqual(self.registry(), before)
        self.assertTrue(self.floor.is_file())
        self.success(self.revoke())
        self.assert_revoked_after_restart()

    @unittest.skipUnless(os.environ.get("VEYL_REVOCATION_CRASH") == "1", "requires test hooks")
    def test_sigkill_after_publish_keeps_tombstone_without_duplicate_outcome(self):
        result = self.revoke("after_publish")
        self.assertEqual(result.returncode, -signal.SIGKILL, result.stderr)
        before = self.registry()
        listed = subprocess.run([self.candidate, "provider-sessions", "list", "--config", self.f.config],
                                capture_output=True, text=True, timeout=10)
        self.success(listed)
        self.assertEqual(json.loads(listed.stdout)["sessions"][0]["state"], "revoked")
        self.assertTrue(self.floor.is_file())
        audit = self.f.audit.read_bytes()
        self.assertIn(b"provider_session_revoke", audit)
        self.success(self.revoke())
        self.assertEqual(self.registry(), before)
        self.assertEqual(self.f.audit.read_bytes(), audit)
        self.assert_revoked_after_restart()
        verified = subprocess.run([self.candidate, "audit", "verify", "--config", self.f.config],
                                  capture_output=True, text=True, timeout=10)
        self.success(verified)
        self.assertIn("VERIFY_RESULT=VALID", verified.stdout)

    @unittest.skipUnless(os.environ.get("VEYL_REVOCATION_CRASH") == "1", "requires test hooks")
    def test_interrupted_install_refuses_incompatible_backups_and_recovers_forward(self):
        self.success(self.revoke())
        saved_floor = self.floor.read_bytes()
        before = self.registry()
        # Emulate an old binary already present through an out-of-band restore
        # in a disposable home, then interrupt the compatible native update.
        shutil.copy2(self.published, self.bin)
        result = self.update(self.new / "veyl", "--from-dir", self.new, crash="veyl")
        self.assertIn(result.returncode, (-signal.SIGKILL, 137), result.stderr)
        saved_journal = self.journal.read_bytes()
        saved_binary = self.bin.read_bytes()
        self.refused(self.update(self.new / "veyl", "--recover"),
                     "Rollback executable cannot read the current persistent state")
        self.refused(self.update(self.new / "veyl", "--recover-forward", self.old),
                     "Forward recovery executable cannot read the current persistent state")
        self.assertEqual(self.journal.read_bytes(), saved_journal)
        self.assertEqual(self.bin.read_bytes(), saved_binary)
        self.assertEqual(self.registry(), before)
        self.success(self.update(self.new / "veyl", "--recover-forward", self.new))
        self.assertFalse(self.journal.exists())
        self.installed(self.candidate)
        self.assertEqual(self.floor.read_bytes(), saved_floor)
        self.assertEqual(self.registry(), before)
        self.assert_revoked_after_restart()


if __name__ == "__main__":
    unittest.main(verbosity=2)
