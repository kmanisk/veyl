#!/usr/bin/env python3
"""Real marketplace install and rollback SIGKILL boundaries, local fixtures only."""
import json
import os
import subprocess
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import product_features as pf
from marketplace_install import PY_MCP_SERVER, make_whl, sha256_hex


class MarketplaceCrash(unittest.TestCase):
    def fixture(self):
        f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc["policy_version"] = 4
        for c in f.doc["clients"]:
            c.update(mode="standard", disabled=False)
        f.write_config()
        return f

    def setUp(self):
        self.files = {}
        files = self.files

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
        thread = threading.Thread(target=peer.serve_forever, daemon=True)
        thread.start()
        self.addCleanup(peer.server_close)
        self.addCleanup(thread.join, 3)
        self.addCleanup(peer.shutdown)
        self.url = f"http://127.0.0.1:{peer.server_port}"
        for version in ("1.0.0", "2.0.0"):
            filename = f"py_demo-{version}-py3-none-any.whl"
            source = PY_MCP_SERVER.replace("PY:", f"PY{version}:")
            code = "def main():\n" + "\n".join("    " + line for line in source.splitlines())
            wheel = make_whl({
                "py_demo/__init__.py": "",
                "py_demo/server.py": code,
                f"py_demo-{version}.dist-info/METADATA":
                    f"Metadata-Version: 2.1\nName: py-demo\nVersion: {version}\n",
                f"py_demo-{version}.dist-info/entry_points.txt":
                    "[console_scripts]\npy-demo = py_demo.server:main\n",
            })
            self.files["/" + filename] = wheel
            self.files[f"/pypi/py-demo/{version}/json"] = json.dumps({
                "info": {"name": "py-demo", "version": version, "requires_dist": []},
                "urls": [{"filename": filename, "packagetype": "bdist_wheel",
                          "url": self.url + "/" + filename, "digests": {"sha256": sha256_hex(wheel)}}],
            }).encode()

    def command(self, f, *args):
        return [pf.BIN, *args, "--config", f.config]

    def install_args(self, version, update):
        return ["marketplace", "update" if update else "install", "pydemo",
                "--type", "pypi", "--registry", self.url,
                "--version", version, "--entrypoint", "py-demo"]

    def environment(self, f):
        return dict(HOME=str(f.base), PATH="/usr/bin:/bin", LC_ALL="C.UTF-8",
                    XDG_CONFIG_HOME=str(f.base / "config"), XDG_STATE_HOME=str(f.base / "state"))

    def run_cli(self, f, *args):
        return subprocess.run(self.command(f, *args), env=self.environment(f),
                              text=True, capture_output=True, timeout=15)

    def success(self, f, *args):
        result = self.run_cli(f, *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def crash(self, f, args, stage):
        marker = f.base / ("crash-" + stage)
        env = dict(self.environment(f), VEYL_TEST_UPSTREAM_POLICY_PHASE=stage,
                   VEYL_TEST_UPSTREAM_POLICY_MARKER=str(marker))
        with subprocess.Popen(self.command(f, *args), env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            try:
                deadline = time.monotonic() + 10
                while not marker.exists() or marker.read_text() != stage:
                    self.assertIsNone(child.poll(), "installer exited before crash marker")
                    self.assertLess(time.monotonic(), deadline, stage)
                    time.sleep(.01)
                # Concurrent explicit recovery must not touch an active transaction.
                busy = self.run_cli(f, "marketplace", "recover")
                self.assertNotEqual(busy.returncode, 0)
                self.assertIn("already active", busy.stderr)
            finally:
                if child.poll() is None:
                    child.kill()
                out, err = child.communicate(timeout=5)
                if child.returncode != -9:
                    print(out, err, flush=True)
        self.assertEqual(child.returncode, -9)
        pending = f.config.with_name(".clients.json.policy-pending")
        self.assertEqual(pending.exists(), stage not in (
            "after_journal", "after_finish", "rollback_after_finish"))
        if pending.exists():
            denied = self.run_cli(f, "http", "--listen", "127.0.0.1:0")
            self.assertNotEqual(denied.returncode, 0)
            self.assertIn("Interrupted policy", denied.stderr)

    def server(self, f):
        return json.loads(f.config.read_text()).get("mcp_servers", {}).get("pydemo")

    def receipt(self, f):
        p = f.base / "upstream-installs/pydemo.json"
        return json.loads(p.read_text()) if p.exists() else None

    def bundle(self, f):
        return f.base / "upstream-bundles/pydemo"

    def original(self, f):
        self.success(f, *self.install_args("1.0.0", False))
        self.success(f, "mcp-servers", "grant", "primary", "pydemo", "echo_py")
        return self.server(f), self.receipt(f), self.bundle(f).stat().st_ino

    def clean(self, f):
        self.assertFalse((f.base / ".clients.json.policy-pending").exists())
        self.assertFalse(list((f.base / "upstream-installs").glob(".journal-*")))
        self.assertFalse((f.base / "upstream-bundles/.backup-pydemo").exists())
        self.assertFalse(list((f.base / "upstream-staging").iterdir()))
        self.assertEqual(json.loads(self.success(f, "marketplace", "recover"))["recovered"], [])
        self.assertIn("VERIFY_RESULT=VALID", self.success(f, "audit", "verify"))

    def check_version(self, f, version):
        f.start()
        session = f.connect()
        res = f.call("pydemo__echo_py", {"msg": "fixture"}, session)
        self.assertFalse(res.get("isError", False), res)
        self.assertEqual(res["content"][0]["text"], f"PY{version}:fixture")

    def test_update_interruption_boundaries(self):
        for stage in ("after_journal", "before_backup", "after_backup", "before_publish",
                      "after_publish", "after_receipt", "after_audit",
                      "after_commit", "after_cleanup", "after_finish"):
            with self.subTest(stage=stage):
                f = self.fixture()
                prior, receipt, ino = self.original(f)
                self.crash(f, self.install_args("2.0.0", True), stage)
                self.assertEqual(json.loads(self.success(f, "marketplace", "recover"))["recovered"], ["pydemo"])
                committed = stage in ("after_commit", "after_cleanup", "after_finish")
                if committed:
                    self.assertNotEqual(self.server(f)["registration_id"], prior["registration_id"])
                    self.assertEqual(self.receipt(f)["version"], "2.0.0")
                    self.assertNotEqual(self.bundle(f).stat().st_ino, ino)
                else:
                    self.assertEqual(self.server(f), prior)
                    self.assertEqual(self.receipt(f), receipt)
                    self.assertEqual(self.bundle(f).stat().st_ino, ino)
                self.clean(f)
                self.check_version(f, "2.0.0" if committed else "1.0.0")
                f.doCleanups()

    def test_rollback_interruption_boundaries(self):
        for stage in ("rollback_before_restore", "rollback_after_remove",
                      "rollback_after_restore", "rollback_after_publish", "rollback_after_finish"):
            with self.subTest(stage=stage):
                f = self.fixture()
                prior, receipt, ino = self.original(f)
                self.crash(f, self.install_args("2.0.0", True), "after_publish")
                self.crash(f, ["marketplace", "recover"], stage)
                self.success(f, "marketplace", "recover")
                self.assertEqual(self.server(f), prior)
                self.assertEqual(self.receipt(f), receipt)
                self.assertEqual(self.bundle(f).stat().st_ino, ino)
                self.clean(f)
                self.check_version(f, "1.0.0")
                f.doCleanups()

    def test_fresh_install_interruptions(self):
        for stage in ("before_publish", "after_publish", "after_commit"):
            with self.subTest(stage=stage):
                f = self.fixture()
                self.crash(f, self.install_args("1.0.0", False), stage)
                self.success(f, "marketplace", "recover")
                if stage == "after_commit":
                    self.assertIsNotNone(self.server(f))
                    self.assertTrue(self.bundle(f).is_dir())
                    self.assertEqual(self.receipt(f)["version"], "1.0.0")
                    self.success(f, "mcp-servers", "grant", "primary", "pydemo", "echo_py")
                    self.check_version(f, "1.0.0")
                else:
                    self.assertIsNone(self.server(f))
                    self.assertFalse(self.bundle(f).exists())
                    self.assertIsNone(self.receipt(f))
                self.clean(f)
                f.doCleanups()

    def test_ambiguous_legacy_backup_is_preserved(self):
        f = self.fixture()
        prior, receipt, ino = self.original(f)
        journal = f.base / "upstream-installs/.journal-op-legacy.json"
        journal.write_text(json.dumps(dict(
            op_id="op-legacy", id="pydemo", kind="pypi", phase="swapping",
            is_skill=False, skill_name=None, had_previous_bundle=True,
            previous_server=prior, previous_receipt=receipt, started_at=1,
        )))
        before = f.config.read_bytes()
        outcome = self.run_cli(f, "marketplace", "recover")
        self.assertNotEqual(outcome.returncode, 0, outcome.stdout)
        self.assertIn("Ambiguous legacy", outcome.stderr)
        self.assertTrue(journal.exists())
        self.assertEqual(self.bundle(f).stat().st_ino, ino)
        self.assertEqual(f.config.read_bytes(), before)
        self.assertEqual(self.receipt(f), receipt)

    def test_foreign_bundle_and_unrelated_marker_fail_closed(self):
        f = self.fixture()
        prior, receipt, ino = self.original(f)
        self.crash(f, self.install_args("2.0.0", True), "after_publish")
        pending = f.base / ".clients.json.policy-pending"
        value = pending.read_bytes()
        pending.write_text("unrelated")
        config = f.config.read_bytes()
        backup = f.base / "upstream-bundles/.backup-pydemo"
        self.assertNotEqual(self.run_cli(f, "marketplace", "recover").returncode, 0)
        self.assertEqual(backup.stat().st_ino, ino)
        self.assertEqual(f.config.read_bytes(), config)
        self.assertEqual(pending.read_text(), "unrelated")
        pending.write_bytes(value)
        # Substitute an unrelated directory while retaining the real staged one.
        foreign = f.base / "foreign"
        self.bundle(f).rename(foreign)
        self.bundle(f).mkdir(mode=0o700)
        sentinel = self.bundle(f) / "must-survive"
        sentinel.write_text("foreign")
        self.assertNotEqual(self.run_cli(f, "marketplace", "recover").returncode, 0)
        self.assertEqual(sentinel.read_text(), "foreign")
        self.assertEqual(backup.stat().st_ino, ino)
        self.assertEqual(f.config.read_bytes(), config)
        sentinel.unlink()
        self.bundle(f).rmdir()
        foreign.rename(self.bundle(f))
        self.success(f, "marketplace", "recover")
        self.assertEqual(self.server(f), prior)
        self.assertEqual(self.receipt(f), receipt)
        self.clean(f)


if __name__ == "__main__":
    unittest.main(verbosity=2)
