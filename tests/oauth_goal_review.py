#!/usr/bin/env python3
"""Real OAuth-owned goals and an independent Standard review principal."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shlex
import signal
import subprocess
import time
import unittest

from connection_code import HOST
from global_authorization import GlobalAuthorization


class OAuthReview(GlobalAuthorization):
    def fixture(self, *, nested, artifact=None):
        self.review_root = self.workspace / "review" if nested else self.workspace
        self.review_root.mkdir(exist_ok=True)
        if artifact:
            from shutil import copyfile
            copyfile(artifact, self.review_root / "veyl")
        else:
            (self.review_root / "veyl").write_bytes(b"exact review sample\n")
        for command in (["init", "-q"], ["add", "."],
                        ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                         "commit", "-qm", "fixture"]):
            subprocess.run(["git", "-C", str(self.review_root), *command], check=True,
                           timeout=8, capture_output=True)
        self.reviewer = "independent"
        self.secret = "b9" * 32
        self.prep(initial_mode="yolo", workspace_jobs=True)
        return self.pair("goal owner")

    def restart(self, env=None, serve=False):
        # Set up the separate test principal before opening the listener.
        policy = self.document()
        if not any(entry["id"] == self.reviewer for entry in policy["clients"]):
            policy["job_profiles"]["check"] = {
                "executable": "/usr/bin/cat", "args": ["veyl"], "timeout_seconds": 4}
            policy["clients"].append({
                "id": self.reviewer, "root": str(self.review_root), "mode": "standard", "disabled": False,
                "token_sha256": hashlib.sha256(self.secret.encode()).hexdigest(),
                "expires_at_unix_seconds": 2_000_000_000,
                "tools": ["review_run", "job_wait", "job_logs", "job_status"],
            })
            self.cfg.write_text(json.dumps(policy))
        if not os.environ.get("VEYL_REVIEW_NAMESPACE"):
            return super().restart(env, serve)
        original = self.BIN
        wrapper = self.tmp / "restricted-gateway"
        # Match the installed gateway: restricted UID mapping AND a
        # read-only system executable mount. A bare user namespace leaves
        # /usr writable and correctly fails the independent sandbox probe.
        overlay = getattr(self, "review_executable_override", None)
        extra_mount = ("--ro-bind " + shlex.quote(str(overlay)) + " /usr/bin/sha256sum ") if overlay else ""
        pidfile = self.tmp / "restricted-gateway.pid"
        entry = 'printf "%s\\n" "$$" > "$1"; shift; exec "$@"'
        wrapper.write_text("#!/bin/sh\nexec /usr/bin/bwrap --unshare-user --die-with-parent "
                           + f"--uid {os.getuid()} --gid {os.getgid()} "
                           + "--bind / / --ro-bind /usr /usr --dev-bind /dev /dev "
                           + extra_mount + "--cap-drop ALL -- "
                           + "/usr/bin/sh -c " + shlex.quote(entry) + " fixture "
                           + shlex.quote(str(pidfile)) + " "
                           + shlex.quote(str(original)) + ' "$@"\n')
        wrapper.chmod(0o700)
        self.BIN = wrapper
        try:
            super().restart(env, serve)
        finally:
            self.BIN = original
        # Bubblewrap has a supervising parent. Attest the actual gateway
        # process rather than accidentally checking the launcher namespace.
        pid = int(pidfile.read_text())
        proc = Path(f"/proc/{pid}")
        self.assertEqual((proc / "exe").resolve(), Path(original).resolve())
        mapping = (proc / "uid_map").read_text().split()
        self.assertEqual(mapping, [str(os.getuid()), str(os.getuid()), "1"])
        mounts = [line.split() for line in (proc / "mountinfo").read_text().splitlines()]
        self.assertTrue(any(row[4] == "/usr" and "ro" in row[5].split(",") for row in mounts))

    def create(self, access, sid, key):
        return self.tool_json(access, sid, "goal_create", {"request_id": key,
            "description": "Independent evidence", "require_review": True,
            "acceptance_criteria": [{"description": "expected artifact", "evidence": "fixture candidate"}]})

    def cli_review(self, action, goal, *args, success=True):
        result = self.run_cli("goal", "review", action, goal["id"], str(goal["revision"]),
                              *args, "--confirm-review", ok=success)
        return json.loads(result.stdout) if success else result.stderr

    def review_call(self, session, name, args, *, token=None, error=False):
        status, _, response = self.rpc(self.mcp, self.mcp, token or self.secret,
                                       "tools/call", {"name": name, "arguments": args},
                                       session=session, via_tunnel=False)
        self.assertEqual(status, 200, response)
        result = response["result"]
        self.assertEqual(result["isError"], error, result)
        return result["content"][0]["text"] if error else json.loads(result["content"][0]["text"])

    def reviewer_session(self):
        status, session, _ = self.rpc(self.mcp, self.mcp, self.secret, "initialize", {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "independent fixture", "version": "1"}}, via_tunnel=False)
        self.assertEqual(status, 200)
        self.assertIsNotNone(session)
        self.assertEqual(self.rpc(self.mcp, self.mcp, self.secret, "notifications/initialized",
                                  session=session, via_tunnel=False)[0], 202)
        return session

    def test_oauth_owner_same_root(self):
        _, issued = self.fixture(nested=False)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.create(access, sid, "same-root")
        wanted = hashlib.sha256(b"exact review sample\n").hexdigest()
        plan = self.cli_review("prepare", goal, self.reviewer, "check", wanted)
        request = {"goal_id": goal["id"], "request_id": plan["review"]["request_id"]}
        session = self.reviewer_session()
        # The installed baseline reaches this call and rejects the OAuth
        # owner because its family-derived principal is not a static client.
        job = self.review_call(session, "review_run", request)
        self.review_call(session, "job_wait", {"job_id": job["job_id"], "timeout_seconds": 5})
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        accepted = self.cli_review("accept", current)
        self.assertEqual(accepted["state"], "completed")
        self.assertEqual(accepted["review"]["proof"]["job_id"], job["job_id"])

    def test_nested_root_and_revocation(self):
        registered, issued = self.fixture(nested=True)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.create(access, sid, "nested")
        before = self.create(access, sid, "revoke-before-dispatch")
        file_digest = hashlib.sha256(b"exact review sample\n").hexdigest()
        wanted = hashlib.sha256((file_digest + "  ./veyl\n").encode()).hexdigest()
        self.cli_review("prepare", goal, self.reviewer, "veyl-review-artifact-v1", wanted,
                        success=False)
        link = self.workspace / "link"
        link.symlink_to(self.review_root, target_is_directory=True)
        for bad in (link, self.tmp, self.review_root / ".." / "review"):
            self.cli_review("prepare", goal, self.reviewer, "veyl-review-artifact-v1", wanted,
                            "--review-root", str(bad), success=False)
        plan = self.cli_review("prepare", goal, self.reviewer, "veyl-review-artifact-v1", wanted,
                               "--review-root", str(self.review_root))
        other_plan = self.cli_review("prepare", before, self.reviewer, "veyl-review-artifact-v1", wanted,
                                     "--review-root", str(self.review_root))
        self.assertEqual(plan["workspace"], str(self.workspace))
        self.assertEqual(plan["review"]["review_root"], str(self.review_root))
        access = self.refresh(registered, issued["refresh_token"])["access_token"]
        sid = self.session(access)
        self.assertEqual(self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})["id"], goal["id"])
        request = {"goal_id": goal["id"], "request_id": plan["review"]["request_id"]}

        # Masking a reviewer change behind a fresh MCP session must still
        # fail the saved plan's root and credential binding.
        original = self.document()
        elsewhere = self.workspace / "different-root"
        elsewhere.mkdir()
        original_token = self.secret
        for change in ({"root": str(elsewhere)},
                       {"token_sha256": hashlib.sha256(("f8" * 32).encode()).hexdigest()}):
            edited = json.loads(json.dumps(original))
            next(client for client in edited["clients"] if client["id"] == self.reviewer).update(change)
            self.cfg.write_text(json.dumps(edited))
            self.secret = "f8" * 32 if "token_sha256" in change else original_token
            fresh = self.reviewer_session()
            self.review_call(fresh, "review_run", request, error=True)
        self.secret = original_token
        self.cfg.write_text(json.dumps(original))
        session = self.reviewer_session()
        self.review_call(session, "job_start", {"profile": "veyl-review-artifact-v1"}, error=True)
        def send(_):
            status, _, body = self.rpc(self.mcp, self.mcp, self.secret, "tools/call", {
                "name": "review_run", "arguments": request}, session=session, via_tunnel=False)
            self.assertEqual(status, 200, body)
            result = body["result"]
            if result["isError"]:
                self.assertEqual(result["content"][0]["text"], "State in use or lock unavailable")
                return None
            return json.loads(result["content"][0]["text"])["job_id"]
        with ThreadPoolExecutor(max_workers=2) as pool:
            ids = set(pool.map(send, range(2))) - {None}
        first = self.review_call(session, "review_run", request)
        self.assertEqual(ids, {first["job_id"]})
        self.review_call(session, "job_wait", {"job_id": first["job_id"], "timeout_seconds": 5})
        self.assertEqual(self.review_call(session, "job_logs", {"job_id": first["job_id"]})["stdout"],
                         file_digest + "  ./veyl\n")
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.cli_review("accept", plan, success=False)
        self.run_cli("clients", "revoke", registered, "--yes")
        self.cli_review("accept", current, success=False)
        self.review_call(session, "review_run", request, error=True)
        self.review_call(session, "review_run", {"goal_id": before["id"],
                         "request_id": other_plan["review"]["request_id"]}, error=True)
        self.assertEqual(self.rpc(self.mcp, HOST, access, "tools/list", session=sid)[0], 401)

    def test_operator_grant_and_independent_receipt(self):
        artifact = os.environ.get("VEYL_EXACT_REVIEW_FILE")
        _, issued = self.fixture(nested=True, artifact=artifact)
        access = issued["access_token"]
        sid = self.session(access)
        before = self.document()
        secret = "c8" * 32
        verifier = hashlib.sha256(secret.encode()).hexdigest()
        name = "veyl-review-enrolled"
        expires = str(int(time.time()) + 600)
        args = ("goal", "review", "grant", name, str(self.review_root), verifier, expires)
        self.run_cli(*args, ok=False)
        self.run_cli(*args[:-1], "1", "--confirm-review", ok=False)
        self.run_cli(*args[:-1], str(int(time.time()) + 90000), "--confirm-review", ok=False)
        self.assertEqual(self.document(), before)
        granted = json.loads(self.run_cli(*args, "--confirm-review").stdout)
        self.assertEqual(granted["reviewer"], name)
        after = self.document()
        self.assertEqual(after["clients"][:-1], before["clients"])
        self.assertEqual({k: v for k, v in after.items() if k != "clients"},
                         {k: v for k, v in before.items() if k != "clients"})
        self.assertNotIn(secret, self.cfg.read_text())
        self.run_cli(*args, "--confirm-review", ok=False)
        self.run_cli("mode", "yolo", name, "--yes", ok=False)
        self.run_cli("yolo", "--yes")
        self.assertEqual(next(c for c in self.document()["clients"] if c["id"] == name)["mode"], "standard")
        self.secret, self.reviewer = secret, name
        reviewer = self.reviewer_session()
        status, _, payload = self.rpc(self.mcp, self.mcp, secret, "tools/list",
                                      session=reviewer, via_tunnel=False)
        self.assertEqual(status, 200, payload)
        self.assertEqual({tool["name"] for tool in payload["result"]["tools"]},
                         {"review_run", "job_status", "job_logs", "job_wait"})
        goal = self.create(access, sid, "grant-keeps-oauth")
        with (self.review_root / "veyl").open("rb") as file:
            file_digest = hashlib.file_digest(file, "sha256").hexdigest()
        if artifact:
            self.assertEqual(file_digest, os.environ["VEYL_EXACT_REVIEW_SHA256"])
        stdout = file_digest + "  ./veyl\n"
        plan = self.cli_review("prepare", goal, self.reviewer, "veyl-review-artifact-v1",
                               hashlib.sha256(stdout.encode()).hexdigest(), "--review-root", str(self.review_root))
        job = self.review_call(reviewer, "review_run", {
            "goal_id": goal["id"], "request_id": plan["review"]["request_id"]})
        self.review_call(reviewer, "job_wait", {"job_id": job["job_id"], "timeout_seconds": 5})
        self.assertEqual(self.review_call(reviewer, "job_logs", {"job_id": job["job_id"]})["stdout"], stdout)
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        proof = self.cli_review("accept", current)
        self.assertEqual(proof["state"], "completed")
        self.assertEqual(proof["review"]["proof"]["job_id"], job["job_id"])
        if baseline := os.environ.get("VEYL_REVIEW_BASELINE"):
            old = subprocess.run([baseline, "goal", "get", goal["id"], "--config", self.cfg],
                                 env=self.env, capture_output=True, check=True, timeout=8)
            self.assertEqual(json.loads(old.stdout)["review"]["proof"], proof["review"]["proof"])

    def test_replaced_review_executable_denied_before_dispatch(self):
        # Only the disposable gateway namespace sees the different inode.
        # The local operator still attests the real host system executable.
        from shutil import copyfile
        from unittest.mock import patch
        self.review_executable_override = self.tmp / "sha256sum-replacement"
        copyfile("/usr/bin/sha256sum", self.review_executable_override)
        self.review_executable_override.chmod(0o755)
        self.assertNotEqual(self.review_executable_override.stat().st_ino,
                            Path("/usr/bin/sha256sum").stat().st_ino)
        with patch.dict(os.environ, {"VEYL_REVIEW_NAMESPACE": "1"}):
            _, issued = self.fixture(nested=True)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.create(access, sid, "replaced-review-executable")
        digest = hashlib.sha256(b"exact review sample\n").hexdigest()
        wanted = hashlib.sha256((digest + "  ./veyl\n").encode()).hexdigest()
        plan = self.cli_review("prepare", goal, self.reviewer, "veyl-review-artifact-v1", wanted,
                               "--review-root", str(self.review_root))
        jobs = Path(self.document()["job_state_dir"])
        def receipts():
            return {p.parent.name for p in jobs.glob("*/receipt.json")}
        before = receipts()
        denied = self.review_call(self.reviewer_session(), "review_run", {
            "goal_id": goal["id"], "request_id": plan["review"]["request_id"]}, error=True)
        self.assertEqual(denied, "Review admission denied or stale")
        self.assertEqual(receipts(), before)
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.assertEqual(current["revision"], plan["revision"])
        self.assertEqual(current["state"], "paused")
        self.assertFalse(current["review"].get("dispatching", False))

    def test_publication_crash_recovers_signed_proof(self):
        _, issued = self.fixture(nested=True)
        access = issued["access_token"]
        sid = self.session(access)
        goal = self.create(access, sid, "review-publication-crash")
        digest = hashlib.sha256(b"exact review sample\n").hexdigest()
        wanted = hashlib.sha256((digest + "  ./veyl\n").encode()).hexdigest()
        plan = self.cli_review("prepare", goal, self.reviewer, "veyl-review-artifact-v1", wanted,
                               "--review-root", str(self.review_root))
        request = {"goal_id": goal["id"], "request_id": plan["review"]["request_id"]}
        reviewer = self.reviewer_session()
        job = self.review_call(reviewer, "review_run", request)["job_id"]
        self.review_call(reviewer, "job_wait", {"job_id": job, "timeout_seconds": 5})
        current = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        result = self.run_cli("goal", "review", "accept", goal["id"], str(current["revision"]),
                              "--confirm-review", env=dict(self.env, VEYL_TEST_SCOPED_PIN_CRASH="review"),
                              ok=False)
        self.assertEqual(result.returncode, -signal.SIGKILL)
        receipt = Path(self.document()["job_state_dir"]) / job / "receipt.json"
        self.assertTrue(json.loads(receipt.read_text())["goal_pending"])
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8), 0)
        self.restart(serve=True)
        sid = self.session(access)
        complete = self.tool_json(access, sid, "goal_get", {"goal_id": goal["id"]})
        self.assertEqual(complete["state"], "completed")
        self.assertEqual(complete["review"]["proof"]["job_id"], job)
        recovered = json.loads(receipt.read_text())
        self.assertNotIn("goal_pending", recovered)
        self.assertEqual(recovered["state"], "completed")
        self.run_cli("audit", "verify", "--config", str(self.cfg))


if __name__ == "__main__":
    import sys
    names = sys.argv[1:] or ["test_oauth_owner_same_root", "test_nested_root_and_revocation",
                             "test_operator_grant_and_independent_receipt"]
    suite = unittest.TestSuite(OAuthReview(name) for name in names)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
