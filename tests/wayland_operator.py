#!/usr/bin/env python3
"""Local desktop prerequisite controls; private headless Sway, never host GUI."""
import json
import os
from pathlib import Path
import socket
import stat
import subprocess
import sys
import time
import unittest

BIN = Path(os.environ.get("MCP_GATEWAY_BIN", "/candidate")).resolve()


def report(env):
    p = subprocess.run(["/candidate", "platform", "--desktop"], env=env,
                       capture_output=True, text=True, timeout=5)
    assert p.returncode == 0, p.stderr
    d = json.loads(p.stdout)
    assert set(d) == {"sway", "session_bus", "graphical_handoff", "authority"}
    assert d["authority"] == "local_operator_only"
    assert not any(x in p.stdout + p.stderr for x in ("/run/", "/tmp/", "CANARY"))
    return d


def wait_for(proc, predicate, log):
    until = time.monotonic() + 6
    while time.monotonic() < until:
        assert proc.poll() is None, log.read_text()
        value = predicate()
        if value:
            return value
        time.sleep(.05)
    raise AssertionError(log.read_text())


def stop(proc):
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=3)
    assert proc.poll() is not None


def inside(case):
    uid = os.geteuid()
    assert uid != 0
    runtime = Path(f"/run/user/{uid}")
    runtime.mkdir(parents=True, mode=0o700)
    env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime),
               WAYLAND_DISPLAY="wayland-0", SWAYSOCK=str(runtime / f"sway-ipc.{uid}.{os.getpid()}.sock"),
               DBUS_SESSION_BUS_ADDRESS=f"unix:path={runtime}/bus")
    denied = {"sway": "unavailable", "session_bus": "unavailable",
              "graphical_handoff": "operator_action_required", "authority": "local_operator_only"}
    if case == "headless":
        assert report(dict(os.environ)) == denied
        assert report(env) == denied
        assert report(dict(env, XDG_RUNTIME_DIR="/tmp/CANARY")) == denied
        assert report(dict(env, WAYLAND_DISPLAY="../CANARY")) == denied
        return
    if case == "fake":
        with socket.socket(socket.AF_UNIX) as wayland, socket.socket(socket.AF_UNIX) as ipc, socket.socket(socket.AF_UNIX) as bus:
            for s, path in ((wayland, runtime / "wayland-0"), (ipc, env["SWAYSOCK"]), (bus, runtime / "bus")):
                s.bind(str(path))
                s.listen(8)
            assert report(env) == denied
            for s in (wayland, bus):
                s.settimeout(1)
                conn, _ = s.accept()
                with conn:
                    conn.settimeout(1)
                    assert conn.recv(1) == b""
            # A same-UID socket alone must not impersonate either service.
            (runtime / "wayland-0").unlink()
            (runtime / "wayland-0").symlink_to(runtime / "bus")
            assert report(env) == denied
        return
    if case == "backlog":
        with socket.socket(socket.AF_UNIX) as server, socket.socket(socket.AF_UNIX) as filler:
            server.bind(str(runtime / "wayland-0"))
            server.listen(0)
            filler.settimeout(1)
            filler.connect(str(runtime / "wayland-0"))
            started = time.monotonic()
            assert report(env) == denied
            assert time.monotonic() - started < 2
        return
    assert case == "sway"
    Path("/etc/machine-id").write_text("0123456789abcdef0123456789abcdef\n")
    Path("/etc/passwd").write_text(f"fixture:x:{uid}:{os.getegid()}:Fixture:/tmp:/usr/bin/sh\n")
    Path("/tmp/sway.conf").write_text("xwayland disable\noutput * mode 640x480\n")
    sway_env = dict(env, WLR_BACKENDS="headless", WLR_RENDERER="pixman",
                    WLR_HEADLESS_OUTPUTS="1", WLR_LIBINPUT_NO_DEVICES="1")
    sway_env.pop("WAYLAND_DISPLAY")
    sway_env.pop("SWAYSOCK")
    with open("/tmp/sway.log", "wb") as log:
        sway = subprocess.Popen(["/usr/bin/sway", "-c", "/tmp/sway.conf"],
                                env=sway_env, stdout=log, stderr=log)
        try:
            def ready():
                displays = [p for p in runtime.glob("wayland-*") if stat.S_ISSOCK(p.lstat().st_mode)]
                ipcs = list(runtime.glob(f"sway-ipc.{uid}.{sway.pid}.sock"))
                return (displays[0], ipcs[0]) if len(displays) == len(ipcs) == 1 else None
            display, ipc = wait_for(sway, ready, Path("/tmp/sway.log"))
            env.update(WAYLAND_DISPLAY=display.name, SWAYSOCK=str(ipc))
            no_bus = report(env)
            assert no_bus == dict(denied, sway="available"), no_bus
            with open("/tmp/bus.log", "wb") as bus_log:
                bus = subprocess.Popen(["/usr/bin/dbus-daemon", "--session", "--nofork", "--nopidfile",
                                        f"--address=unix:path={runtime}/bus"],
                                       env=env, stdout=bus_log, stderr=bus_log)
                try:
                    wait_for(bus, lambda: (runtime / "bus").exists(), Path("/tmp/bus.log"))
                    available = report(env)
                    assert available == dict(denied, sway="available", session_bus="available",
                                             graphical_handoff="manual_dashboard_pairing"), available
                    assert report(dict(env, WAYLAND_DISPLAY="wayland-99999"))["sway"] == "unavailable"
                    assert report(dict(env, SWAYSOCK="/tmp/CANARY"))["sway"] == "unavailable"
                    assert report(dict(env, DBUS_SESSION_BUS_ADDRESS="unix:path=/tmp/CANARY"))["graphical_handoff"] == "operator_action_required"
                finally:
                    stop(bus)
            assert report(env)["graphical_handoff"] == "operator_action_required"
        finally:
            stop(sway)
    assert report(env) == denied


class Desktop(unittest.TestCase):
    def fixture(self, case):
        cmd = ["/usr/bin/bwrap", "--unshare-all", "--die-with-parent", "--new-session",
               "--cap-drop", "ALL", "--clearenv", "--ro-bind", "/usr", "/usr",
               "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib", "/lib64",
               "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--tmpfs", "/run",
               "--dir", "/etc", "--setenv", "HOME", "/tmp", "--setenv", "PATH", "/usr/bin",
               "--ro-bind", str(BIN), "/candidate", "--ro-bind", str(Path(__file__).resolve()), "/fixture.py",
               "--chdir", "/tmp", "/usr/bin/python3", "-B", "/fixture.py", "--inside", case]
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=35)
        self.assertEqual(p.returncode, 0, p.stderr)

    def test_headless_and_spoofed_environment(self):
        self.fixture("headless")

    def test_fake_same_uid_socket_and_symlink(self):
        self.fixture("fake")

    def test_real_disposable_sway_and_session_bus(self):
        self.fixture("sway")

    def test_full_socket_backlog_is_bounded(self):
        self.fixture("backlog")

    def test_no_remote_desktop_tool_and_manual_pair(self):
        import product_features as pf
        f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.start()
        session = f.connect()
        _, listing = f.rpc("tools/list", session)
        names = {t["name"] for t in listing["result"]["tools"]}
        for name in ("platform_info", "desktop_status", "desktop_handoff", "screenshot", "read_clipboard", "write_clipboard"):
            self.assertNotIn(name, names)
            _, reply = f.rpc("tools/call", session, params={"name":name, "arguments":{}})
            self.assertTrue("error" in reply or reply["result"]["isError"], reply)
        self.assertTrue(f.pair())


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--inside":
        inside(sys.argv[2])
    else:
        unittest.main(verbosity=2)