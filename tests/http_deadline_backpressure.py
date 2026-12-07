#!/usr/bin/env python3
"""Exercise actual handler deadlines with a deliberately blocked/broken stderr.
Required admission logging fails closed rather than wedging the HTTP runtime.
Only disposable localhost processes, synthetic credentials and policy locks.
"""
from concurrent.futures import ThreadPoolExecutor
import fcntl
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import select
import subprocess
import tempfile
import time
import unittest

TOKEN = "ec" * 32

class DeadlineBackpressure(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="veyl-deadline-sink-")
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        state = self.base / "state"
        state.mkdir(mode=0o700)
        ws = self.base / "workspace"
        ws.mkdir(mode=0o700)
        audit = state / "audit.jsonl"
        audit.touch(mode=0o600)
        self.config = state / "clients.json"
        self.config.write_text(json.dumps({
            "policy_version": 4, "audit_log": str(audit),
            "admin_listen": "127.0.0.1:0",
            "clients": [{"id": "primary", "root": str(ws),
                "token_sha256": hashlib.sha256(TOKEN.encode()).hexdigest(),
                "expires_at_unix_seconds": int(time.time()) + 600,
                "mode": "standard", "disabled": False,
                "tools": ["read_file"], "allowed_servers": []}]
        }))
        self.config.chmod(0o600)
        self.r, self.w = os.pipe()
        self.addCleanup(self.close_pipes)
        fcntl.fcntl(self.r, fcntl.F_SETPIPE_SZ, 4096)
        env = dict(os.environ, HOME=str(self.base))
        env.pop("VEYL_OAUTH_HTTP_TRACE", None)
        self.proc = subprocess.Popen(
            [os.environ["MCP_GATEWAY_BIN"], "http", "--listen", "127.0.0.1:0",
             "--config", str(self.config)], env=env, stdout=subprocess.DEVNULL,
            stderr=self.w)
        self.addCleanup(self.stop)
        data = b""
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            readable, _, _ = select.select([self.r], [], [], .1)
            if readable:
                data += os.read(self.r, 4096)
            match = re.search(rb"MCP_HTTP_LISTEN=127\.0\.0\.1:(\d+)", data)
            if match:
                self.port = int(match.group(1))
                break
        else:
            self.fail("No listener readiness")
        self.lock = state / ".clients.json.policy-lock"
        self.assertTrue(self.lock.exists())
        self.assertEqual(self.initialize()[0], 200)
        self.drain()

    def stop(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=2)

    def close_pipes(self):
        for fd in (self.r, self.w):
            if fd is not None:
                os.close(fd)

    def drain(self):
        data = b""
        while select.select([self.r], [], [], 0)[0]:
            chunk = os.read(self.r, 4096)
            if not chunk:
                break
            data += chunk
        return data

    def initialize(self, token=TOKEN, timeout=8):
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=timeout)
        try:
            conn.request("POST", "/mcp", json.dumps({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                    "clientInfo": {"name": "deadline-sink", "version": "1"}}}),
                {"Content-Type": "application/json", "Authorization": "Bearer "+token})
            start = time.monotonic()
            reply = conn.getresponse()
            return reply.status, reply.read(), time.monotonic()-start
        finally:
            conn.close()

    def assert_deadline(self, result):
        status, body, elapsed = result
        self.assertEqual(status, 408, (status, body, elapsed))
        self.assertGreaterEqual(elapsed, 4.5)
        self.assertLess(elapsed, 7.5)

    def test_full_pipe_real_deadlines_and_recovery(self):
        with self.lock.open("rb") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            # Fill the pipe without changing flags on the gateway's descriptor.
            size = fcntl.fcntl(self.r, fcntl.F_GETPIPE_SZ)
            self.assertEqual(os.write(self.w, b"x" * size), size)
            with ThreadPoolExecutor(max_workers=8) as pool:
                results = list(pool.map(lambda _: self.initialize(), range(8)))
            for result in results:
                self.assert_deadline(result)
        # A required log is unavailable, so authenticated admission must fail
        # closed quickly (not queue-success, not a hung event loop).
        status, body, elapsed = self.initialize(timeout=3)
        self.assertEqual(status, 503, (status, body))
        self.assertLess(elapsed, 2.5)
        self.assertIsNone(self.proc.poll())
        # Optional rejection diagnostics cannot block even with the sink full.
        self.assertEqual(self.initialize(token="bad", timeout=3)[0], 401)
        data = self.drain()
        until = time.monotonic()+5
        while time.monotonic() < until:
            data += self.drain()
            status, _, _ = self.initialize(timeout=3)
            if status == 200:
                break
        self.assertEqual(status, 200)
        data += self.drain()
        self.assertIn(b"<4>MCP_HTTP_DEADLINE budget_seconds=5 tracked_tool_call=false route=static", data)
        self.assertNotIn(TOKEN.encode(), data)

    def test_broken_pipe_real_deadline_and_fail_closed(self):
        with self.lock.open("rb") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            # A real HTTP deadline must survive EPIPE on the logging sink.
            os.close(self.r)
            self.r = None
            self.assert_deadline(self.initialize())
        status, _, elapsed = self.initialize(timeout=3)
        self.assertEqual(status, 503)
        self.assertLess(elapsed, 2.5)
        self.assertEqual(self.initialize(token="bad", timeout=3)[0], 401)
        self.assertIsNone(self.proc.poll())

if __name__ == "__main__":
    unittest.main(verbosity=2)
