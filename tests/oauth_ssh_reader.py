#!/usr/bin/env python3
"""Named SSH read grants belong to one real OAuth family."""
import json
import os
from pathlib import Path
import shutil
import sys
import time
import unittest
from concurrent.futures import ThreadPoolExecutor

os.environ["MCP_GATEWAY_BIN"] = str(Path(sys.argv[1]).resolve())
import external_ssh_project as ssh
from connection_code import HOST
from global_authorization import GlobalAuthorization


class OAuthSshReader(GlobalAuthorization):
    def tools(self, token, session):
        status, _, payload = self.rpc(self.mcp, HOST, token, "tools/list", session=session)
        self.assertEqual(status, 200, payload)
        return {row["name"] for row in payload["result"]["tools"]}

    def test_grant_is_family_scoped_and_revocable(self):
        remote = ssh.SSHProject()
        self.addCleanup(remote.doCleanups)
        remote.setUp()
        self.prep(initial_mode="standard", workspace_jobs=True)
        registration, issued = self.pair("SSH reader fixture")
        _, foreign = self.pair("independent nonreader")
        access = issued["access_token"]
        session = self.session(access)
        other = foreign["access_token"]
        other_session = self.session(other)
        self.assertNotIn("ssh_project", self.tools(access, session))
        goal = self.tool_json(access, session, "goal_create", {
            "request_id": "ssh-owner", "description": "SSH owner fixture",
            "acceptance_criteria": [{"description": "Verified exact family"}],
        })
        credentials = self.cfg.parent / "ssh-project-credentials"
        credentials.mkdir(mode=0o700)
        connection = dict(remote.settings)
        for field, name in (("identity_file", "key"), ("known_hosts_file", "known")):
            path = credentials / name
            shutil.copyfile(connection[field], path)
            path.chmod(0o600)
            connection[field] = str(path)
        original = self.document()
        granted = original | {"ssh_projects": {"manuals": {
            "connection": connection | {"inspect": True},
            "clients": [], "oauth_readers": [goal["owner"]],
        }}}
        self.cfg.write_text(json.dumps(granted))
        args = {"operation": "read", "project_id": "manuals", "path": "hello.txt"}
        wanted = {"ssh_project", "ssh_project_mutate", "ssh_project_job"}
        self.assertEqual(self.tools(access, session) & wanted, {"ssh_project"})
        self.assertEqual(self.tools(other, other_session) & wanted, set())
        self.assertTrue(self.call(other, other_session, "ssh_project", args)["isError"])
        self.assertTrue(self.call(access, session, "ssh_project",
                                  args | {"path": "../outside.txt"})["isError"])
        reply = self.call(access, session, "ssh_project", args)
        self.assertFalse(reply["isError"], reply)
        self.assertEqual(reply["content"][0]["text"], "External SSH fixture\n")
        token = self.refresh(registration, issued["refresh_token"])["access_token"]
        session = self.session(token)
        self.assertIn("ssh_project", self.tools(token, session))
        self.cfg.write_text(json.dumps(original))
        self.assertNotIn("ssh_project", self.tools(token, session))
        self.assertTrue(self.call(token, session, "ssh_project", args)["isError"])
        self.cfg.write_text(json.dumps(granted))
        self.assertIn("ssh_project", self.tools(token, session))
        marker = remote.root / "reader-entered"
        wrapper = remote.root / "delayed-read"
        wrapper.write_text(f"#!/bin/sh\n: > {marker}\n/usr/bin/sleep 1\n"
                           f"exec {ssh.BIN} ssh-project serve --workspace {remote.workspace}\n")
        wrapper.chmod(0o700)
        (remote.root / "authorized_keys").write_text(
            f'restrict,command="{wrapper}" ' + (remote.root / "client.pub").read_text())
        with ThreadPoolExecutor(max_workers=1) as pool:
            pending = pool.submit(self.call, token, session, "ssh_project", args)
            until = time.monotonic() + 5
            while not marker.exists() and time.monotonic() < until:
                time.sleep(.01)
            self.assertTrue(marker.exists(), "authorized read reached the real SSH helper")
            self.run_cli("clients", "revoke", registration, "--yes")
            refused = pending.result(timeout=5)
        self.assertTrue(refused["isError"], refused)
        self.assertNotIn("External SSH fixture", json.dumps(refused))
        self.assertEqual(self.rpc(self.mcp, HOST, token, "tools/list", session=session)[0], 401)


if __name__ == "__main__":
    suite = unittest.TestSuite([OAuthSshReader("test_grant_is_family_scoped_and_revocable")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
