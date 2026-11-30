#!/usr/bin/env python3
"""Image grants through a fresh, explicitly approved OAuth issuer."""
import base64
import json
import os
import struct
import unittest
import zlib

from connection_code import ConnectionCode, HOST, RESOURCE
import shared_oauth

def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

PNG = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"\x00\x12\x34\x56\xff")) + chunk(b"IEND", b"")

class OAuthImage(ConnectionCode):
    def start_images(self, enabled):
        daemon, sock = self.start_fake_tailscale()
        daemon.allow_shared = True
        port = f"127.0.0.1:{shared_oauth.reserved_free_port()}"
        self.command = ("up", "--root", str(self.workspace), "--tailscale",
                        "--funnel-port", "443", "--funnel-socket", str(sock), "--listen", port)
        if enabled:
            self.command += ("--workspace-images",)
        self.process, self.mcp, _, _ = self.start_bg(*self.command)
        self.assert_routes_active(daemon, port)
        self.assertEqual(self.process.stdout.readline().decode().strip(), f"PUBLIC_MCP_URL={RESOURCE}")
        self.process.stdout.readline()
        (self.workspace / "picture.png").write_bytes(PNG)

    def pair(self):
        client = self.register("Image fixture")
        verifier = "a" * 43
        status, _, page = self.request("GET", self.authorize_path(client, verifier, "image"))
        self.assertEqual(status, 200)
        code = self.short_code(page)
        result = self.connect_terminal(code)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return client, self.exchange(client, self.finish(code, "image"), verifier)

    def names(self, token, session):
        status, _, payload = self.rpc(self.mcp, HOST, token, "tools/list", session=session)
        self.assertEqual(status, 200, payload)
        return {t["name"] for t in payload["result"]["tools"]}

    def image(self, token, session):
        result = self.call(token, session, "view_image", {"path": "picture.png"})
        self.assertFalse(result.get("isError"), result)
        self.assertEqual(len(result["content"]), 1)
        content = result["content"][0]
        self.assertEqual(content["type"], "image")
        self.assertEqual(content["mimeType"], "image/png")
        data = base64.b64decode(content["data"], validate=True)
        self.assertEqual(data[:8], PNG[:8])
        pos, compressed = 8, b""
        while pos < len(data):
            size, kind = struct.unpack(">I4s", data[pos:pos+8])
            body = data[pos+8:pos+8+size]
            self.assertEqual(zlib.crc32(kind+body), struct.unpack(">I", data[pos+8+size:pos+12+size])[0])
            if kind == b"IHDR":
                self.assertEqual(struct.unpack(">IIBBBBB", body), (1,1,8,6,0,0,0))
            if kind == b"IDAT":
                compressed += body
            pos += size+12
        self.assertEqual(pos, len(data))
        self.assertEqual(zlib.decompress(compressed)[1:], b"\x12\x34\x56\xff")

    def test_approved_scope_survives_restart_and_revocation(self):
        self.start_images(True)
        client, credentials = self.pair()
        token = credentials["access_token"]
        session = self.session(token)
        self.assertIn("view_image", self.names(token, session))
        self.image(token, session)
        outside = self.tmp / "outside.png"
        outside.write_bytes(PNG)
        (self.workspace / "escape.png").symlink_to(outside)
        os.link(outside, self.workspace / "hard.png")
        for path in (str(outside), "../outside.png", "escape.png", "hard.png"):
            self.assertTrue(self.call(token, session, "view_image", {"path": path})["isError"], path)
        self.run_cli("down")
        self.process.wait(timeout=8)
        self.process, self.mcp, _, _ = self.start_bg(*self.command)
        renewed = self.refresh(client, credentials["refresh_token"])
        token = renewed["access_token"]
        self.image(token, self.session(token))
        self.run_cli("clients", "revoke", client, "--yes")
        self.assertEqual(self.rpc(self.mcp, HOST, token, "tools/list")[0], 401)
        self.refresh(client, renewed["refresh_token"], 400)

    def test_default_denied_and_resume_cannot_widen(self):
        self.start_images(False)
        client, credentials = self.pair()
        token = credentials["access_token"]
        session = self.session(token)
        self.assertNotIn("view_image", self.names(token, session))
        self.assertTrue(self.call(token, session, "view_image", {"path": "picture.png"})["isError"])
        self.run_cli("down")
        self.process.wait(timeout=8)
        config = self.home / ".config/veyl/clients.json"
        if not config.exists():
            config = self.home / ".local/state/veyl/clients.json"
        self.assertTrue(config.is_file(), config)
        before = config.read_bytes()
        self.run_cli(*self.command, "--workspace-images", ok=False)
        self.assertEqual(config.read_bytes(), before)
        # Even editing the saved JSON cannot silently widen a durable issuer.
        document = json.loads(before)
        document["oauth"]["workspace_images"] = True
        try:
            config.write_text(json.dumps(document))
            self.run_cli(*self.command, ok=False)
        finally:
            config.write_bytes(before)
        self.process, self.mcp, _, _ = self.start_bg(*self.command)
        renewed = self.refresh(client, credentials["refresh_token"])
        token = renewed["access_token"]
        self.assertNotIn("view_image", self.names(token, self.session(token)))

if __name__ == "__main__":
    suite = unittest.TestSuite(OAuthImage(name) for name in (
        "test_approved_scope_survives_restart_and_revocation",
        "test_default_denied_and_resume_cannot_widen",
    ))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
