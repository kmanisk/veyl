#!/usr/bin/env python3
"""Isolated, serial microbenchmark; no production state or listeners."""
import argparse
import hashlib
import json
from pathlib import Path
import statistics
import time

import product_features as product

parser = argparse.ArgumentParser()
parser.add_argument("baseline", type=Path)
parser.add_argument("candidate", type=Path)
args = parser.parse_args()
results = {}
for name, binary in (("baseline", args.baseline), ("candidate", args.candidate)):
    product.BIN = binary.resolve()
    runs = []
    for _ in range(3):
        fixture = product.ProductFeatures()
        fixture.setUp()
        try:
            (fixture.workspace / "sample.txt").write_bytes(b"v" * 4096)
            start = time.monotonic_ns()
            process = fixture.start()
            startup = (time.monotonic_ns() - start) / 1e6
            session = fixture.connect()
            time.sleep(0.7)
            rss = int(next(line.split()[1] for line in
                Path(f"/proc/{process.pid}/status").read_text().splitlines()
                if line.startswith("VmRSS:")))
            latencies = []
            for i in range(110):
                start = time.monotonic_ns()
                response = fixture.call("read_file", {"path": "sample.txt"}, session)
                assert not response.get("isError", False), response
                if i >= 10:
                    latencies.append((time.monotonic_ns() - start) / 1e6)
            runs.append(dict(startup_ms=startup, idle_rss_kib=rss,
                             read_median_ms=statistics.median(latencies),
                             read_p95_ms=sorted(latencies)[94]))
        finally:
            fixture.doCleanups()
    results[name] = dict(sha256=hashlib.sha256(product.BIN.read_bytes()).hexdigest(),
                         runs=runs, median={k: statistics.median(r[k] for r in runs)
                                            for k in runs[0]})
results["method"] = ("3 serial loopback starts per binary; VmRSS after session and 0.7 s idle; "
                     "100 measured 4 KiB read_file calls after 10 warmups; "
                     "startup polling resolution 15 ms; not final M8 benchmark")
print(json.dumps(results, indent=2))
