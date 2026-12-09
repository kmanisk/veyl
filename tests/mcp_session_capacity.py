#!/usr/bin/env python3
"""Bounded session-capacity regression using isolated synthetic bearer clients."""
import concurrent.futures
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import unittest

BIN = Path(sys.argv.pop(1)).resolve()
TOKENS = ["a3" * 32, "b4" * 32]
INIT = {"jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                   "clientInfo": {"name": "capacity-fixture", "version": "1"}}}


class Capacity(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="veyl-session-capacity-")
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        state, workspace = root / "state", root / "workspace"
        state.mkdir(mode=0o700)
        workspace.mkdir(mode=0o700)
        audit = state / "audit.jsonl"
        audit.touch(mode=0o600)
        config = state / "clients.json"
        config.write_text(json.dumps({
            "policy_version": 4, "audit_log": str(audit),
            "audit_retain_history": False, "admin_listen": "127.0.0.1:0",
            "clients": [{"id": f"client-{i}", "root": str(workspace),
                "token_sha256": hashlib.sha256(token.encode()).hexdigest(),
                "expires_at_unix_seconds": int(time.time()) + 1800,
                "mode": "standard", "disabled": False,
                "tools": ["read_file"], "allowed_servers": []}
                for i, token in enumerate(TOKENS)]
        }))
        config.chmod(0o600)
        self.log = root / "gateway.log"
        env = dict(os.environ, HOME=str(root))
        env.pop("MCP_GATEWAY_CONFIG", None)
        env.pop("VEYL_OAUTH_HTTP_TRACE", None)
        with self.log.open("wb") as output:
            self.proc = subprocess.Popen([str(BIN), "http", "--listen", "127.0.0.1:0",
                "--config", str(config)], env=env, stdout=subprocess.DEVNULL, stderr=output)
        self.addCleanup(self.stop)
        until = time.monotonic() + 10
        while time.monotonic() < until:
            match = re.search(rb"MCP_HTTP_LISTEN=127\.0\.0\.1:(\d+)", self.log.read_bytes())
            if match:
                self.port = int(match.group(1))
                return
            self.assertIsNone(self.proc.poll(), self.log.read_text())
            time.sleep(.025)
        self.fail("Listener did not become ready")

    def stop(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=3)

    def request(self, payload=INIT, session=None, client=0, method="POST"):
        headers = {"Content-Type": "application/json", "Authorization": "Bearer " + TOKENS[client]}
        if session:
            headers["Mcp-Session-Id"] = session
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=8)
        try:
            conn.request(method, "/mcp", json.dumps(payload) if method == "POST" else None, headers)
            reply = conn.getresponse()
            return reply.status, reply.getheader("Mcp-Session-Id"), reply.read()
        finally:
            conn.close()

    def allocate(self, count):
        def open_one(i):
            status, sid, body = self.request(client=i % 2)
            self.assertEqual(status, 200, (i, status, body))
            self.assertIsNotNone(sid)
            return sid
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
            ids = list(pool.map(open_one, range(count)))
        self.assertEqual(len(set(ids)), count)
        return ids

    def test_beyond_legacy_capacity(self):
        ids = self.allocate(256)
        for i in (0, 127, 128, 255):
            self.assertEqual(self.request({"jsonrpc": "2.0", "method": "notifications/initialized"},
                session=ids[i], client=i % 2)[0], 202)
            self.assertEqual(self.request({"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
                session=ids[i], client=i % 2)[0], 200)
            self.assertEqual(self.request({"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
                session=ids[i], client=1-i % 2)[0], 403)

    def test_hard_bound_and_safe_reclamation(self):
        ids = self.allocate(4096)
        status, sid, body = self.request()
        self.assertEqual((status, sid, body), (503, None, b"Session capacity reached"))
        self.assertEqual(self.request(session=ids[0], client=1, method="DELETE")[0], 403)
        self.assertEqual(self.request(session=ids[0], client=0, method="DELETE")[0], 204)
        status, new, body = self.request()
        self.assertEqual(status, 200, body)
        self.assertNotIn(new, ids)
        self.assertEqual(self.request(session=ids[0], method="DELETE")[0], 404)
        self.assertEqual(self.request(session=ids[1], client=1, method="DELETE")[0], 204)
        self.assertEqual(self.request(client=1)[0], 200)
        until = time.monotonic() + 2
        while b"MCP_UNAVAILABLE reason=session_capacity" not in self.log.read_bytes() and time.monotonic() < until:
            time.sleep(.025)
        log = self.log.read_bytes()
        self.assertIn(b"MCP_UNAVAILABLE reason=session_capacity", log)
        for token in TOKENS:
            self.assertNotIn(token.encode(), log)
        for sid in ids[:8]:
            self.assertNotIn(sid.encode(), log)


if __name__ == "__main__":
    unittest.main(verbosity=2)
