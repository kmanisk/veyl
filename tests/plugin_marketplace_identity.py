#!/usr/bin/env python3
"""Local-only marketplace registration identity and rollback regression."""
import json
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from marketplace_install import (
    MarketplaceInstallerTests, PY_MCP_SERVER, make_whl, sha256_hex,
)


class RegistrationIdentity(MarketplaceInstallerTests):
    def test_install_update_rollback_and_reinstall(self):
        files = {}

        class Peer(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                data = files.get(self.path)
                if data is None:
                    self.send_error(404)
                    return
                self.send_response(200)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        peer = ThreadingHTTPServer(("127.0.0.1", 0), Peer)
        worker = threading.Thread(target=peer.serve_forever, daemon=True)
        worker.start()
        self.addCleanup(peer.server_close)
        self.addCleanup(worker.join, 3)
        self.addCleanup(peer.shutdown)
        url = f"http://127.0.0.1:{peer.server_port}"
        good = "def main():\n" + "\n".join("    " + line for line in PY_MCP_SERVER.splitlines())
        for version, code in (("1.0.0", good), ("2.0.0", "def main():\n    raise SystemExit(1)\n"),
                              ("3.0.0", good)):
            filename = f"py_demo-{version}-py3-none-any.whl"
            wheel = make_whl({
                "py_demo/__init__.py": "",
                "py_demo/server.py": code,
                f"py_demo-{version}.dist-info/METADATA":
                    f"Metadata-Version: 2.1\nName: py-demo\nVersion: {version}\n",
                f"py_demo-{version}.dist-info/entry_points.txt":
                    "[console_scripts]\npy-demo = py_demo.server:main\n",
            })
            files["/" + filename] = wheel
            files[f"/pypi/py-demo/{version}/json"] = json.dumps({
                "info": {"name": "py-demo", "version": version, "requires_dist": []},
                "urls": [{"filename": filename, "packagetype": "bdist_wheel",
                          "url": url + "/" + filename, "digests": {"sha256": sha256_hex(wheel)}}],
            }).encode()

        def install(version, update=False):
            status, _, body = self.f.request(
                self.f.admin, "POST", "/api/dashboard/marketplace/install",
                {"id": "pydemo", "kind": "pypi", "entrypoint": "py-demo",
                 "registry_url": url, "version": version, "update": update, "confirm": True},
                **self.headers)
            self.assertEqual(status, 200, body)
            return self.wait_op(json.loads(body)["op_id"])

        def config():
            return json.loads(self.f.config.read_text())

        def identity():
            value = config()["mcp_servers"]["pydemo"]["registration_id"]
            self.assertRegex(value, r"^[0-9a-f]{32}$")
            return value

        self.assertEqual(install("1.0.0")["phase"], "ready")
        first = identity()
        self.f.cli("mcp-servers", "grant", "secondary", "pydemo", "echo_py")
        failed = install("2.0.0", True)
        self.assertEqual(failed["phase"], "failed", failed)
        self.assertIn("rolled back", failed.get("error", ""))
        self.assertEqual(identity(), first)
        self.assertEqual(install("3.0.0", True)["phase"], "ready")
        second = identity()
        self.assertNotEqual(second, first)
        status, _, body = self.f.request(
            self.f.admin, "POST", "/api/dashboard/marketplace/uninstall",
            {"id": "pydemo", "confirm": True}, **self.headers)
        self.assertEqual(status, 200, body)
        self.assertNotIn("pydemo", config()["mcp_servers"])
        self.assertEqual(install("1.0.0")["phase"], "ready")
        self.assertNotIn(identity(), (first, second))
        client = next(c for c in config()["clients"] if c["id"] == "secondary")
        self.assertNotIn("pydemo", client.get("allowed_servers", []))
        self.assertNotIn("pydemo", client.get("allowed_server_tools", {}))
        self.assertIn("VERIFY_RESULT=VALID", self.f.cli("audit", "verify"))

    def test_interrupted_install_recovery_and_oauth_uninstall(self):
        import subprocess
        from pathlib import Path
        import product_features as pf

        state = self.f.config.parent
        installs = state / "upstream-installs"
        bundles = state / "upstream-bundles"
        installs.mkdir(exist_ok=True, mode=0o700)
        bundles.mkdir(exist_ok=True, mode=0o700)

        # Case 1: Interrupted marketplace install (both before_publish and after_publish)
        # leaves .clients.json.policy-pending = marketplace:install:<id>:<op_id>.
        # Recovery must clear .policy-pending, revert mcp_servers & bundle, and verify audit.
        for stage in ("before_publish", "after_publish"):
            with self.subTest(stage=stage):
                before_cfg = self.f.config.read_bytes()
                (bundles / "pydemo" / "bin").mkdir(parents=True, exist_ok=True)
                (bundles / "pydemo" / "bin" / "py-demo").write_text("#!/bin/sh\n")
                (installs / ".journal-op-rec.json").write_text(json.dumps({
                    "op_id": "op-rec",
                    "id": "pydemo",
                    "kind": "pypi",
                    "phase": "swapping",
                    "is_skill": False,
                    "skill_name": None,
                    "had_previous_bundle": False,
                    "previous_server": None,
                    "previous_receipt": None,
                    "started_at": 1700000000,
                }))
                if stage == "after_publish":
                    doc = json.loads(before_cfg)
                    doc.setdefault("mcp_servers", {})["pydemo"] = {
                        "transport": "stdio", "command": "/usr/bin/true", "args": [],
                        "enabled": True, "runtime_bundle": True, "registration_id": "a" * 32,
                    }
                    self.f.config.write_text(json.dumps(doc))
                pending = state / ".clients.json.policy-pending"
                pending.write_text("marketplace:install:pydemo:op-rec")
                pending.chmod(0o600)

                # Negative control: unavailable audit fails recovery and preserves journal & pending.
                self.f.audit.chmod(0o400)
                try:
                    fail = subprocess.run([pf.BIN, "marketplace", "recover", "--config", self.f.config],
                                          capture_output=True, text=True, timeout=10)
                    self.assertNotEqual(fail.returncode, 0)
                    self.assertTrue(pending.exists())
                    self.assertTrue((installs / ".journal-op-rec.json").exists())
                finally:
                    self.f.audit.chmod(0o600)

                out = json.loads(self.f.cli("marketplace", "recover"))
                self.assertEqual(out["recovered"], ["pydemo"])
                self.assertFalse(pending.exists())
                self.assertFalse((installs / ".journal-op-rec.json").exists())
                self.assertFalse((bundles / "pydemo").exists())
                self.assertNotIn("pydemo", json.loads(self.f.config.read_text()).get("mcp_servers", {}))
                self.assertIn("servers", json.loads(self.f.cli("mcp-servers", "list")))

        # Case 2: marketplace uninstall must clean oauth.allowed_server_tools
        # so policy validation does not fail.
        import hashlib, tempfile
        with tempfile.TemporaryDirectory(prefix="veyl-mkt-oauth-") as tmp:
            tbase = Path(tmp)
            tstate = tbase / "state"; tstate.mkdir(mode=0o700)
            oauth_state = tbase / "oauth-state"; oauth_state.mkdir(mode=0o700)
            tws = tbase / "workspace"; tws.mkdir(mode=0o700)
            taudit = tstate / "audit.jsonl"; taudit.touch(mode=0o600)
            tbundles = tstate / "upstream-bundles" / "rust-anything"
            tbundles.mkdir(parents=True)
            (tbundles / "rust-anything").write_text("stub")
            tinstalls = tstate / "upstream-installs"; tinstalls.mkdir(mode=0o700)
            (tinstalls / "rust-anything.json").write_text(json.dumps({
                "id": "rust-anything", "kind": "binary", "version": "4.1.0",
                "source_url": "https://example.invalid/ra.tar.gz", "digest": "0" * 64,
                "installed_at": 1700000000, "enabled": True, "command": "/usr/bin/true", "args": [],
            }))
            tcfg = tstate / "clients.json"
            tcfg.write_text(json.dumps({
                "policy_version": 4,
                "workspace": str(tws),
                "clients": [],
                "audit_log": str(taudit),
                "oauth": {
                    "enabled": True,
                    "local_client": "veyl-oauth",
                    "state_dir": str(oauth_state),
                    "workspace_upstreams": True,
                    "allowed_server_tools": {"rust-anything": ["analyze"]},
                },
                "mcp_servers": {
                    "rust-anything": {
                        "transport": "stdio", "command": "/usr/bin/true", "args": [],
                        "enabled": True, "runtime_bundle": True, "registration_id": "b" * 32,
                    }
                },
            }))
            tcfg.chmod(0o600)
            un = json.loads(subprocess.check_output(
                [pf.BIN, "marketplace", "uninstall", "rust-anything", "--config", tcfg],
                text=True, timeout=10))
            self.assertTrue(un["uninstalled"])
            after = json.loads(tcfg.read_text())
            self.assertNotIn("rust-anything", after["mcp_servers"])
            self.assertNotIn("allowed_server_tools", after["oauth"])
            self.assertFalse(after["oauth"]["workspace_upstreams"])
            self.assertFalse(tbundles.exists())
            self.assertIn("VERIFY_RESULT=VALID", subprocess.check_output(
                [pf.BIN, "audit", "verify", "--config", tcfg], text=True, timeout=10))


if __name__ == "__main__":
    suite = unittest.TestSuite([
        RegistrationIdentity("test_install_update_rollback_and_reinstall"),
        RegistrationIdentity("test_interrupted_install_recovery_and_oauth_uninstall"),
    ])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())