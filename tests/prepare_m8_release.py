#!/usr/bin/env python3
"""Freeze guarded optimized and hook artifacts with Cargo and source receipts."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

import guarded_cargo as guard
from prepare_locked_artifacts import candidate_artifact, checked_artifact, digest, SOURCE, source_identity


def build(out, hooks, identity):
    label = "hooks" if hooks else "release"
    cargo_log = out / f"{label}.cargo.jsonl"
    flags = ["build", "--bin", "veyl", "--message-format=json"]
    flags += ["--features", "test-hooks"] if hooks else ["--release"]

    def execute(command, env, roots):
        if source_identity() != identity:
            raise ValueError("Source changed before build")
        with cargo_log.open("x") as log:
            rc = guard.supervise(command, env, roots, stdout=log)
        if rc:
            return rc
        messages = [json.loads(line) for line in cargo_log.read_text().splitlines()]
        if not any(m.get("reason") == "build-finished" and m.get("success") for m in messages):
            raise ValueError("Cargo did not report build success")
        artifact = candidate_artifact(messages, "veyl", "bin")
        if ("test-hooks" in artifact["features"]) != hooks:
            raise ValueError("Incorrect build feature provenance")
        target = checked_artifact(artifact["executable"], Path(env["CARGO_TARGET_DIR"]))
        directory = out / label
        directory.mkdir(mode=0o700)
        shutil.copy2(target, directory / "veyl")
        sha = digest(directory / "veyl")
        if source_identity() != identity or digest(target) != sha:
            raise ValueError("Build artifact changed before publication")
        (directory / "SHA256SUMS").write_text(f"{sha}  veyl\n")
        return 0

    rc = guard.main(flags, executor=execute)
    (out / f"{label}.exit").write_text(f"{rc}\n")
    if rc:
        raise SystemExit(rc)


def main():
    if len(sys.argv) != 2 or Path.cwd().resolve() != SOURCE:
        raise SystemExit("Run from the candidate root with a new external output directory")
    out = Path(sys.argv[1]).resolve()
    if out.is_relative_to(SOURCE):
        raise SystemExit("Choose a directory outside the source checkout")
    if subprocess.check_output(["git", "status", "--porcelain", "-unormal"]):
        raise SystemExit("Commit candidate changes before preparing exact artifacts")
    out.mkdir(mode=0o700)
    identity = source_identity()
    files = subprocess.check_output(["git", "ls-files", "-z"]).split(b"\0")
    manifest = "".join(f"{digest(SOURCE / name.decode())}  {name.decode()}\n"
                       for name in sorted(set(files) - {b""}))
    (out / "SOURCE_SHA256SUMS").write_text(manifest)
    (out / "compiler.txt").write_bytes(subprocess.check_output(["rustc", "-vV"]))
    build(out, False, identity)
    build(out, True, identity)
    binaries = {f"{label}/veyl": digest(out / label / "veyl") for label in ("release", "hooks")}
    elf = (out / "release/veyl").read_bytes()
    if any(marker in elf for marker in (b"VEYL_TEST_UPDATE_CRASH", b"VEYL_TEST_UPDATE_REPLACE_FAILURE",
                                       b"VEYL_TEST_SCOPED_EXPORT_CRASH", b"VEYL_TEST_CONTINUATION_STOP")):
        raise ValueError("Release contains a test hook marker")
    (out / "SHA256SUMS").write_text("".join(f"{sha}  {path}\n" for path, sha in binaries.items()))
    (out / "source.json").write_text(json.dumps({**identity, "files": len(files)-1,
         "manifest_sha256": hashlib.sha256(manifest.encode()).hexdigest(), "binaries": binaries},
         indent=2) + "\n")


if __name__ == "__main__":
    main()
