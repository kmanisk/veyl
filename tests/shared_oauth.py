#!/usr/bin/env python3
"""Shared HTTPS OAuth lifecycle & crash-safety suite (fake LocalAPI daemon)."""
import copy
import errno
import hashlib
import http.server
import http.client
import json
import os
import pathlib
import re
import signal
import socket
import subprocess
import threading
import time
import unittest
import urllib.parse
import unified_lifecycle_e2e as u

SHARED_PATHS = [
    "/veyl-oauth/",
    "/veyl-oauth/.well-known/veyl-serve",
    "/.well-known/oauth-protected-resource/veyl-oauth/mcp",
    "/.well-known/oauth-authorization-server/veyl-oauth",
]


def reserved_free_port():
    raw = pathlib.Path("/proc/sys/net/ipv4/ip_local_port_range").read_text().split()
    lo, hi = int(raw[0]), int(raw[1])
    for port in range(18000, min(lo, 30000)):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            try:
                s.bind(("127.0.0.1", port))
                return port
            except OSError:
                continue
    for port in range(hi + 1, 65000):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            try:
                s.bind(("127.0.0.1", port))
                return port
            except OSError:
                continue
    raise RuntimeError("No free non-ephemeral loopback port available")


def ephemeral_free_port():
    raw = pathlib.Path("/proc/sys/net/ipv4/ip_local_port_range").read_text().split()
    lo, hi = int(raw[0]), int(raw[1])
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
        assert lo <= port <= hi
        return port


class SharedOAuth(u.UnifiedLifecycleSuite):
    def assert_routes_disabled(self, fk):
        host = u.funnel.HOST
        handlers = fk.snapshot()["Web"][host + ":443"]["Handlers"]
        self.assertEqual(handlers[SHARED_PATHS[0]], {"Text": "Veyl OAuth MCP disabled"})
        self.assertEqual(handlers[SHARED_PATHS[2]], {"Text": "Veyl OAuth MCP disabled"})
        self.assertEqual(handlers[SHARED_PATHS[3]], {"Text": "Veyl OAuth MCP disabled"})
        self.assertIn("Proxy", json.dumps(handlers["/"]))
        self.assertEqual(fk.snapshot()["AllowFunnel"][host + ":443"], True)

    def assert_routes_active(self, fk, listen):
        host = u.funnel.HOST
        handlers = fk.snapshot()["Web"][host + ":443"]["Handlers"]
        self.assertEqual(handlers[SHARED_PATHS[0]], {"Proxy": "http://" + listen})
        self.assertEqual(
            handlers[SHARED_PATHS[2]],
            {"Proxy": "http://" + listen + "/.well-known/oauth-protected-resource/mcp"},
        )
        self.assertEqual(
            handlers[SHARED_PATHS[3]],
            {"Proxy": "http://" + listen + "/.well-known/oauth-authorization-server"},
        )

    def authorize_client(self, mcp, admin, name="Shared fixture"):
        host = u.funnel.HOST
        issuer = "https://" + host + "/veyl-oauth"
        resource = issuer + "/mcp"

        def req(method, path, body=None, headers=None):
            return self.proxy_request(mcp, host, method, path, body, headers)

        reg = {
            "client_name": name,
            "redirect_uris": ["https://client.example/cb"],
            "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "scope": "mcp",
        }
        st, _, raw = req("POST", "/oauth/register", json.dumps(reg), {"Content-Type": "application/json"})
        self.assertEqual(st, 201, raw)
        cid = json.loads(raw)["client_id"]
        verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
        query = {
            "client_id": cid,
            "redirect_uri": reg["redirect_uris"][0],
            "resource": resource,
            "scope": "mcp",
            "code_challenge": u.pkce_s256(verifier),
            "code_challenge_method": "S256",
            "response_type": "code",
            "state": "fixture",
        }
        bad = dict(query, resource="https://" + host + ":10000/mcp")
        st, _, _ = req("GET", "/oauth/authorize?" + urllib.parse.urlencode(bad))
        self.assertGreaterEqual(st, 400)
        st, _, raw = req("GET", "/oauth/authorize?" + urllib.parse.urlencode(query))
        self.assertEqual(st, 200, raw)
        handle = re.search(r'id="request">([^<]+)<', raw.decode()).group(1)
        cookie, csrf = self.pair_dashboard(admin)
        st, info = self.dashboard_oauth(admin, cookie, csrf, {"action": "inspect", "request": handle})
        self.assertEqual(st, 200, info)
        self.assertEqual(info["mode"], "standard")
        st, approved = self.dashboard_oauth(
            admin,
            cookie,
            csrf,
            {
                "action": "approve",
                "request": handle,
                "confirm": True,
                "client_id": cid,
                "redirect_uri": reg["redirect_uris"][0],
                "resource": resource,
                "local_client": info["local_client"],
                "mode": "standard",
                "scope_fingerprint": info["scope_fingerprint"],
            },
        )
        self.assertEqual(st, 200, approved)
        st, h, raw = req("GET", "/oauth/authorize?request=" + urllib.parse.quote(handle))
        self.assertEqual(st, 303, raw)
        loc = next(v for k, v in h.items() if k.lower() == "location")
        code = urllib.parse.parse_qs(urllib.parse.urlparse(loc).query)["code"][0]
        st, _, raw = req(
            "POST",
            "/oauth/token",
            urllib.parse.urlencode(
                {
                    "grant_type": "authorization_code",
                    "code": code,
                    "redirect_uri": reg["redirect_uris"][0],
                    "client_id": cid,
                    "resource": resource,
                    "code_verifier": verifier,
                }
            ),
            {"Content-Type": "application/x-www-form-urlencoded"},
        )
        self.assertEqual(st, 200, raw)
        return cid, json.loads(raw), req

    def test_shared_roundtrip(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        before = fk.snapshot()
        host = u.funnel.HOST
        authority = host + ":443"
        issuer = "https://" + host + "/veyl-oauth"
        resource = issuer + "/mcp"
        listen = "127.0.0.1:" + str(reserved_free_port())
        p, mcp, admin, _ = self.start_bg(
            "up",
            "--root",
            str(self.workspace),
            "--tailscale",
            "--funnel-port",
            "443",
            "--funnel-socket",
            str(sock),
            "--listen",
            listen,
            "--no-ui",
        )
        def unrelated():
            state = fk.snapshot()
            handlers = state["Web"][authority]["Handlers"]
            for path in SHARED_PATHS:
                handlers.pop(path, None)
            self.assertEqual(state, before)

        unrelated()
        self.assert_routes_active(fk, listen)
        cookie, csrf = self.pair_dashboard(admin)
        def integration():
            conn = http.client.HTTPConnection(admin, timeout=6)
            try:
                conn.request("GET","/api/dashboard/integrations",headers={"Cookie":cookie,"Host":admin,"Origin":f"http://{admin}"})
                res=conn.getresponse(); body=json.loads(res.read())
                self.assertEqual(res.status,200,body)
                return body["tailscale"]
            finally:
                conn.close()
        posts=fk.posts
        health=integration()
        self.assertEqual(health["state"],"active",health)
        self.assertEqual(health["mcp"],resource)
        self.assertTrue(health["public"])
        self.assertEqual(fk.posts,posts)
        with fk.lock:
            saved=copy.deepcopy(fk.state["Web"][authority]["Handlers"][SHARED_PATHS[0]])
            fk.state["Web"][authority]["Handlers"][SHARED_PATHS[0]]={"Text":"changed by fixture"}
        try:
            health=integration()
            self.assertNotEqual(health["state"],"active",health)
            self.assertFalse(health["public"])
            self.assertEqual(fk.posts,posts)
        finally:
            with fk.lock:
                fk.state["Web"][authority]["Handlers"][SHARED_PATHS[0]]=saved
        st, h, _ = self.proxy_request(mcp, host, "POST", "/mcp", "{}")
        self.assertEqual(st, 401)
        self.assertIn("https://" + host + SHARED_PATHS[2], str(h))
        st, _, raw = self.proxy_request(mcp, host, "GET", "/.well-known/oauth-protected-resource/mcp")
        self.assertEqual(st, 200)
        self.assertEqual(json.loads(raw)["resource"], resource)
        st, _, raw = self.proxy_request(mcp, host, "GET", "/.well-known/oauth-authorization-server")
        self.assertEqual(st, 200)
        meta = json.loads(raw)
        self.assertEqual(meta["issuer"], issuer)
        self.assertEqual(meta["registration_endpoint"], issuer + "/oauth/register")
        self.assertEqual(meta["token_endpoint"], issuer + "/oauth/token")

        cid, tokens, req = self.authorize_client(mcp, admin)
        token = tokens["access_token"]
        st, sid, raw = self.rpc(
            mcp,
            host,
            token,
            "initialize",
            {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "fixture", "version": "1"}},
        )
        self.assertIsNotNone(sid, raw)
        self.rpc(mcp, host, token, "notifications/initialized", {}, session=sid)
        _, _, raw = self.rpc(mcp, host, token, "tools/call", {"name": "read_file", "arguments": {"path": "hello.txt"}}, session=sid)
        self.assertFalse(raw["result"].get("isError"), raw)
        self.assertEqual(raw["result"]["content"][0]["text"], "workspace-hello")
        _, _, raw = self.rpc(mcp, host, token, "tools/call", {"name": "read_file", "arguments": {"path": str(self.outside)}}, session=sid)
        self.assertTrue(raw["result"].get("isError"), raw)

        # Refresh token rotation works and old access token stops or new one works.
        st, _, raw = req(
            "POST",
            "/oauth/token",
            urllib.parse.urlencode({"grant_type": "refresh_token", "refresh_token": tokens["refresh_token"], "client_id": cid, "resource": resource}),
            {"Content-Type": "application/x-www-form-urlencoded"},
        )
        self.assertEqual(st, 200, raw)
        fresh = json.loads(raw)["access_token"]
        self.assertNotEqual(fresh, token)
        st, _, _ = self.rpc(mcp, host, fresh, "tools/call", {"name": "read_file", "arguments": {"path": "hello.txt"}}, session=sid)
        self.assertEqual(st, 200)

        # Clean revocation rejects subsequent MCP calls.
        self.run_cli("clients", "revoke", cid, "--yes")
        st, _, _ = self.rpc(mcp, host, fresh, "tools/list", {}, session=sid)
        self.assertEqual(st, 401)

        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        unrelated()
        self.assert_routes_disabled(fk)
        p, _, _, _ = self.start_bg("serve", "--funnel-socket", str(sock), "--listen", listen)
        unrelated()
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)

    def test_service_waits_for_tailscale_boot_readiness(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        listen = "127.0.0.1:" + str(reserved_free_port())
        p, _, _, _ = self.start_bg(
            "up", "--root", str(self.workspace), "--tailscale",
            "--funnel-port", "443", "--funnel-socket", str(sock),
            "--listen", listen, "--no-ui",
        )
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        self.assert_routes_disabled(fk)
        before = fk.snapshot()
        posts_before = fk.posts
        fk.backend_state = "Starting"
        posts_at_readiness = []
        def become_ready():
            posts_at_readiness.append(fk.posts)
            fk.backend_state = "Running"
        timer = threading.Timer(1.5, become_ready)
        timer.start()
        try:
            p, _, _, _ = self.start_bg(
                "serve", "--funnel-socket", str(sock), "--listen", listen,
                env=dict(self.env, INVOCATION_ID="0123456789abcdef0123456789abcdef"),
            )
        finally:
            timer.cancel()
            timer.join()
        self.assertEqual(fk.backend_state, "Running")
        self.assertEqual(posts_at_readiness, [posts_before])
        self.assertGreater(fk.posts, posts_before)
        self.assert_routes_active(fk, listen)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        self.assert_routes_disabled(fk)
        self.assertEqual(fk.snapshot(), before)

    def test_service_waits_for_missing_localapi_socket(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        listen = "127.0.0.1:" + str(reserved_free_port())
        p, _, _, _ = self.start_bg(
            "up", "--root", str(self.workspace), "--tailscale",
            "--funnel-port", "443", "--funnel-socket", str(sock),
            "--listen", listen, "--no-ui",
        )
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        self.assert_routes_disabled(fk)
        before = fk.snapshot()
        posts_before = fk.posts
        hidden = sock.with_suffix(".waiting")
        sock.rename(hidden)
        posts_at_readiness = []
        def become_ready():
            posts_at_readiness.append(fk.posts)
            hidden.rename(sock)
        timer = threading.Timer(1.5, become_ready)
        timer.start()
        try:
            p, _, _, _ = self.start_bg(
                "serve", "--funnel-socket", str(sock), "--listen", listen,
                env=dict(self.env, INVOCATION_ID="0123456789abcdef0123456789abcdef"),
            )
        finally:
            timer.cancel()
            timer.join()
            if hidden.exists():
                hidden.rename(sock)
        self.assertEqual(posts_at_readiness, [posts_before])
        self.assert_routes_active(fk, listen)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        self.assertEqual(fk.snapshot(), before)

    def test_service_does_not_wait_for_permanent_funnel_denial(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        listen = "127.0.0.1:" + str(reserved_free_port())
        p, _, _, _ = self.start_bg(
            "up", "--root", str(self.workspace), "--tailscale",
            "--funnel-port", "443", "--funnel-socket", str(sock),
            "--listen", listen, "--no-ui",
        )
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        before = fk.snapshot()
        posts_before = fk.posts
        fk.funnel_allowed = False
        r = self.run_cli(
            "serve", "--funnel-socket", str(sock), "--listen", listen,
            env=dict(self.env, INVOCATION_ID="0123456789abcdef0123456789abcdef"),
            ok=False, timeout=5,
        )
        self.assertIn("Funnel permission for 443 unavailable", r.stderr)
        self.assertEqual(fk.posts, posts_before)
        self.assertEqual(fk.snapshot(), before)

    def test_ephemeral_port_rejected(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        before = fk.snapshot()
        for bad_port in (0, 80, ephemeral_free_port()):
            r = self.run_cli(
                "up",
                "--root",
                str(self.workspace),
                "--tailscale",
                "--funnel-port",
                "443",
                "--funnel-socket",
                str(sock),
                "--listen",
                f"127.0.0.1:{bad_port}",
                "--no-ui",
                ok=False,
            )
            self.assertIn("ip_local_port_range", r.stderr)
        self.assertEqual(fk.snapshot(), before)

    def test_sigkill_pins_port_and_disables_routes_across_restart(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        host = u.funnel.HOST
        port = reserved_free_port()
        listen = f"127.0.0.1:{port}"
        p, mcp, admin, _ = self.start_bg(
            "up",
            "--root",
            str(self.workspace),
            "--tailscale",
            "--funnel-port",
            "443",
            "--funnel-socket",
            str(sock),
            "--listen",
            listen,
            "--no-ui",
        )
        cid, tokens, _ = self.authorize_client(mcp, admin, "SIGKILL Test Client")
        self.assert_routes_active(fk, listen)

        # Race-probe thread continuously tries to steal the bound port immediately upon SIGKILL.
        leaked_headers = []
        stop_probe = threading.Event()
        stole_while_active = []

        class SinkHandler(http.server.BaseHTTPRequestHandler):
            def do_POST(self):
                leaked_headers.append(self.headers.get("Authorization"))
                self.send_response(500)
                self.end_headers()
            def log_message(self, *args):
                pass

        def bind_after_kill():
            while not stop_probe.is_set():
                s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                try:
                    s.bind(("127.0.0.1", port))
                    s.close()
                    # The instant the port becomes bindable, Tailscale Proxy routes MUST ALREADY be disabled!
                    handlers = fk.snapshot()["Web"][host + ":443"]["Handlers"]
                    for k in (SHARED_PATHS[0], SHARED_PATHS[2], SHARED_PATHS[3]):
                        if "Proxy" in handlers.get(k, {}):
                            stole_while_active.append((k, handlers[k]))
                    srv = http.server.HTTPServer(("127.0.0.1", port), SinkHandler)
                    srv.timeout = 0.2
                    srv.handle_request()
                    srv.server_close()
                    return
                except OSError:
                    s.close()
                    time.sleep(0.002)

        t = threading.Thread(target=bind_after_kill, daemon=True)
        t.start()
        os.kill(p.pid, signal.SIGKILL)
        self.assertEqual(p.wait(timeout=5), -signal.SIGKILL)

        deadline = time.monotonic() + 5.0
        while time.monotonic() < deadline:
            handlers = fk.snapshot()["Web"][host + ":443"]["Handlers"]
            if handlers.get(SHARED_PATHS[0]) == {"Text": "Veyl OAuth MCP disabled"}:
                break
            time.sleep(0.02)
        stop_probe.set()
        t.join(timeout=2)

        self.assertEqual(stole_while_active, [], "Port became bindable while Proxy route was still active!")
        self.assertEqual(leaked_headers, [], "Unrelated listener received forwarded credentials!")
        self.assert_routes_disabled(fk)

        # Clean restart recovers service & preserves existing OAuth authorization.
        p2, mcp2, _, _ = self.start_bg("serve", "--funnel-socket", str(sock), "--listen", listen)
        self.assert_routes_active(fk, listen)
        st, sid, _ = self.rpc(
            mcp2,
            host,
            tokens["access_token"],
            "initialize",
            {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "after-kill", "version": "1"}},
        )
        self.assertEqual(st, 200)
        self.assertIsNotNone(sid)
        self.run_cli("down")
        self.assertEqual(p2.wait(timeout=8), 0)
        self.assert_routes_disabled(fk)

    def test_guard_pins_port_during_localapi_outage(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        port = reserved_free_port()
        listen = f"127.0.0.1:{port}"
        p, _, _, _ = self.start_bg(
            "up", "--root", str(self.workspace), "--tailscale", "--funnel-port", "443",
            "--funnel-socket", str(sock), "--listen", listen, "--no-ui",
        )
        self.assert_routes_active(fk, listen)
        audit_path = json.loads((self.home / ".local/state/veyl/clients.json").read_text())["audit_log"]
        root_handler = fk.snapshot()["Web"][u.funnel.HOST + ":443"]["Handlers"]["/"]
        posts_before = fk.posts

        def deny(path="/mcp"):
            conn = http.client.HTTPConnection(listen, timeout=2)
            try:
                conn.request("GET", path, headers={"Authorization": "Bearer synthetic"})
                res = conn.getresponse()
                self.assertEqual(res.status, 503)
                self.assertEqual(res.getheader("Cache-Control"), "no-store")
                self.assertEqual(res.read(), b"Veyl shared ingress unavailable\n")
            finally:
                conn.close()

        fk.serve_config_unavailable = True
        foreign = "/fixture-unrelated"
        try:
            p.kill()
            self.assertEqual(p.wait(timeout=5), -signal.SIGKILL)
            for _ in range(16):
                deny("/veyl-oauth/mcp?redacted-fixture")
                with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
                    with self.assertRaises(OSError) as error:
                        probe.bind(("127.0.0.1", port))
                    self.assertEqual(error.exception.errno, errno.EADDRINUSE)
                time.sleep(.15)
            self.assert_routes_active(fk, listen)
            self.assertEqual(fk.posts, posts_before)
            self.run_cli("serve", "--funnel-socket", str(sock), "--listen", listen, ok=False)
            deny()
            # The control API responds intermittently but provides no CAS token.
            fk.no_etag = True
            for _ in range(3):
                fk.serve_config_unavailable = False
                deny()
                time.sleep(.2)
                fk.serve_config_unavailable = True
                deny()
            self.assertEqual(fk.posts, posts_before)
            with fk.lock:
                handlers = fk.state["Web"][u.funnel.HOST + ":443"]["Handlers"]
                handlers[foreign] = {"Proxy": f"http://localhost:{port}"}
                fk.revision += 1
            fk.no_etag = False
            fk.serve_config_unavailable = False
            deadline = time.monotonic() + 8
            while fk.snapshot()["Web"][u.funnel.HOST + ":443"]["Handlers"][SHARED_PATHS[0]].get("Proxy"):
                deny()
                self.assertLess(time.monotonic(), deadline)
                time.sleep(.05)
            handlers = fk.snapshot()["Web"][u.funnel.HOST + ":443"]["Handlers"]
            self.assertEqual(handlers[foreign], {"Proxy": f"http://localhost:{port}"})
            self.assertEqual(handlers["/"], root_handler)
            deny()
        finally:
            with fk.lock:
                fk.state["Web"][u.funnel.HOST + ":443"]["Handlers"].pop(foreign, None)
                fk.revision += 1
            fk.no_etag = False
            fk.serve_config_unavailable = False

        deadline = time.monotonic() + 8
        while True:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
                probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                try:
                    probe.bind(("127.0.0.1", port))
                    break
                except OSError:
                    self.assertLess(time.monotonic(), deadline, fk.snapshot())
            time.sleep(0.05)
        self.assert_routes_disabled(fk)
        phases = [e["phase"] for e in map(json.loads, pathlib.Path(audit_path).read_text().splitlines())
                  if e.get("tool") == "shared_oauth_guard"]
        self.assertEqual(phases[-2:], ["intent", "success"])

    def start_isolated_session_bg(self, *args):
        cmd = [str(self.BIN), *args]
        p = subprocess.Popen(
            cmd,
            env=self.env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            text=True,
            start_new_session=True,
        )
        self.procs.append(p)
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            line = p.stderr.readline()
            if not line:
                if p.poll() is not None:
                    raise RuntimeError(f"Exited early ({p.returncode}): {p.stderr.read()}")
                time.sleep(0.02)
                continue
            if line.startswith("MCP_HTTP_LISTEN="):
                p.stderr.close()
                return p
        p.stderr.close()
        raise RuntimeError("Timed out waiting for listener")

    def simulate_power_loss_kill(self, p, fk, listen):
        # Record active route snapshot (simulating tailscaled persisting state on disk),
        # kill parent cleanly, wait for guard exit, then restore persisted Proxy routes
        # as tailscaled would on boot before any user process runs.
        saved = fk.snapshot()
        os.kill(p.pid, signal.SIGKILL)
        p.wait(timeout=5)
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                try:
                    s.bind(("127.0.0.1", int(listen.split(":")[1])))
                    break
                except OSError:
                    time.sleep(0.01)
        fk.state.clear()
        fk.state.update(copy.deepcopy(saved))

    def test_reboot_port_hijack_and_explicit_recovery(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        port = reserved_free_port()
        listen = f"127.0.0.1:{port}"
        p = self.start_isolated_session_bg(
            "up",
            "--root",
            str(self.workspace),
            "--tailscale",
            "--funnel-port",
            "443",
            "--funnel-socket",
            str(sock),
            "--listen",
            listen,
            "--no-ui",
        )
        state_dir = self.home / ".local/state/veyl"
        self.simulate_power_loss_kill(p, fk, listen)
        self.assert_routes_active(fk, listen)

        # Clean explicit recovery via `veyl serve recover-shared-oauth` disables stale routes.
        rec = self.run_cli("serve", "recover-shared-oauth", "--config", str(state_dir / "clients.json"), "--funnel-socket", str(sock))
        self.assertIn("SHARED_OAUTH_RECOVERED=true", rec.stdout)
        self.assert_routes_disabled(fk)

        # Now start again, power-loss kill, AND hijack the port with an unrelated server before restart.
        p2 = self.start_isolated_session_bg("serve", "--funnel-socket", str(sock), "--listen", listen)
        self.simulate_power_loss_kill(p2, fk, listen)
        self.assert_routes_active(fk, listen)

        rogue = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        rogue.bind(("127.0.0.1", port))
        rogue.listen(1)
        try:
            # Attempting startup while unrelated server holds port MUST disable the stale route before failing!
            r = self.run_cli("serve", "--funnel-socket", str(sock), "--listen", listen, ok=False)
            self.assertIn("cannot bind", r.stderr)
            self.assert_routes_disabled(fk)
        finally:
            rogue.close()

        # Also `veyl down` disables any stale active routes left by power loss.
        p3 = self.start_isolated_session_bg("serve", "--funnel-socket", str(sock), "--listen", listen)
        self.simulate_power_loss_kill(p3, fk, listen)
        self.assert_routes_active(fk, listen)
        d = self.run_cli("down")
        self.assertIn("disabled", d.stdout.lower())
        self.assert_routes_disabled(fk)

    def test_route_conflicts_and_interrupted_migration(self):
        fk, sock = self.start_fake_tailscale()
        fk.allow_shared = True
        host = u.funnel.HOST
        authority = host + ":443"
        # Pre-existing foreign handler on /veyl-oauth/ must be refused without changing :443 /
        fk.state["Web"][authority]["Handlers"]["/veyl-oauth/"] = {"Proxy": "http://127.0.0.1:9999"}
        before = fk.snapshot()
        listen = "127.0.0.1:" + str(reserved_free_port())
        r = self.run_cli(
            "up", "--root", str(self.workspace), "--tailscale", "--funnel-port", "443",
            "--funnel-socket", str(sock), "--listen", listen, "--no-ui", ok=False,
        )
        self.assertNotEqual(r.returncode, 0)
        self.assertEqual(fk.snapshot(), before)
        # A foreign handler forwarding elsewhere does not require pinning our failed listener.
        port = int(listen.split(":")[1])
        deadline = time.monotonic() + 3
        while True:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
                try:
                    probe.bind(("127.0.0.1", port))
                    break
                except OSError:
                    self.assertLess(time.monotonic(), deadline)
            time.sleep(0.05)
        self.assertEqual(fk.snapshot(), before)

        # Foreground :443 conflict must also fail cleanly without modifying routes.
        fk.state["Web"][authority]["Handlers"].pop("/veyl-oauth/", None)
        fk.state["Foreground"]["other"] = {"TCP": {"443": {"HTTPS": True}}}
        before_fg = fk.snapshot()
        r_fg = self.run_cli(
            "up", "--root", str(self.workspace), "--tailscale", "--funnel-port", "443",
            "--funnel-socket", str(sock), "--listen", listen, "--no-ui", ok=False,
        )
        self.assertNotEqual(r_fg.returncode, 0)
        self.assertEqual(fk.snapshot(), before_fg)

    def test_migrate_empty(self):
        fk, sock = self.start_fake_tailscale()
        p, _, _, _ = self.start_bg("up", "--root", str(self.workspace), "--tailscale", "--funnel-socket", str(sock), "--no-ui")
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        state = self.home / ".local/state/veyl"
        cfg = state / "clients.json"
        old_policy = cfg.read_bytes()
        old = json.loads(old_policy)
        old_dir = u.Path(old["oauth"]["state_dir"])
        old_files = {f.name: f.read_bytes() for f in old_dir.iterdir() if f.is_file()}
        fk.allow_shared = True
        listen = "127.0.0.1:" + str(reserved_free_port())

        # Interrupted unified migration marker must fail closed.
        (state / ".migration-pending").write_text("{}")
        r_int = self.run_cli("up", "--tailscale", "--funnel-port", "443", "--migrate-empty-oauth-issuer", "--funnel-socket", str(sock), "--listen", listen, "--no-ui", ok=False)
        self.assertIn("Interrupted", r_int.stderr)
        (state / ".migration-pending").unlink()

        # Simulate interrupted shared migration leaving identical backup + empty oauth-shared-443.
        (state / "clients.pre-shared-oauth.json").write_bytes(old_policy)
        (state / "clients.pre-shared-oauth.json").chmod(0o600)
        (state / "oauth-shared-443").mkdir(mode=0o700)

        p, mcp, _, _ = self.start_bg(
            "up", "--tailscale", "--funnel-port", "443", "--migrate-empty-oauth-issuer",
            "--funnel-socket", str(sock), "--listen", listen, "--no-ui",
        )
        new = json.loads(cfg.read_bytes())
        self.assertEqual(new["tailscale_serve"]["mcp_https_port"], 443)
        self.assertEqual((state / "clients.pre-shared-oauth.json").read_bytes(), old_policy)
        self.assertEqual({f.name: f.read_bytes() for f in old_dir.iterdir() if f.is_file()}, old_files)
        self.assertEqual(new["oauth"]["state_dir"], str(state / "oauth-shared-443"))
        old["tailscale_serve"]["mcp_https_port"] = 443
        old["oauth"]["state_dir"] = new["oauth"]["state_dir"]
        self.assertEqual(old, new)
        st, _, raw = self.proxy_request(mcp, u.funnel.HOST, "GET", "/.well-known/oauth-authorization-server")
        self.assertEqual(st, 200)
        self.assertEqual(json.loads(raw)["issuer"], "https://" + u.funnel.HOST + "/veyl-oauth")
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
