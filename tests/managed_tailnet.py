#!/usr/bin/env python3
"""Managed lifecycle with disposable state and a compile-time-only LocalAPI fixture."""
import base64
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import signal
import socket
import subprocess
import time
import unittest
from urllib.parse import urlencode

import dedicated_issuer_migration as existing

MANAGED_HOST = "managed.fixture.ts.net"
SYSTEM_HOST = existing.u.funnel.HOST
PROFILE = "5da0"
PROFILE_KEY = f"profile-{PROFILE}"
SERVE_KEY = f"_serve/{PROFILE}"

# Match the distribution Tailscale file-store encoding and profile registry.
PROFILE_STATE = {
    "_current-profile": base64.b64encode(PROFILE_KEY.encode()).decode(),
    "_profiles": base64.b64encode(json.dumps({
        PROFILE: {"ID": PROFILE, "Key": PROFILE_KEY}
    }).encode()).decode(),
    PROFILE_KEY: "e30=",
}
PERSISTED_SERVE = "Managed identity contains persisted Serve routes; retire them before adoption"


def encoded_state(config):
    return base64.b64encode(json.dumps(config).encode()).decode()


def foreground_config(host=MANAGED_HOST):
    authority = f"{host}:443"
    return {"Foreground": {"stale-session": {
        "TCP": {"443": {"HTTPS": True}},
        "Web": {authority: {"Handlers": {"/": {"Proxy": "http://127.0.0.1:7331"}}}},
        "AllowFunnel": {authority: True},
    }}}


FIXTURE = '''#!/usr/bin/python3 -B
import base64, json, os, signal, sys, threading
from pathlib import Path
socket_path = next(arg.split("=", 1)[1] for arg in sys.argv if arg.startswith("--socket="))
state = Path(socket_path).parent
sys.stderr = (state / "fixture.stderr").open("a", buffering=1)
sys.path.insert(0, {tests!r})
sys.argv = [sys.argv[0], {binary!r}]
import oauth_funnel as funnel
funnel.HOST = {host!r}
state_file = state / "tailscaled.state"
persist = {persist!r}
delayed = {delayed!r}
serve_key = {serve_key!r}

def save_serve(routes):
    keys = json.loads(state_file.read_bytes())
    keys[serve_key] = base64.b64encode(json.dumps(routes).encode()).decode()
    staging = state / "fixture.state.tmp"
    staging.write_text(json.dumps(keys))
    staging.chmod(0o600)
    staging.replace(state_file)

class PersistentHandler(funnel.Handler):
    def do_GET(self):
        if delayed and self.path == funnel.STATUS:
            marker = state / "fixture.delayed-readiness"
            if not marker.exists():
                marker.touch()
                return self.send_json(200, {{"BackendState": "Starting"}})
        super().do_GET()

    def send_json(self, status, value, etag=None):
        if self.command == "POST" and status == 200:
            save_serve(self.server.state)
        super().send_json(status, value, etag)

initial = {{"Foreground": {{}}}}
if persist:
    saved = state_file.read_bytes()
    (state / "fixture.start.state").write_bytes(saved)
    initial.update(json.loads(base64.b64decode(json.loads(saved)[serve_key])))
daemon = funnel.FakeDaemon(socket_path)
with daemon.lock:
    daemon.state = initial
    daemon.initial = daemon.state.copy()
    if persist:
        daemon.RequestHandlerClass = PersistentHandler
(state / "fixture.pid").write_text(str(os.getpid()))
done = threading.Event()
signal.signal(signal.SIGTERM, lambda *args: done.set())
done.wait()
daemon.close()
if persist:
    save_serve({{}})
Path(socket_path).unlink(missing_ok=True)
'''


class Managed(existing.DedicatedMigration):
    def setUp(self):
        super().setUp()
        self.root = self.home / ".local/state/veyl"
        self.config = self.root / "clients.json"
        self.preview = self.root / "tailnet-preview"
        self.managed = self.root / "tailnet"
        self.run_cli("init", "--root", str(self.workspace))
        policy = json.loads(self.config.read_text())
        policy["admin_listen"] = "127.0.0.1:0"
        self.config.write_text(json.dumps(policy))

    def safe_preview(self, content=None):
        self.preview.mkdir(mode=0o700)
        state = self.preview / "tailscaled.state"
        state.write_text(json.dumps(content or {**PROFILE_STATE, SERVE_KEY: "e30="}))
        state.chmod(0o600)
        return state

    def test_adopt_stopped_identity_without_copying_and_reject_persisted_routes(self):
        state = self.safe_preview({"_current-profile": "fixture-only", "_serve/fixture": base64.b64encode(
            b'{"TCP":{"443":{"HTTPS":true}},"Web":{"fixture:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3200"}}}}}'
        ).decode()})
        self.run_cli("tailnet", "adopt-preview", ok=False)
        self.assertIn("persisted Serve", self.run_cli("tailnet", "adopt-preview", "--yes", ok=False).stderr)
        self.assertFalse(self.managed.exists())
        state.write_text(json.dumps({**PROFILE_STATE, SERVE_KEY: "e30="}))

        live_sock = Path(self.env["XDG_RUNTIME_DIR"]) / "veyl-tailnet-preview.sock"
        with socket.socket(socket.AF_UNIX) as server:
            server.bind(str(live_sock))
            server.listen(1)
            self.assertIn("preview daemon", self.run_cli("tailnet", "adopt-preview", "--yes", ok=False).stderr)
        live_sock.unlink()
        with DirectoryLock(state.parent):
            self.assertIn("in use", self.run_cli("tailnet", "adopt-preview", "--yes", ok=False).stderr)
        before = state.stat()
        data = state.read_bytes()
        self.run_cli("tailnet", "adopt-preview", "--yes")
        self.assertFalse(self.preview.exists())
        adopted = self.managed / "tailscaled.state"
        self.assertEqual(adopted.stat().st_ino, before.st_ino)
        self.assertEqual(adopted.read_bytes(), data)

    def test_adopt_preview_rejects_foreground_state(self):
        state = self.safe_preview({**PROFILE_STATE, SERVE_KEY: encoded_state(foreground_config())})
        before = state.read_bytes()
        self.assertIn(PERSISTED_SERVE, self.run_cli("tailnet", "adopt-preview", "--yes", ok=False).stderr)
        self.assertEqual(state.read_bytes(), before)
        self.assertFalse(self.managed.exists())

    def set_managed_policy(self):
        policy = json.loads(self.config.read_text())
        policy["tailscale_serve"] = {"hostname": MANAGED_HOST, "mcp_https_port": 443,
                                    "admin_https_port": 9443, "foreground_oauth_443": True,
                                    "managed_node": True}
        self.config.write_text(json.dumps(policy))

    def test_recovery_rejects_foreign_routes_without_replacing_state(self):
        self.fake_daemon()
        self.set_managed_policy()
        self.managed.mkdir(mode=0o700)
        state = self.managed / "tailscaled.state"
        authority = f"{MANAGED_HOST}:443"
        persistent = foreground_config()["Foreground"]["stale-session"]
        non_loopback = foreground_config()
        non_loopback["Foreground"]["stale-session"]["Web"][authority]["Handlers"]["/"]["Proxy"] = (
            "http://192.0.2.1:7331")
        extra_handler = foreground_config()
        extra_handler["Foreground"]["stale-session"]["Web"][authority]["Handlers"]["/other"] = {
            "Proxy": "http://127.0.0.1:7331"}
        cases = {
            "background route": {SERVE_KEY: encoded_state(persistent)},
            "non-loopback proxy": {SERVE_KEY: encoded_state(non_loopback)},
            "extra handler": {SERVE_KEY: encoded_state(extra_handler)},
            "hostname mismatch": {SERVE_KEY: encoded_state(foreground_config("other.fixture.ts.net"))},
            "foreign profile alongside owned route": {
                SERVE_KEY: encoded_state(foreground_config()),
                "_serve/foreign": encoded_state(foreground_config()),
            },
        }
        for name, entries in cases.items():
            with self.subTest(name=name):
                state.write_text(json.dumps({**PROFILE_STATE, **entries}, indent=2))
                state.chmod(0o600)
                before = state.read_bytes()
                inode = state.stat().st_ino
                result = self.run_cli("up", "--managed-tailnet", ok=False)
                self.assertIn(PERSISTED_SERVE, result.stderr)
                self.assertEqual(state.read_bytes(), before)
                self.assertEqual(state.stat().st_ino, inode)
                self.assertFalse((self.managed / "daemon.sock").exists())

        # A foreground-shaped route alone is insufficient evidence of ownership.
        policy = json.loads(self.config.read_text())
        del policy["tailscale_serve"]
        self.config.write_text(json.dumps(policy))
        state.write_text(json.dumps({**PROFILE_STATE, SERVE_KEY: encoded_state(foreground_config())}))
        before = state.read_bytes()
        self.assertIn(PERSISTED_SERVE, self.run_cli("up", "--managed-tailnet", ok=False).stderr)
        self.assertEqual(state.read_bytes(), before)

    def test_login_and_child_keep_foreground_state_strict(self):
        self.fake_daemon()
        self.set_managed_policy()
        self.managed.mkdir(mode=0o700)
        state = self.managed / "tailscaled.state"
        state.write_text(json.dumps({**PROFILE_STATE, SERVE_KEY: encoded_state(foreground_config())}))
        state.chmod(0o600)
        before = state.read_bytes()
        with DirectoryLock(self.managed) as lease:
            locked = self.run_cli("up", "--managed-tailnet", ok=False)
            self.assertIn("Managed node already in use", locked.stderr)
            child = subprocess.run([str(self.BIN), "--managed-tailnet-child", str(os.getpid())],
                                   stdin=lease, env=self.env, capture_output=True, text=True, timeout=8)
            self.assertNotEqual(child.returncode, 0)
            self.assertIn(PERSISTED_SERVE, child.stderr)
        login = self.run_cli("tailnet", "login", ok=False)
        self.assertIn(PERSISTED_SERVE, login.stderr)
        self.assertEqual(state.read_bytes(), before)
        self.assertFalse((self.managed / "daemon.sock").exists())

    def test_real_daemon_starts_and_cleans_up_before_authentication(self):
        # Runs the distribution tailscaled with an empty profile. No login,
        # account changes, public route or production socket is used.
        self.managed.mkdir(mode=0o700)
        sock = self.managed / "daemon.sock"
        sock.touch(mode=0o600)
        self.assertIn("Unexpected object", self.run_cli("up", "--managed-tailnet", ok=False).stderr)
        self.assertTrue(sock.is_file())
        sock.unlink()
        with socket.socket(socket.AF_UNIX) as stale:
            stale.bind(str(sock))
        started = time.monotonic()
        result = self.run_cli("up", "--managed-tailnet", ok=False, timeout=45)
        self.assertNotIn("PUBLIC_MCP_URL", result.stdout)
        self.assertIn("MagicDNS", result.stderr)
        self.assertFalse(sock.exists())
        with DirectoryLock(self.managed):
            pass
        print(f"REAL_UNAUTHENTICATED_MANAGED_DAEMON_CLEAN_SHUTDOWN {time.monotonic()-started:.3f}s")

    def test_real_systemd_preflight_namespace(self):
        # Real user-manager transient units, not a fake LocalAPI. No login,
        # credentials, production unit changes, fixed ports or public routes.
        self.managed.mkdir(mode=0o700)
        policy = json.loads(self.config.read_text())
        policy["tailscale_serve"] = {"hostname": MANAGED_HOST, "mcp_https_port": 443,
                                    "admin_https_port": 9443, "foreground_oauth_443": True,
                                    "managed_node": True}
        self.config.write_text(json.dumps(policy))
        common = ["systemd-run", "--user", "--wait", "--pipe", "--collect",
                  "-p", "ProtectSystem=full", "-p", "NoNewPrivileges=yes",
                  "-p", "UMask=0077", "-p", "RuntimeMaxSec=25",
                  "--setenv=HOME=" + str(self.home),
                  "--setenv=XDG_RUNTIME_DIR=" + str(self.tmp / "run")]
        probe = subprocess.run(common + ["/usr/bin/stat", "-Lc", "%u", "/usr/bin/tailscaled"],
                               capture_output=True, text=True, timeout=35)
        self.assertEqual(probe.returncode, 0, probe.stderr)
        if probe.stdout.strip() == "0":
            self.skipTest("This user manager maps host root; overflow test not applicable")
        rendered = self.run_cli("service", "print-unit").stdout
        preflight = next(line.removeprefix("ExecStartPre=") for line in rendered.splitlines()
                         if line.startswith("ExecStartPre="))
        self.assertIn("ProtectSystem=full", rendered)
        self.assertIn("NoNewPrivileges=yes", rendered)
        serve = [str(self.BIN), "serve", "--listen", "127.0.0.1:0"]
        def invoke(pre):
            return subprocess.run(common + pre + serve, capture_output=True, text=True, timeout=40)
        missing = invoke([])
        self.assertNotEqual(missing.returncode, 0)
        self.assertIn("Missing managed executable attestation", missing.stderr)
        checked = invoke(["-p", "ExecStartPre=" + preflight])
        self.assertNotEqual(checked.returncode, 0)
        self.assertIn("MagicDNS", checked.stderr)
        self.assertNotIn("Unsafe Tailscale executable", checked.stderr)
        self.assertFalse((self.managed / "daemon.sock").exists())
        with DirectoryLock(self.managed):
            pass
        stale = invoke([])
        self.assertNotEqual(stale.returncode, 0)
        self.assertIn("Stale managed executable attestation", stale.stderr)

    def test_startup_error_has_error_priority_in_real_journal(self):
        self.set_managed_policy()
        self.managed.mkdir(mode=0o700)
        state = self.managed / "tailscaled.state"
        original = json.dumps({
            **PROFILE_STATE, SERVE_KEY: encoded_state(foreground_config("other.fixture.ts.net")),
        }).encode()
        state.write_bytes(original)
        state.chmod(0o600)
        identifier = f"veyl-startup-test-{os.getpid()}"
        proc = subprocess.run(
            ["systemd-run", "--user", "--wait", "--quiet", "--collect",
             "-p", f"SyslogIdentifier={identifier}", "-p", "SyslogLevel=info",
             "-p", "SyslogLevelPrefix=yes",
             "-p", "StandardOutput=journal", "-p", "StandardError=journal",
             "--setenv=HOME=" + str(self.home),
             "--setenv=XDG_RUNTIME_DIR=" + str(self.tmp / "run"),
             str(self.BIN), "serve", "--listen", "127.0.0.1:0"],
            capture_output=True, text=True, timeout=25,
        )
        self.assertEqual(proc.returncode, 2, (proc.stdout, proc.stderr))
        subprocess.run(
            ["journalctl", "--user", "--sync"], check=True, capture_output=True, timeout=15,
        )
        entries = subprocess.check_output(
            ["journalctl", "--user", "--quiet", "--no-pager", "--since", "-1 min",
             "--priority=err", "--identifier", identifier, "--output=cat"],
            text=True, timeout=15,
        )
        self.assertIn(f"veyl: {PERSISTED_SERVE}", entries)
        self.assertEqual(state.read_bytes(), original)
        self.assertFalse((self.managed / "daemon.sock").exists())

    def test_managed_policy_blocks_updater_downgrade(self):
        old_binary = Path(self.env["VEYL_MANAGED_OLD_BIN"]).resolve()
        old_bundle = self.tmp / "old-bundle"
        old_bundle.mkdir(mode=0o700)
        shutil.copyfile(old_binary, old_bundle / "veyl")
        (old_bundle / "veyl").chmod(0o755)
        digest = hashlib.sha256((old_bundle / "veyl").read_bytes()).hexdigest()
        (old_bundle / "SHA256SUMS").write_text(f"{digest}  veyl\n")

        policy = json.loads(self.config.read_text())
        policy["tailscale_serve"] = {"hostname": MANAGED_HOST, "mcp_https_port": 443,
                                    "admin_https_port": 9443, "foreground_oauth_443": True,
                                    "managed_node": True}
        self.config.write_text(json.dumps(policy))
        bin_dir = self.home / ".local/bin"
        bin_dir.mkdir(mode=0o700)
        installed = bin_dir / "veyl"
        shutil.copyfile(self.BIN, installed)
        installed.chmod(0o755)
        for alias in ("mcp-gateway", "veyl-monitor"):
            (bin_dir / alias).symlink_to("veyl")
        expected = installed.read_bytes()
        policy_bytes = self.config.read_bytes()
        self.BIN = installed
        self.env["DBUS_SESSION_BUS_ADDRESS"] = "unix:path=" + str(self.tmp / "no-user-bus.sock")
        rejected = self.run_cli("update", "--from-dir", str(old_bundle), ok=False, timeout=20)
        self.assertIn("Staged binary identity, version mismatch or downgrade refused", rejected.stderr)
        self.assertEqual(installed.read_bytes(), expected)
        self.assertEqual(self.config.read_bytes(), policy_bytes)

        # Exercise the separate state-compatibility check with a bundle that
        # has the same version but cannot read the managed state format.
        version = self.run_cli("--version").stdout.split()[1]
        stub = old_bundle / "veyl"
        source = self.tmp / "version_only.c"
        source.write_text(
            "#include <stdio.h>\n"
            "#include <string.h>\n"
            "int main(int argc, char **argv) {\n"
            '    if (argc != 2 || strcmp(argv[1], "--version")) return 2;\n'
            "    const char *name = strrchr(argv[0], '/');\n"
            f'    printf("%s %s\\n", name ? name + 1 : argv[0], {json.dumps(version)});\n'
            "    return 0;\n"
            "}\n"
        )
        subprocess.run(["/usr/bin/cc", "-O2", str(source), "-o", str(stub)], check=True, timeout=15)
        digest = hashlib.sha256(stub.read_bytes()).hexdigest()
        (old_bundle / "SHA256SUMS").write_text(f"{digest}  veyl\n")
        rejected = self.run_cli("update", "--from-dir", str(old_bundle), ok=False, timeout=20)
        self.assertIn("Staged executable cannot read the current persistent state", rejected.stderr)
        self.assertEqual(installed.read_bytes(), expected)
        self.assertEqual(self.config.read_bytes(), policy_bytes)

    def fake_daemon(self, host=MANAGED_HOST, persist=False, delayed=False):
        backend = self.tmp / "fixture.py"
        backend.write_text(FIXTURE.format(tests=str(Path(__file__).resolve().parent),
                                          binary=str(self.BIN), host=host,
                                          persist=persist, delayed=delayed, serve_key=SERVE_KEY))
        script = self.tmp / "tailscaled-fixture"
        # Python starts with /dev/null on stdin. Keep the inherited identity lease on fd 3.
        script.write_text(f'#!/usr/bin/sh\nexec 3<&0\nexec /usr/bin/python3 -B {shlex.quote(str(backend))} "$@" </dev/null\n')
        script.chmod(0o700)
        self.env["VEYL_TEST_MANAGED_TAILSCALED"] = str(script)

    def wait_for_exit(self, pid):
        end = time.monotonic() + 8
        proc = Path(f"/proc/{pid}/stat")
        while proc.exists():
            try:
                if proc.read_text().rsplit(")", 1)[-1].split()[0] == "Z":
                    return
            except (FileNotFoundError, ProcessLookupError):
                return
            self.assertLess(time.monotonic(), end)
            time.sleep(.05)

    def pid(self):
        return int((self.managed / "fixture.pid").read_text())

    def wait_for_lease_release(self):
        # A zombie can be observed just before the kernel releases its files.
        deadline = time.monotonic() + 3
        while True:
            try:
                with DirectoryLock(self.managed):
                    return
            except BlockingIOError:
                self.assertLess(time.monotonic(), deadline, "Identity lease leaked after crash")
                time.sleep(.025)

    def test_sigkill_recovers_persisted_foreground(self):
        self.run_cli("mode", "yolo", "--yes")
        self.fake_daemon(persist=True)
        keys = {**PROFILE_STATE, "profile-value": "AAEC/w==",
                "_serve/unused": encoded_state(None), SERVE_KEY: "e30="}
        self.safe_preview(keys)
        self.run_cli("tailnet", "adopt-preview", "--yes")
        state = self.managed / "tailscaled.state"
        p, mcp, admin, _ = self.start_bg("up", "--managed-tailnet", "--root", str(self.workspace), "--listen", "127.0.0.1:0")
        client, tokens = self.authorize(mcp, admin, MANAGED_HOST, "https://" + MANAGED_HOST, "yolo")
        sid = self.connect(mcp, MANAGED_HOST, tokens["access_token"])
        self.assertEqual(self.tool(mcp, MANAGED_HOST, tokens["access_token"], sid,
                                  "read_file", {"path": "hello.txt"}), "workspace-hello")
        child = self.pid()
        active = json.loads(state.read_bytes())
        sessions = json.loads(base64.b64decode(active[SERVE_KEY]))["Foreground"]
        self.assertEqual(len(sessions), 1)
        self.assertEqual(next(iter(sessions.values()))["Web"][f"{MANAGED_HOST}:443"],
                         {"Handlers": {"/": {"Proxy": f"http://{mcp}"}}})
        p.kill()
        self.assertEqual(p.wait(timeout=8), -signal.SIGKILL)
        self.wait_for_exit(child)
        self.wait_for_lease_release()
        self.assertEqual(json.loads(state.read_bytes()), active)

        p, mcp, _, lines = self.start_bg("serve", "--listen", "127.0.0.1:0")
        self.assertIn("Retired stale Veyl foreground Funnel state", lines)
        self.assertEqual(json.loads((self.managed / "fixture.start.state").read_bytes()), keys)
        self.assertEqual(state.stat().st_mode & 0o7777, 0o600)
        fresh = json.loads(base64.b64decode(json.loads(state.read_bytes())[SERVE_KEY]))["Foreground"]
        self.assertEqual(len(fresh), 1)
        self.assertTrue(sessions.keys().isdisjoint(fresh))
        self.assertEqual(next(iter(fresh.values()))["Web"][f"{MANAGED_HOST}:443"],
                         {"Handlers": {"/": {"Proxy": f"http://{mcp}"}}})
        rotated, original_refresh = self.refresh_access(mcp, MANAGED_HOST, client, tokens)
        sid = self.connect(mcp, MANAGED_HOST, rotated)
        self.assertEqual(self.tool(mcp, MANAGED_HOST, rotated, sid, "read_file", {"path": "hello.txt"}),
                         "workspace-hello")
        # A daemon-only crash leaves the route in the file store and the
        # bound socket behind. Restart against that same persisted identity.
        child = self.pid()
        os.kill(child, signal.SIGKILL)
        self.assertNotEqual(p.wait(timeout=8), 0)
        self.wait_for_exit(child)
        self.wait_for_lease_release()
        sock = self.managed / "daemon.sock"
        if not sock.exists():
            with socket.socket(socket.AF_UNIX) as stale:
                stale.bind(str(sock))
        self.assertTrue(sock.is_socket())
        self.fake_daemon(persist=True, delayed=True)
        p, mcp, _, lines = self.start_bg("serve", "--listen", "127.0.0.1:0")
        self.assertIn("Retired stale Veyl foreground Funnel state", lines)
        self.assertTrue((self.managed / "fixture.delayed-readiness").exists())
        self.assertEqual(json.loads((self.managed / "fixture.start.state").read_bytes()), keys)
        sid = self.connect(mcp, MANAGED_HOST, rotated)
        self.assertEqual(self.tool(mcp, MANAGED_HOST, rotated, sid, "read_file", {"path": "hello.txt"}),
                         "workspace-hello")
        self.assert_refresh_replay_denied(mcp, MANAGED_HOST, original_refresh, rotated)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        self.assertEqual(json.loads(state.read_bytes()), keys)

    def refresh_access(self, mcp, authority, client, tokens):
        form = urlencode({"grant_type": "refresh_token", "client_id": client,
                          "refresh_token": tokens["refresh_token"],
                          "resource": f"https://{authority}/mcp"})
        headers = {"Content-Type": "application/x-www-form-urlencoded"}
        status, _, body = self.proxy_request(mcp, authority, "POST", "/oauth/token", form, headers)
        self.assertEqual(status, 200, "OAuth refresh failed")
        result = json.loads(body)
        self.assertTrue(result["access_token"] != tokens["access_token"])
        self.assertTrue(result["refresh_token"] != tokens["refresh_token"])
        return result["access_token"], form

    def assert_refresh_replay_denied(self, mcp, authority, form, access):
        headers = {"Content-Type": "application/x-www-form-urlencoded"}
        self.assertEqual(self.proxy_request(mcp, authority, "POST", "/oauth/token", form, headers)[0], 400)
        self.assertEqual(self.rpc(mcp, authority, access, "initialize")[0], 401)

    def test_released_oauth_and_receipt_survive_state5_update(self):
        candidate = self.BIN
        released = Path(self.env["VEYL_MANAGED_OLD_BIN"]).resolve()
        self.assertEqual(hashlib.sha256(released.read_bytes()).hexdigest(),
                         "69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd")
        self.BIN = released
        self.run_cli("mode", "yolo", "--yes")
        daemon, socket_path = self.start_fake_tailscale()
        p, mcp, admin, _ = self.start_bg("up", "--tailscale", "--root", str(self.workspace),
            "--public-port", "10000", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0")
        authority = SYSTEM_HOST + ":10000"
        client, tokens = self.authorize(mcp, admin, authority, "https://" + authority, "yolo")
        sid = self.connect(mcp, authority, tokens["access_token"])
        args = (mcp, authority, tokens["access_token"], sid)
        goal = json.loads(self.tool(*args, "goal_create", {
            "description": "Release state fixture", "request_id": "release-state-goal",
            "acceptance_criteria": [{"description": "Retain owner across update"}]}))
        job = json.loads(self.tool(*args, "exec_command", {
            "command": "printf upgrade-canary", "request_id": "upgrade-proof", "timeout_seconds": 5}))
        self.assertEqual(job["exit_code"], 0, job)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        policy = json.loads(self.config.read_bytes())
        receipt = Path(policy["job_state_dir"]) / job["job_id"] / "receipt.json"
        oauth = Path(policy["oauth"]["state_dir"]) / "oauth-state.json"
        goals = self.root / ".clients.json.goals/goals.json"
        preserved = [self.config, receipt, oauth, goals]
        before = [p.read_bytes() for p in preserved]

        installed = self.home / ".local/bin/veyl"
        installed.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        shutil.copy2(released, installed)
        bundle = self.tmp / "bundle"
        bundle.mkdir(mode=0o700)
        shutil.copy2(candidate, bundle / "veyl")
        digest = hashlib.sha256(candidate.read_bytes()).hexdigest()
        (bundle / "SHA256SUMS").write_text(f"{digest}  veyl\n")
        update = subprocess.run(["/usr/bin/bwrap", "--unshare-net", "--unshare-pid",
            "--die-with-parent", "--ro-bind", "/", "/", "--bind", str(self.tmp), str(self.tmp),
            "--tmpfs", "/run", "--proc", "/proc", "--dev", "/dev", "--",
            str(bundle / "veyl"), "update", "--from-dir", str(bundle)],
            env=dict(self.env, DBUS_SESSION_BUS_ADDRESS="unix:path=" + str(self.tmp / "no-bus")),
            capture_output=True, text=True, timeout=35)
        self.assertEqual(update.returncode, 0, update.stderr)
        self.assertEqual(hashlib.sha256(installed.read_bytes()).hexdigest(), digest)
        self.assertEqual([p.read_bytes() for p in preserved], before)
        self.BIN = installed
        p, mcp, _, _ = self.start_bg("serve", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0")
        access, original_refresh = self.refresh_access(mcp, authority, client, tokens)
        sid = self.connect(mcp, authority, access)
        self.assertEqual(json.loads(self.tool(mcp, authority, access, sid, "goal_get", {"goal_id": goal["id"]})), goal)
        self.assertEqual(json.loads(self.tool(mcp, authority, access, sid,
                          "job_status", {"job_id": job["job_id"]}))["exit_code"], 0)
        self.assert_refresh_replay_denied(mcp, authority, original_refresh, access)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        self.assertEqual(daemon.snapshot(), daemon.initial)

    def test_owned_daemon_recovery_migration_and_safe_return(self):
        old_node, socket_path = self.start_fake_tailscale()
        saved_state = old_node.snapshot()
        self.run_cli("mode", "yolo", "--yes")
        daemon, mcp, admin, _ = self.start_bg("up", "--tailscale", "--root", str(self.workspace),
            "--public-port", "10000", "--funnel-socket", str(socket_path), "--listen", "127.0.0.1:0")
        old_authority = SYSTEM_HOST + ":10000"
        old_origin = "https://" + old_authority
        old_client, old_tokens = self.authorize(mcp, admin, old_authority, old_origin, "yolo")
        sid = self.connect(mcp, old_authority, old_tokens["access_token"])
        goal = json.loads(self.tool(mcp, old_authority, old_tokens["access_token"], sid,
            "goal_create", {"description":"Keep original goal", "request_id":"issuer-goal",
                            "acceptance_criteria":[{"description":"Retain original grant owner"}]}))
        job = json.loads(self.tool(mcp, old_authority, old_tokens["access_token"], sid,
            "exec_command", {"command":"printf retained", "request_id":"issuer-job","timeout_seconds":5}))
        self.assertEqual(job["exit_code"], 0, job)
        self.run_cli("down")
        self.assertEqual(daemon.wait(timeout=8), 0)
        old_policy = json.loads(self.config.read_bytes())
        persisted_goal = self.root / ".clients.json.goals/goals.json"
        goal_bytes = persisted_goal.read_bytes()
        receipt = Path(old_policy["job_state_dir"]) / job["job_id"] / "receipt.json"
        receipt_bytes = receipt.read_bytes()

        self.fake_daemon()
        self.safe_preview()
        self.run_cli("tailnet", "adopt-preview", "--yes")
        migration = ("serve", "change-funnel-port", "--public-port", "443", "--managed-tailnet")
        self.run_cli(*migration, "wrong.fixture.ts.net", "--yes", ok=False)
        self.assertEqual(json.loads(self.config.read_bytes()), old_policy)
        try:
            self.run_cli(*migration, MANAGED_HOST, "--yes")
        except AssertionError:
            error_log = self.managed / "fixture.stderr"
            if error_log.exists():
                print(error_log.read_text())
            raise
        new_policy = json.loads(self.config.read_bytes())
        self.assertTrue(new_policy["tailscale_serve"]["managed_node"])
        self.assertEqual(new_policy["tailscale_serve"]["hostname"], MANAGED_HOST)
        for key in old_policy.keys() - {"tailscale_serve", "oauth"}:
            self.assertEqual(old_policy[key], new_policy[key], key)
        original_registry = Path(old_policy["oauth"]["state_dir"]) / "oauth-state.json"
        self.assertEqual(json.loads(original_registry.read_bytes())["payload"]["families"], [])
        self.assertEqual(persisted_goal.read_bytes(), goal_bytes)
        self.assertEqual(receipt.read_bytes(), receipt_bytes)
        self.assertEqual(old_node.snapshot(), saved_state)

        # Hostname drift on the first start cannot publish a new OAuth issuer.
        self.fake_daemon("different.fixture.ts.net")
        drift = self.run_cli("serve", "--listen", "127.0.0.1:0", ok=False)
        self.assertIn("explicit issuer migration required", drift.stderr)
        self.assertFalse((Path(new_policy["oauth"]["state_dir"]) / "oauth-state.json").exists())
        self.assertFalse((self.managed / "daemon.sock").exists())
        self.fake_daemon()

        p, mcp, admin, _ = self.start_bg("serve", "--listen", "127.0.0.1:0")
        child = self.pid()
        self.assertEqual(Path(f"/proc/{child}/fd/3").resolve(), self.managed)
        self.run_cli("serve", ok=False)
        self.assertEqual(self.rpc(mcp, MANAGED_HOST, old_tokens["access_token"], "initialize")[0], 401)
        _, minted = self.authorize(mcp, admin, MANAGED_HOST, "https://" + MANAGED_HOST, "yolo")
        sid = self.connect(mcp, MANAGED_HOST, minted["access_token"])
        self.assertEqual(self.tool(mcp, MANAGED_HOST, minted["access_token"], sid,
                         "read_file", {"path":"hello.txt"}), "workspace-hello")
        self.tool(mcp, MANAGED_HOST, minted["access_token"], sid, "goal_get", {"goal_id":goal["id"]}, ok=False)
        p.kill()
        self.assertEqual(p.wait(timeout=8), -signal.SIGKILL)
        self.wait_for_exit(child)
        self.wait_for_lease_release()
        p, mcp, _, _ = self.start_bg("serve", "--listen", "127.0.0.1:0")
        child = self.pid()
        os.kill(child, signal.SIGKILL)
        self.assertNotEqual(p.wait(timeout=8), 0)
        self.wait_for_exit(child)
        p, mcp, _, _ = self.start_bg("serve", "--listen", "127.0.0.1:0")
        sid = self.connect(mcp, MANAGED_HOST, minted["access_token"])
        self.assertEqual(self.tool(mcp, MANAGED_HOST, minted["access_token"], sid,
                         "read_file", {"path":"hello.txt"}), "workspace-hello")
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8), 0)
        self.wait_for_exit(self.pid())
        self.run_cli("serve", "change-funnel-port", "--public-port", "10000", "--system-tailnet",
                     SYSTEM_HOST, "--funnel-socket", str(socket_path), "--yes")
        returned = json.loads(self.config.read_bytes())
        self.assertNotIn("managed_node", returned["tailscale_serve"])
        self.assertNotEqual(old_policy["oauth"]["state_dir"], returned["oauth"]["state_dir"])
        self.assertEqual(receipt.read_bytes(), receipt_bytes)
        self.assertEqual(persisted_goal.read_bytes(), goal_bytes)


class DirectoryLock:
    def __init__(self, path):
        self.path = path

    def __enter__(self):
        self.fd = os.open(self.path, os.O_RDONLY | os.O_DIRECTORY)
        try:
            fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BaseException:
            os.close(self.fd)
            raise
        return self.fd

    def __exit__(self, *_):
        os.close(self.fd)


if __name__ == "__main__":
    import sys
    names = sys.argv[1:] or ["test_adopt_stopped_identity_without_copying_and_reject_persisted_routes",
                             "test_adopt_preview_rejects_foreground_state",
                             "test_recovery_rejects_foreign_routes_without_replacing_state",
                             "test_login_and_child_keep_foreground_state_strict",
                             "test_real_daemon_starts_and_cleans_up_before_authentication",
                             "test_startup_error_has_error_priority_in_real_journal"]
    suite = unittest.TestSuite(Managed(name) for name in names)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
