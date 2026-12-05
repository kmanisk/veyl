#!/usr/bin/env python3
"""Real host-job acceptance. Run as the unprivileged operator in a disposable systemd VM."""

import errno
import json
import os
import pty
import select
import signal
import subprocess
import time
import unittest
from pathlib import Path

import oauth_scoped_parity
import product_features as product


class Terminal:
    def __init__(self, binary, config, job):
        self.job = job
        self.output = bytearray()
        self.status = None
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.execv(binary, [binary, "host-job", "approve", job, "--config", config])

    def read(self):
        if not select.select([self.fd], [], [], 0.05)[0]:
            return
        try:
            self.output.extend(os.read(self.fd, 8192))
        except OSError as exc:
            if exc.errno != errno.EIO:
                raise

    def await_prompt(self, phrase):
        deadline = time.monotonic() + 12
        while phrase not in self.output:
            self.read()
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                self.status = status
                raise AssertionError(self.output.decode(errors="replace"))
            if time.monotonic() >= deadline:
                raise AssertionError((phrase, self.output.decode(errors="replace")))

    def authenticate(self):
        self.await_prompt(b"password for")
        os.write(self.fd, os.environ["VEYL_VM_FIXTURE_PASSWORD"].encode() + b"\n")
        self.await_prompt(b"to execute or Enter to decline:")

    def approve(self):
        os.write(self.fd, f"approve {self.job}\n".encode())

    def reap(self, timeout=12):
        deadline = time.monotonic() + timeout
        while self.status is None and time.monotonic() < deadline:
            self.read()
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                self.status = status
        self.read()
        if self.status is None:
            raise AssertionError(self.output.decode(errors="replace"))
        return os.waitstatus_to_exitcode(self.status), self.output.decode(errors="replace")

    def close(self):
        if self.status is None:
            os.kill(self.pid, signal.SIGKILL)
            _, self.status = os.waitpid(self.pid, 0)
        os.close(self.fd)


def eventually(check, seconds=12):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if value := check():
            return value
        time.sleep(0.05)
    raise AssertionError(f"Condition did not become true within {seconds}s")


class HostAuthority(unittest.TestCase):
    def setUp(self):
        self.fixture = f = product.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc.update(policy_version=4, job_state_dir=str(f.base / "jobs"), job_profiles={
            "probe": {"executable": "/usr/bin/true", "args": [], "timeout_seconds": 5},
        })
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False, tools=[
                "exec_command", "task_run", "job_status", "job_logs", "job_cancel", "list_jobs",
            ])
        f.write_config()
        f.cli("mode", "yolo", "primary", "--confirm-native")
        self.gateway = f.start()
        self.session = f.connect()
        self.standard = f.connect(product.OTHER_TOKEN)
        self.binary = product.BIN
        self.config = f.config

    def call(self, name, args, *, denied=False, standard=False):
        session = self.standard if standard else self.session
        token = product.OTHER_TOKEN if standard else product.TOKEN
        result = self.fixture.call(name, args, session, token)
        self.assertEqual(result["isError"], denied, result)
        return result if denied else json.loads(result["content"][0]["text"])

    def schema(self, standard=False):
        headers, doc = self.fixture.rpc("tools/list", self.standard if standard else self.session,
                                        product.OTHER_TOKEN if standard else product.TOKEN)
        self.assertIsNotNone(headers)
        return next(tool["inputSchema"]["properties"] for tool in doc["result"]["tools"]
                    if tool["name"] == "task_run")

    def request(self, argv, **args):
        result = self.call("task_run", {"argv": argv, "privileged": True, **args})
        self.assertEqual(result["local_approval"], "required", result)
        return result["job_id"]

    def terminal(self, job):
        terminal = Terminal(str(self.binary), str(self.config), job)
        self.addCleanup(terminal.close)
        terminal.authenticate()
        return terminal

    def state(self, job, expected):
        return eventually(lambda: self.read_state(job, expected))

    def read_state(self, job, expected):
        status = self.call("job_status", {"job_id": job})
        return status if status["state"] == expected else None

    def log(self, job):
        return self.call("job_logs", {"job_id": job})

    def run_host(self, argv, **args):
        job = self.request(argv, **args)
        terminal = self.terminal(job)
        terminal.approve()
        exit_code, trace = terminal.reap()
        self.assertEqual(exit_code, 0, trace)
        return self.state(job, "completed"), self.log(job)

    def test_schema_admission_dedup_and_native_identity(self):
        self.assertEqual(self.schema()["privileged"]["type"], "boolean")
        self.assertFalse(self.schema()["privileged"]["default"])
        self.assertNotIn("privileged", self.schema(standard=True))
        args = {"privileged": True, "argv": ["/usr/bin/id", "-u"], "request_id": "host-id"}
        self.call("task_run", args, standard=True, denied=True)
        self.call("task_run", dict(args, privileged="true"), denied=True)
        self.call("task_run", dict(args, cwd=str(self.fixture.workspace)), denied=True)
        self.call("task_run", dict(args, argv=["id", "-u"]), denied=True)
        status, _, _ = self.fixture.request(self.fixture.mcp, "POST", "/mcp", {
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "task_run", "arguments": args},
        })
        self.assertEqual(status, 401)
        native = self.call("exec_command", {"argv": ["/usr/bin/id", "-u"], "timeout_seconds": 5})
        self.assertEqual(native["stdout"], f"{os.getuid()}\n")
        native = self.call("exec_command", {"argv": ["/usr/bin/sudo", "-n", "/usr/bin/id", "-u"],
                                            "timeout_seconds": 5})
        self.assertNotEqual(native["exit_code"], 0)
        self.assertNotEqual(native["stdout"], "0\n")
        job = self.request(args["argv"], request_id=args["request_id"])
        self.assertEqual(self.call("task_run", args)["job_id"], job)
        self.call("task_run", dict(args, argv=["/usr/bin/id", "-g"]), denied=True)
        self.call("job_cancel", {"job_id": job}, standard=True, denied=True)
        self.assertEqual(self.log(job)["stdout"], "")
        declined = self.terminal(job)
        os.write(declined.fd, b"\n")
        self.assertEqual(declined.reap()[0], 0)
        self.state(job, "canceled")

    def test_system_uid_namespaces_and_literal_argv(self):
        command = (
            "import os,pathlib,sys; "
            "assert os.geteuid()==0; "
            "assert all(os.readlink('/proc/self/ns/'+n)==os.readlink('/proc/1/ns/'+n) "
            "for n in ('user','mnt')); "
            "assert 'NoNewPrivs:\\t0' in pathlib.Path('/proc/self/status').read_text(); "
            "print(sys.argv[1]); print(os.geteuid()); "
            "assert pathlib.Path('/sys/fs/cgroup/cgroup.controllers').is_file()"
        )
        status, logs = self.run_host(["/usr/bin/python3", "-c", command, r"$HOME ${PATH} $(literal)"])
        self.assertEqual(status["exit_code"], 0)
        self.assertEqual(logs["stdout"], "$HOME ${PATH} $(literal)\n0\n")
        self.fixture.cli("audit", "verify")
        self.assertIn("yolo_host_approved", self.fixture.audit.read_text())

    def test_host_systemd_package_query_mount_and_bounded_output(self):
        status, logs = self.run_host(["/usr/bin/systemctl", "is-active", "systemd-journald.service"])
        self.assertEqual(status["exit_code"], 0)
        self.assertEqual(logs["stdout"], "active\n")
        status, _ = self.run_host(["/usr/bin/dpkg", "--audit"])
        self.assertEqual(status["exit_code"], 0)
        mount = self.fixture.workspace / "private-mount"
        mount.mkdir()
        status, _ = self.run_host(["/usr/bin/mount", "-t", "tmpfs", "-o", "size=1m,nosuid,nodev,noexec",
                                   "tmpfs", str(mount)])
        self.assertEqual(status["exit_code"], 0)
        self.assertTrue(os.path.ismount(mount))
        status, _ = self.run_host(["/usr/bin/umount", str(mount)])
        self.assertEqual(status["exit_code"], 0)
        self.assertFalse(os.path.ismount(mount))
        status, logs = self.run_host(["/usr/bin/python3", "-c",
            "import sys; print('o'*300); print('e'*300,file=sys.stderr); sys.exit(23)"],
            max_output_bytes=64)
        self.assertEqual(status["exit_code"], 23)
        self.assertTrue(status["stdout_truncated"])
        self.assertTrue(status["stderr_truncated"])
        self.assertEqual(logs["stdout"], "o" * 64)
        self.assertEqual(logs["stderr"], "e" * 64)

    def launch_descendant(self, seconds, name):
        marker = self.fixture.workspace / name
        child_script = f"echo $$ > {marker}; exec /usr/bin/sleep 300"
        job = self.request(["/usr/bin/sh", "-c", f"/usr/bin/setsid /usr/bin/sh -c '{child_script}' & wait"],
                           timeout_seconds=seconds)
        terminal = self.terminal(job)
        terminal.approve()
        pid = eventually(lambda: int(marker.read_text()) if marker.exists() and marker.stat().st_size else None)
        self.assertTrue(Path(f"/proc/{pid}").exists())
        return job, terminal, pid

    def descendant_gone(self, pid):
        eventually(lambda: not Path(f"/proc/{pid}").exists())

    def test_cancellation_and_timeout_kill_setsid_descendants(self):
        job, terminal, pid = self.launch_descendant(30, "cancel.pid")
        self.call("job_cancel", {"job_id": job})
        self.assertEqual(terminal.reap()[0], 0)
        self.state(job, "canceled")
        self.descendant_gone(pid)
        job, terminal, pid = self.launch_descendant(2, "timeout.pid")
        self.assertEqual(terminal.reap()[0], 0)
        self.state(job, "timed_out")
        self.descendant_gone(pid)

    def test_supervisor_crash_and_gateway_restart_recover_without_replay(self):
        job, terminal, pid = self.launch_descendant(45, "crash.pid")
        os.kill(terminal.pid, signal.SIGKILL)
        terminal.reap()
        self.descendant_gone(pid)
        self.fixture.stop(self.gateway)
        self.fixture.start()
        self.session = self.fixture.connect()
        self.state(job, "uncertain")
        self.fixture.cli("host-job", "reconcile", job)
        self.state(job, "lost")
        self.fixture.cli("audit", "verify")

    def test_audit_replacement_prevents_approved_command(self):
        marker = self.fixture.workspace / "forbidden-marker"
        job = self.request(["/usr/bin/touch", str(marker)])
        terminal = self.terminal(job)
        audit = self.fixture.audit
        displaced = audit.with_suffix(".displaced")
        audit.rename(displaced)
        try:
            audit.touch(mode=0o600)
            terminal.approve()
            rc, trace = terminal.reap()
            self.assertNotEqual(rc, 0, trace)
            self.assertFalse(marker.exists())
        finally:
            audit.unlink()
            displaced.rename(audit)
        self.state(job, "uncertain")
        self.fixture.cli("host-job", "reconcile", job)
        self.fixture.cli("audit", "verify")


class OAuthHostAuthority(HostAuthority):
    def setUp(self):
        self.fixture = f = oauth_scoped_parity.ScopedParity()
        f.setUp()
        self.addCleanup(f.doCleanups)
        self.addCleanup(f.tearDown)
        f.prep(initial_mode="yolo", workspace_jobs=True)
        _, issued = f.pair("privileged fixture")
        self.access = issued["access_token"]
        self.session = f.session(self.access)
        self.binary, self.config = f.BIN, f.cfg

    def call(self, name, args, *, denied=False):
        result = self.fixture.call(self.access, self.session, name, args)
        self.assertEqual(result["isError"], denied, result)
        return result if denied else json.loads(result["content"][0]["text"])

    def test_oauth_real_privilege_and_downgrade_stops_host_job(self):
        from global_authorization import c
        code, _, reply = self.fixture.rpc(self.fixture.mcp, c.HOST, self.access, "tools/list",
                                           session=self.session)
        self.assertEqual(code, 200)
        schema = next(t["inputSchema"]["properties"] for t in reply["result"]["tools"]
                      if t["name"] == "task_run")
        self.assertEqual(schema["privileged"]["type"], "boolean")
        self.assertFalse(schema["privileged"]["default"])
        job = self.request(["/usr/bin/id", "-u"])
        terminal = self.terminal(job)
        terminal.approve()
        self.assertEqual(terminal.reap()[0], 0)
        self.assertEqual(self.state(job, "completed")["exit_code"], 0)
        self.assertEqual(self.log(job)["stdout"], "0\n")
        job, terminal, pid = self.launch_descendant(30, "oauth-revoke.pid")
        self.fixture.choose("standard")
        self.assertEqual(terminal.reap()[0], 0)
        self.descendant_gone(pid)
        self.fixture.run_cli("audit", "verify", "--config", str(self.config))


if __name__ == "__main__":
    if (os.getuid() == 0 or not os.environ.get("VEYL_VM_FIXTURE_PASSWORD")
            or Path("/etc/hostname").read_text().strip() != "veyl-host-test"):
        raise SystemExit("Run as the disposable veyl-host-test VM operator with fixture sudo credentials.")
    tests = unittest.defaultTestLoader.loadTestsFromTestCase(HostAuthority)
    tests.addTest(OAuthHostAuthority("test_oauth_real_privilege_and_downgrade_stops_host_job"))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(tests).wasSuccessful())
