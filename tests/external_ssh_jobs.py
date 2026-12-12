#!/usr/bin/env python3
"""Named, confined durable jobs over actual OpenSSH with a forced helper."""
import hashlib
import json
import os
import subprocess
import time
import unittest

import external_ssh_project as ssh


class RemoteJobs(unittest.TestCase):
    setUp = ssh.SSHProject.setUp
    stop = ssh.SSHProject.stop
    write_project = ssh.SSHProject.write_project

    def configure_jobs(self):
        for name in ("link", "hardlink", "fifo"):
            (self.workspace / name).unlink()
        state = self.root / "job-operator"
        state.mkdir(mode=0o700)
        self.config = state / "policy.json"
        self.audit = state / "audit.jsonl"
        self.audit.touch(mode=0o600)
        self.remote = {
            "policy_version": 4,
            "audit_log": str(self.audit),
            "audit_retain_history": True,
            "job_state_dir": str(state / "jobs"),
            "job_profiles": {
                "hello": {"executable": "/usr/bin/cat", "args": ["hello.txt"], "timeout_seconds": 4},
                "sleep": {"executable": "/usr/bin/sleep", "args": ["9"], "timeout_seconds": 2},
            },
            "clients": [
                {"id": "remote-operator", "token_sha256": hashlib.sha256(b"fixture").hexdigest(),
                 "mode": "standard", "root": str(self.workspace), "disabled": False,
                 "expires_at_unix_seconds": int(time.time()) + 120,
                 "tools": ["job_start", "job_status", "job_logs", "job_cancel", "list_jobs"]},
            ],
        }
        self.write_policy()
        self.no_scope = f"{ssh.BIN} ssh-project serve-jobs --workspace {self.workspace} --policy {self.config} --client remote-operator"
        remote = f"/usr/bin/env XDG_RUNTIME_DIR=/run/user/{os.getuid()} {self.no_scope}"
        self.authorize_job_key(remote)
        self.command = remote
        self.grant = {"identity_file": str(self.root / "wrong"),
                      "policy": str(self.config), "client": "remote-operator"}
        self.write_project(jobs=self.grant)

    def authorize_job_key(self, remote):
        (self.root / "authorized_keys").write_text(
            "restrict " + (self.root / "client.pub").read_text()
            + f'restrict,command="{remote}" ' + (self.root / "wrong.pub").read_text()
        )

    def write_policy(self):
        self.config.write_text(json.dumps(self.remote))
        self.config.chmod(0o600)

    def job(self, expected=True, **req):
        result = subprocess.run(
            [ssh.BIN, "ssh-project", "job", "--project", self.project],
            input=json.dumps(req).encode(), capture_output=True, timeout=20,
        )
        if not expected:
            self.assertNotEqual(result.returncode, 0, result.stdout)
            return result.stderr
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def test_signed_request_receipt_and_output_survive_disconnect(self):
        self.configure_jobs()
        request = dict(action="start", profile="hello", request_id="ssh-receipt-fixture")
        first = self.job(**request)
        job = self.job(action="status", request_id=request["request_id"])
        self.assertEqual(first["job_id"], job["job_id"])
        duplicate = self.job(**request)
        self.assertEqual(duplicate["job_id"], first["job_id"])
        self.assertTrue(duplicate["idempotent_replay"])
        for _ in range(30):
            status = self.job(action="status", job_id=first["job_id"])
            if status["state"] == "completed":
                break
            time.sleep(.05)
        self.assertEqual(status["state"], "completed", status)
        self.assertEqual(status["exit_code"], 0, status)
        self.assertEqual(status["resource_ceilings"],
                         {"cpu_percent": 100, "memory_bytes": 268435456})
        output = self.job(action="logs", job_id=first["job_id"])
        self.assertEqual(output["stdout"], "External SSH fixture\n")
        rows = self.audit.read_text().splitlines()
        self.assertTrue(any(first["job_id"] in row and '"intent"' in row for row in rows), rows)
        self.assertTrue(any(first["job_id"] in row and '"success"' in row for row in rows), rows)

    def test_policy_revocation_rejects_followup_and_unscoped_profiles(self):
        self.configure_jobs()
        self.job(False, action="start", profile="unknown", request_id="unapproved")
        self.job(False, action="start", profile="hello", request_id="wrong-fields", argv=["true"])
        first = self.job(action="start", profile="sleep", request_id="cancel-fixture")
        self.job(action="cancel", job_id=first["job_id"])
        until = time.monotonic() + 6
        while time.monotonic() < until:
            status = self.job(action="status", job_id=first["job_id"])
            if status["state"] == "canceled":
                break
            time.sleep(.065)
        self.assertEqual(status["state"], "canceled", status)
        self.assertEqual(status["exit_reason"], "cancelled")
        self.remote["clients"][0]["disabled"] = True
        self.write_policy()
        self.job(False, action="status", job_id=first["job_id"])
        self.job(False, action="start", profile="hello", request_id="after-revocation")

    def test_deadline_and_audit_failure(self):
        self.configure_jobs()
        start = self.job(action="start", profile="sleep", request_id="timeout-fixture")
        until = time.monotonic() + 8
        while time.monotonic() < until:
            status = self.job(action="status", job_id=start["job_id"])
            if status["state"] == "timed_out":
                break
            time.sleep(.065)
        self.assertEqual(status["state"], "timed_out", status)
        self.audit.chmod(0o644)
        self.job(False, action="start", profile="hello", request_id="unavailable-audit")
        self.audit.chmod(0o600)
        self.job(False, action="status", request_id="unavailable-audit")

    def test_remote_jobs_require_manager_and_reject_unsafe_workspace(self):
        self.configure_jobs()
        self.authorize_job_key(self.no_scope)
        decision = self.job(False, action="start", profile="hello", request_id="no-resource-ceilings")
        self.assertIn(b"kernel resource ceilings", decision)
        self.authorize_job_key(self.command)
        self.job(False, action="status", request_id="no-resource-ceilings")
        os.link(self.root / "outside.txt", self.workspace / "foreign-alias")
        self.job(False, action="start", profile="hello", request_id="alias-fenced")
        self.job(False, action="status", request_id="alias-fenced")

    def test_client_killed_before_result_delivery_recovers_one_job(self):
        self.configure_jobs()
        reply = self.root / "held-reply.json"
        wrapper = self.root / "hold-reply"
        wrapper.write_text(f"#!/bin/sh\n{self.command} > {reply}\n/usr/bin/sleep 1\n/bin/cat {reply}\n")
        wrapper.chmod(0o700)
        self.authorize_job_key(str(wrapper))
        request = {"action": "start", "profile": "hello", "request_id": "cut-before-response"}
        process = subprocess.Popen([ssh.BIN, "ssh-project", "job", "--project", self.project],
                                   stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=subprocess.PIPE)
        try:
            process.stdin.write(json.dumps(request).encode())
            process.stdin.close()
            until = time.monotonic() + 5
            while time.monotonic() < until and not (reply.exists() and reply.stat().st_size):
                time.sleep(.025)
            self.assertIsNone(process.poll(), "Returning client was still running before SIGKILL")
            self.assertTrue(reply.exists() and reply.stat().st_size)
            process.kill()
            self.assertEqual(process.wait(timeout=4), -9)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=4)
            process.stdout.close()
            process.stderr.close()
        self.authorize_job_key(self.command)
        found = self.job(action="status", request_id=request["request_id"])
        recovered = self.job(**request)
        self.assertEqual(found["job_id"], recovered["job_id"])
        self.assertTrue(recovered["idempotent_replay"])
        intent = [row for row in self.audit.read_text().splitlines()
                  if found["job_id"] in row and '"intent"' in row]
        self.assertEqual(len(intent), 1, intent)


if __name__ == "__main__":
    unittest.main(verbosity=2)
