#!/usr/bin/env python3
"""Correlate real HTTP/1 replies and interrupted OAuth jobs on localhost."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import http.client
import json
import socket
import struct
import threading
import time
import unittest

from connection_code import HOST
from global_authorization import GlobalAuthorization


class TransportLifecycle(GlobalAuthorization):
    def test_transport_correlation_and_recovery(self):
        self.env["VEYL_OAUTH_HTTP_TRACE"] = "1"
        self.env["VEYL_YOLO_NATIVE_SUDO"] = "1"
        self.prep(initial_mode="yolo", workspace_jobs=True)
        logs = []
        reader = threading.Thread(target=lambda: logs.append(self.process.stderr.read()), daemon=True)
        reader.start()
        host, port = self.mcp.rsplit(":", 1)
        addr = (host, int(port))
        try:
            # One accepted socket fails before the router, after a partial header.
            with socket.create_connection(addr, timeout=8) as conn:
                conn.sendall(b"GET / HTTP/1.1\r\n")
                self.assertEqual(conn.recv(1024), b"")

            _, issued = self.pair("correlation fixture")
            access = issued["access_token"]
            sid = self.session(access)
            args = {"command": "printf once >> trace-effect.txt; sleep 1.5",
                    "request_id": "private-request-canary", "wait_seconds": 2}
            payload = json.dumps({"jsonrpc": "2.0", "id": "private-rpc-canary",
                                  "method": "tools/call", "params": {
                                      "name": "task_run", "arguments": args}})
            headers = {"Host": HOST, "X-Forwarded-Host": HOST, "X-Forwarded-Proto": "https",
                       "X-Forwarded-For": "203.0.113.42", "Tailscale-Funnel-Request": "?1",
                       "Content-Type": "application/json", "Authorization": "Bearer " + access,
                       "Mcp-Session-Id": sid, "Content-Length": str(len(payload))}
            with socket.create_connection(addr, timeout=5) as conn:
                wire = "POST /mcp HTTP/1.1\r\n" + "".join(
                    f"{key}: {value}\r\n" for key, value in headers.items())
                conn.sendall((wire + "\r\n" + payload).encode())
                effect = self.workspace / "trace-effect.txt"
                deadline = time.monotonic() + 1.4
                while not effect.exists() or not effect.stat().st_size:
                    self.assertLess(time.monotonic(), deadline, "Command effect never reached")
                    time.sleep(.01)
                # Close with a reset while the tool is still waiting for the job.
                conn.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))

            sid = self.session(access)
            recovered = self.tool_json(access, sid, "job_status", {"request_id": args["request_id"]})
            replay = self.tool_json(access, sid, "task_run", args)
            self.assertTrue(replay["idempotent_replay"], replay)
            self.assertEqual(replay["job_id"], recovered["job_id"])
            self.assertEqual(replay["exit_code"], 0, replay)
            self.assertEqual(effect.read_bytes(), b"once")

            path = "/.well-known/oauth-authorization-server"
            with ThreadPoolExecutor(max_workers=6) as pool:
                replies = list(pool.map(lambda _: self.request("GET", path, headers={
                    "X-Veyl-Request-Id": "private-header-canary",
                }), range(6)))
            replies.append(self.request("HEAD", path))
            ids = []
            for status, response_headers, _ in replies:
                self.assertEqual(status, 200)
                value = {key.lower(): value for key, value in response_headers.items()}["x-veyl-request-id"]
                self.assertTrue(value.isdecimal())
                ids.append(value.encode())
            self.assertEqual(len(set(ids)), len(replies))
            self.assertEqual(replies[-1][2], b"")

            # Both existing timers use five seconds. Either body validation
            # or the outer deadline can win when they expire on the same tick.
            with closing(http.client.HTTPConnection(host, int(port), timeout=8)) as conn:
                conn.request("POST", "/mcp", b"{", {**headers, "Content-Length": "64",
                                                  "Mcp-Session-Id": sid})
                expired = conn.getresponse()
                deadline_status = expired.status
                self.assertIn(deadline_status, (400, 408))
                self.assertEqual(expired.read(), {
                    400: b"Invalid request body", 408: b"Request timed out",
                }[deadline_status])
                deadline_id = expired.getheader("X-Veyl-Request-Id")
        finally:
            self.run_cli("down")
            self.assertEqual(self.process.wait(timeout=10), 0)
            reader.join(timeout=5)
        self.assertFalse(reader.is_alive())
        log = logs[0]
        for secret in (b"private-", access.encode(), sid.encode()):
            self.assertNotIn(secret, log)
        traces = defaultdict(list)
        for line in log.splitlines():
            if line.startswith((b"VEYL_OAUTH_HTTP ", b"VEYL_OAUTH_TRANSPORT ")):
                fields = dict(field.split(b"=", 1) for field in line.split()[1:])
                traces[fields[b"id"]].append(fields)
        for request in ids:
            events = traces[request]
            self.assertEqual([item[b"event"] for item in events],
                             [b"tcp_accept", b"start", b"end", b"response", b"body", b"close"], events)
            self.assertEqual(events[3][b"status"], b"200")
            self.assertEqual(events[4][b"detail"], b"empty" if request == ids[-1] else b"frame_polled")
            self.assertEqual(events[-1][b"detail"], b"complete")
        timeout, = [events for events in traces.values()
                    if any(item.get(b"detail") == b"timeout" for item in events)]
        self.assertEqual([item[b"event"] for item in timeout], [b"tcp_accept", b"http_error", b"close"])
        interrupted = [events for request, events in traces.items() if
                       request != (deadline_id or "").encode() and
                       any(item.get(b"stage") == b"mcp_dispatch" for item in events) and
                       any(item[b"event"] == b"http_error" for item in events)]
        self.assertEqual(len(interrupted), 1, interrupted)
        self.assertEqual(interrupted[0][0][b"event"], b"tcp_accept")
        self.assertEqual(interrupted[0][-1][b"detail"], b"error")
        self.assertIsNotNone(deadline_id)
        events = traces[deadline_id.encode()]
        handler_event, detail = (b"aborted", b"deadline") if deadline_status == 408 else (b"end", b"handler")
        self.assertTrue(any(item[b"event"] == handler_event and item[b"stage"] == b"mcp_dispatch"
                            for item in events), events)
        self.assertTrue(any(item[b"event"] == b"response" and
                            item[b"status"] == str(deadline_status).encode() and
                            item[b"detail"] == detail for item in events), events)
        self.assertEqual(events[-1][b"event"], b"close")
        print(f"Stalled body returned HTTP {deadline_status}, trace {deadline_id}", flush=True)


if __name__ == "__main__":
    test = TransportLifecycle("test_transport_correlation_and_recovery")
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite([test])).wasSuccessful())
