#!/usr/bin/env python3
"""Reproducible acceptance suite for safe OAuth optional-scope reauthorization."""

import hashlib
import json
import os
from pathlib import Path
import pty
import select
import shutil
import subprocess
import time
import unittest

from global_authorization import GlobalAuthorization
import connection_code as c
from upstream_workspace import PEER


NODE_UTILS_PEER = """#!/usr/bin/env python3
import json
import sys


def respond(mid, result):
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": mid, "result": result}) + "\\n")
    sys.stdout.flush()


for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    req = json.loads(line)
    mid = req.get("id")
    method = req.get("method")
    if method == "initialize":
        respond(mid, {"protocolVersion": "2025-11-25", "serverInfo": {"name": "node-utils", "version": "1.0"}, "capabilities": {"tools": {}}})
    elif method == "tools/list":
        respond(mid, {"tools": [{
            "name": "json_summary",
            "description": "Summarize JSON keys",
            "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]},
        }]})
    elif method == "tools/call":
        name = req["params"]["name"]
        args = req["params"].get("arguments") or {}
        if name == "json_summary":
            parsed = json.loads(args["text"])
            respond(mid, {"isError": False, "content": [{"type": "text", "text": json.dumps({"keys": sorted(parsed.keys())})}]})
        else:
            respond(mid, {"isError": True, "content": [{"type": "text", "text": "unknown tool"}]})
"""


class OAuthScopeReauthorize(GlobalAuthorization):
    def run_interactive_connect(self, code, reply):
        master, slave = pty.openpty()
        proc = subprocess.Popen(
            [self.BIN, "connect", code],
            env=self.env,
            stdin=slave,
            stdout=slave,
            stderr=slave,
            close_fds=True,
        )
        os.close(slave)
        output = bytearray()
        sent = False
        deadline = time.monotonic() + 10.0
        try:
            while time.monotonic() < deadline:
                ready, _, _ = select.select([master], [], [], 0.2)
                if ready:
                    try:
                        chunk = os.read(master, 4096)
                    except OSError:
                        break
                    if not chunk:
                        break
                    output.extend(chunk)
                    if not sent and b"[y/N]" in output:
                        os.write(master, (reply + "\n").encode())
                        sent = True
                elif proc.poll() is not None:
                    break
            proc.wait(timeout=5)
            while True:
                ready, _, _ = select.select([master], [], [], 0.05)
                if not ready:
                    break
                try:
                    chunk = os.read(master, 4096)
                except OSError:
                    break
                if not chunk:
                    break
                output.extend(chunk)
        finally:
            os.close(master)
        return proc.returncode, output.decode("utf-8", errors="replace")

    def tool_names(self, token, session):
        status, _, payload = self.rpc(
            self.mcp, c.HOST, token, "tools/list", {}, session=session
        )
        self.assertEqual(status, 200, payload)
        return {tool["name"]: tool for tool in payload["result"]["tools"]}

    def static_session(self):
        status, sid, payload = self.rpc(
            self.mcp,
            self.mcp,
            self.static,
            "initialize",
            {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "static-fixture", "version": "1"},
            },
            via_tunnel=False,
        )
        self.assertEqual(status, 200, payload)
        self.assertIsNotNone(sid)
        self.assertEqual(
            self.rpc(self.mcp, self.mcp, self.static, "notifications/initialized", session=sid, via_tunnel=False)[0],
            202,
        )
        return sid

    def static_call(self, sid, name, args):
        status, _, payload = self.rpc(
            self.mcp,
            self.mcp,
            self.static,
            "tools/call",
            {"name": name, "arguments": args},
            session=sid,
            via_tunnel=False,
        )
        self.assertEqual(status, 200, payload)
        return payload["result"]

    def assert_no_workspace_access(self, token, session, name, args):
        res = self.call(token, session, name, args)
        if res.get("isError", False):
            return
        payload = json.loads(res["content"][0]["text"])
        self.assertFalse(payload.get("workspace", True), payload)
        self.assertFalse(payload.get("visible", True), payload)
        self.assertNotIn("content", payload)
        self.assertNotIn("files", payload)
    def call_json(self, token, session, name, args, ok=True):
        res = self.call(token, session, name, args)
        self.assertEqual(not res.get("isError", False), ok, res)
        return json.loads(res["content"][0]["text"]) if ok else res

    def setup_migrated_fixture(self):
        self.run_cli("init", "--root", str(self.workspace))
        self.root = self.home / ".local/state/veyl"
        self.cfg = self.root / "clients.json"
        self.pending = self.root / ".clients.json.policy-pending"
        self.marker = self.tmp / "authorization-boundary"
        self.audit = self.root / "audit/events.jsonl"
        self.shared_oauth_dir = self.root / "oauth-shared-443"

        self.scope = self.workspace / "project"
        self.scope.mkdir(mode=0o700)
        self.sample = self.scope / "sample.txt"
        self.sample.write_text("original")
        self.outside = self.tmp / "outside.txt"
        self.outside.write_text("outside")

        bundles = self.root / "upstream-bundles"
        bundles.mkdir(mode=0o700)
        servers = {}
        for name in ("rea", "rust-anything"):
            bundle = bundles / name
            bundle.mkdir(mode=0o700)
            script = bundle / "server.py"
            script.write_text(PEER)
            script.chmod(0o600)
            servers[name] = {
                "transport": "stdio",
                "command": "/usr/bin/python3",
                "args": ["/upstream/bundle/server.py"],
                "runtime_bundle": True,
                "enabled": True,
            }
        node_utils = self.root / "node_utils.py"
        node_utils.write_text(NODE_UTILS_PEER)
        node_utils.chmod(0o700)
        servers["node-utils"] = {
            "transport": "stdio",
            "command": str(node_utils),
            "args": [],
            "enabled": True,
        }

        policy = self.document()
        policy["admin_listen"] = "127.0.0.1:0"
        policy["workspace"] = str(self.workspace)
        policy["tailscale_serve"] = {
            "hostname": c.HOST,
            "mcp_https_port": 443,
            "admin_https_port": 9443,
        }
        policy["oauth"] = {
            "enabled": True,
            "state_dir": str(self.shared_oauth_dir),
            "local_client": "oauth-preview",
            "workspace_jobs": True,
        }
        policy["mcp_servers"] = servers
        self.cfg.write_text(json.dumps(policy))
        self.static = (self.root / "dev.bearer").read_text().strip()
        self.env["XDG_RUNTIME_DIR"] = f"/run/user/{os.getuid()}"
        self.choose("yolo")
        self.daemon, sock = self.start_fake_tailscale()
        self.daemon.allow_shared = True
        self.serve_args = (
            "--tailscale",
            "--funnel-port",
            "443",
            "--funnel-socket",
            str(sock),
            "--listen",
            f"127.0.0.1:{c.shared_oauth.reserved_free_port()}",
        )
        self.command = ("up", "--root", str(self.workspace), *self.serve_args)
        self.restart()

    def test_reauthorize_isolation_discovery_and_narrowing(self):
        self.setup_migrated_fixture()

        # Run a static job before OAuth changes to confirm static credentials and
        # job history remain preserved throughout reauthorization.
        static_sid = self.static_session()
        static_res = self.static_call(
            static_sid,
            "exec_command",
            {"argv": ["/usr/bin/printf", "static-ok"], "cwd": str(self.workspace)},
        )
        self.assertFalse(static_res.get("isError", False), static_res)
        static_job_id = json.loads(static_res["content"][0]["text"])["job_id"]

        # Pair an initial OAuth registration BEFORE TimeShift / workspace folders exist.
        old_cid, old_tokens = self.pair("legacy-chatgpt")
        old_access = old_tokens["access_token"]
        old_sid = self.session(old_access)
        old_tools = self.tool_names(old_access, old_sid)
        self.assertIn("edit_file", old_tools)
        self.assertIn("edits", old_tools["edit_file"]["inputSchema"]["properties"])
        self.assertIn("node-utils__json_summary", old_tools)
        self.assertNotIn("rewind", old_tools)
        self.assertNotIn("rewind_restore", old_tools)
        self.assertNotIn("rewind_clear", old_tools)

        # Bare mcp-servers oauth-* commands without --reauthorize MUST fail closed.
        before_cfg = self.cfg.read_bytes()
        self.run_cli("mcp-servers", "oauth-timeshift", "16", ok=False)
        self.run_cli("mcp-servers", "oauth-workspace-folder", "rea", str(self.scope), ok=False)
        self.run_cli("mcp-servers", "oauth-unworkspace", "rea", ok=False)
        self.assertEqual(self.cfg.read_bytes(), before_cfg)

        # Live --reauthorize --yes succeeds against custom migrated state_dir (oauth-shared-443)
        # both with omitted --config and explicit --config PATH.
        res = self.run_cli("mcp-servers", "oauth-timeshift", "16", "--reauthorize", "--yes")
        self.assertEqual(json.loads(res.stdout)["status"], "reauthorized_requires_connect")
        res = self.run_cli(
            "mcp-servers", "oauth-workspace-folder", "rea", str(self.scope),
            "--reauthorize", "--yes",
        )
        self.assertEqual(json.loads(res.stdout)["status"], "reauthorized_requires_connect")
        res = self.run_cli(
            "mcp-servers", "oauth-workspace-folder", "rust-anything", str(self.scope),
            "--reauthorize", "--yes", "--config", str(self.cfg),
        )
        self.assertEqual(json.loads(res.stdout)["status"], "reauthorized_requires_connect")

        # Pre-existing OAuth token MUST NOT silently inherit newly authorized optional scopes,
        # not immediately, not after refresh, and not after restart.
        self.assertNotIn("rewind", self.tool_names(old_access, old_sid))
        target_file = self.workspace / "batch.txt"
        target_file.write_text("alpha\nbeta\ngamma\n")
        self.call_json(old_access, old_sid, "rewind", {"path": str(target_file), "action": "list"}, ok=False)
        self.assert_no_workspace_access(old_access, old_sid, "rea__inspect_python_pyc", {"path": str(self.sample)})
        self.assert_no_workspace_access(old_access, old_sid, "rust-anything__analyze", {"root": str(self.scope)})
        # Core YOLO + node-utils still work on the existing registration.
        summary = self.call_json(old_access, old_sid, "node-utils__json_summary", {"text": "{\"a\":1,\"b\":2}"})
        self.assertEqual(summary["keys"], ["a", "b"])

        old_refreshed = self.refresh(old_cid, old_tokens["refresh_token"])
        old_access = old_refreshed["access_token"]
        old_sid = self.session(old_access)
        self.assertNotIn("rewind", self.tool_names(old_access, old_sid))
        self.call_json(old_access, old_sid, "rewind", {"path": str(target_file), "action": "list"}, ok=False)
        self.assert_no_workspace_access(old_access, old_sid, "rea__inspect_python_pyc", {"path": str(self.sample)})

        # Interactive veyl connect MUST display TimeShift retention and upstream workspace folders
        # and cancel cleanly if the operator declines.
        declined_cid = self.register("declined-connect")
        declined_handle = self.pending_code(declined_cid, "declined-connect")
        rc, prompt_text = self.run_interactive_connect(declined_handle, "n")
        self.assertNotEqual(rc, 0, prompt_text)
        self.assertIn("Optional TimeShift retention: last 16 snapshots", prompt_text)
        self.assertIn("Optional upstream workspace folder (rea):", prompt_text)
        self.assertIn("Optional upstream workspace folder (rust-anything):", prompt_text)
        self.run_cli("disconnect", declined_cid, "--yes")

        # Explicitly approve a fresh plugin registration via interactive veyl connect.
        new_cid = self.register("fresh-chatgpt")
        new_handle = self.pending_code(new_cid, "fresh-chatgpt")
        rc, connect_out = self.run_interactive_connect(new_handle, "y")
        self.assertEqual(rc, 0, connect_out)
        self.assertIn("Optional TimeShift retention: last 16 snapshots", connect_out)
        self.assertIn(f"Optional upstream workspace folder (rea): {self.scope}", connect_out)
        self.assertIn(f"Optional upstream workspace folder (rust-anything): {self.scope}", connect_out)
        self.assertIn("Connection approved (yolo).", connect_out)
        new_tokens = self.exchange(new_cid, self.finish(new_handle, "fresh-chatgpt"), self.VERIFIER)
        new_access = new_tokens["access_token"]
        new_sid = self.session(new_access)

        # New registration discovers updated schemas: batch edit_file, rewind*, rea__*, rust-anything__*, node-utils__*.
        new_tools = self.tool_names(new_access, new_sid)
        for expected in (
            "edit_file",
            "rewind",
            "rewind_restore",
            "rewind_clear",
            "rea__inspect_python_pyc",
            "rust-anything__analyze",
            "node-utils__json_summary",
        ):
            self.assertIn(expected, new_tools)
        self.assertIn("edits", new_tools["edit_file"]["inputSchema"]["properties"])

        # Atomic batch edit_file + TimeShift checkpoint + cross-client isolation + approved upstreams.
        self.call_json(
            new_access,
            new_sid,
            "edit_file",
            {
                "path": str(target_file),
                "edits": [
                    {"old_text": "alpha", "new_text": "ALPHA"},
                    {"old_text": "gamma", "new_text": "GAMMA"},
                ],
            },
        )
        self.assertEqual(target_file.read_text(), "ALPHA\nbeta\nGAMMA\n")
        history = self.call_json(new_access, new_sid, "rewind", {"path": str(target_file), "action": "list"})
        self.assertEqual(len(history["checkpoints"]), 1)
        self.assertEqual(
            self.call_json(
                new_access, new_sid, "rea__inspect_python_pyc", {"path": str(self.sample)}
            )["content"],
            "original",
        )
        self.assertEqual(
            self.call_json(
                new_access, new_sid, "rust-anything__analyze", {"root": str(self.scope)}
            )["files"],
            ["sample.txt"],
        )

        # Restart persistence: both old non-widened and new approved scopes remain exact.
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8), 0)

        # Stopped reauthorization works and enforces narrowing/revocation while stopped.
        self.run_cli("mcp-servers", "oauth-timeshift", "16", "--reauthorize", "--yes")
        # Bare commands still rejected when stopped.
        self.run_cli("mcp-servers", "oauth-unworkspace", "rea", ok=False)
        self.restart(serve=True)

        self.assertNotIn("rewind", self.tool_names(old_access, self.session(old_access)))
        self.call_json(old_access, self.session(old_access), "rewind", {"path": str(target_file), "action": "list"}, ok=False)

        new_refreshed = self.refresh(new_cid, new_tokens["refresh_token"])
        new_access = new_refreshed["access_token"]
        new_sid = self.session(new_access)
        self.assertIn("rewind", self.tool_names(new_access, new_sid))
        self.assertEqual(
            len(self.call_json(new_access, new_sid, "rewind", {"path": str(target_file), "action": "list"})["checkpoints"]),
            1,
        )

        # Narrow/revoke scopes live: unworkspace rea keeps rust-anything; timeshift off revokes rewind* immediately.
        self.run_cli("mcp-servers", "oauth-unworkspace", "rea", "--reauthorize", "--yes")
        self.assert_no_workspace_access(new_access, new_sid, "rea__inspect_python_pyc", {"path": str(self.sample)})
        self.assertEqual(
            self.call_json(new_access, new_sid, "rust-anything__analyze", {"root": str(self.scope)})["files"],
            ["sample.txt"],
        )
        self.run_cli("mcp-servers", "oauth-timeshift", "off", "--reauthorize", "--yes")
        self.assertNotIn("rewind", self.tool_names(new_access, new_sid))
        self.call_json(new_access, new_sid, "rewind", {"path": str(target_file), "action": "list"}, ok=False)

        # Disconnect old registration; new registration, static dev client, static jobs, and audit ledger stay intact.
        self.run_cli("disconnect", old_cid, "--yes")
        self.assertEqual(
            self.rpc(self.mcp, c.HOST, old_access, "tools/list", session=old_sid)[0],
            401,
        )
        self.assertEqual(
            self.call_json(new_access, new_sid, "node-utils__json_summary", {"text": "{\"ok\":true}"})["keys"],
            ["ok"],
        )
        static_sid2 = self.static_session()
        job_info = self.static_call(static_sid2, "job_status", {"job_id": static_job_id})
        self.assertFalse(job_info.get("isError", False), job_info)
        self.run_cli("audit", "verify", "--config", str(self.cfg))
        print("OAUTH_SCOPE_REAUTHORIZE_PASS", flush=True)


if __name__ == "__main__":
    suite = unittest.TestSuite([OAuthScopeReauthorize("test_reauthorize_isolation_discovery_and_narrowing")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
