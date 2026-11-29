#!/usr/bin/env python3
"""Real OAuth requests with a saturated stderr pipe and broken writer."""
from concurrent.futures import ThreadPoolExecutor
import fcntl
import http.client
import json
from pathlib import Path
import statistics
import threading
import time
import unittest

from oauth_discovery_wire import METADATA, OAuthDiscoveryWire


class Backpressure(OAuthDiscoveryWire):
    def snapshot(self):
        proc = Path(f"/proc/{self.process.pid}")
        names = [(task / "comm").read_text().strip() for task in (proc / "task").iterdir()
                 if (task / "comm").exists()]
        rss = int(next(line.split()[1] for line in (proc / "status").read_text().splitlines()
                       if line.startswith("VmRSS:")))
        return rss, [name for name in names if name.startswith("veyl-oauth-tr")]

    def operator_status(self):
        cookie, _ = self.pair_dashboard(self.admin)
        with Connection(self.admin) as conn:
            conn.request("GET", "/api/dashboard/status", headers={"Cookie": cookie})
            response = conn.getresponse()
            self.assertEqual(response.status, 200)
            return json.loads(response.read())

    def burst(self):
        samples = []
        with ThreadPoolExecutor(max_workers=32) as pool:
            for _ in range(6):
                gate = threading.Barrier(32, timeout=4)

                def request(client):
                    gate.wait()
                    start = time.monotonic()
                    status, _, body = self.request("GET", METADATA, headers={
                        "X-Forwarded-For": f"203.0.113.{client + 1}",
                    })
                    self.assertIn(status, (200, 429), body)
                    if status == 429:
                        self.assertEqual(json.loads(body), {"error": "temporarily_unavailable"})
                    return status, (time.monotonic() - start) * 1000

                samples.extend(pool.map(request, range(32)))
        served = sorted(elapsed for status, elapsed in samples if status == 200)
        self.assertGreaterEqual(len(served), 16)
        return dict(count=len(samples), served=len(served), p50_ms=statistics.median(served),
                    p95_ms=served[int(len(served) * .95) - 1])

    def start_dedicated(self, trace=False):
        self.daemon, sock = self.start_fake_tailscale()
        self.initial = self.daemon.snapshot()
        env = self.env.copy()
        env.pop("VEYL_OAUTH_HTTP_TRACE", None)
        if trace:
            env["VEYL_OAUTH_HTTP_TRACE"] = "1"
        self.process, self.mcp, self.admin, _ = self.start_bg(
            "up", "--root", str(self.workspace), "--tailscale", "--public-port", "10000",
            "--funnel-socket", str(sock), "--no-ui", env=env,
        )
        self.addCleanup(self.process.stderr.close)
        self.addCleanup(self.process.stdout.close)

    def test_undrained_stderr_saturates_and_requests_continue(self):
        self.start_dedicated(trace=False)
        self.assertFalse(self.snapshot()[1])
        self.assertIsNone(self.operator_status()["oauth_diagnostic_drops"])
        control = self.burst()
        self.stop()

        self.start_dedicated(trace=True)
        fcntl.fcntl(self.process.stderr, fcntl.F_SETPIPE_SZ, 4096)
        before, writers = self.snapshot()
        self.assertEqual(len(writers), 1)
        traced = self.burst()
        after, writers = self.snapshot()
        self.assertEqual(len(writers), 1)
        drops = self.operator_status()["oauth_diagnostic_drops"]
        self.assertGreater(drops, 0)
        deadline = time.monotonic() + 12
        while self.request("GET", METADATA)[0] != 200:
            self.assertLess(time.monotonic(), deadline)
            time.sleep(.2)
        self.assertLess(after - before, 8192)
        self.assertLess(traced["p95_ms"], control["p95_ms"] + 250)
        print(json.dumps({"disabled": control, "blocked": traced, "rss_before_kib": before,
                          "rss_after_kib": after, "drops": drops}), flush=True)
        # Release the writer only after the assertions and measurements.
        drain = threading.Thread(target=self.process.stderr.read, daemon=True)
        drain.start()
        self.stop()
        drain.join(timeout=4)
        self.assertFalse(drain.is_alive())

    def test_writer_failure_is_observable_and_does_not_stop_requests(self):
        self.start_dedicated(trace=True)
        self.process.stderr.close()
        for _ in range(24):
            self.assertEqual(self.request("GET", METADATA)[0], 200)
        self.assertGreater(self.operator_status()["oauth_diagnostic_drops"], 0)
        self.assertFalse(self.snapshot()[1])
        self.stop()


class Connection(http.client.HTTPConnection):
    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


if __name__ == "__main__":
    suite = unittest.TestSuite(Backpressure(name) for name in (
        "test_undrained_stderr_saturates_and_requests_continue",
        "test_writer_failure_is_observable_and_does_not_stop_requests",
    ))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
