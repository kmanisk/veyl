#!/usr/bin/env python3
"""connect-r8 contract. Use a test-hooks Veyl binary and a disposable fixture.

Pass the executable first, then optionally a unittest method name.
The stale consent case also runs on the preserved r7 release as a negative
control. Crash and concurrent request cases require the r8 publication hooks.
"""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
import fcntl
import hashlib
import http.client
import json
import os
from pathlib import Path
import signal
import socket
import socketserver
import stat
import subprocess
import threading
import time
import unittest
from urllib.parse import parse_qs, urlencode, urlsplit

import connection_code as c


class GlobalAuthorization(c.ConnectionCode):
    VERIFIER = "a" * 43
    DISABLED = "1" * 64

    def prep(self, boundary=None, initial_mode="standard", workspace_jobs=False):
        self.run_cli("init", "--root", str(self.workspace))
        self.root = self.home / ".local/state/veyl"
        self.cfg = self.root / "clients.json"
        self.pending = self.root / ".clients.json.policy-pending"
        self.marker = self.tmp / "authorization-boundary"
        self.audit = self.root / "audit/events.jsonl"
        policy = self.document()
        policy["admin_listen"] = "127.0.0.1:0"
        policy["job_profiles"]["fixture-input"] = {
            "executable": "/usr/bin/cat", "args": [], "timeout_seconds": 30, "interactive": True,
        }
        policy["clients"].append(dict(
            policy["clients"][0],
            id="disabled",
            token_sha256=hashlib.sha256(self.DISABLED.encode()).hexdigest(),
        ))
        if workspace_jobs:
            policy["workspace"] = str(self.workspace)
            policy["tailscale_serve"] = {
                "hostname": c.HOST, "mcp_https_port": 443, "admin_https_port": 9443,
            }
            policy["oauth"] = {
                "enabled": True, "state_dir": str(self.root / "oauth"),
                "local_client": "veyl-oauth", "workspace_jobs": True,
            }
        self.cfg.write_text(json.dumps(policy))
        self.run_cli("mode", "disable", "disabled")
        self.static = (self.root / "dev.bearer").read_text().strip()
        self.env["XDG_RUNTIME_DIR"] = f"/run/user/{os.getuid()}"
        if initial_mode == "yolo":
            self.choose("yolo")
        self.daemon, sock = self.start_fake_tailscale()
        self.daemon.allow_shared = True
        self.serve_args = ("--tailscale", "--funnel-port", "443", "--funnel-socket",
                           str(sock), "--listen", f"127.0.0.1:{c.shared_oauth.reserved_free_port()}")
        self.command = ("up", "--root", str(self.workspace), *self.serve_args)
        self.restart(self.hook_env(boundary) if boundary else None)

    def restart(self, env=None, serve=False):
        command = ("serve", *self.serve_args) if serve else self.command
        self.process, self.mcp, self.admin, _ = self.start_bg(*command, env=env)
        self.addCleanup(self.process.stderr.close)
        self.addCleanup(self.process.stdout.close)

    def hook_env(self, boundary):
        return dict(self.env, VEYL_TEST_GLOBAL_AUTH_BOUNDARY=boundary,
                    VEYL_TEST_GLOBAL_AUTH_MARKER=str(self.marker))

    def document(self):
        return json.loads(self.cfg.read_text())

    def wait_boundary(self, boundary):
        deadline = time.monotonic() + 4
        while time.monotonic() < deadline and (not self.marker.exists() or not self.marker.stat().st_size):
            time.sleep(0.01)
        self.assertTrue(self.marker.exists(), "Writer failed to reach the durable boundary")
        self.assertEqual(self.marker.read_text(), boundary)
        self.assertEqual(stat.S_IMODE(self.pending.stat().st_mode), 0o600)
        pending_text = self.pending.read_text()
        self.assertTrue(
            pending_text == "@global-authorization"
            or pending_text.startswith("@global-authorization:")
        )

    def choose(self, mode, **kwargs):
        return self.run_cli(*self.mode_args(mode), **kwargs)

    @staticmethod
    def mode_args(mode):
        return (mode, "--yes") if mode == "yolo" else (mode,)

    def spawn_mode(self, mode, env=None):
        child = subprocess.Popen(
            [self.BIN, *self.mode_args(mode)], env=env or self.env,
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        self.procs.append(child)
        self.addCleanup(child.stdout.close)
        self.addCleanup(child.stderr.close)
        return child

    def pending_code(self, client, name):
        status, _, page = self.request("GET", self.authorize_path(client, self.VERIFIER, name))
        self.assertEqual(status, 200, page)
        return self.short_code(page)

    def issue_code(self, client, name):
        handle = self.pending_code(client, name)
        result = self.connect_terminal(handle, "--confirm-native")
        self.assertEqual(result.returncode, 0, result.stderr)
        return handle

    def pair(self, name):
        client = self.register(name)
        handle = self.issue_code(client, name)
        return client, self.exchange(client, self.finish(handle, name), self.VERIFIER)

    def tool_json(self, token, session, tool, args):
        result = self.call(token, session, tool, args)
        self.assertFalse(result["isError"], result)
        return json.loads(result["content"][0]["text"])

    def native_args(self):
        return {"argv": ["/usr/bin/printf", "authorization-canary"],
                "cwd": str(self.tmp), "timeout_seconds": 3}

    def expect_mode(self, access, session, mode):
        document = self.document()
        clients = {client["id"]: client for client in document["clients"]}
        self.assertEqual(document["default_mode"], mode)
        self.assertEqual(clients["dev"]["mode"], mode)
        self.assertTrue(clients["disabled"]["disabled"])
        self.assertEqual(clients["disabled"]["mode"], "standard")
        self.assertEqual(
            self.rpc(self.mcp, self.mcp, self.DISABLED, "initialize", via_tunnel=False)[0], 401
        )
        self.assertEqual(self.tool_json(access, session, "system_info", {})["effective_mode"], mode)
        result = self.call(access, session, "exec_command", self.native_args())
        self.assertEqual(result["isError"], mode == "standard", result)
        if mode == "yolo":
            payload = json.loads(result["content"][0]["text"])
            self.assertEqual(payload["stdout"], "authorization-canary")
            return payload["job_id"]
        return None

    def expect_quarantine(self, tokens, session, client, issued):
        access = tokens["access_token"]
        status, _, reply = self.rpc(self.mcp, c.HOST, access, "tools/call", {
            "name": "exec_command", "arguments": self.native_args(),
        }, session=session)
        self.assertEqual(status, 503, reply)
        self.refresh(client, tokens["refresh_token"], status=503)
        self.exchange(client, issued, self.VERIFIER, status=503)
        # Static handlers can wait for the policy lock. While the writer is
        # parked they must never return successful authorization.
        try:
            status, _, reply = self.rpc(self.mcp, self.mcp, self.static, "initialize",
                                        via_tunnel=False, timeout=0.25)
        except TimeoutError:
            pass
        else:
            self.assertIn(status, (401, 403, 503), reply)

    def dashboard_mode(self, mode, cookie, csrf, sent):
        with closing(http.client.HTTPConnection(self.admin, timeout=8)) as conn:
            conn.request("POST", "/api/dashboard/clients/mode",
                         json.dumps({"action": "default", "mode": mode, "confirm": True}), {
                             "Host": self.admin, "Origin": f"http://{self.admin}",
                             "Content-Type": "application/json", "Cookie": cookie,
                             "X-CSRF-Token": csrf,
                         })
            sent.set()
            response = conn.getresponse()
            return response.status, response.read()

    def concurrent(self, first, second):
        self.prep("oauth", initial_mode="yolo" if first == "standard" else "standard")
        _, tokens = self.pair("concurrent")
        cookie, csrf = self.pair_dashboard(self.admin)
        access = tokens["access_token"]
        session = self.session(access)
        command = self.spawn_mode(first)
        self.wait_boundary("oauth")
        sent = threading.Event()
        with ThreadPoolExecutor(max_workers=1) as workers:
            other = workers.submit(self.dashboard_mode, second, cookie, csrf, sent)
            try:
                self.assertTrue(sent.wait(2))
                self.assertEqual(self.rpc(self.mcp, c.HOST, access, "tools/list", session=session)[0], 503)
            finally:
                self.marker.with_suffix(".release").touch()
            status, body = other.result(timeout=8)
        stdout, stderr = command.communicate(timeout=6)
        self.assertIn(command.returncode, (0, 1), (stdout, stderr))
        self.assertIn(status, (200, 400, 409, 503), body)
        if status == 200:
            self.expect_mode(access, session, second)
        else:
            self.expect_mode(access, session, first if command.returncode == 0 else self.document()["default_mode"])
        self.assertFalse(self.pending.exists())

    def test_cli_yolo_then_dashboard_standard(self):
        self.concurrent("yolo", "standard")

    def test_cli_standard_then_dashboard_yolo(self):
        self.concurrent("standard", "yolo")

    def test_crash(self):
        target, boundary, stopped = self.crash_case
        with self.subTest(target=target, boundary=boundary, stopped=stopped):
            self.prep(None if stopped else boundary,
                      initial_mode="yolo" if target == "standard" else "standard")
            client, tokens = self.pair("recover")
            old = tokens["access_token"]
            if stopped:
                self.run_cli("down")
                self.assertEqual(self.process.wait(timeout=8), 0)
                session = issued = None
            else:
                session = self.session(old)
                self.expect_mode(old, session, "yolo" if target == "standard" else "standard")
                issued = self.finish(self.issue_code(client, "before-crash"), "before-crash")
            command = self.spawn_mode(target, self.hook_env(boundary) if stopped else None)
            self.wait_boundary(boundary)
            if not stopped:
                self.expect_quarantine(tokens, session, client, issued)
            pending_text = self.pending.read_text().strip()
            if ":" in pending_text:
                generation = pending_text.split(":")[-1]
            else:
                audit_records = [json.loads(line) for line in self.audit.read_text().splitlines()]
                generation = [rec for rec in audit_records if rec.get("tool") == "global_authorization" and rec.get("phase") == "intent"][-1]["policy_revision"]
            victim = command if stopped else self.process
            victim.kill()
            self.assertEqual(victim.wait(timeout=5), -signal.SIGKILL)
            if not stopped:
                command.communicate(timeout=6)
                self.assertNotEqual(command.returncode, 0)
                # The detached ingress guard owns the old listener until its
                # compare-and-set route cleanup is complete. Use a new port.
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline:
                    try:
                        self.assert_routes_disabled(self.daemon)
                    except AssertionError:
                        time.sleep(0.02)
                    else:
                        break
                self.assert_routes_disabled(self.daemon)
            self.restart(serve=True)
            self.assertFalse(self.pending.exists())
            session = self.session(old)
            self.expect_mode(old, session, "standard")
            refreshed = self.refresh(client, tokens["refresh_token"])
            self.expect_mode(refreshed["access_token"], session, "standard")
            audit = [json.loads(line) for line in self.audit.read_text().splitlines()]
            records = [rec for rec in audit if rec["tool"] == "global_authorization"]
            attempted = [rec for rec in records if rec["policy_revision"] == generation]
            expected = ["intent", "success"] if boundary == "audited" else ["intent"]
            self.assertEqual([rec["phase"] for rec in attempted], expected)
            self.assertTrue(any(rec["recovers_policy_revision"] == generation
                                and rec["phase"] == "success" for rec in records))
            self.assertIn("VALID", self.run_cli("audit", "verify", "--config", str(self.cfg)).stdout)

    def test_stale_approval_issued_code_and_delivery(self):
        self.prep()
        self.choose("yolo")
        cookie, csrf = self.pair_dashboard(self.admin)
        client = self.register("stale")
        target = self.pending_code(client, "stale")
        status, info = self.dashboard_oauth(self.admin, cookie, csrf,
                                           {"action": "inspect", "request": target, "mode": "yolo"})
        self.assertEqual(status, 200, info)
        request = {key: info[key] for key in ("client_id", "redirect_uri", "resource",
                                              "local_client", "scope_fingerprint", "mode")}
        request.update(action="approve", request=target, confirm=True)
        delivered_client = self.register("delivered")
        delivered = self.finish(self.issue_code(delivered_client, "delivered"), "delivered")
        waiting_client = self.register("waiting-delivery")
        waiting = self.issue_code(waiting_client, "waiting-delivery")
        self.choose("standard")

        status, body = self.dashboard_oauth(self.admin, cookie, csrf, request)
        self.assertIn(status, (400, 403, 409), body)
        for client_id, code in [(delivered_client, delivered), (waiting_client, None)]:
            if code is None:
                proof = hashlib.sha256(waiting.encode()).hexdigest()
                status, headers, reply = self.request("GET", "/oauth/authorize?continue=" + proof)
                if status != 303:
                    self.assertIn(status, (400, 409), reply)
                    continue
                callback = next(value for key, value in headers.items() if key.lower() == "location")
                code = parse_qs(urlsplit(callback).query)["code"][0]
            status, _, raw = self.request("POST", "/oauth/token", urlencode({
                "grant_type": "authorization_code", "client_id": client_id, "code": code,
                "code_verifier": self.VERIFIER, "resource": c.RESOURCE, "redirect_uri": c.REDIRECT,
            }), c.FORM)
            if status == 200:
                access = json.loads(raw)["access_token"]
                self.expect_mode(access, self.session(access), "standard")
            else:
                self.assertEqual(status, 400, raw)

        # A new inspection and confirmation under Standard can still pair.
        result = self.connect_terminal(target)
        self.assertEqual(result.returncode, 0, result.stderr)
        renewed = self.exchange(client, self.finish(target, "stale"), self.VERIFIER)
        self.expect_mode(renewed["access_token"], self.session(renewed["access_token"]), "standard")

    def test_persistent_targeted_mode_and_job_ownership(self):
        self.prep(workspace_jobs=True)
        cid, first = self.pair("owner")
        _, second = self.pair("other")
        access, other = first["access_token"], second["access_token"]
        session, other_session = self.session(access), self.session(other)
        self.choose("standard")
        self.expect_mode(access, session, "standard")
        self.run_cli("mode", "yolo", cid, "--yes")
        self.assertEqual(self.document()["default_mode"], "standard")
        job = self.tool_json(access, session, "exec_command", self.native_args())
        self.assertEqual(job["stdout"], "authorization-canary")
        self.expect_mode(other, other_session, "standard")
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8), 0)
        self.restart(serve=True)
        fresh = self.refresh(cid, first["refresh_token"])["access_token"]
        session = self.session(fresh)
        self.assertEqual(self.tool_json(fresh, session, "system_info", {})["effective_mode"], "yolo")
        self.choose("standard")
        self.expect_mode(fresh, session, "standard")
        args = {"job_id": job["job_id"]}
        self.assertEqual(self.tool_json(fresh, session, "job_status", args)["job_id"], job["job_id"])
        self.assertTrue(self.call(other, self.session(other), "job_status", args)["isError"])
        self.choose("yolo")
        self.expect_mode(fresh, session, "yolo")

    def test_stopped_global_elevation_and_downgrade(self):
        self.prep()
        cid, tokens = self.pair("stopped")
        for mode in ("yolo", "standard"):
            self.run_cli("down")
            self.assertEqual(self.process.wait(timeout=8), 0)
            self.choose(mode)
            self.restart(serve=True)
            access = tokens["access_token"]
            self.expect_mode(access, self.session(access), mode)
            tokens = self.refresh(cid, tokens["refresh_token"])
            self.expect_mode(tokens["access_token"], self.session(tokens["access_token"]), mode)

    def test_native_process_input_after_global_downgrade(self):
        self.prep(initial_mode="yolo", workspace_jobs=True)
        _, tokens = self.pair("native-process")
        access = tokens["access_token"]
        session = self.session(access)
        job = self.tool_json(access, session, "process_start", {"profile": "fixture-input"})["job_id"]
        args = {"job_id": job}
        deadline = time.monotonic() + 5
        while self.tool_json(access, session, "job_status", args)["state"] != "running":
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.03)
        accepted = self.tool_json(access, session, "process_input", dict(args, sequence=0, data="before\n"))
        self.assertEqual(accepted["next_sequence"], 1)
        self.choose("standard")
        denied = self.call(access, session, "process_input", dict(args, sequence=1, data="after\n"))
        self.assertTrue(denied["isError"], denied)
        self.assertEqual(self.tool_json(access, session, "job_status", args)["job_id"], job)

    @contextmanager
    def held_control(self, match):
        sock_path = self.root / "control.sock"
        real_path = self.root / "control.sock.real"
        sock_path.rename(real_path)
        held = threading.Event()
        release = threading.Event()
        finished = threading.Event()

        class Handler(socketserver.StreamRequestHandler):
            def handle(self):
                data = self.rfile.readline(8192)
                payload = json.loads(data)
                hold = match(payload) and not held.is_set()
                try:
                    if hold:
                        held.set()
                        release.wait(8)
                    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as upstream:
                        upstream.settimeout(8)
                        upstream.connect(str(real_path))
                        upstream.sendall(data)
                        with upstream.makefile("rb") as reply:
                            self.wfile.write(reply.readline(65536))
                finally:
                    if hold:
                        finished.set()

        server = socketserver.ThreadingUnixStreamServer(str(sock_path), Handler)
        server.daemon_threads = True
        os.chmod(sock_path, 0o600)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield held, release, finished
        finally:
            release.set()
            server.shutdown()
            server.server_close()
            thread.join(timeout=2)
            if real_path.exists():
                sock_path.unlink(missing_ok=True)
                real_path.rename(sock_path)

    def test_held_control_older_yolo_rejected_after_newer_standard(self):
        self.prep()
        cid, tokens = self.pair("race")
        access = tokens["access_token"]
        session = self.session(access)
        self.expect_mode(access, session, "standard")
        with self.held_control(lambda p: p.get("action") == "global_mode" and p.get("mode") == "yolo") as (held, release, finished):
            older_yolo = self.spawn_mode("yolo")
            self.assertTrue(held.wait(4), "Held control socket never received older yolo request")
            self.choose("standard")
            release.set()
            self.assertTrue(finished.wait(4))
            stdout, stderr = older_yolo.communicate(timeout=6)
            self.assertNotEqual(older_yolo.returncode, 0, (stdout, stderr))
        self.expect_mode(access, session, "standard")
        renewed = self.refresh(cid, tokens["refresh_token"])["access_token"]
        self.expect_mode(renewed, self.session(renewed), "standard")

    def test_control_socket_missing_or_stale_precondition_rejected(self):
        self.prep()
        cid, tokens = self.pair("precond")
        access = tokens["access_token"]
        session = self.session(access)
        self.expect_mode(access, session, "standard")

        def send_control(cmd):
            sock_path = self.root / "control.sock"
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                s.settimeout(5)
                s.connect(str(sock_path))
                s.sendall(json.dumps(cmd).encode() + b"\n")
                with s.makefile("rb") as f:
                    return json.loads(f.readline().decode())

        # Missing precondition -> 409
        reply = send_control({"action": "global_mode", "config": str(self.cfg), "mode": "yolo", "confirm": True})
        self.assertEqual(reply["status"], 409, reply)
        self.assertIn("Missing or invalid", reply["body"]["error"])

        # Stale precondition -> 409
        policy_sha = hashlib.sha256(self.cfg.read_bytes()).hexdigest()
        reply = send_control({
            "action": "global_mode", "config": str(self.cfg), "mode": "yolo", "confirm": True,
            "expected_generation": "0" * 32,
            "expected_policy_sha256": policy_sha,
        })
        self.assertEqual(reply["status"], 409, reply)
        self.assertIn("Stale global authorization decision", reply["body"]["error"])

        # Stale sha precondition -> 409
        reply = send_control({
            "action": "global_mode", "config": str(self.cfg), "mode": "yolo", "confirm": True,
            "expected_generation": None,
            "expected_policy_sha256": "0" * 64,
        })
        self.assertEqual(reply["status"], 409, reply)
        self.assertIn("Stale global authorization decision", reply["body"]["error"])

        self.expect_mode(access, session, "standard")

    def hold_admission_boundary(self, target, kill):
        lock_path = Path(self.document()["oauth"]["state_dir"]) / ".oauth-admission-lock"
        with lock_path.open("rb") as lock_fd:
            fcntl.flock(lock_fd.fileno(), fcntl.LOCK_SH)
            cli = self.spawn_mode(target)
            deadline = time.monotonic() + 2.5
            while time.monotonic() < deadline:
                if self.pending.exists() and (self.pending.read_text() == "@global-authorization" or self.pending.read_text().startswith("@global-authorization:")):
                    break
                if cli.poll() is not None:
                    self.fail(f"Transition exited before global pending marker: {cli.stderr.read()}")
                time.sleep(0.005)
            else:
                self.fail("Never observed durable pending global authorization marker")
            if kill:
                self.process.kill()
                self.process.wait(timeout=5)
            out, err = cli.communicate(timeout=10)
            self.assertNotEqual(cli.returncode, 0, (out, err))
            self.assertTrue(self.pending.exists())

    def assert_boundary_recovered(self, cid, tokens):
        renewed = self.refresh(cid, tokens["refresh_token"])["access_token"]
        self.expect_mode(renewed, self.session(renewed), "standard")
        self.assertFalse(self.pending.exists())

    def test_admission_lock_elevation_kill(self):
        self.prep(initial_mode="standard")
        cid, tokens = self.pair("admit-elev")
        self.hold_admission_boundary("yolo", kill=True)
        try:
            self.restart()
        except RuntimeError:
            self.choose("standard")
            self.restart()
        self.assert_boundary_recovered(cid, tokens)

    def test_admission_lock_downgrade_kill(self):
        self.prep(initial_mode="yolo")
        cid, tokens = self.pair("admit-down")
        self.hold_admission_boundary("standard", kill=True)
        try:
            self.restart()
        except RuntimeError:
            self.choose("standard")
            self.restart()
        self.assert_boundary_recovered(cid, tokens)

    def test_admission_lock_live_quarantine_recovery(self):
        self.prep(initial_mode="yolo")
        cid, tokens = self.pair("admit-live")
        access = tokens["access_token"]
        session = self.session(access)
        self.hold_admission_boundary("standard", kill=False)
        self.assertEqual(self.rpc(self.mcp, c.HOST, access, "tools/call", {
            "name": "exec_command", "arguments": self.native_args(),
        }, session=session)[0], 503)
        self.refresh(cid, tokens["refresh_token"], status=503)
        self.choose("standard")
        self.assert_boundary_recovered(cid, tokens)


if __name__ == "__main__":
    import sys

    suite = unittest.TestSuite()
    release_safe = (
        "test_stale_approval_issued_code_and_delivery",
        "test_persistent_targeted_mode_and_job_ownership",
        "test_stopped_global_elevation_and_downgrade",
        "test_native_process_input_after_global_downgrade",
        "test_held_control_older_yolo_rejected_after_newer_standard",
        "test_control_socket_missing_or_stale_precondition_rejected",
        "test_admission_lock_elevation_kill",
        "test_admission_lock_downgrade_kill",
        "test_admission_lock_live_quarantine_recovery",
    )
    cases = (
        "test_cli_yolo_then_dashboard_standard",
        "test_cli_standard_then_dashboard_yolo",
        *release_safe,
    )
    requested = sys.argv[1:]
    if requested == ["--release-only"]:
        requested = list(release_safe)
        include_crash = False
    else:
        include_crash = not requested or "test_crash" in requested
    for case in requested or cases:
        if case != "test_crash":
            suite.addTest(GlobalAuthorization(case))
    if include_crash:
        for target in ("yolo", "standard"):
            for boundary in ("pending", "oauth_intent", "oauth", "policy", "generation", "audited"):
                for stopped in (False, True):
                    test = GlobalAuthorization("test_crash")
                    test.crash_case = target, boundary, stopped
                    suite.addTest(test)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
