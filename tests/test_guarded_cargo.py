#!/usr/bin/env python3
"""Guard verification uses tiny disposable processes, never Cargo."""
import fcntl
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import guarded_cargo as guard


class GuardTests(unittest.TestCase):
    def test_preflight_does_not_spawn(self):
        with patch.object(guard.subprocess, "Popen") as spawn:
            self.assertEqual(guard.supervise(["unused"], {}, (), lambda _: guard.STOP_FREE - 1), 75)
            spawn.assert_not_called()

    def test_low_space_terminates_owned_process(self):
        values = iter((guard.STOP_FREE, guard.STOP_FREE - 1))
        self.assertEqual(guard.supervise(
            [sys.executable, "-c", "import time; time.sleep(60)"],
            os.environ.copy(), (), lambda _: next(values)), 75)

    def test_exit_code_propagated(self):
        self.assertEqual(guard.supervise(
            [sys.executable, "-c", "raise SystemExit(7)"], os.environ.copy(),
            (), lambda _: guard.STOP_FREE), 7)

    def test_shared_lock_refuses_second_invocation(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            (home / "Projects/veyl/target").mkdir(parents=True)
            state = home / ".local/share/veyl-development"
            state.mkdir(parents=True)
            with (state / "guarded-cargo.lock").open("w") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                with patch.object(guard.Path, "home", return_value=home), \
                     patch.object(guard, "supervise") as spawn:
                    self.assertEqual(guard.main(["test"]), 75)
                    spawn.assert_not_called()

    def test_scratch_and_shared_build_configuration(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            target = home / "Projects/veyl/target"
            target.mkdir(parents=True)
            (home / ".local/share/veyl-development").mkdir(parents=True)
            scratch_paths = []

            def inspect(command, env, paths):
                self.assertEqual(command, ["cargo", "test", "--offline", "--locked", "-j", "1"])
                self.assertEqual(env["CARGO_TARGET_DIR"], str(target))
                self.assertEqual(env["CARGO_INCREMENTAL"], "0")
                self.assertEqual(env["CARGO_PROFILE_TEST_DEBUG"], "0")
                self.assertEqual(env["VEYL_GUARDED_SOURCE"], guard.source_fingerprint())
                scratch = Path(env["TMPDIR"])
                self.assertEqual(scratch.parent, target)
                self.assertTrue(scratch.is_dir())
                self.assertIn(target, paths)
                scratch_paths.append(scratch)
                return 0

            with patch.object(guard.Path, "home", return_value=home), \
                 patch.object(guard, "supervise", side_effect=inspect):
                self.assertEqual(guard.main(["test"]), 0)
            self.assertFalse(scratch_paths[0].exists())

    def test_source_fingerprint_distinguishes_worktrees_and_content(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("one", "two"):
                path = root / name
                path.mkdir()
                (path / "src").mkdir()
                (path / "src/lib.rs").write_text("const N: u8 = 1;")
                (path / "Cargo.toml").write_text("[package]")
            a, b = root / "one", root / "two"
            first = guard.source_fingerprint(a)
            self.assertNotEqual(first, guard.source_fingerprint(b))
            (a / "src/lib.rs").write_text("const N: u8 = 2;")
            self.assertNotEqual(first, guard.source_fingerprint(a))

    def test_build_storage_version_must_be_integer_one(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            target = home / "Projects/veyl/target"
            state = home / ".local/share/veyl-development"
            volume = home / "volume"
            backing = volume / "build-cache"
            for path in (target, state, backing):
                path.mkdir(parents=True)
            for version in (True, False, 1.0, "1", 2, None):
                with self.subTest(version=version), \
                     patch.object(guard.Path, "home", return_value=home), \
                     patch.object(guard.subprocess, "check_output") as findmnt, \
                     patch.object(guard, "supervise") as spawn:
                    (state / "build-storage.json").write_text(json.dumps({
                        "version": version, "volume": str(volume),
                        "uuid": "fixture-uuid", "backing": str(backing),
                    }))
                    self.assertEqual(guard.main(["check"]), 75)
                    findmnt.assert_not_called()
                    spawn.assert_not_called()

    def test_configured_cache_missing_or_wrong_bind_refuses_build(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            target = home / "Projects/veyl/target"
            state = home / ".local/share/veyl-development"
            volume = home / "volume"
            backing = volume / "build-cache"
            for path in (target, state, backing):
                path.mkdir(parents=True)
            (state / "build-storage.json").write_text(json.dumps({
                "version": 1, "volume": str(volume), "uuid": "fixture-uuid",
                "backing": str(backing),
            }))
            physical = {"target": str(volume), "fstype": "ntfs3",
                        "uuid": "fixture-uuid", "fsroot": "/", "id": 123}
            correct = {"target": str(target), "fstype": "ntfs3",
                       "uuid": "fixture-uuid", "fsroot": "/build-cache", "id": 124}
            # Isolate each metadata predicate: matching directory identity
            # must not mask a missing mount, filesystem, UUID or root check.
            bad = [
                ("physical target", dict(physical, target=str(home)), correct),
                ("physical filesystem", dict(physical, fstype="btrfs"), correct),
                ("physical UUID", dict(physical, uuid="wrong-uuid"), correct),
                ("physical root", dict(physical, fsroot="/other"), correct),
                ("logical target", physical, dict(correct, target=str(home))),
                ("logical filesystem", physical, dict(correct, fstype="btrfs")),
                ("logical UUID", physical, dict(correct, uuid="wrong-uuid")),
                ("logical root", physical, dict(correct, fsroot="/other")),
            ]

            def mount_results(physical_entry, logical_entry):
                return [json.dumps({"filesystems": [entry]})
                        for entry in (physical_entry, logical_entry)]

            for label, physical_entry, logical_entry in bad:
                with self.subTest(check=label), \
                     patch.object(guard.Path, "home", return_value=home), \
                     patch.object(guard.subprocess, "check_output", side_effect=
                                  mount_results(physical_entry, logical_entry)), \
                     patch.object(guard.os.path, "samefile", return_value=True), \
                     patch.object(guard, "supervise") as spawn:
                    self.assertEqual(guard.main(["check"]), 75)
                    spawn.assert_not_called()

            # Correct metadata is not sufficient when the actual directories
            # differ. Here samefile is deliberately not mocked.
            with patch.object(guard.Path, "home", return_value=home), \
                 patch.object(guard.subprocess, "check_output", side_effect=
                              mount_results(physical, correct)), \
                 patch.object(guard, "supervise") as spawn:
                self.assertFalse(os.path.samefile(target, backing))
                self.assertEqual(guard.main(["check"]), 75)
                spawn.assert_not_called()

            # Positive control: the fully valid synthetic mount is admitted
            # exactly once, without running Cargo or mounting anything.
            with patch.object(guard.Path, "home", return_value=home), \
                 patch.object(guard.subprocess, "check_output", side_effect=
                              mount_results(physical, correct)), \
                 patch.object(guard.os.path, "samefile", return_value=True), \
                 patch.object(guard, "supervise", return_value=0) as spawn:
                self.assertEqual(guard.main(["check"]), 0)
                spawn.assert_called_once()
                self.assertEqual(spawn.call_args.args[0],
                                 ["cargo", "check", "--offline", "--locked", "-j", "1"])
                with patch.object(guard, "free_bytes", return_value=guard.STOP_FREE):
                    self.assertEqual(spawn.call_args.kwargs["measure"]((target,)),
                                     guard.STOP_FREE)

            # A change of the verified mount identity also fails closed.
            with patch.object(guard, "free_bytes", return_value=guard.STOP_FREE):
                self.assertEqual(guard.measure_storage((target,), target, (-1, -1)), 0)

    def test_override_denied(self):
        for flag in ("-j4", "--jobs=4", "--target-dir=/tmp", "--config=foo"):
            with self.subTest(flag=flag):
                self.assertEqual(guard.main(["test", flag]), 2)


if __name__ == "__main__":
    unittest.main()
