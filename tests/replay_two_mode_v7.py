#!/usr/bin/env python3
"""Replay the existing independently authored V7 contract without changing its pins.

This reports a distinct current-policy result. It does not suppress the
historical three-mode suite or confer independent acceptance.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys

from run_locked_acceptance import digest, run_suite

V7_PINS = {
    "locked_two_mode_v7.py": "ca825c312844f8fdce5c3f72f93de91131571d1e5f3b515d48ef385f6153274e",
    "gate_fixture.py": "96f78d08c24fc120f7cbda22ceecd10fcb2757acc64114671a739806e1a4587c",
}
MIGRATION_BASELINE = "b534c40338a9a52e2d9e7805ee551051bbb88ce0655cbffdc23d37b9ffea9a39"


def require_digest(path, expected):
    if (not path.is_absolute() or path.is_symlink() or not path.is_file()
            or digest(path) != expected):
        raise ValueError(f"Unexpected pinned input: {path}")


def verify_registry(registry, fixture):
    rows = [line.split("  ", 1) for line in registry.read_text().splitlines()]
    if len(rows) != len(V7_PINS):
        raise ValueError("Unexpected V7 registry size")
    registered = {Path(name): sha for sha, name in rows}
    if registered != {fixture / n: sha for n, sha in V7_PINS.items()}:
        raise ValueError("V7 registry does not match original independent pins")
    for name, sha in V7_PINS.items():
        require_digest(fixture / name, sha)


def replay(fixture, registry, old, release, release_sha, out):
    if os.getuid() != 1000 or os.geteuid() != 1000:
        raise ValueError("Run as the designated ordinary fixture UID")
    for path in (fixture, registry, old, release, out):
        if not path.is_absolute() or path.resolve() != path:
            raise ValueError(f"Use a canonical absolute path: {path}")
    source = Path(__file__).resolve().parents[1]
    if out.exists() or any(out.is_relative_to(p) for p in (fixture, registry.parent, source)):
        raise ValueError("Use a fresh separate evidence directory")
    verify_registry(registry, fixture)
    require_digest(old, MIGRATION_BASELINE)
    require_digest(release, release_sha)
    os.umask(0o077)
    out.mkdir(mode=0o700)
    stage = out / "fixture"
    stage.mkdir(mode=0o700)
    for name, sha in V7_PINS.items():
        shutil.copy2(fixture / name, stage / name)
        require_digest(stage / name, sha)
    # Keep the original fixture and executable identities; no installed fallback.
    status = run_suite(
        "locked_two_mode_v7",
        [sys.executable, "-I", "-B", str(stage / "locked_two_mode_v7.py"),
         str(old), str(release)], stage, out,
        extra={"GIT_AUTHOR_NAME": "Veyl fixture",
               "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
               "GIT_COMMITTER_NAME": "Veyl fixture",
               "GIT_COMMITTER_EMAIL": "fixture@example.invalid"},
        binary_binding=(release, release_sha),
    )
    verify_registry(registry, fixture)
    require_digest(old, MIGRATION_BASELINE)
    require_digest(release, release_sha)
    for name, sha in V7_PINS.items():
        require_digest(stage / name, sha)
    report = {
        "scope": "current two-mode V7 only; historical locked result remains separate",
        "registry": str(registry), "pins": V7_PINS,
        "migration_baseline_sha256": MIGRATION_BASELINE,
        "suite": status, "pass": status["pass"] and status["cases"] == 8,
        "independent_acceptance": False,
    }
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report["pass"] else 1


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--fixture", required=True, type=Path)
    p.add_argument("--registry", required=True, type=Path)
    p.add_argument("--migration-baseline", required=True, type=Path)
    p.add_argument("--release", required=True, type=Path)
    p.add_argument("--release-sha256", required=True)
    p.add_argument("output", type=Path)
    a = p.parse_args()
    return replay(a.fixture, a.registry, a.migration_baseline, a.release,
                  a.release_sha256, a.output)


if __name__ == "__main__":
    sys.exit(main())
