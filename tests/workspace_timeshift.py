#!/usr/bin/env python3
"""Real isolated OAuth MCP and local dashboard workspace-switch regressions."""
import hashlib
import http.client
import json
import os
from pathlib import Path
import signal
import subprocess
import unittest

from global_authorization import c, GlobalAuthorization
from oauth_scoped_parity import ScopedParity, PEER


class WorkspaceTimeshift(ScopedParity):
    def restart(self, env=None, serve=False):
        # The existing ScopedParity fixture deliberately shares its provider
        # root with the static client. That becomes an incompatible grant
        # when the OAuth default moves. Exercise that refusal separately.
        if self._testMethodName == "test_conflicting_provider_grant_refused":
            return super().restart(env, serve)
        if not hasattr(self, "scope"):
            self.scope = self.tmp / "provider-only-project"
            self.scope.mkdir(mode=0o700)
            (self.scope / "sample.txt").write_text("separate provider project")
            doc = self.document()
            bundle = self.root / "upstream-bundles" / "rea"
            bundle.mkdir(parents=True, mode=0o700)
            script = bundle / "server.py"
            script.write_text(PEER)
            script.chmod(0o600)
            doc["mcp_servers"] = {"rea":{"transport":"stdio","command":"/usr/bin/python3",
                "args":["/upstream/bundle/server.py"],"runtime_bundle":True}}
            self.cfg.write_text(json.dumps(doc))
            self.run_cli("mcp-servers", "oauth-workspace-folder", "rea", str(self.scope))
            self.run_cli("mcp-servers", "oauth-timeshift", "16")
        return GlobalAuthorization.restart(self, env, serve)

    def prepare(self):
        self.prep(initial_mode="yolo", workspace_jobs=True)
        self.client, self.token = self.pair("workspace-change")
        self.access = self.token["access_token"]
        self.sid = self.session(self.access)

    def ok(self, name, args, access=None, sid=None):
        result = self.call(access or self.access, sid or self.sid, name, args)
        self.assertFalse(result["isError"], result)
        return json.loads(result["content"][0]["text"])

    def deny(self, name, args):
        result = self.call(self.access, self.sid, name, args)
        self.assertTrue(result["isError"], result)

    def state(self):
        return json.loads(self.run_cli("workspace", "show").stdout)

    def stage(self, root):
        return json.loads(self.run_cli("workspace", "set", str(root), "--yes").stdout)

    def stop_gateway(self):
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8), 0)

    def new_root(self):
        root = self.tmp / "next-workspace"
        root.mkdir(mode=0o700)
        return root

    def dashboard(self, payload=None, headers=None):
        conn = http.client.HTTPConnection(self.admin, timeout=8)
        values = {"Host": self.admin, "Origin": f"http://{self.admin}",
                  "Cookie": self.cookie, "X-CSRF-Token": self.csrf,
                  "Content-Type": "application/json"}
        if headers is not None:
            for key, value in headers.items():
                if value is None:
                    values.pop(key, None)
                else:
                    values[key] = value
        try:
            conn.request("GET" if payload is None else "POST", "/api/dashboard/workspace",
                         None if payload is None else json.dumps(payload), values)
            response = conn.getresponse()
            raw = response.read()
            try:
                body = json.loads(raw)
            except ValueError:
                body = raw.decode(errors="replace")
            return response.status, body
        finally:
            conn.close()

    def dashboard_stage(self, root):
        status, value = self.dashboard()
        self.assertEqual(status, 200, value)
        return {"action":"stage", "path":str(root), "confirm":True,
                "expected_policy_sha256":value["policy_sha256"],
                "expected_generation":value["generation"]}

    def test_inventory_default_directory_isolation(self):
        self.prepare()
        folder = self.workspace / "sub"
        folder.mkdir()
        for path in ("root.txt", "sub/child.txt"):
            self.ok("write_file", {"path":path, "content":"before", "overwrite":False})
            self.ok("edit_file", {"path":path, "target":"before", "replacement":"after"})
        def paths(value):
            return sorted(item["path"] for item in value["checkpoints"])
        default = self.ok("rewind", {"action":"inventory"})
        self.assertEqual(default["retained"], 4)
        self.assertEqual(paths(default), sorted([str(self.workspace / "root.txt")]*2 + [str(folder / "child.txt")]*2))
        for path in (".", str(self.workspace), "root.txt"):
            self.assertEqual(paths(self.ok("rewind", {"action":"inventory", "path":path})), paths(default))
        for path in ("sub", str(folder)):
            result = self.ok("rewind", {"action":"inventory", "path":path})
            self.assertEqual(paths(result), [str(folder / "child.txt")]*2)
            self.assertEqual(result["retained"], 4)
        alias = self.workspace / "alias"
        alias.symlink_to(folder, target_is_directory=True)
        for path in ("", None, 7, "..", "../outside.txt", str(self.outside), "alias", "missing", "sub/../sub"):
            self.deny("rewind", {"action":"inventory", "path":path})
        for action in ("list", "status", "preview"):
            self.deny("rewind", {"action":action})
        self.deny("rewind", {"action":"inventory", "checkpoint":"unexpected"})
        _, second = self.pair("inventory-isolation")
        token = second["access_token"]
        result = self.ok("rewind", {"action":"inventory"}, token, self.session(token))
        self.assertEqual(result["checkpoints"], [])
        self.assertEqual(result["retained"], 0)
        status, _, response = self.rpc(self.mcp, c.HOST, self.access, "tools/list", session=self.sid)
        self.assertEqual(status, 200)
        schema = next(tool["inputSchema"] for tool in response["result"]["tools"] if tool["name"] == "rewind")
        self.assertNotIn("path", schema["required"])

    def test_dashboard_and_cli_restart(self):
        self.prepare()
        root = self.new_root()
        old_root = self.workspace
        old = self.document()
        self.ok("write_file", {"path":"keep.txt","content":"old","overwrite":False})
        prior = self.ok("rewind", {"action":"inventory"})
        self.assertEqual(len(prior["checkpoints"]), 1)
        record_id = prior["checkpoints"][0]["checkpoint"]
        records = list((self.root / "timeshift").rglob(record_id + ".json"))
        self.assertEqual(len(records), 1)
        record = records[0]
        record_hash = hashlib.sha256(record.read_bytes()).hexdigest()
        key_hash = hashlib.sha256((record.parent / "key").read_bytes()).hexdigest()
        self.assertEqual(self.state()["workspace"], str(old_root))
        self.assertFalse(self.stage(old_root)["changed"])
        self.run_cli("workspace", "set", str(root), ok=False)
        alias = self.tmp / "alias"
        alias.symlink_to(root, target_is_directory=True)
        for invalid in (self.root, self.home, self.outside, alias, Path("/"), Path("relative")):
            self.run_cli("workspace", "set", str(invalid), "--yes", ok=False)
        self.cookie, self.csrf = self.pair_dashboard(self.admin)
        payload = self.dashboard_stage(root)
        for headers in ({"X-CSRF-Token":None}, {"Origin":"https://evil.invalid"}, {"X-Forwarded-For":"203.0.113.5"}):
            self.assertEqual(self.dashboard(payload, headers)[0], 403)
        self.assertEqual(self.dashboard(dict(payload, confirm=False))[0], 403)
        self.assertEqual(self.dashboard(dict(payload, expected_policy_sha256="0"*64))[0], 409)
        self.assertEqual(self.dashboard(dict(payload, expected_generation="0"*32))[0], 409)
        response = self.dashboard(payload)
        self.assertEqual(response[0], 200, response)
        self.assertEqual(self.document(), old)
        self.assertEqual(self.state()["pending"]["path"], str(root))
        self.assertEqual(self.dashboard(payload)[0], 409)
        self.run_cli("workspace", "cancel", "--yes")
        self.assertIsNone(self.state()["pending"])
        self.assertTrue(self.stage(root)["staged"])
        staged = self.state()["pending"]["id"]
        self.assertEqual(self.dashboard({"action":"cancel","expected_id":"0"*64,"confirm":True})[0], 409)
        self.assertEqual(self.dashboard({"action":"cancel","expected_id":staged,"confirm":True})[0], 200)
        self.assertEqual(self.dashboard(payload)[0], 200)
        self.assertEqual(self.ok("rewind", {"action":"inventory"})["checkpoints"], prior["checkpoints"])
        self.stop_gateway()
        self.restart(serve=True)
        self.assertEqual(self.state()["workspace"], str(root))
        self.assertIsNone(self.state()["pending"])
        after = self.document()
        self.assertEqual(after["clients"], old["clients"])
        self.assertEqual(after["oauth"], old["oauth"])
        self.assertEqual(after["default_mode"], old["default_mode"])
        self.assertEqual(self.rpc(self.mcp, c.HOST, self.access, "initialize")[0], 401)
        self.refresh(self.client, self.token["refresh_token"], status=400)
        # The same registration is explicitly reapproved. Old workspace records
        # must remain inaccessible through the new TimeShift inventory.
        name = "workspace-reapproved"
        code = self.issue_code(self.client, name)
        fresh = self.exchange(self.client, self.finish(code, name), self.VERIFIER)
        self.access = fresh["access_token"]
        self.sid = self.session(self.access)
        self.assertEqual(self.ok("system_info", {})["workspace"], str(root))
        self.assertEqual(self.ok("rewind", {"action":"inventory"})["checkpoints"], [])
        self.deny("rewind", {"action":"inventory", "path":str(old_root)})
        self.ok("write_file", {"path":"new.txt","content":"new","overwrite":False})
        self.assertEqual((root/"new.txt").read_text(), "new")
        self.assertEqual((old_root/"keep.txt").read_text(), "old")
        # Reapproval creates a new grant family, even for the same registered client.
        # Switching back must not transfer ownership of earlier private snapshots.
        self.stage(old_root)
        self.stop_gateway()
        self.restart(serve=True)
        name = "workspace-return"
        code = self.issue_code(self.client, name)
        fresh = self.exchange(self.client, self.finish(code, name), self.VERIFIER)
        self.access = fresh["access_token"]
        self.sid = self.session(self.access)
        records = self.ok("rewind", {"action":"inventory"})["checkpoints"]
        self.assertEqual(records, [])
        self.deny("rewind", {"action":"preview","path":"keep.txt","checkpoint":record_id})
        self.assertEqual(hashlib.sha256(record.read_bytes()).hexdigest(), record_hash)
        self.assertEqual(hashlib.sha256((record.parent / "key").read_bytes()).hexdigest(), key_hash)
        self.run_cli("audit","verify","--config",str(self.cfg))

    def test_conflicting_provider_grant_refused(self):
        self.prepare()
        root = self.new_root()
        old = self.cfg.read_bytes()
        denied = self.run_cli("workspace", "set", str(root), "--yes", ok=False)
        self.assertIn("Provider-only folders require managed policy", denied.stderr)
        self.assertEqual(self.cfg.read_bytes(), old)
        self.assertIsNone(self.state()["pending"])

    def test_replaced_directory_refuses_start(self):
        self.prepare()
        root = self.new_root()
        old = self.cfg.read_bytes()
        self.stage(root)
        self.stop_gateway()
        root.rename(root.with_name("old-directory"))
        root.mkdir(mode=0o700)
        self.run_cli("serve", *self.serve_args, ok=False, timeout=12)
        self.assertEqual(self.cfg.read_bytes(), old)
        self.assertEqual(self.state()["pending"]["path"], str(root))
        self.run_cli("workspace","cancel","--yes")
        self.restart(serve=True)
        self.assertEqual(self.state()["workspace"], str(self.workspace))

    @unittest.skipUnless(os.environ.get("VEYL_WORKSPACE_CRASH") == "1", "requires test-hooks")
    def test_interrupted_rebind_recovery(self):
        self.prepare()
        root = self.new_root()
        self.stage(root)
        self.stop_gateway()
        phase = os.environ.get("VEYL_WORKSPACE_PHASE", "after_publish")
        result = subprocess.run([str(self.BIN),"serve",*self.serve_args],
                                env=dict(self.env,VEYL_TEST_WORKSPACE_REBIND=phase),
                                stdin=subprocess.DEVNULL,capture_output=True,timeout=12)
        self.assertEqual(result.returncode, -signal.SIGKILL, result.stderr)
        self.assertEqual(self.pending.read_text(), "@workspace-rebind")
        self.restart(serve=True)
        self.assertEqual(self.state()["workspace"], str(root))
        self.assertFalse(self.pending.exists())
        self.assertIsNone(self.state()["pending"])
        self.assertEqual(self.rpc(self.mcp, c.HOST, self.access, "initialize")[0], 401)
        self.refresh(self.client, self.token["refresh_token"], status=400)
        _, fresh = self.pair("workspace-recovered")
        self.assertEqual(self.ok("system_info", {},fresh["access_token"],self.session(fresh["access_token"]))["workspace"],str(root))
        self.run_cli("audit","verify","--config",str(self.cfg))


if __name__ == "__main__":
    import sys
    names = ("test_inventory_default_directory_isolation", "test_dashboard_and_cli_restart",
             "test_conflicting_provider_grant_refused", "test_replaced_directory_refuses_start", "test_interrupted_rebind_recovery")
    selected = sys.argv[1:] or names  # oauth_http_preview consumes the binary argument.
    assert all(name in names for name in selected), selected
    suite = unittest.TestSuite(WorkspaceTimeshift(name) for name in selected)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
