#!/usr/bin/env python3
"""On-demand, cooperative disk guard for Veyl development builds (Linux)."""
import contextlib
import fcntl
import json
import hashlib
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time

GIB = 1024 ** 3
STOP_FREE = 5 * GIB  # Operator-approved lower reserve, 2026-12-10.
INTERVAL = 0.5
COMMANDS = {"build", "test", "check", "clippy"}


def source_fingerprint(root=None):
    root = (root or Path.cwd()).resolve()
    # Include canonical worktree identity, build inputs and source contents,
    # not mtimes: Cargo's shared depfiles can refer to another worktree.
    digest = hashlib.sha256(os.fsencode(root) + b"\0")
    files = [root / name for name in ("Cargo.toml", "Cargo.lock", "build.rs")]
    for directory in ("src", "assets", "tests", "examples", ".cargo"):
        files.extend(p for p in (root / directory).rglob("*") if p.is_file()
                     and "__pycache__" not in p.parts)
    for path in sorted(set(files)):
        if path.is_file():
            digest.update(os.fsencode(path.relative_to(root)) + b"\0")
            with path.open("rb") as stream:
                digest.update(hashlib.file_digest(stream, "sha256").digest())
    return digest.hexdigest()



def storage_identity(target, state):
    """Validate an explicitly configured, machine-local shared-cache mount."""
    config = state / "build-storage.json"
    try:
        raw = config.read_text()
    except FileNotFoundError:
        return None
    spec = json.loads(raw)
    if (not isinstance(spec, dict)
            or set(spec) != {"version", "volume", "uuid", "backing"}
            or type(spec["version"]) is not int
            or spec["version"] != 1
            or not all(isinstance(spec[key], str) and spec[key]
                       for key in ("volume", "uuid", "backing"))):
        raise ValueError("invalid build-storage configuration")
    volume = Path(spec["volume"])
    backing = Path(spec["backing"])
    if not volume.is_absolute() or not backing.is_absolute():
        raise ValueError("build-storage paths must be absolute")
    relative = backing.relative_to(volume)
    if not relative.parts or ".." in relative.parts:
        raise ValueError("invalid build-storage backing path")

    def mounted(path):
        raw = subprocess.check_output(
            ["/usr/bin/findmnt", "-J", "-T", str(path), "-o",
             "TARGET,FSTYPE,UUID,FSROOT,ID"], text=True, timeout=5)
        (entry,) = json.loads(raw)["filesystems"]
        return entry

    physical = mounted(backing)
    logical = mounted(target)
    if (physical["target"] != str(volume)
            or physical["fstype"] != "ntfs3"
            or physical["uuid"] != spec["uuid"]
            or physical["fsroot"] != "/"
            or logical["target"] != str(target)
            or logical["fstype"] != "ntfs3"
            or logical["uuid"] != spec["uuid"]
            or logical["fsroot"] != "/" + relative.as_posix()
            or not os.path.samefile(target, backing)):
        raise ValueError("expected NTFS bind mount is missing or incorrect")
    info = target.stat()
    return (info.st_dev, info.st_ino)


def measure_storage(paths, target, identity):
    if identity is not None:
        try:
            info = target.stat()
            if (info.st_dev, info.st_ino) != identity:
                raise OSError("shared target mount identity changed")
        except OSError as error:
            print(f"Build storage refused: {error}", file=sys.stderr)
            return 0
    try:
        return free_bytes(paths)
    except OSError as error:
        print(f"Build storage refused: {error}", file=sys.stderr)
        return 0


def free_bytes(paths):
    return min(shutil.disk_usage(path).free for path in paths)


def stop_group(child):
    # Only signal the process group created by this invocation.
    try:
        os.killpg(child.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        child.wait(timeout=3)
    except subprocess.TimeoutExpired:
        pass
    try:
        os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    child.wait()


def supervise(command, env, paths, measure=free_bytes, stdout=None):
    if measure(paths) < STOP_FREE:
        print("Build stopped: available storage below 5 GiB.", file=sys.stderr)
        return 75
    child = subprocess.Popen(command, env=env, start_new_session=True, stdout=stdout)
    try:
        while child.poll() is None:
            if measure(paths) < STOP_FREE:
                print("Build stopped: available storage below 5 GiB.", file=sys.stderr)
                stop_group(child)
                return 75
            time.sleep(INTERVAL)
        return child.returncode if child.returncode >= 0 else 128 - child.returncode
    except BaseException:
        stop_group(child)
        raise


def main(args, executor=None):
    if not args or args[0] not in COMMANDS:
        print("Usage: guarded_cargo.py build|test|check|clippy [cargo arguments]", file=sys.stderr)
        return 2
    # Refuse competing output/parallelism settings; the wrapper owns these.
    cargo_args = args[:args.index("--")] if "--" in args else args
    if any(a.startswith(("-j", "--jobs", "--target-dir", "--build-dir", "--config"))
           for a in cargo_args[1:]):
        print("Build guard owns Cargo jobs, paths and configuration overrides.", file=sys.stderr)
        return 2
    home = Path.home()
    target = home / "Projects/veyl/target"
    state = home / ".local/share/veyl-development"
    if not target.is_dir() or not state.is_dir():
        print("Shared target or Veyl development directory missing.", file=sys.stderr)
        return 75
    paths = (Path("/"), home, Path.cwd(), state, target)
    env = dict(os.environ, CARGO_TARGET_DIR=str(target),
               CARGO_BUILD_BUILD_DIR=str(target / "build"), CARGO_BUILD_JOBS="1",
               CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0",
               CARGO_PROFILE_TEST_DEBUG="0")
    # This lock coordinates all callers of the guard, including separate worktrees.
    # It cannot prevent an unrelated or manually launched unguarded build.
    lock_path = state / "guarded-cargo.lock"
    fd = os.open(lock_path, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "r+") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print("Another guarded Veyl build owns the lock.", file=sys.stderr)
            return 75
        env["VEYL_GUARDED_SOURCE"] = source_fingerprint()
        try:
            identity = storage_identity(target, state)
        except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
            print(f"Build storage refused: {error}", file=sys.stderr)
            return 75
        # Preserve cargo's argument separator and force serial compilation.
        cmd = ["cargo", args[0], "--offline", "--locked", "-j", "1", *args[1:]]
        # Keep linker scratch on the monitored disk, not the small /tmp tmpfs.
        with tempfile.TemporaryDirectory(prefix=".guard-tmp-", dir=target) as scratch:
            for name in ("TMPDIR", "TMP", "TEMP"):
                env[name] = scratch
            # Native mutation/recovery fixtures require O_TMPFILE, which
            # NTFS3 does not support. Cargo/rustc keep NTFS scratch; only
            # executed host test programs receive private Linux scratch.
            with contextlib.ExitStack() as cleanup:
                if identity is not None and args[0] == "test":
                    runner = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER"
                    if env.get(runner) or env.get("CARGO_BUILD_TARGET") not in (
                            None, "", "x86_64-unknown-linux-gnu"):
                        print("Build storage refused: competing native test runner/target",
                              file=sys.stderr)
                        return 75
                    native = cleanup.enter_context(tempfile.TemporaryDirectory(
                        prefix=".guard-test-", dir=state))
                    if Path(native).stat().st_dev == target.stat().st_dev or any(
                            ch.isspace() for ch in native):
                        print("Build storage refused: native test scratch is unsuitable",
                              file=sys.stderr)
                        return 75
                    env[runner] = "/usr/bin/env " + " ".join(
                        f"{name}={native}" for name in ("TMPDIR", "TMP", "TEMP"))
                    paths = (*paths, Path(native))
                if executor is not None or identity is None:
                    return (executor or supervise)(cmd, env, paths)
                return supervise(cmd, env, paths,
                                 measure=lambda current: measure_storage(current, target, identity))


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise SystemExit(128 + signum)

    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGINT, interrupted)
    sys.exit(main(sys.argv[1:]))
