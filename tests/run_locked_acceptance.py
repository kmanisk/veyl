#!/usr/bin/env python3
"""Run guarded, prepared locked acceptance artifacts and report every suite."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile

from prepare_locked_artifacts import LAB, digest, pins, source_identity

THREE = ("acceptance_pass4_three_modes/locked_three_modes.py",
         "616300d6f5dc788a5be1685d51c83b5fd04fd3f796503a04d3cf0a3d29962ac3")
STEP1 = LAB / "acceptance_cos_step1"
BINS = ("veyl", "mcp-gateway", "veyl-monitor", "veyl-connector")
TEST_COUNT = re.compile(r"^Ran (\d+) tests? in |^running (\d+) tests?$", re.M)


def verify_pins():
    legacy = dict(pins())
    entries = (LAB / "harness/supplemental_cos_step1.py").read_text()
    pairs = re.findall(r"LAB_ROOT / '([^']+)',\s*'([0-9a-f]{64})'", entries)
    supplemental = dict(pairs)
    if len(pairs) != 10 or len(supplemental) != 10:
        raise ValueError("Expected ten independently registered supplemental pins")
    for name, expected in (*pairs, THREE):
        path = LAB / name
        if not path.resolve().is_relative_to(LAB) or digest(path) != expected:
            raise ValueError(f"Locked test pin mismatch: {name}")
    return legacy, supplemental


def verify_artifacts(root, receipt):
    for name, sha in receipt["artifact_sha256"].items():
        path = root / name
        if (not path.resolve().is_relative_to(root) or path.is_symlink()
                or digest(path) != sha):
            raise ValueError(f"Prepared artifact changed: {name}")
    required = [f"target/debug/{name}" for name in BINS]
    required += [f"target/debug/{Path(name).stem}" for name in receipt["locked_pins"]
                 if name.endswith(".rs")]
    required += ["target/test-hooks/debug/mcp-gateway"]
    if not set(required) <= set(receipt["artifact_sha256"]):
        raise ValueError("Prepared receipt does not cover all required artifacts")


def run_suite(name, cmd, cwd, out, extra=None, binary_binding=None):
    # Frozen three-mode suite has a historical installed-binary fallback.
    # Bind it explicitly to the selected staged executable, never that fallback.
    if binary_binding is not None:
        binary, expected_sha = binary_binding
        if (not binary.is_absolute() or binary.is_symlink()
                or not binary.is_file() or digest(binary) != expected_sha):
            raise ValueError("Bound suite executable digest mismatch")
        if extra and "VEYL_BIN" in extra:
            raise ValueError("Cannot override bound suite executable")
    with tempfile.TemporaryDirectory(prefix="veyl-locked-home-") as root:
        env = dict(HOME=root, XDG_CONFIG_HOME=root + "/config", XDG_STATE_HOME=root + "/state",
                   XDG_RUNTIME_DIR=f"/run/user/{os.getuid()}", PATH="/usr/bin:/bin",
                   LC_ALL="C.UTF-8", DBUS_SESSION_BUS_ADDRESS="unix:path=" + root + "/no-bus")
        if extra:
            env.update(extra)
        if binary_binding is not None:
            env["VEYL_BIN"] = str(binary)
        log = out / f"{name}.log"
        with log.open("xb") as stream:
            proc = subprocess.Popen(cmd, env=env, cwd=cwd, stdout=stream,
                                    stderr=subprocess.STDOUT, start_new_session=True)
            try:
                code = proc.wait(timeout=90)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
                proc.wait()
                code = 124
    output = log.read_text(errors="replace")
    cases = sum(int(a or b) for a, b in TEST_COUNT.findall(output))
    skipped = sum(int(s) for s in re.findall(r"\bskipped=(\d+)", output))
    ignored = sum(int(s) for s in re.findall(r"; (\d+) ignored;", output))
    status = {"suite": name, "exit": code, "cases": cases, "skipped": skipped + ignored,
              "log": log.name, "pass": code == 0 and cases > 0 and not skipped and not ignored}
    if binary_binding is not None:
        try:
            after = digest(binary) if binary.is_file() and not binary.is_symlink() else None
        except OSError:
            after = None
        status.update(binary=str(binary), binary_sha256=expected_sha,
                      binary_sha256_after=after)
        status["pass"] = status["pass"] and after == expected_sha
    with (out / "suites.jsonl").open("a") as f:
        f.write(json.dumps(status) + "\n")
    print(json.dumps(status), flush=True)
    return status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prepared", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--release", type=Path)
    parser.add_argument("--release-sha256")
    args = parser.parse_args()
    if os.geteuid() == 0:
        parser.error("Run as the ordinary fixture user")
    if bool(args.release) != bool(args.release_sha256):
        parser.error("--release and --release-sha256 are required together")
    root = args.prepared.resolve()
    out = args.output.resolve()
    if out.is_relative_to(root) or out.is_relative_to(LAB):
        parser.error("Use a separate output directory")
    os.umask(0o077)
    old, supplemental = verify_pins()
    receipt = json.loads((root / "receipt.json").read_text())
    identity = source_identity()
    if receipt["locked_pins"] != old or any(receipt[k] != v for k, v in identity.items()):
        raise ValueError("Prepared receipt differs from current source or trusted pins")
    verify_artifacts(root, receipt)
    if args.release and digest(args.release) != args.release_sha256:
        raise ValueError("Selected release digest mismatch")
    out.mkdir(mode=0o700)
    stage = out / "fixture"
    shutil.copytree(root / "target", stage / "target")
    bin_dir = stage / "target/debug"
    hooks = stage / "target/test-hooks/debug/mcp-gateway"
    if args.release:
        for alias in BINS:
            shutil.copy2(args.release, bin_dir / alias)
            if digest(bin_dir / alias) != args.release_sha256:
                raise ValueError(f"Staged release digest mismatch: {alias}")

    results = []
    for name in [*old, THREE[0]]:
        path = LAB / name
        if path.suffix == ".rs":
            cmd = [str(bin_dir / path.stem)]
        elif path.name == "locked_audit_chain.py":
            code = ("import sys,unittest,pathlib;"
                    f"sys.path.insert(0,{str(path.parent)!r});import locked_audit_chain as t;"
                    f"t.BIN=pathlib.Path({str(hooks)!r});unittest.main(module=t)")
            cmd = [sys.executable, "-I", "-B", "-c", code]
        else:
            cmd = [sys.executable, "-I", "-B", str(path)]
        binding = None
        if name == THREE[0]:
            selected_sha = (args.release_sha256 if args.release
                            else receipt["artifact_sha256"]["target/debug/veyl"])
            binding = (bin_dir / "veyl", selected_sha)
        results.append(run_suite(path.stem, cmd, stage, out, binary_binding=binding))

    for path, binary, flags in (
        (STEP1 / "evidence/receipt_binding_probe.py", hooks, ["ReceiptBinding"]),
        (STEP1 / "evidence/combined_runtime_probe.py", bin_dir / "veyl", ["RuntimeProbe.test_runtime_probe"]),
        (STEP1 / "source/tests/test_guarded_cargo.py", bin_dir / "veyl", []),
        (STEP1 / "source/tests/durable_goals.py", hooks, []),
        (STEP1 / "source/tests/goal_runner.py", hooks, []),
    ):
        results.append(run_suite(f"step1-{path.stem}", [sys.executable, "-B", str(path), *flags],
                                 stage, out, dict(MCP_GATEWAY_BIN=str(binary),
                                                  VEYL_CONTINUATION_CRASH_TEST="1",
                                                  VEYL_GOAL_CRASH_TEST="1")))
    if verify_pins() != (old, supplemental) or source_identity() != identity:
        raise ValueError("Source or pins changed during acceptance")
    verify_artifacts(root, receipt)
    passed = all(row["pass"] for row in results)
    report = {**identity, "legacy_pins": old, "supplemental_pins": supplemental,
              "release_sha256": args.release_sha256, "results": results, "pass": passed}
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
