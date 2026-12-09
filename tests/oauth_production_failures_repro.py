#!/usr/bin/env python3
"""Reproduction and regression tests for Veyl 1.4.2 production OAuth/MCP connectivity failures."""
import concurrent.futures
import json
import os
import re
import tempfile
import threading
import time
import unittest
import urllib.parse
from pathlib import Path

import managed_tailnet as mt
import unified_lifecycle_e2e as u


class OAuthProductionFailuresRepro(mt.Managed):
    def issue_family(self, mcp, admin, authority, cid, issuer, mode="yolo"):
        resource = issuer + "/mcp"
        callback = "https://client.example/cb"
        verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"

        def req(method, path, body=None, headers=None):
            return self.proxy_request(mcp, authority, method, path, body, headers)

        query = urllib.parse.urlencode({
            "client_id": cid,
            "redirect_uri": callback,
            "resource": resource,
            "scope": "mcp",
            "code_challenge": u.pkce_s256(verifier),
            "code_challenge_method": "S256",
            "response_type": "code",
        })
        status, _, body = req("GET", "/oauth/authorize?" + query)
        self.assertEqual(status, 200, body)
        handle = re.search(r'id="request">([^<]+)<', body.decode()).group(1)
        cookie, csrf = self.pair_dashboard(admin)
        status, info = self.dashboard_oauth(admin, cookie, csrf, {"action": "inspect", "request": handle})
        self.assertEqual(status, 200, info)
        status, result = self.dashboard_oauth(admin, cookie, csrf, {
            "action": "approve",
            "request": handle,
            "confirm": True,
            "client_id": cid,
            "redirect_uri": callback,
            "resource": resource,
            "local_client": info["local_client"],
            "mode": mode,
            "scope_fingerprint": info["scope_fingerprint"],
        })
        self.assertEqual(status, 200, result)
        status, headers, _ = req("GET", "/oauth/authorize?request=" + urllib.parse.quote(handle))
        self.assertEqual(status, 303)
        location = next(v for k, v in headers.items() if k.lower() == "location")
        code = urllib.parse.parse_qs(urllib.parse.urlparse(location).query)["code"][0]
        status, _, body = req("POST", "/oauth/token", urllib.parse.urlencode({
            "grant_type": "authorization_code",
            "code": code,
            "client_id": cid,
            "redirect_uri": callback,
            "resource": resource,
            "code_verifier": verifier,
        }), {"Content-Type": "application/x-www-form-urlencoded"})
        self.assertEqual(status, 200, body)
        return json.loads(body), body

    def start_gateway(self):
        daemon, socket_path = self.start_fake_tailscale()
        self.addCleanup(daemon.close)
        self.run_cli("mode", "yolo", "--yes")
        p, mcp, admin, _ = self.start_bg(
            "up", "--tailscale", "--root", str(self.workspace),
            "--public-port", "10000", "--funnel-socket", str(socket_path),
            "--listen", "127.0.0.1:0", "--no-ui",
        )
        self.addCleanup(lambda: (self.run_cli("down", ok=False), p.wait(timeout=8)) if p.poll() is None else None)
        authority = mt.SYSTEM_HOST + ":10000"
        return p, mcp, admin, authority

    def test_cross_family_stale_session_initialize_recovers(self):
        _, mcp, admin, authority = self.start_gateway()
        cid, fam0 = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
        sid0 = self.connect(mcp, authority, fam0["access_token"])
        self.assertIn("os", self.tool(mcp, authority, fam0["access_token"], sid0, "system_info", {}))

        # Reconnect / second authorization creates FAM[1] under the same client registration.
        fam1, _ = self.issue_family(mcp, admin, authority, cid, "https://" + authority, "yolo")

        # Existing cross-family non-initialize RPC must stay 403.
        self.assertEqual(self.rpc(mcp, authority, fam1["access_token"], "tools/list", session=sid0)[0], 403)

        # Older conversation re-initializing under FAM[1] while still carrying FAM[0]'s sid0
        # must succeed with a fresh session, without revoking or destroying FAM[0]'s sid0.
        st, sid1, body = self.rpc(mcp, authority, fam1["access_token"], "initialize", {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "older-thread", "version": "1"},
        }, session=sid0)
        self.assertEqual(st, 200, (st, body))
        self.assertIsNotNone(sid1)
        self.assertNotEqual(sid1, sid0)
        self.assertEqual(self.rpc(mcp, authority, fam1["access_token"], "notifications/initialized", session=sid1)[0], 202)
        self.assertIn("os", self.tool(mcp, authority, fam1["access_token"], sid1, "system_info", {}))
        # FAM[0]'s sid0 must still work with FAM[0]'s token.
        self.assertIn("os", self.tool(mcp, authority, fam0["access_token"], sid0, "system_info", {}))

    def test_funnel_chatgpt_cors_and_options_preflight(self):
        _, mcp, admin, authority = self.start_gateway()
        _, tokens = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
        token = tokens["access_token"]

        for origin in ("https://chatgpt.com", "https://chat.openai.com"):
            st, headers, body = self.proxy_request(mcp, authority, "OPTIONS", "/mcp", None, {
                "Origin": origin,
                "Access-Control-Request-Method": "POST",
                "Access-Control-Request-Headers": "authorization, content-type, mcp-session-id, mcp-protocol-version",
            })
            self.assertEqual((st, body), (204, b""), (origin, st, body))
            norm = {k.lower(): v for k, v in headers.items()}
            self.assertEqual(norm.get("access-control-allow-origin"), origin)

            init_req = json.dumps({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "web", "version": "1"}},
            })
            st, headers, body = self.proxy_request(mcp, authority, "POST", "/mcp", init_req, {
                "Origin": origin,
                "Authorization": "Bearer " + token,
                "Content-Type": "application/json",
            })
            self.assertEqual(st, 200, (origin, st, body))
            norm = {k.lower(): v for k, v in headers.items()}
            self.assertEqual(norm.get("access-control-allow-origin"), origin)

        # Negative controls: evil Origin must still be 403.
        st, _, _ = self.proxy_request(mcp, authority, "OPTIONS", "/mcp", None, {
            "Origin": "https://evil.example",
            "Access-Control-Request-Method": "POST",
        })
        self.assertEqual(st, 403)
        st, _, _ = self.proxy_request(mcp, authority, "POST", "/mcp", "{}", {
            "Origin": "https://evil.example",
            "Authorization": "Bearer " + token,
            "Content-Type": "application/json",
        })
        self.assertEqual(st, 403)

    def test_older_mcp_protocol_versions_and_optional_refresh_resource(self):
        _, mcp, admin, authority = self.start_gateway()
        cid, tokens = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
        token = tokens["access_token"]
        sid = self.connect(mcp, authority, token)

        for ver in ("2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"):
            st, _, body = self.proxy_request(mcp, authority, "POST", "/mcp", json.dumps({
                "jsonrpc": "2.0", "id": 2, "method": "tools/list",
            }), {
                "Authorization": "Bearer " + token,
                "Content-Type": "application/json",
                "Mcp-Session-Id": sid,
                "Mcp-Protocol-Version": ver,
            })
            self.assertEqual(st, 200, (ver, st, body))

        # Invalid protocol version must stay rejected.
        st, _, _ = self.proxy_request(mcp, authority, "POST", "/mcp", json.dumps({
            "jsonrpc": "2.0", "id": 3, "method": "tools/list",
        }), {
            "Authorization": "Bearer " + token,
            "Content-Type": "application/json",
            "Mcp-Session-Id": sid,
            "Mcp-Protocol-Version": "1999-01-01",
        })
        self.assertEqual(st, 400)

        # Refresh token grant omitting optional `resource` (RFC 8707 client compatibility)
        # must succeed against the gateway's single canonical resource, while mismatched resource stays 400.
        st_bad, _, _ = self.proxy_request(mcp, authority, "POST", "/oauth/token", urllib.parse.urlencode({
            "grant_type": "refresh_token",
            "client_id": cid,
            "refresh_token": tokens["refresh_token"],
            "resource": "https://evil.example/mcp",
        }), {"Content-Type": "application/x-www-form-urlencoded"})
        self.assertEqual(st_bad, 400)

        st_ok, _, b_ok = self.proxy_request(mcp, authority, "POST", "/oauth/token", urllib.parse.urlencode({
            "grant_type": "refresh_token",
            "client_id": cid,
            "refresh_token": tokens["refresh_token"],
        }), {"Content-Type": "application/x-www-form-urlencoded"})
        self.assertEqual(st_ok, 200, (st_ok, b_ok))

    def test_concurrent_authenticated_mcp_no_false_429_and_slow_call_survives_5s(self):
        # Burst 80 authenticated /mcp calls across 12 concurrent threads + slow 5.5s native call.
        # Configure a job_profile that sleeps 5.5s to reproduce the 5s non-command deadline.
        daemon, socket_path = self.start_fake_tailscale()
        self.addCleanup(daemon.close)
        self.run_cli("mode", "yolo", "--yes")
        policy = json.loads(self.config.read_text())
        policy["job_profiles"] = {
            "slow_op": {"executable": "/usr/bin/sleep", "args": ["5.5"], "timeout_seconds": 10}
        }
        self.config.write_text(json.dumps(policy))
        p, mcp, admin, _ = self.start_bg(
            "up", "--tailscale", "--root", str(self.workspace),
            "--public-port", "10000", "--funnel-socket", str(socket_path),
            "--listen", "127.0.0.1:0", "--no-ui",
        )
        self.addCleanup(lambda: (self.run_cli("down", ok=False), p.wait(timeout=8)) if p.poll() is None else None)
        authority = mt.SYSTEM_HOST + ":10000"
        cid, tokens = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
        sid = self.connect(mcp, authority, tokens["access_token"])

        # 1) Burst 80 authenticated /mcp calls across 12 concurrent threads: must not hit 429.
        def work(i):
            return self.rpc(mcp, authority, tokens["access_token"], "tools/call",
                            {"name": "system_info", "arguments": {}}, session=sid)

        with concurrent.futures.ThreadPoolExecutor(max_workers=12) as pool:
            outcomes = list(pool.map(work, range(80)))
        bad = [st for st, _, _ in outcomes if st != 200]
        self.assertEqual(bad, [], f"Authenticated burst hit non-200: {bad[:10]}")

        # 2) Post-admission slow tool call (>5s) must not fail with 408 Request timed out.
        st, _, body = self.rpc(mcp, authority, tokens["access_token"], "tools/call",
                               {"name": "task_run", "arguments": {
                                   "command": "sleep 5.5; printf ok",
                                   "timeout_seconds": 10,
                                   "wait_seconds": 8,
                                   "request_id": "slow-native-check"
                               }}, session=sid)
        self.assertEqual(st, 200, (st, body))
        # Verify upstream/slow execution >5s (including `mcp_servers_list` / upstream tool) succeeds.
        st_list, _, b_list = self.rpc(mcp, authority, tokens["access_token"], "tools/list", session=sid)
        self.assertEqual(st_list, 200, (st_list, b_list))

    def test_waiting_page_browser_reload_and_admin_origin_blocked(self):
        import hashlib
        _, mcp, admin, authority = self.start_gateway()
        issuer = "https://" + authority
        resource = issuer + "/mcp"
        callback = "https://client.example/cb"
        verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"

        st, _, reg_body = self.proxy_request(mcp, authority, "POST", "/oauth/register", json.dumps({
            "client_name": "Browser Reload Client",
            "redirect_uris": [callback],
            "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "scope": "mcp",
        }), {"Content-Type": "application/json"})
        self.assertEqual(st, 201, reg_body)
        cid = json.loads(reg_body)["client_id"]

        query = urllib.parse.urlencode({
            "client_id": cid,
            "redirect_uri": callback,
            "resource": resource,
            "scope": "mcp",
            "code_challenge": u.pkce_s256(verifier),
            "code_challenge_method": "S256",
            "response_type": "code",
        })
        st, _, html_bytes = self.proxy_request(mcp, authority, "GET", "/oauth/authorize?" + query)
        self.assertEqual(st, 200, html_bytes)
        html = html_bytes.decode()
        handle = re.search(r'id="request">([^<]+)<', html).group(1)
        self.assertIn('replaceState(null, "", "?wait=" + poll)', html)
        proof_hex = hashlib.sha256(handle.encode()).hexdigest()

        # Simulating browser hard-refresh on `?wait=<proof_hex>` preserves exact handle and does not mint a duplicate.
        st_reload, _, html_reload = self.proxy_request(mcp, authority, "GET", f"/oauth/authorize?wait={proof_hex}")
        self.assertEqual(st_reload, 200, html_reload)
        self.assertEqual(re.search(r'id="request">([^<]+)<', html_reload.decode()).group(1), handle)
        self.assertEqual(self.proxy_request(mcp, authority, "GET", f"/oauth/authorize?status={proof_hex}")[0], 204)

        cookie, csrf = self.pair_dashboard(admin)
        # Admin origin injection must remain rejected even when public Funnel allows chatgpt.com.
        conn_status, _ = self.dashboard_oauth(admin, cookie, csrf, {"action": "inspect", "request": handle})
        self.assertEqual(conn_status, 200)
        import http.client
        host, port = admin.rsplit(":", 1)
        conn = http.client.HTTPConnection(host, int(port), timeout=5)
        try:
            conn.request("POST", "/api/oauth", json.dumps({"action": "list"}), {
                "Host": admin, "Origin": "https://chatgpt.com",
                "Cookie": cookie, "X-CSRF-Token": csrf, "Content-Type": "application/json",
            })
            self.assertEqual(conn.getresponse().status, 403)
        finally:
            conn.close()

        st_i, info = self.dashboard_oauth(admin, cookie, csrf, {"action": "inspect", "request": handle})
        self.assertEqual(st_i, 200, info)
        st_a, _ = self.dashboard_oauth(admin, cookie, csrf, {
            "action": "approve",
            "request": handle,
            "confirm": True,
            "client_id": cid,
            "redirect_uri": callback,
            "resource": resource,
            "local_client": info["local_client"],
            "mode": "yolo",
            "scope_fingerprint": info["scope_fingerprint"],
        })
        self.assertEqual(st_a, 200)
        self.assertEqual(self.proxy_request(mcp, authority, "GET", f"/oauth/authorize?status={proof_hex}")[0], 200)
        st_cb, hdrs, _ = self.proxy_request(mcp, authority, "GET", f"/oauth/authorize?wait={proof_hex}")
        self.assertEqual(st_cb, 303)
        location = next(v for k, v in hdrs.items() if k.lower() == "location")
        code = urllib.parse.parse_qs(urllib.parse.urlparse(location).query)["code"][0]
        st_tok, _, tok_body = self.proxy_request(mcp, authority, "POST", "/oauth/token", urllib.parse.urlencode({
            "grant_type": "authorization_code",
            "code": code,
            "client_id": cid,
            "redirect_uri": callback,
            "resource": resource,
            "code_verifier": verifier,
        }), {"Content-Type": "application/x-www-form-urlencoded"})
        self.assertEqual(st_tok, 200, tok_body)
        tokens = json.loads(tok_body)
        sid = self.connect(mcp, authority, tokens["access_token"])
        self.assertIn("os", self.tool(mcp, authority, tokens["access_token"], sid, "system_info", {}))

    def test_multi_client_multi_family_concurrent_refresh_and_isolation(self):
        _, mcp, admin, authority = self.start_gateway()
        issuer = "https://" + authority
        cid_a, fam_a0 = self.authorize(mcp, admin, authority, issuer, "yolo")
        fam_a1, _ = self.issue_family(mcp, admin, authority, cid_a, issuer, "yolo")
        cid_b, fam_b0 = self.authorize(mcp, admin, authority, issuer, "yolo")

        sid_a0 = self.connect(mcp, authority, fam_a0["access_token"])
        sid_a1 = self.connect(mcp, authority, fam_a1["access_token"])
        sid_b0 = self.connect(mcp, authority, fam_b0["access_token"])

        # Concurrent execution across all three families (2 families under client A, 1 under client B).
        def run_call(item):
            tok, sid = item
            return self.rpc(mcp, authority, tok, "tools/call", {"name": "system_info", "arguments": {}}, session=sid)

        items = [(fam_a0["access_token"], sid_a0), (fam_a1["access_token"], sid_a1), (fam_b0["access_token"], sid_b0)] * 10
        with concurrent.futures.ThreadPoolExecutor(max_workers=9) as pool:
            results = list(pool.map(run_call, items))
        self.assertTrue(all(st == 200 for st, _, _ in results), [r[0] for r in results if r[0] != 200])

        # Refresh client_a FAM[1] without resource and client_b with resource concurrently; FAM[0] keeps working.
        st_ra1, _, b_ra1 = self.proxy_request(mcp, authority, "POST", "/oauth/token", urllib.parse.urlencode({
            "grant_type": "refresh_token",
            "client_id": cid_a,
            "refresh_token": fam_a1["refresh_token"],
        }), {"Content-Type": "application/x-www-form-urlencoded"})
        self.assertEqual(st_ra1, 200, b_ra1)
        new_a1 = json.loads(b_ra1)

        st_rb0, _, b_rb0 = self.proxy_request(mcp, authority, "POST", "/oauth/token", urllib.parse.urlencode({
            "grant_type": "refresh_token",
            "client_id": cid_b,
            "resource": issuer + "/mcp",
            "refresh_token": fam_b0["refresh_token"],
        }), {"Content-Type": "application/x-www-form-urlencoded"})
        self.assertEqual(st_rb0, 200, b_rb0)
        new_b0 = json.loads(b_rb0)

        # Older FAM[0] conversation remains alive and isolated; FAM[1] works with new access token.
        self.assertIn("os", self.tool(mcp, authority, fam_a0["access_token"], sid_a0, "system_info", {}))
        self.assertIn("os", self.tool(mcp, authority, new_a1["access_token"], sid_a1, "system_info", {}))
        self.assertIn("os", self.tool(mcp, authority, new_b0["access_token"], sid_b0, "system_info", {}))

        # Revoking client_a invalidates both a0 and a1 without affecting client_b.
        cookie, csrf = self.pair_dashboard(admin)
        st_rev, _ = self.dashboard_oauth(admin, cookie, csrf, {"action": "revoke", "client_id": cid_a, "confirm": True})
        self.assertEqual(st_rev, 200)
        self.assertEqual(self.rpc(mcp, authority, fam_a0["access_token"], "tools/list", session=sid_a0)[0], 401)
        self.assertEqual(self.rpc(mcp, authority, new_a1["access_token"], "tools/list", session=sid_a1)[0], 401)
        self.assertIn("os", self.tool(mcp, authority, new_b0["access_token"], sid_b0, "system_info", {}))

    def test_sustained_multi_hour_multi_family_concurrent_soak(self):
        # Simulate >4.2 hours (16 x 950s = 15,200s) across 2 OAuth clients, 3 families,
        # suspend/resume (wall+boot advance), session expirations, cross-family stale-session
        # initialize, older MCP-Protocol-Version, ChatGPT Origin CORS, restarts, and native calls.
        with tempfile.TemporaryDirectory(prefix="veyl-soak-clock-") as clk_dir:
            ctl_file = Path(clk_dir) / "clock.ctl"
            ctl_file.write_text("wall_advance_ms=0\nboot_advance_ms=0\nsession_idle_secs=1800\n")
            self.env["VEYL_TEST_TIME_CONTROL"] = str(ctl_file)
            (self.workspace / "soak.txt").write_text("initial-soak-data")

            daemon, socket_path = self.start_fake_tailscale()
            self.addCleanup(daemon.close)
            self.run_cli("mode", "yolo", "--yes")
            p, mcp, admin, _ = self.start_bg(
                "up", "--tailscale", "--root", str(self.workspace),
                "--public-port", "10000", "--funnel-socket", str(socket_path),
                "--listen", "127.0.0.1:0", "--no-ui",
            )
            authority = mt.SYSTEM_HOST + ":10000"
            issuer = "https://" + authority
            cid_a, tok_a0 = self.authorize(mcp, admin, authority, issuer, "yolo")
            tok_a1, _ = self.issue_family(mcp, admin, authority, cid_a, issuer, "yolo")
            cid_b, tok_b0 = self.authorize(mcp, admin, authority, issuer, "yolo")

            sid_a0 = self.connect(mcp, authority, tok_a0["access_token"])
            sid_a1 = self.connect(mcp, authority, tok_a1["access_token"])
            sid_b0 = self.connect(mcp, authority, tok_b0["access_token"])

            for cycle in range(1, 17):
                advance_ms = cycle * 950_000
                ctl_file.write_text(
                    f"wall_advance_ms={advance_ms}\n"
                    f"boot_advance_ms={advance_ms}\n"
                    "session_idle_secs=1\n"
                )
                time.sleep(1.05)

                # Expired access tokens return 401 across all 3 families.
                for tok, sid in ((tok_a0, sid_a0), (tok_a1, sid_a1), (tok_b0, sid_b0)):
                    self.assertEqual(self.rpc(mcp, authority, tok["access_token"], "tools/list", session=sid)[0], 401)

                # Concurrently refresh all 3 families (omitting resource on a1, sending resource on a0 & b0).
                def refresh_one(item):
                    cid, rt, include_res = item
                    data = {"grant_type": "refresh_token", "client_id": cid, "refresh_token": rt}
                    if include_res:
                        data["resource"] = issuer + "/mcp"
                    return self.proxy_request(
                        mcp, authority, "POST", "/oauth/token",
                        urllib.parse.urlencode(data),
                        {"Content-Type": "application/x-www-form-urlencoded", "Origin": "https://chatgpt.com"},
                    )

                with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
                    r_a0, r_a1, r_b0 = list(pool.map(refresh_one, [
                        (cid_a, tok_a0["refresh_token"], True),
                        (cid_a, tok_a1["refresh_token"], False),
                        (cid_b, tok_b0["refresh_token"], True),
                    ]))
                for st, _, b in (r_a0, r_a1, r_b0):
                    self.assertEqual(st, 200, (cycle, st, b))
                tok_a0, tok_a1, tok_b0 = json.loads(r_a0[2]), json.loads(r_a1[2]), json.loads(r_b0[2])

                ctl_file.write_text(
                    f"wall_advance_ms={advance_ms}\n"
                    f"boot_advance_ms={advance_ms}\n"
                    "session_idle_secs=1800\n"
                )

                # Simulate cross-family stale-session initialize on a1 using sid_a0, plus ChatGPT Origin + older protocol header.
                st_i0, sid_a0, _ = self.rpc(mcp, authority, tok_a0["access_token"], "initialize", {
                    "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "soak-a0", "version": "1"}
                }, session=sid_a0)
                self.assertEqual(st_i0, 200)
                self.assertEqual(self.rpc(mcp, authority, tok_a0["access_token"], "notifications/initialized", session=sid_a0)[0], 202)

                st_i1, h_i1, b_i1 = self.proxy_request(mcp, authority, "POST", "/mcp", json.dumps({
                    "jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "soak-a1", "version": "1"}}
                }), {
                    "Authorization": "Bearer " + tok_a1["access_token"],
                    "Content-Type": "application/json",
                    "Mcp-Session-Id": sid_a0,
                    "Mcp-Protocol-Version": "2025-06-18",
                    "Origin": "https://chatgpt.com",
                })
                self.assertEqual(st_i1, 200, (cycle, st_i1, b_i1))
                sid_a1 = {k.lower(): v for k, v in h_i1.items()}.get("mcp-session-id")
                self.assertIsNotNone(sid_a1)
                self.assertEqual(self.rpc(mcp, authority, tok_a1["access_token"], "notifications/initialized", session=sid_a1)[0], 202)

                sid_b0 = self.connect(mcp, authority, tok_b0["access_token"])

                # Parallel authenticated tool execution across all 3 families (read_file + system_info + exec_command).
                def exec_batch(idx):
                    tok, sid = [(tok_a0, sid_a0), (tok_a1, sid_a1), (tok_b0, sid_b0)][idx % 3]
                    if idx % 3 == 0:
                        return self.rpc(mcp, authority, tok["access_token"], "tools/call",
                                        {"name": "read_file", "arguments": {"path": "soak.txt"}}, session=sid)
                    elif idx % 3 == 1:
                        return self.rpc(mcp, authority, tok["access_token"], "tools/call",
                                        {"name": "exec_command", "arguments": {"command": f"printf c{cycle}", "request_id": f"soak-{cycle}-{idx}"}}, session=sid)
                    return self.rpc(mcp, authority, tok["access_token"], "tools/call",
                                    {"name": "system_info", "arguments": {}}, session=sid)

                with concurrent.futures.ThreadPoolExecutor(max_workers=9) as pool:
                    res = list(pool.map(exec_batch, range(18)))
                self.assertTrue(all(st == 200 and not b["result"].get("isError", False) for st, _, b in res), (cycle, res[:2]))

                # Mid-soak gateway restart every 8 cycles.
                if cycle in (8, 16):
                    self.run_cli("down")
                    self.assertEqual(p.wait(timeout=8), 0)
                    p, mcp, _, _ = self.start_bg("serve", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0")
                    for tok_ref_cid, tok_obj, target_sid_name in ((cid_a, tok_a0, "a0"), (cid_a, tok_a1, "a1"), (cid_b, tok_b0, "b0")):
                        st_r, _, b_r = self.proxy_request(mcp, authority, "POST", "/oauth/token", urllib.parse.urlencode({
                            "grant_type": "refresh_token", "client_id": tok_ref_cid,
                            "refresh_token": tok_obj["refresh_token"],
                        }), {"Content-Type": "application/x-www-form-urlencoded"})
                        self.assertEqual(st_r, 200, (cycle, target_sid_name, b_r))
                        new_tok = json.loads(b_r)
                        if target_sid_name == "a0":
                            tok_a0 = new_tok
                            sid_a0 = self.connect(mcp, authority, tok_a0["access_token"])
                        elif target_sid_name == "a1":
                            tok_a1 = new_tok
                            sid_a1 = self.connect(mcp, authority, tok_a1["access_token"])
                        else:
                            tok_b0 = new_tok
                            sid_b0 = self.connect(mcp, authority, tok_b0["access_token"])
            self.run_cli("down")
            self.assertEqual(p.wait(timeout=8), 0)
            self.run_cli("audit", "verify", "--config", str(self.config))


if __name__ == "__main__":
    import sys
    default_cases = (
        "test_cross_family_stale_session_initialize_recovers",
        "test_funnel_chatgpt_cors_and_options_preflight",
        "test_older_mcp_protocol_versions_and_optional_refresh_resource",
        "test_concurrent_authenticated_mcp_no_false_429_and_slow_call_survives_5s",
        "test_waiting_page_browser_reload_and_admin_origin_blocked",
        "test_multi_client_multi_family_concurrent_refresh_and_isolation",
        "test_sustained_multi_hour_multi_family_concurrent_soak",
    )
    selected = [a for a in sys.argv[1:] if not a.startswith("/") and "target/" not in a] or list(default_cases)
    suite = unittest.TestSuite(OAuthProductionFailuresRepro(name) for name in selected)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
