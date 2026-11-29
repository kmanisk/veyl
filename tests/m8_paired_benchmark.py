#!/usr/bin/env python3
"""Pinned AB/BA trials with matched Standard workers and persisted goal history."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import random
import statistics
import time

import product_features as product

BASELINE_SHA = "69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd"
HISTORY = 96
SAMPLES = 100
WORKERS = (product.TOKEN, product.OTHER_TOKEN, "81" * 32)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def memory(pid):
    fields = (Path("/proc") / str(pid) / "smaps_rollup").read_text().splitlines()
    return {name.lower() + "_kib": int(next(line.split()[1] for line in fields
                                             if line.startswith(name + ":")))
            for name in ("Rss", "Pss")}


def trial(path, seed, cpu):
    product.BIN = path
    fixture = product.ProductFeatures()
    fixture.setUp()
    try:
        root = fixture.base / "jobs"
        root.mkdir(mode=0o700)
        fixture.doc.update(policy_version=4, job_state_dir=str(root), job_profiles={
            "worker": {"executable": "/usr/bin/sleep", "args": ["8"], "timeout_seconds": 10}})
        fixture.doc["clients"].append(dict(fixture.doc["clients"][1], id="worker-three",
                                           token_sha256=hashlib.sha256(WORKERS[2].encode()).hexdigest()))
        for client in fixture.doc["clients"]:
            client.update(mode="standard", disabled=False, expires_at_unix_seconds=int(time.time())+600,
                          tools=["read_file", "goal_create", "goal_list", "job_start", "job_status", "job_cancel"])
        fixture.write_config()
        canary = "v" * 4096
        (fixture.workspace / "sample.txt").write_text(canary)
        store = fixture.base / ".clients.json.goals"
        store.mkdir(mode=0o700)
        data = json.loads(seed)
        for goal in data["goals"].values():
            goal["workspace"] = str(fixture.workspace)
        goals = store / "goals.json"
        goals.write_text(json.dumps(data, sort_keys=True, separators=(",", ":")))
        goals.chmod(0o600)
        start = time.perf_counter_ns()
        gateway = fixture.start()
        startup = (time.perf_counter_ns() - start) / 1e6
        if os.sched_getaffinity(gateway.pid) != {cpu}:
            raise RuntimeError("Gateway did not inherit pinned CPU affinity")
        sessions = [(fixture.connect(token), token) for token in WORKERS]

        def call(who, name, args):
            reply = fixture.call(name, args, *sessions[who])
            if reply["isError"]:
                raise RuntimeError(f"{name}: {reply}")
            return reply["content"][0]["text"]

        owner_count = 0
        args = {}
        while True:
            page = json.loads(call(0, "goal_list", args))
            owner_count += len(page["goals"])
            if not page["next_cursor"] or owner_count > HISTORY:
                break
            args = {"cursor": page["next_cursor"]}
        if owner_count != HISTORY:
            raise RuntimeError("Goal history was not loaded")
        time.sleep(.05)
        idle = memory(gateway.pid)
        jobs = [json.loads(call(i, "job_start", {"profile": "worker"}))["job_id"] for i in range(3)]

        def all_running():
            return all(json.loads(call(i, "job_status", {"job_id": name}))["state"] == "running"
                       for i, name in enumerate(jobs))
        until = time.monotonic() + 4
        while not all_running():
            if time.monotonic() >= until:
                raise RuntimeError("Three real Standard runner jobs did not reach running")
            time.sleep(.025)
        active = memory(gateway.pid)
        samples = []
        for i in range(SAMPLES + 15):
            start = time.perf_counter_ns()
            result = call(i % 3, "read_file", {"path": "sample.txt"})
            delta = (time.perf_counter_ns() - start) / 1e6
            if result != canary:
                raise RuntimeError("File canary mismatch")
            if i >= 15:
                samples.append(delta)
        if not all_running():
            raise RuntimeError("One of the three workers exited during measurement")
        active_end = memory(gateway.pid)
        for i, job in enumerate(jobs):
            if json.loads(call(i, "job_cancel", {"job_id": job}))["state"] != "canceled":
                raise RuntimeError("Could not cancel owned benchmark job")
        return {"startup_ms": startup, "idle": idle, "active": active, "active_end": active_end,
                "p50_ms": statistics.median(samples), "p95_ms": sorted(samples)[94],
                "samples_ms": samples}
    finally:
        fixture.doCleanups()


def seed_history(baseline):
    product.BIN = baseline
    fixture = product.ProductFeatures()
    fixture.setUp()
    try:
        fixture.doc["policy_version"] = 4
        for client in fixture.doc["clients"]:
            client.update(mode="standard", disabled=False, tools=["goal_create"])
        fixture.write_config()
        for i in range(HISTORY):
            fixture.cli("goal", "create", f"Benchmark objective {i}", "--criterion",
                        "Retain a recorded history entry", "--client", "primary")
        return (fixture.base / ".clients.json.goals/goals.json").read_bytes()
    finally:
        fixture.doCleanups()


def confidence(pairs, key, rng):
    logs = [math.log(key(pair["candidate"]) / key(pair["baseline"])) for pair in pairs]
    boots = sorted(math.exp(statistics.mean(rng.choices(logs, k=len(logs)))) for _ in range(10000))
    return {"ratio": math.exp(statistics.mean(logs)), "95_ci": [boots[250], boots[9749]],
            **{side: statistics.median(key(row[side]) for row in pairs)
               for side in ("baseline", "candidate")}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--pairs", default=30, type=int)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--progress", type=Path)
    opt = parser.parse_args()
    if opt.pairs < 30 or digest(opt.baseline) != BASELINE_SHA:
        parser.error("Require at least 30 pairs and the exact released 0.9.2 baseline")
    allowed = os.sched_getaffinity(0)
    cpu = opt.cpu if opt.cpu is not None else min(allowed)
    if cpu not in allowed:
        parser.error("Requested CPU is outside the allowed affinity mask")
    os.sched_setaffinity(0, {cpu})
    rng = random.Random(271828)
    orders = [("baseline", "candidate"), ("candidate", "baseline")] * (opt.pairs // 2)
    if len(orders) < opt.pairs:
        orders.append(("baseline", "candidate"))
    rng.shuffle(orders)
    paths = {"baseline": opt.baseline.resolve(), "candidate": opt.candidate.resolve()}
    seed = seed_history(paths["baseline"])
    if len(json.loads(seed)["goals"]) != HISTORY:
        raise RuntimeError("Wrong persisted goal history size")
    pairs = []
    for order in orders:
        row = {"order": order, **{name: trial(paths[name], seed, cpu) for name in order}}
        pairs.append(row)
        if opt.progress:
            with opt.progress.open("a") as stream:
                stream.write(json.dumps(row) + "\n")
    metrics = {name: confidence(pairs, lambda x, k=name: x[k], rng)
               for name in ("p50_ms", "p95_ms", "startup_ms")}
    for load in ("idle", "active", "active_end"):
        for name in ("rss_kib", "pss_kib"):
            metrics[f"{load}_{name}"] = confidence(pairs, lambda x, l=load, k=name: x[l][k], rng)
    intervals = [metrics[name]["95_ci"] for name in ("p50_ms", "p95_ms")]
    verdict = ("PASS" if all(high < 1.10 for _, high in intervals) else
               "FAIL" if any(low >= 1.10 for low, _ in intervals) else "INCONCLUSIVE")
    print(json.dumps({"verdict": verdict, "cpu": cpu, "history": HISTORY, "workers": 3,
                      "binaries": {key: digest(path) for key, path in paths.items()},
                      "metrics": metrics, "raw_pairs": pairs,
                      "method": "Random balanced AB/BA, paired log-ratio bootstrap, 10000 resamples."}, indent=2))
    return 0 if verdict == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
