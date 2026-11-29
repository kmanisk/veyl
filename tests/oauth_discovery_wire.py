#!/usr/bin/env python3
"""Discovery, Fetch-style encoding and bounded OAuth tracing on dedicated ingress."""
import hashlib
import json
import re
import threading
import unittest
from urllib.parse import parse_qs, urlencode, urlsplit

import unified_lifecycle_e2e as unified


AUTHORITY = unified.funnel.HOST + ":10000"
ISSUER = "https://" + AUTHORITY
RESOURCE = ISSUER + "/mcp"
CALLBACK = "https://chatgpt.com/connector/oauth/veyl-disposable-fixture"
METADATA = "/.well-known/oauth-protected-resource/mcp"
FORM = {"Content-Type": "application/x-www-form-urlencoded;charset=UTF-8"}


class OAuthDiscoveryWire(unified.UnifiedLifecycleSuite):
    def start_dedicated(self, trace=False):
        self.daemon, self.socket = self.start_fake_tailscale()
        self.initial = self.daemon.snapshot()
        env = self.env.copy()
        env.pop("VEYL_OAUTH_HTTP_TRACE", None)
        if trace:
            env["VEYL_OAUTH_HTTP_TRACE"] = "1"
        self.process, self.mcp, _, _ = self.start_bg(
            "up", "--root", str(self.workspace), "--tailscale",
            "--public-port", "10000", "--funnel-socket", str(self.socket), "--no-ui",
            env=env,
        )
        self.addCleanup(self.process.stderr.close)
        self.addCleanup(self.process.stdout.close)

    def request(self, method, path, body=None, headers=None):
        return self.proxy_request(self.mcp, AUTHORITY, method, path, body, headers)

    def stop(self):
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=10), 0)
        self.assertEqual(self.daemon.snapshot(), self.initial)

    def test_head_metadata_has_same_headers_as_get(self):
        self.start_dedicated()
        for path in (METADATA, "/.well-known/oauth-protected-resource",
                     "/.well-known/oauth-authorization-server"):
            with self.subTest(path=path):
                status, get_headers, content = self.request("GET", path)
                self.assertEqual(status, 200)
                status, head_headers, payload = self.request("HEAD", path)
                self.assertEqual(status, 200)
                self.assertEqual(payload, b"")
                for field in ("content-type", "content-length", "cache-control"):
                    self.assertEqual(head_headers[field], get_headers[field])
                self.assertEqual(int(head_headers["content-length"]), len(content))
        self.assertEqual(self.request("HEAD", "/oauth/authorize")[0], 405)
        self.assertEqual(self.request("HEAD", METADATA, headers={"Origin": "https://evil.example"})[0], 403)
        self.assertEqual(self.request("HEAD", "/mcp")[0], 401)
        self.stop()

    def test_discover_register_pair_refresh_and_call_with_utf8_content_types(self):
        self.start_dedicated()
        status, headers, _ = self.request("POST", "/mcp", "{}")
        self.assertEqual(status, 401)
        advertised = re.search(r'resource_metadata="([^"]+)"', headers["www-authenticate"])[1]
        self.assertEqual(advertised, ISSUER + METADATA)
        status, _, body = self.request("GET", urlsplit(advertised).path)
        self.assertEqual(status, 200)
        resource = json.loads(body)
        self.assertEqual(resource["resource"], RESOURCE)
        self.assertEqual(resource["authorization_servers"], [ISSUER])
        status, _, body = self.request("GET", "/.well-known/oauth-authorization-server")
        self.assertEqual(status, 200)
        metadata = json.loads(body)
        self.assertEqual(metadata["issuer"], ISSUER)
        self.assertIn("S256", metadata["code_challenge_methods_supported"])
        register_at = urlsplit(metadata["registration_endpoint"]).path
        register_body = json.dumps({
            "client_name": "Disposable discovery client",
            "redirect_uris": [CALLBACK],
            "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "scope": "mcp",
        })
        for unsupported in ("application/json; charset=latin1", "application/json; charset=UTF-8; charset=UTF-8",
                            "text/plain; charset=UTF-8"):
            self.assertEqual(self.request("POST", register_at, register_body, {"Content-Type": unsupported})[0], 415)
        status, _, payload = self.request("POST", register_at, register_body,
                                          {"Content-Type": 'application/json; charset="utf-8"'})
        self.assertEqual(status, 201, payload)
        client = json.loads(payload)["client_id"]
        verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW5gFWFOEjXk"
        query = urlencode({"client_id": client, "redirect_uri": CALLBACK, "resource": RESOURCE,
                           "code_challenge": unified.pkce_s256(verifier), "code_challenge_method": "S256",
                           "scope": "mcp", "response_type": "code", "state": "disposable-state"})
        authorize_at = urlsplit(metadata["authorization_endpoint"]).path
        status, _, html = self.request("GET", authorize_at + "?" + query)
        self.assertEqual(status, 200)
        pairing = re.search(rb'id="request">([a-f0-9]{64})<', html)[1].decode()
        self.run_cli("connect", pairing)
        proof = hashlib.sha256(pairing.encode()).hexdigest()
        status, headers, _ = self.request("GET", authorize_at + "?continue=" + proof)
        self.assertEqual(status, 303)
        redirect = urlsplit(headers["location"])
        self.assertEqual(redirect.netloc, "chatgpt.com")
        self.assertEqual("https://" + redirect.netloc + redirect.path, CALLBACK)
        fields = parse_qs(redirect.query)
        self.assertEqual(fields["state"], ["disposable-state"])
        token_at = urlsplit(metadata["token_endpoint"]).path
        payload = urlencode({"grant_type": "authorization_code", "client_id": client,
                             "code": fields["code"][0], "code_verifier": verifier,
                             "resource": RESOURCE, "redirect_uri": CALLBACK})
        status, _, data = self.request("POST", token_at, payload, FORM)
        self.assertEqual(status, 200, data)
        tokens = json.loads(data)
        self.assert_tool_read(tokens["access_token"])
        self.stop()
        self.assertNotIn(b"VEYL_OAUTH_HTTP", self.process.stderr.read())

        self.process, self.mcp, _, _ = self.start_bg("serve", "--funnel-socket", str(self.socket))
        self.addCleanup(self.process.stderr.close)
        self.addCleanup(self.process.stdout.close)
        payload = urlencode({"grant_type": "refresh_token", "client_id": client,
                             "refresh_token": tokens["refresh_token"], "resource": RESOURCE})
        status, _, data = self.request("POST", token_at, payload, FORM)
        self.assertEqual(status, 200, data)
        refreshed = json.loads(data)
        self.assertNotEqual(tokens["refresh_token"], refreshed["refresh_token"])
        self.assert_tool_read(refreshed["access_token"])
        self.assertEqual(self.request("POST", token_at, payload, FORM)[0], 400)
        self.stop()

    def assert_tool_read(self, token):
        status, session, body = self.rpc(self.mcp, AUTHORITY, token, "initialize", {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "discovery-fixture", "version": "1"},
        })
        self.assertEqual(status, 200, body)
        self.assertIsNotNone(session)
        self.assertEqual(self.rpc(self.mcp, AUTHORITY, token, "notifications/initialized", session=session)[0], 202)
        status, _, body = self.rpc(self.mcp, AUTHORITY, token, "tools/call",
                                   {"name": "read_file", "arguments": {"path": "hello.txt"}}, session=session)
        self.assertEqual(status, 200, body)
        self.assertEqual(body["result"]["content"][0]["text"], "workspace-hello")

    def test_diagnostics_are_redacted_and_capped(self):
        self.start_dedicated(trace=True)
        data = []
        reader = threading.Thread(target=lambda: data.append(self.process.stderr.read()))
        reader.start()
        try:
            self.assertEqual(self.request("GET", METADATA, headers={"Host": "known-private-host.invalid"})[0], 403)
            self.assertEqual(self.request("GET", "/oauth/authorize?canary-private-query=yes")[0], 400)
            self.assertEqual(self.request("POST", "/mcp", "canary-private-body", {
                "Authorization": "Bearer canary-private-bearer", "User-Agent": "canary-private-agent",
            })[0], 401)
            self.assertEqual(self.request("GET", METADATA)[0], 200)
            for _ in range(130):
                self.assertEqual(self.request("HEAD", "/canary-private-path", headers={
                    "Host": "known-private-host.invalid",
                })[0], 403)
        finally:
            self.stop()
            reader.join(timeout=5)
        self.assertFalse(reader.is_alive())
        log = data[0]
        self.assertEqual(log.count(b"VEYL_OAUTH_HTTP event=start"), 128)
        self.assertEqual(log.count(b"VEYL_OAUTH_HTTP event=end"), 128)
        for secret in (b"canary-private", b"known-private-host.invalid", b"203.0.113.42", AUTHORITY.encode()):
            self.assertNotIn(secret, log)
        self.assertRegex(log, rb"stage=proxy_validation status=403")
        self.assertRegex(log, rb"stage=mcp_authentication status=401")
        self.assertRegex(log, rb"stage=metadata status=200")
        self.assertIn(b"VEYL_OAUTH_TRANSPORT event=tcp_accept id=1 detail=public", log)

    def test_prehandler_transport_timeout_and_malformed_http_emit_diagnostics(self):
        import socket as py_socket

        self.start_dedicated(trace=True)
        data = []
        reader = threading.Thread(target=lambda: data.append(self.process.stderr.read()))
        reader.start()
        try:
            host, port = self.mcp.rsplit(":", 1)
            with py_socket.create_connection((host, int(port)), timeout=5) as s1:
                s1.sendall(b"NOT_VALID_HTTP \r\n\r\n")
                _ = s1.recv(1024)
            with py_socket.create_connection((host, int(port)), timeout=8) as s2:
                s2.sendall(b"GET / HTTP/1.1\r\n")
                # Trigger Hyper 5s header_read_timeout before OAuth handler
                _ = s2.recv(1024)
        finally:
            self.stop()
            reader.join(timeout=5)
        self.assertFalse(reader.is_alive())
        log = data[0]
        self.assertIn(b"VEYL_OAUTH_TRANSPORT event=tcp_accept", log)
        self.assertIn(b"VEYL_OAUTH_TRANSPORT event=http_error", log)
        self.assertIn(b"detail=timeout", log)
        self.assertNotIn(b"VEYL_OAUTH_HTTP event=start", log)


if __name__ == "__main__":
    cases = (
        "test_head_metadata_has_same_headers_as_get",
        "test_discover_register_pair_refresh_and_call_with_utf8_content_types",
        "test_diagnostics_are_redacted_and_capped",
        "test_prehandler_transport_timeout_and_malformed_http_emit_diagnostics",
    )
    suite = unittest.TestSuite(OAuthDiscoveryWire(name) for name in cases)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
