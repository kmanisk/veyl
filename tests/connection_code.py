#!/usr/bin/env python3
"""Single-code OAuth onboarding on disposable shared HTTPS routing and a real browser."""

from concurrent.futures import ThreadPoolExecutor
import hashlib
import http.server
import json
import os
from pathlib import Path
from queue import Queue
import re
import shutil
import subprocess
import threading
import unittest
from urllib.parse import parse_qs, urlencode, urlsplit

import shared_oauth
import unified_lifecycle_e2e as unified

HOST = unified.funnel.HOST
ISSUER = f"https://{HOST}/veyl-oauth"
RESOURCE = ISSUER + "/mcp"
REDIRECT = "https://client.example/cb"
FORM = {"Content-Type": "application/x-www-form-urlencoded"}


class ConnectionCode(shared_oauth.SharedOAuth):
    def start_gateway(self):
        daemon, sock = self.start_fake_tailscale()
        daemon.allow_shared = True
        port = f"127.0.0.1:{shared_oauth.reserved_free_port()}"
        self.command = ("up", "--root", str(self.workspace), "--tailscale", "--funnel-port", "443", "--funnel-socket", str(sock),
                        "--listen", port)
        self.process, self.mcp, _, _ = self.start_bg(*self.command)
        self.assert_routes_active(daemon, port)
        self.assertEqual(self.process.stdout.readline().decode().strip(), f"PUBLIC_MCP_URL={RESOURCE}")
        self.assertIn("veyl connect", self.process.stdout.readline().decode())

    def request(self, method, path, body=None, headers=None):
        return self.proxy_request(self.mcp, HOST, method, path, body, headers)

    def register(self, name):
        status, _, payload = self.request("POST", "/oauth/register", json.dumps({
            "client_name": name,
            "redirect_uris": [REDIRECT],
            "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "scope": "mcp",
        }), {"Content-Type": "application/json"})
        self.assertEqual(status, 201, payload)
        return json.loads(payload)["client_id"]

    def authorize_path(self, client_id, verifier, state):
        return "/oauth/authorize?" + urlencode({
            "response_type": "code",
            "client_id": client_id,
            "redirect_uri": REDIRECT,
            "resource": RESOURCE,
            "scope": "mcp",
            "code_challenge": unified.pkce_s256(verifier),
            "code_challenge_method": "S256",
            "state": state,
            "ui_locales": "en-US en",
        })

    def short_code(self, page):
        self.assertIsNotNone(re.search(rb'<h1>Connect Veyl</h1>', page))
        match = re.search(rb'id="request">([a-f0-9]{64})<', page)
        self.assertIsNotNone(match)
        return match.group(1).decode()

    def connect_terminal(self, code, *options, via_stdin=False):
        args = [self.BIN, "connect", *([] if via_stdin else [code]), *options]
        return subprocess.run(args, env=self.env, text=True, capture_output=True,
                              input=code + "\n" if via_stdin else "", timeout=8)

    def finish(self, code, state):
        proof = hashlib.sha256(code.encode()).hexdigest()
        status, _, _ = self.request("GET", "/oauth/authorize?status=" + proof)
        self.assertEqual(status, 200)
        status, headers, _ = self.request("GET", "/oauth/authorize?continue=" + proof)
        self.assertEqual(status, 303)
        location = next(value for key, value in headers.items() if key.lower() == "location")
        self.assertTrue(location.startswith(REDIRECT + "?"))
        fields = parse_qs(urlsplit(location).query)
        self.assertEqual(fields["state"], [state])
        self.assertEqual(self.request("GET", "/oauth/authorize?continue=" + proof)[0], 400)
        return fields["code"][0]

    def exchange(self, client_id, code, verifier, status=200):
        result, _, payload = self.request("POST", "/oauth/token", urlencode({
            "grant_type": "authorization_code",
            "client_id": client_id,
            "code": code,
            "code_verifier": verifier,
            "resource": RESOURCE,
            "redirect_uri": REDIRECT,
        }), FORM)
        self.assertEqual(result, status)
        return json.loads(payload)

    def refresh(self, client_id, token, status=200):
        result, _, payload = self.request("POST", "/oauth/token", urlencode({
            "grant_type": "refresh_token",
            "client_id": client_id,
            "refresh_token": token,
            "resource": RESOURCE,
        }), FORM)
        self.assertEqual(result, status)
        return json.loads(payload)

    def session(self, token):
        status, session, payload = self.rpc(self.mcp, HOST, token, "initialize", {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "connection-code", "version": "1"},
        })
        self.assertEqual(status, 200, payload)
        self.assertIsNotNone(session)
        self.assertEqual(self.rpc(self.mcp, HOST, token, "notifications/initialized", session=session)[0], 202)
        return session

    def call(self, token, session, name, args):
        status, _, payload = self.rpc(self.mcp, HOST, token, "tools/call",
                                      {"name": name, "arguments": args}, session=session)
        self.assertEqual(status, 200, payload)
        return payload["result"]

    def test_real_browser_approves_by_terminal_without_dashboard_and_survives_restart(self):
        self.start_gateway()
        browser = os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave") or shutil.which("chromium")
        self.assertIsNotNone(browser, "Browser required for the automatic continuation check")
        client = self.register("Browser connection fixture")
        other = self.register("Independent connection fixture")
        verifier = "a" * 43
        authorize = self.authorize_path(client, verifier, "browser")
        shown = Queue()
        callbacks = Queue()
        requested_paths = []
        request = self.request
        fixture = self

        class BrowserProxy(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                requested_paths.append(self.path)
                if self.path.startswith("/callback?"):
                    callbacks.put(parse_qs(urlsplit(self.path).query))
                    response = b"Fixture OAuth client received the callback"
                    headers = {"Content-Type": "text/plain"}
                    code = 200
                elif self.path.startswith("/oauth/authorize?"):
                    code, headers, response = request("GET", self.path)
                    if code == 200 and "response_type=" in self.path:
                        shown.put(response)
                    if code == 303:
                        header = next(key for key in headers if key.lower() == "location")
                        location = headers[header]
                        fixture.assertTrue(location.startswith(REDIRECT + "?"))
                        headers[header] = "/callback?" + urlsplit(location).query
                else:
                    code, headers, response = 404, {}, b""
                self.send_response(code)
                for key, val in headers.items():
                    if key.lower() not in {"connection", "content-length", "date", "server"}:
                        self.send_header(key, val)
                self.send_header("Content-Length", str(len(response)))
                self.end_headers()
                self.wfile.write(response)

        proxy = http.server.ThreadingHTTPServer(("127.0.0.1", 0), BrowserProxy)
        self.addCleanup(proxy.server_close)
        threading.Thread(target=proxy.serve_forever, daemon=True).start()
        self.addCleanup(proxy.shutdown)
        chromium = subprocess.Popen([
            browser, "--headless", "--ozone-platform=headless", "--disable-gpu",
            "--disable-background-networking", "--no-first-run", "--no-proxy-server",
            "--user-data-dir=" + str(self.tmp / "browser"),
            f"http://127.0.0.1:{proxy.server_port}{authorize}",
        ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.procs.append(chromium)
        code = self.short_code(shown.get(timeout=12))
        proof = hashlib.sha256(code.encode()).hexdigest()
        self.assertEqual(self.request("GET", "/oauth/authorize?status=" + proof)[0], 204)
        self.assertEqual(self.request("GET", "/oauth/authorize?continue=" + proof)[0], 409)
        # A would-be remote operator or a browser digest cannot approve requests.
        self.assertEqual(self.request("POST", "/approve", "{}", {"Content-Type": "application/json"})[0], 404)
        self.assertNotEqual(self.connect_terminal(proof).returncode, 0)
        self.assertNotEqual(self.connect_terminal("incorrect").returncode, 0)
        self.assertEqual(self.rpc(self.mcp, HOST, code, "tools/list")[0], 401)
        other_path = self.authorize_path(other, "b" * 43, "other")
        status, _, body = self.request("GET", other_path)
        self.assertEqual(status, 200)
        other_code = self.short_code(body)
        self.assertNotEqual(other_code, code)
        for invalid_path in (authorize + "&ui_locales=fr", authorize + "&unexpected=1"):
            self.assertEqual(self.request("GET", invalid_path)[0], 400)
        with ThreadPoolExecutor(max_workers=2) as pool:
            attempts = [pool.submit(self.connect_terminal, code, via_stdin=use_stdin)
                        for use_stdin in (True, False)]
            results = [attempt.result() for attempt in attempts]
        self.assertEqual(sorted(r.returncode for r in results), [0, 2])
        result = next(r for r in results if r.returncode == 0)
        self.assertIn("(standard)", result.stdout)
        self.assertNotIn(code, result.stdout + result.stderr)
        self.assertNotEqual(self.connect_terminal(code).returncode, 0)
        callback = callbacks.get(timeout=10)
        self.assertEqual(callback["state"], ["browser"])
        self.assertTrue(any(path.startswith("/oauth/authorize?status=") for path in requested_paths))
        self.assertFalse(any(code in path for path in requested_paths))
        self.assertEqual(self.request("GET", "/oauth/authorize?status=" + hashlib.sha256(other_code.encode()).hexdigest())[0], 204)
        oauth_code = callback["code"][0]
        self.exchange(other, oauth_code, verifier, 400)
        self.exchange(client, oauth_code, "x" * 43, 400)
        credentials = self.exchange(client, oauth_code, verifier)
        access = credentials["access_token"]
        session = self.session(access)
        self.assertEqual(self.call(access, session, "read_file", {"path": "hello.txt"})["content"][0]["text"], "workspace-hello")
        self.assertTrue(self.call(access, session, "read_file", {"path": str(self.outside)})["isError"])
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8), 0)
        root = self.home / ".local/state/veyl"
        self.assertFalse((root / ".clients.json.dashboard-pair").exists())
        oauth_state = root / "oauth/oauth-state.json"
        sealed = oauth_state.read_bytes()
        self.assertNotIn(code.encode(), sealed)
        candidate = self.BIN
        try:
            self.BIN = Path(os.environ["VEYL_OAUTH_BASELINE_BIN"])
            refused = self.run_cli(*self.command, ok=False)
            self.assertIn("OAuth state", refused.stderr)
        finally:
            self.BIN = candidate
        self.assertEqual(oauth_state.read_bytes(), sealed)
        self.process, self.mcp, _, _ = self.start_bg(*self.command)
        self.assertNotEqual(self.connect_terminal(other_code).returncode, 0)
        self.assertNotEqual(self.connect_terminal(code).returncode, 0)
        renewed = self.refresh(client, credentials["refresh_token"])
        access = renewed["access_token"]
        session = self.session(access)
        self.assertFalse(self.call(access, session, "read_file", {"path": "hello.txt"})["isError"])
        self.run_cli("clients", "revoke", client, "--yes")
        self.assertEqual(self.rpc(self.mcp, HOST, access, "tools/list", session=session)[0], 401)
        self.refresh(client, renewed["refresh_token"], 400)
        print("BROWSER_AUTOMATIC_CALLBACK_RESTART_AND_REVOCATION_PASS")

    def test_mixed_job_profiles_through_standard_and_explicit_native_yolo(self):
        self.run_cli("init", "--root", str(self.workspace))
        root = self.home / ".local/state/veyl"
        config = root / "clients.json"
        document = json.loads(config.read_text())
        document["admin_listen"] = "127.0.0.1:0"
        document["workspace"] = str(self.workspace)
        document["default_mode"] = "yolo"
        document["oauth"] = {
            "enabled": True, "state_dir": str(root / "oauth"), "local_client": "veyl-oauth",
            "workspace_jobs": True, "workspace_interactive": True,
        }
        document["tailscale_serve"] = {"hostname": HOST, "mcp_https_port": 443, "admin_https_port": 9443}
        document["job_profiles"] = {
            "short": {"executable": "/usr/bin/printf", "args": ["bounded"], "timeout_seconds": 10},
            "shell": {"executable": "/usr/bin/sh", "args": ["-s"], "timeout_seconds": 30,
                      "interactive": True},
            "extended": {"executable": "/usr/bin/printf", "args": ["extended"], "timeout_seconds": 500,
                         "extended_runtime": True},
        }
        config.write_text(json.dumps(document))
        self.env["XDG_RUNTIME_DIR"] = f"/run/user/{os.getuid()}"
        self.start_gateway()
        verifier = "s" * 43
        standard = self.register("Standard")
        self.run_cli("mode", "standard", standard)
        status, _, page = self.request("GET", self.authorize_path(standard, verifier, "standard"))
        self.assertEqual(status, 200)
        standard_code = self.short_code(page)
        result = self.connect_terminal(standard_code)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("(standard)", result.stdout)
        standard_tokens = self.exchange(standard, self.finish(standard_code, "standard"), verifier)
        standard_access = standard_tokens["access_token"]
        standard_session = self.session(standard_access)
        status, _, inventory = self.rpc(self.mcp, HOST, standard_access, "tools/list", session=standard_session)
        self.assertEqual(status, 200, inventory)
        tools = {tool["name"] for tool in inventory["result"]["tools"]}
        self.assertIn("job_start", tools, tools)
        short_job = self.call(standard_access, standard_session, "job_start", {"profile": "short"})
        self.assertFalse(short_job["isError"], short_job)
        self.assertTrue(self.call(standard_access, standard_session, "job_start", {"profile": "extended"})["isError"])
        session = self.call(standard_access, standard_session, "process_start", {"profile": "shell"})
        self.assertFalse(session["isError"], session)
        job = json.loads(session["content"][0]["text"])["job_id"]
        native = self.register("Native")
        status, _, page = self.request("GET", self.authorize_path(native, verifier, "native"))
        self.assertEqual(status, 200)
        native_code = self.short_code(page)
        refused = self.connect_terminal(native_code)
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("confirmation", refused.stderr)
        approved = self.connect_terminal(native_code, "--confirm-native")
        self.assertEqual(approved.returncode, 0, approved.stderr)
        self.assertIn("(yolo)", approved.stdout)
        native_tokens = self.exchange(native, self.finish(native_code, "native"), verifier)
        native_access = native_tokens["access_token"]
        native_session = self.session(native_access)
        self.assertEqual(self.rpc(self.mcp, HOST, native_access, "tools/list", session=standard_session)[0], 403)
        self.assertTrue(self.call(native_access, native_session, "job_status", {"job_id": job})["isError"])
        self.assertFalse(self.call(native_access, native_session, "job_start", {"profile": "extended"})["isError"])
        result = self.call(native_access, native_session, "task_run", {
            "command": "printf native-code-canary", "cwd": str(self.outside.parent),
            "wait_seconds": 2, "timeout_seconds": 5,
        })
        self.assertFalse(result["isError"], result)
        self.assertIn("native-code-canary", result["content"][0]["text"])
        self.assertTrue(self.call(standard_access, standard_session, "read_file", {"path": str(self.outside)})["isError"])
        self.call(standard_access, standard_session, "shell_reset", {"job_id": job})
        print("MIXED_PROFILES_AND_STANDARD_YOLO_ISOLATION_PASS")

    def test_reconnect_an_existing_081_oauth_client(self):
        candidate = self.BIN
        baseline = Path(os.environ["VEYL_OAUTH_BASELINE_BIN"])
        self.assertTrue(baseline.is_file(), "Use the retained 0.8.1-beta baseline")
        daemon, sock = self.start_fake_tailscale()
        daemon.allow_shared = True
        port = f"127.0.0.1:{shared_oauth.reserved_free_port()}"
        args = ("up", "--root", str(self.workspace), "--tailscale", "--funnel-port",
                "443", "--funnel-socket", str(sock), "--listen", port, "--no-ui")
        self.BIN = baseline
        old, addr, admin, _ = self.start_bg(*args)
        client, tokens, _ = self.authorize_client(addr, admin, "Earlier OAuth connection")
        self.run_cli("down")
        self.assertEqual(old.wait(timeout=8), 0)
        self.BIN = candidate
        self.process, self.mcp, _, _ = self.start_bg(*args)
        self.assert_routes_active(daemon, port)
        access = self.refresh(client, tokens["refresh_token"])["access_token"]
        session = self.session(access)
        self.assertEqual(self.call(access, session, "read_file", {"path": "hello.txt"})["content"][0]["text"], "workspace-hello")
        print("EARLIER_081_CONNECTION_REFRESH_AND_TOOL_CALL_PASS")


if __name__ == "__main__":
    suite = unittest.TestSuite(ConnectionCode(name) for name in (
        "test_real_browser_approves_by_terminal_without_dashboard_and_survives_restart",
        "test_mixed_job_profiles_through_standard_and_explicit_native_yolo",
        "test_reconnect_an_existing_081_oauth_client",
    ))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
