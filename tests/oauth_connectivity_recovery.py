#!/usr/bin/env python3
"""Deterministic regression suite for Veyl recurring MCP OAuth & transport disconnects."""
import concurrent.futures
import json
import os
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from urllib.parse import urlencode

import managed_tailnet as mt


class OAuthConnectivityRecovery(mt.Managed):
    def wait_for_file(self, path, timeout=5.0):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if path.exists():
                return
            time.sleep(0.01)
        self.fail(f"Timed out waiting for {path}")

    def form_refresh(self, mcp, authority, client, refresh_token):
        form = urlencode({
            "grant_type": "refresh_token",
            "client_id": client,
            "refresh_token": refresh_token,
            "resource": f"https://{authority}/mcp",
        })
        headers = {"Content-Type": "application/x-www-form-urlencoded"}
        return self.proxy_request(mcp, authority, "POST", "/oauth/token", form, headers)

    def test_concurrent_and_dropped_refresh_recovery_plus_replay_protection(self):
        daemon, socket_path = self.start_fake_tailscale()
        self.addCleanup(daemon.close)
        self.run_cli("mode", "yolo", "--yes")
        p, mcp, admin, _ = self.start_bg(
            "up", "--tailscale", "--root", str(self.workspace),
            "--public-port", "10000", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0",
        )
        authority = mt.SYSTEM_HOST + ":10000"
        client, tokens = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
        sid = self.connect(mcp, authority, tokens["access_token"])
        self.assertIn("os", self.tool(mcp, authority, tokens["access_token"], sid, "system_info", {}))

        # Two parallel refresh calls (or a retry after a dropped Funnel response)
        # using R1 before (A2, R2) is redeemed must return the same (A2, R2) without revoking.
        barrier = threading.Barrier(2)

        def worker():
            barrier.wait(timeout=5)
            return self.form_refresh(mcp, authority, client, tokens["refresh_token"])

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            f1 = pool.submit(worker)
            f2 = pool.submit(worker)
            s1, _, b1 = f1.result(timeout=8)
            s2, _, b2 = f2.result(timeout=8)
        self.assertEqual(s1, 200, b1)
        self.assertEqual(s2, 200, b2)
        t1 = json.loads(b1)
        t2 = json.loads(b2)
        self.assertEqual(t1["access_token"], t2["access_token"])
        self.assertEqual(t1["refresh_token"], t2["refresh_token"])
        self.assertNotEqual(t1["access_token"], tokens["access_token"])

        # Another sequential retry of R1 while A2 is still unredeemed also returns (A2, R2).
        s3, _, b3 = self.form_refresh(mcp, authority, client, tokens["refresh_token"])
        self.assertEqual(s3, 200, b3)
        self.assertEqual(json.loads(b3)["access_token"], t1["access_token"])

        # Old access token A1 is rejected immediately on new HTTP admission.
        self.assertEqual(self.rpc(mcp, authority, tokens["access_token"], "initialize")[0], 401)

        # Redeeming A2 on /mcp proves delivery to the legitimate client.
        a2 = t1["access_token"]
        self.assertIn("os", self.tool(mcp, authority, a2, sid, "system_info", {}))

        # Replaying stale R1 AFTER A2 was used must fail closed and revoke the family.
        s_replay, _, _ = self.form_refresh(mcp, authority, client, tokens["refresh_token"])
        self.assertEqual(s_replay, 400)
        self.assertEqual(self.rpc(mcp, authority, a2, "initialize")[0], 401)
        self.assertEqual(self.form_refresh(mcp, authority, client, t1["refresh_token"])[0], 400)

        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)

    def test_intra_request_bearer_rotation_race_during_worker_dispatch(self):
        with tempfile.TemporaryDirectory(prefix="veyl-worker-race-") as race_dir:
            marker = Path(race_dir) / "worker.hold"
            self.env["VEYL_TEST_WORKER_HOLD_MARKER"] = str(marker)
            daemon, socket_path = self.start_fake_tailscale()
            self.addCleanup(daemon.close)
            self.run_cli("mode", "yolo", "--yes")
            p, mcp, admin, _ = self.start_bg(
                "up", "--tailscale", "--root", str(self.workspace),
                "--public-port", "10000", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0",
            )
            authority = mt.SYSTEM_HOST + ":10000"
            client, tokens = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
            sid = self.connect(mcp, authority, tokens["access_token"])

            # Launch tools/call with A1; wait until it has passed HTTP admission and pauses
            # right before entering the dispatch worker.
            with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
                call_future = pool.submit(
                    self.rpc, mcp, authority, tokens["access_token"], "tools/call",
                    {"name": "exec_command", "arguments": {
                        "command": "printf worker-race-ok", "request_id": "race-1", "timeout_seconds": 5}},
                    session=sid,
                )
                self.wait_for_file(marker, timeout=6)

                # Rotate R1 -> (A2, R2) while the already-admitted A1 tool call is in flight.
                status, _, body = self.form_refresh(mcp, authority, client, tokens["refresh_token"])
                self.assertEqual(status, 200, body)
                rotated = json.loads(body)

                # New HTTP calls using A1 must already fail (401).
                self.assertEqual(self.rpc(mcp, authority, tokens["access_token"], "tools/list", session=sid)[0], 401)

                # Release the held worker; the already-admitted call must finish 200 OK.
                marker.with_suffix(".release").write_text("go")
                call_status, _, call_body = call_future.result(timeout=8)
                self.assertEqual(call_status, 200, call_body)
                payload = json.loads(call_body["result"]["content"][0]["text"])
                self.assertEqual(payload["exit_code"], 0, payload)

            # Disable worker hold hook and verify rotated A2 works cleanly.
            marker.with_suffix(".release").write_text("go")
            self.assertIn("os", self.tool(mcp, authority, rotated["access_token"], sid, "system_info", {}))
            self.run_cli("down")
            self.assertEqual(p.wait(timeout=8), 0)

    def test_beyond_15m_access_30m_session_suspend_tunnel_reconnect_and_contention(self):
        with tempfile.TemporaryDirectory(prefix="veyl-clock-ctl-") as ctl_dir:
            ctl_file = Path(ctl_dir) / "clock.ctl"
            ctl_file.write_text("wall_advance_ms=0\nboot_advance_ms=0\nsession_idle_secs=1800\n")
            self.env["VEYL_TEST_TIME_CONTROL"] = str(ctl_file)

            daemon, socket_path = self.start_fake_tailscale()
            self.addCleanup(daemon.close)
            self.run_cli("mode", "yolo", "--yes")
            p, mcp, admin, _ = self.start_bg(
                "up", "--tailscale", "--root", str(self.workspace),
                "--public-port", "10000", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0",
            )
            authority = mt.SYSTEM_HOST + ":10000"
            client, tokens = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
            sid = self.connect(mcp, authority, tokens["access_token"])

            # Multi-hop IPv4/IPv6 X-Forwarded-For and UTF-8 Content-Type through Funnel must succeed,
            # while malformed X-Forwarded-For values remain strictly rejected (403).
            body = json.dumps({
                "jsonrpc": "2.0", "id": 99, "method": "tools/list",
            })
            for valid_xff in (
                "198.51.100.42, 100.64.0.10",
                "2001:db8::42",
                "2001:db8::42, 100.64.0.10",
            ):
                mh_status, _, mh_body = self.proxy_request(
                    mcp, authority, "POST", "/mcp", body, {
                        "Authorization": "Bearer " + tokens["access_token"],
                        "Content-Type": "application/json; charset=utf-8",
                        "Mcp-Session-Id": sid,
                        "X-Forwarded-For": valid_xff,
                    },
                )
                self.assertEqual(mh_status, 200, (valid_xff, mh_body))
            for invalid_xff in ("", "2001:db8::42, ", "[2001:db8::42]:443", "198.51.100.42, bad"):
                bad_status, _, _ = self.proxy_request(
                    mcp, authority, "POST", "/mcp", body, {
                        "Authorization": "Bearer " + tokens["access_token"],
                        "Content-Type": "application/json; charset=utf-8",
                        "Mcp-Session-Id": sid,
                        "X-Forwarded-For": invalid_xff,
                    },
                )
                self.assertEqual(bad_status, 403, invalid_xff)

            # Simulate 4 cycles > 15m access expiry (950s each, 3800s total > 60m) with
            # suspend/resume clock gaps, Tailscale tunnel disconnects, concurrent CLI locks,
            # and parallel MCP + refresh requests.
            current = tokens
            current_sid = sid
            for cycle in range(1, 5):
                advance_ms = cycle * 950_000
                ctl_file.write_text(
                    f"wall_advance_ms={advance_ms}\n"
                    f"boot_advance_ms={advance_ms}\n"
                    "session_idle_secs=1\n"
                )
                time.sleep(1.1)

                # Old access token is expired (>15m).
                self.assertEqual(self.rpc(mcp, authority, current["access_token"], "tools/list", session=current_sid)[0], 401)

                # Persistent refresh token survives OS suspend (>2s) and refreshes cleanly.
                r_status, _, r_body = self.form_refresh(mcp, authority, client, current["refresh_token"])
                self.assertEqual(r_status, 200, f"cycle {cycle} refresh failed: {r_body}")
                current = json.loads(r_body)

                # Expired session (>30m simulated idle) returns 404 on tools/list...
                self.assertEqual(self.rpc(mcp, authority, current["access_token"], "tools/list", session=current_sid)[0], 404)

                # ...restore 1800s idle timeout, simulate abrupt Funnel TCP resets (RST
                # mid-request) without dropping the live daemon, and verify initialize
                # carrying the stale Mcp-Session-Id recovers cleanly!
                ctl_file.write_text(
                    f"wall_advance_ms={advance_ms}\n"
                    f"boot_advance_ms={advance_ms}\n"
                    "session_idle_secs=1800\n"
                )
                import socket
                import struct
                host_ip, port = mcp.rsplit(":", 1)
                for _ in range(4):
                    with socket.create_connection((host_ip, int(port)), timeout=2) as s:
                        s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
                        s.sendall(b"POST /mcp HTTP/1.1\r\nHost: " + authority.encode() + b"\r\n")

                init_status, new_sid, init_body = self.rpc(
                    mcp, authority, current["access_token"], "initialize", {
                        "protocolVersion": "2025-11-25",
                        "capabilities": {},
                        "clientInfo": {"name": "reconnect-probe", "version": "1"},
                    }, session=current_sid,
                )
                self.assertEqual(init_status, 200, init_body)
                self.assertIsNotNone(new_sid)
                self.assertNotEqual(new_sid, current_sid)
                current_sid = new_sid
                self.assertEqual(self.rpc(mcp, authority, current["access_token"], "notifications/initialized", session=current_sid)[0], 202)
                self.assertIn("os", self.tool(mcp, authority, current["access_token"], current_sid, "system_info", {}))

            # Verify DELETE /mcp terminates the session (204) and re-initialize works cleanly.
            del_status, _, _ = self.proxy_request(
                mcp, authority, "DELETE", "/mcp", None, {
                    "Authorization": "Bearer " + current["access_token"],
                    "Mcp-Session-Id": current_sid,
                },
            )
            self.assertEqual(del_status, 204)
            self.assertEqual(self.rpc(mcp, authority, current["access_token"], "tools/list", session=current_sid)[0], 404)
            current_sid = self.connect(mcp, authority, current["access_token"])

            # Concurrent MCP burst alongside live CLI policy lock pressure (`veyl status`).
            stop_cli = threading.Event()
            def cli_storm():
                while not stop_cli.is_set():
                    self.run_cli("status", "--config", str(self.config))
            cli_thread = threading.Thread(target=cli_storm, daemon=True)
            cli_thread.start()
            try:
                def burst_call(idx):
                    return self.tool(mcp, authority, current["access_token"], current_sid, "system_info", {})
                with concurrent.futures.ThreadPoolExecutor(max_workers=12) as pool:
                    results = list(pool.map(burst_call, range(12)))
                self.assertEqual(len(results), 12)
            finally:
                stop_cli.set()
                cli_thread.join(timeout=5)

            # Simulate gateway restart (`down` -> `serve`) recovery: old MCP session is gone (404),
            # persistent OAuth refresh token still refreshes cleanly without reauth, and
            # stale-session `initialize` + `tools/call` succeed on the restarted daemon.
            self.run_cli("down")
            self.assertEqual(p.wait(timeout=8), 0)
            ctl_file.write_text(
                "wall_advance_ms=3800000\n"
                "boot_advance_ms=3800000\n"
                "session_idle_secs=1800\n"
            )
            p, mcp, _, _ = self.start_bg(
                "serve", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0",
            )
            r_status, _, r_body = self.form_refresh(mcp, authority, client, current["refresh_token"])
            self.assertEqual(r_status, 200, r_body)
            current = json.loads(r_body)
            self.assertEqual(self.rpc(mcp, authority, current["access_token"], "tools/list", session=current_sid)[0], 404)
            init_status, current_sid, init_body = self.rpc(
                mcp, authority, current["access_token"], "initialize", {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": {"name": "post-restart-reconnect", "version": "1"},
                }, session=current_sid,
            )
            self.assertEqual(init_status, 200, init_body)
            self.assertEqual(self.rpc(mcp, authority, current["access_token"], "notifications/initialized", session=current_sid)[0], 202)
            self.assertIn("os", self.tool(mcp, authority, current["access_token"], current_sid, "system_info", {}))

            # Negative control: an unbacked wall-clock jump (wall advances without CLOCK_BOOTTIME)
            # must still fail closed rather than reanchoring.
            ctl_file.write_text(
                "wall_advance_ms=99999999\n"
                "boot_advance_ms=0\n"
                "session_idle_secs=1800\n"
            )
            self.assertEqual(self.form_refresh(mcp, authority, client, current["refresh_token"])[0], 503)

            self.run_cli("down")
            self.assertEqual(p.wait(timeout=8), 0)
            self.run_cli("audit", "verify", "--config", str(self.config))


if __name__ == "__main__":
    default_cases = (
        "test_concurrent_and_dropped_refresh_recovery_plus_replay_protection",
        "test_intra_request_bearer_rotation_race_during_worker_dispatch",
        "test_beyond_15m_access_30m_session_suspend_tunnel_reconnect_and_contention",
    )
    selected = sys.argv[1:] or list(default_cases)
    suite = unittest.TestSuite(OAuthConnectivityRecovery(name) for name in selected)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
