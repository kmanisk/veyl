#!/usr/bin/env python3
"""Original browser bytes traverse the actual Veyl native host and signed MCP."""
import base64
from concurrent.futures import ThreadPoolExecutor
import hashlib
import http.server
import json
import os
from pathlib import Path
import shutil
import ssl
import subprocess
import threading
from urllib.parse import parse_qs, urlsplit
import time
import unittest

from chronological_events import GlobalAuthorization, goal_args, native
from cos_image_export import JPEG, WEBP, TOOL
from goal_browser_bridge import uid
import product_features as product
import provider_turns as provider
from view_image import png

IMAGES = [WEBP, JPEG, png()]
GRANTS = {"read_file", "write_file", "project_checkpoint", "usage", TOOL, "goal_create", "goal_get"}


def arm(config, goal, conversation):
    result = subprocess.check_output(
        [product.BIN, "goal", "browser", "arm", goal, conversation,
         "--turns", "2", "--seconds", "600", "--confirm", "--config", config],
        text=True, timeout=5,
    )
    assert json.loads(result)["status"] == "armed", result


def signed_request(fixture, signer, config, conversation, args, *, service=True, proof_conversation=None):
    fixture.number += 1
    body = signer.message(TOOL, args, fixture.number)
    evidence = signer.proof(
        body, fixture.number,
        conversation=hashlib.sha256((proof_conversation or conversation).encode()).digest(),
    )
    if not service:
        return fixture.send(body, evidence)
    with ThreadPoolExecutor(max_workers=1) as executor:
        pending = executor.submit(fixture.send, body, evidence)
        until = time.monotonic() + 5
        while time.monotonic() < until and not pending.done():
            request = native(config, conversation, "image_export_poll")
            if request["status"] == "image_export_requested":
                break
            time.sleep(.035)
        else:
            raise AssertionError(f"Native host received no image request: {pending.result(timeout=8)}")
        nth = request["nth"]
        assert nth == args.get("nth", 1), request
        # The same nonce at a sibling chat's native endpoint cannot deliver bytes.
        assert native(config, uid(), "image_export_reply", id=request["id"], data=None)["status"] == "image_export_idle"
        data = base64.b64encode(IMAGES[-nth]).decode() if nth <= len(IMAGES) else None
        reply = native(config, conversation, "image_export_reply", id=request["id"], data=data)
        assert reply["status"] == "image_export_replied", reply
        return pending.result(timeout=8)


class BrowserImageExport(unittest.TestCase):
    def setUp(self):
        p = self.p = provider.ProviderTurns()
        p.setUp()
        self.addCleanup(p.doCleanups)
        self.f = p.f
        self.f.stop(p.proc)
        for client in self.f.doc["clients"]:
            client["tools"] = sorted(set(client["tools"]) | GRANTS)
        self.f.write_config()
        p.proc = self.f.start()
        p.session, p.binding = p.connect()
        result = self.f.call("goal_create", goal_args("browser-image-owner"), p.session)
        self.assertFalse(result["isError"], result)
        goal = json.loads(result["content"][0]["text"])["id"]
        self.conversation = uid()
        arm(self.f.config, goal, self.conversation)

    def export(self, args, service=True, proof_conversation=None):
        return signed_request(self.p, self.p, self.f.config, self.conversation, args,
                              service=service, proof_conversation=proof_conversation)

    def test_original_bytes_selection_and_format_matching(self):
        for args, path, fmt, data in [
            ({"path": "latest"}, "latest.png", "png", IMAGES[2]),
            ({"path": "previous.jpeg", "nth": 2}, "previous.jpeg", "jpeg", JPEG),
            ({"path": "older", "nth": 3}, "older.webp", "webp", WEBP),
            ({"path": "inferred", "nth": 2}, "inferred.jpg", "jpeg", JPEG),
        ]:
            with self.subTest(args=args):
                result = self.export(args | {"expected_sha256": hashlib.sha256(data).hexdigest()})
                self.assertFalse(result["isError"], result)
                receipt = json.loads(result["content"][0]["text"])
                self.assertEqual((receipt["path"], receipt["format"]), (path, fmt))
                self.assertEqual(receipt["sha256"], hashlib.sha256(data).hexdigest())
                self.assertEqual((self.f.workspace / path).read_bytes(), data)
        self.assertTrue(self.export({"path": "wrong.png", "nth": 2})["isError"])
        self.assertFalse((self.f.workspace / "wrong.png").exists())
        self.assertTrue(self.export({"path": "missing", "nth": 4})["isError"])
        self.assertFalse(list(self.f.workspace.glob("missing*")))

    @unittest.skipUnless(os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave-origin"),
                         "requires Brave and an isolated compositor")
    def test_real_companion_preserves_png_jpeg_and_webp_bytes(self):
        fixture = self
        base = self.f.base
        cert, key = base / "chat-fixture.pem", base / "chat-fixture-key.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                        "-subj", "/CN=chatgpt.com", "-addext", "subjectAltName=DNS:chatgpt.com",
                        "-keyout", key, "-out", cert], capture_output=True, check=True, timeout=8)
        public = subprocess.check_output(["openssl", "x509", "-in", cert, "-pubkey", "-noout"], timeout=5)
        der = subprocess.check_output(["openssl", "pkey", "-pubin", "-outform", "DER"], input=public, timeout=5)
        pin = base64.b64encode(hashlib.sha256(der).digest()).decode()
        images = dict(zip(("older", "previous", "newest"), zip(IMAGES, ("webp", "jpeg", "png"))))
        page = ("<!doctype html><main><div data-message-author-role='assistant'>" +
                "".join(f"<div class='group/imagegen-image'><img width='24' height='24' "
                        f"src='/backend-api/estuary/content?id={name}&amp;sig=fixture-only'></div>"
                        for name in images) +
                "</div><button data-testid='copy-turn-action-button'>Copy</button></main>").encode()

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def send_bytes(self, data, mime):
                self.send_response(200)
                self.send_header("Content-Type", mime)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def do_GET(self):
                url = urlsplit(self.path)
                if self.path == "/c/" + fixture.conversation:
                    return self.send_bytes(page, "text/html")
                query = parse_qs(url.query)
                if url.path == "/backend-api/estuary/content" and query.get("sig") == ["fixture-only"]:
                    image = images.get(query.get("id", [""])[0])
                    if image:
                        return self.send_bytes(image[0], "image/" + image[1])
                self.send_error(404)

            def do_POST(self):
                url = urlsplit(self.path)
                nth = parse_qs(url.query).get("nth", [""])[0]
                if url.path != "/fixture-export" or nth not in ("1", "2", "3", "4"):
                    self.send_error(404)
                    return
                result = fixture.export({"path": "companion-" + nth, "nth": int(nth)}, service=False)
                self.send_bytes(json.dumps(result).encode(), "application/json")

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(cert, key)
        server.socket = tls.wrap_socket(server.socket, server_side=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        extension = base / "extension"
        shutil.copytree(Path(__file__).resolve().parents[1] / "browser-extension", extension)
        manifest = extension / "manifest.json"
        value = json.loads(manifest.read_text())
        value["host_permissions"] = value.pop("optional_host_permissions")
        manifest.write_text(json.dumps(value))
        browser = os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave-origin")
        script = Path(__file__).with_name("browser_extension_end_to_end.mjs")
        fixture_input = {"binary": str(product.BIN), "config": str(self.f.config),
                         "conversation": self.conversation, "extension": str(extension),
                         "port": server.server_port, "pin": pin, "generated_export": True}
        process = subprocess.run(["node", script, browser], input=json.dumps(fixture_input), text=True,
                                 capture_output=True, timeout=60)
        self.assertEqual(process.returncode, 0, process.stdout + process.stderr)
        for nth, suffix in enumerate(("png", "jpg", "webp"), 1):
            self.assertEqual((self.f.workspace / f"companion-{nth}.{suffix}").read_bytes(), IMAGES[-nth])
        self.assertFalse(list(self.f.workspace.glob("companion-4*")))

    def test_no_overwrite_or_cross_chat_lookup(self):
        destination = self.f.workspace / "keep.png"
        destination.write_bytes(b"KEEP EXISTING")
        self.assertTrue(self.export({"path": "keep", "nth": 1})["isError"])
        self.assertTrue(self.export({"path": "keep.png", "overwrite": True}, service=False)["isError"])
        self.assertEqual(destination.read_bytes(), b"KEEP EXISTING")
        for nth in (0, 101, True, "1"):
            self.assertTrue(self.export({"path": "invalid.png", "nth": nth}, service=False)["isError"])
        self.assertTrue(self.export({"path": "invalid.png", "nth": 1,
            "data": base64.b64encode(IMAGES[2]).decode()}, service=False)["isError"])
        self.assertFalse((self.f.workspace / "invalid.png").exists())

        # A new signed conversation can have its own turn numbering but
        # cannot borrow the enrolled chat's image.
        self.p.number = 0
        self.assertTrue(self.export({"path": "foreign.png"}, service=False, proof_conversation=uid())["isError"])
        self.assertFalse((self.f.workspace / "foreign.png").exists())


class OAuthImageExport(GlobalAuthorization):
    def restart(self, env=None, serve=False):
        # Install the exact explicit provider grant before the disposable
        # issuer is first opened and binds its authorization policy.
        policy = self.document()
        policy["oauth"]["workspace_edit"] = self.writable
        tools = GRANTS if self.grant else GRANTS - {"usage"}
        policy["clients"].append({
            "id": "veyl-oauth", "mode": "standard", "disabled": False,
            "root": str(self.workspace), "expires_at_unix_seconds": int(time.time()) + 300,
            "token_sha256": hashlib.sha256(b"fixture-only-provider-client").hexdigest(),
            "tools": sorted(tools), "automatic_project_checkpoints": True,
            "provider_turn_keys": {provider.PROVIDER.hex(): provider.PUBLIC.hex()},
        })
        self.cfg.write_text(json.dumps(policy))
        super().restart(env, serve)

    def setup_scope(self, *, writable, grant):
        self.writable, self.grant = writable, grant
        self.prep(initial_mode="standard", workspace_jobs=True)
        subprocess.run(["/usr/bin/git", "init", "-q", str(self.workspace)], check=True, timeout=5)
        subprocess.run(["/usr/bin/git", "-C", str(self.workspace), "add", "hello.txt"], check=True, timeout=5)
        self.signer = provider.ProviderTurns()
        self.signer.key = self.tmp / "image-test-key.der"
        self.signer.key.write_bytes(bytes.fromhex("302e020100300506032b657004220420") + provider.SEED)
        self.signer.key.chmod(0o600)
        self.signer.sign_input = self.tmp / "image-sign-input"
        self.number = 0

    def pair_family(self):
        return self.pair("image-export fixture")[1]["access_token"]

    def initialize(self, token):
        self.token = token
        code, headers, raw = self.request("POST", "/mcp", json.dumps({
            "jsonrpc": "2.0", "method": "initialize", "id": 1, "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "image-export fixture", "version": "1"},
            },
        }), self.headers())
        self.assertEqual(code, 200, raw)
        headers = {key.lower(): value for key, value in headers.items()}
        self.session_id = headers["mcp-session-id"]
        binding = headers.get("veyl-provider-binding")
        self.signer.binding = provider.unb64(binding) if binding else None
        code, _, raw = self.request("POST", "/mcp",
            json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}), self.headers(self.session_id))
        self.assertEqual(code, 202, raw)
        self.number = 0

    def headers(self, session=None):
        headers = {"Authorization": "Bearer " + self.token, "Content-Type": "application/json"}
        if session is not None:
            headers["Mcp-Session-Id"] = session
        return headers

    def tools(self):
        code, _, raw = self.request("POST", "/mcp",
            json.dumps({"jsonrpc": "2.0", "method": "tools/list", "id": 1}), self.headers(self.session_id))
        self.assertEqual(code, 200, raw)
        return {tool["name"] for tool in json.loads(raw)["result"]["tools"]}

    def send(self, body, evidence=None):
        headers = self.headers(self.session_id)
        if evidence:
            headers[provider.HEADER] = evidence
        code, _, raw = self.request("POST", "/mcp", json.dumps(body), headers)
        self.assertEqual(code, 200, raw)
        return json.loads(raw)["result"]

    def test_explicit_standard_oauth_grant_and_foreign_family(self):
        self.setup_scope(writable=True, grant=True)
        self.initialize(self.pair_family())
        self.assertIn(TOOL, self.tools())
        self.assertNotIn("project_checkpoint", self.tools())
        conversation = uid()
        goal = self.send(self.signer.message("goal_create", goal_args("oauth-image-owner")))
        self.assertFalse(goal["isError"], goal)
        arm(self.cfg, json.loads(goal["content"][0]["text"])["id"], conversation)
        self.assertTrue(self.send(self.signer.message(TOOL, {"path": "unsigned"}))["isError"])
        success = signed_request(self, self.signer, self.cfg, conversation, {"path": "owned", "nth": 2})
        self.assertFalse(success["isError"], success)
        self.assertEqual((self.workspace / "owned.jpg").read_bytes(), JPEG)
        self.initialize(self.pair_family())
        failure = signed_request(self, self.signer, self.cfg, conversation,
                                 {"path": "foreign", "nth": 2}, service=False)
        self.assertTrue(failure["isError"], failure)
        self.assertFalse((self.workspace / "foreign.jpg").exists())

    def test_missing_prerequisite_grant(self):
        self.setup_scope(writable=True, grant=False)
        self.initialize(self.pair_family())
        self.assertNotIn(TOOL, self.tools())
        self.assertIsNone(self.signer.binding)
        result = self.send(self.signer.message(TOOL, {"path": "denied.png", "nth": 1}))
        self.assertTrue(result["isError"], result)
        self.assertFalse((self.workspace / "denied.png").exists())

    def test_read_only_oauth(self):
        self.setup_scope(writable=False, grant=False)
        self.initialize(self.pair_family())
        self.assertNotIn(TOOL, self.tools())
        result = self.send(self.signer.message(TOOL, {"path": "denied.png", "nth": 1}))
        self.assertTrue(result["isError"], result)
        self.assertFalse((self.workspace / "denied.png").exists())


if __name__ == "__main__":
    unittest.main(defaultTest=[
        "BrowserImageExport",
        "OAuthImageExport.test_explicit_standard_oauth_grant_and_foreign_family",
        "OAuthImageExport.test_missing_prerequisite_grant",
        "OAuthImageExport.test_read_only_oauth",
    ], verbosity=2)
