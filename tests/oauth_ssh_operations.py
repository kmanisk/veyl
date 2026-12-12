#!/usr/bin/env python3
"""Independent explicit OAuth writer and job roles on the real SSH gateway."""
import json
import shutil
import subprocess
import unittest

from oauth_ssh_reader import OAuthSshReader
import external_ssh_jobs as jobs


class OAuthSshOperations(OAuthSshReader):
    def test_writer_and_job_roles_can_be_revoked_without_losing_read(self):
        remote = jobs.RemoteJobs()
        self.addCleanup(remote.doCleanups)
        remote.setUp()
        remote.configure_jobs()
        self.prep(initial_mode="standard", workspace_jobs=True)
        _, credential = self.pair("SSH operator fixture")
        _, observer = self.pair("SSH read-only fixture")
        access, other = credential["access_token"], observer["access_token"]
        session, other_session = self.session(access), self.session(other)

        def family(token, session, key):
            return self.tool_json(token, session, "goal_create", {
                "request_id": key, "description": "SSH authorization fixture",
                "acceptance_criteria": [{"description": "Verify exact role"}],
            })["owner"]

        owner = family(access, session, "ssh-role-owner")
        reader = family(other, other_session, "ssh-role-reader")
        base = self.cfg.parent / "ssh-project-credentials"
        base.mkdir(mode=0o700)

        def copy(path, name):
            target = base / name
            shutil.copyfile(path, target)
            target.chmod(0o600)
            return str(target)

        writer = remote.root / "writer"
        subprocess.run(["/usr/bin/ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", writer],
                       check=True, capture_output=True, timeout=8)
        state = remote.root / "ssh-writes"
        state.mkdir(mode=0o700)
        audit = state / "audit.jsonl"
        audit.touch(mode=0o600)
        launcher = f"{jobs.ssh.BIN} ssh-project serve --workspace {remote.workspace}"
        (remote.root / "authorized_keys").write_text(
            f'restrict,command="{launcher}" ' + (remote.root / "client.pub").read_text() +
            f'restrict,command="{launcher} --write-audit {audit}" ' +
            (remote.root / "writer.pub").read_text() +
            f'restrict,command="{remote.command}" ' + (remote.root / "wrong.pub").read_text())
        config = self.document()
        row = {
            "connection": dict(remote.settings,
                identity_file=copy(remote.settings["identity_file"], "reader"),
                known_hosts_file=copy(remote.settings["known_hosts_file"], "known"),
                write_audit=str(audit)),
            "clients": [], "oauth_readers": [owner, reader], "oauth_writers": [owner],
            "write_identity_file": copy(writer, "writer"),
            "job_clients": {owner: remote.grant | {"identity_file": copy(remote.grant["identity_file"], "jobs")}},
        }
        config["ssh_projects"] = {"manuals": row}
        self.cfg.write_text(json.dumps(config))
        roles = {"ssh_project", "ssh_project_mutate", "ssh_project_job"}
        self.assertEqual(self.tools(access, session) & roles, roles)
        self.assertEqual(self.tools(other, other_session) & roles, {"ssh_project"})
        mutate = {"project_id": "manuals", "path": "accepted.txt",
                  "mutation": {"kind": "write", "content": "Explicit OAuth write\n"}}
        self.assertTrue(self.call(other, other_session, "ssh_project_mutate", mutate)["isError"])
        self.assertFalse((remote.workspace / "accepted.txt").exists())
        self.tool_json(access, session, "ssh_project_mutate", mutate)
        self.assertEqual((remote.workspace / "accepted.txt").read_text(), "Explicit OAuth write\n")
        self.assertTrue(self.call(access, session, "ssh_project_mutate", mutate)["isError"])
        job = {"project_id": "manuals", "job": {
            "action": "start", "profile": "hello", "request_id": "oauth-remote-job",
        }}
        self.assertTrue(self.call(other, other_session, "ssh_project_job", job)["isError"])
        receipt = self.tool_json(access, session, "ssh_project_job", job)
        replay = self.tool_json(access, session, "ssh_project_job", job)
        self.assertEqual(replay["job_id"], receipt["job_id"])
        self.assertTrue(replay["idempotent_replay"])
        row["oauth_writers"] = []
        row["job_clients"] = {}
        self.cfg.write_text(json.dumps(config))
        self.assertEqual(self.tools(access, session) & roles, {"ssh_project"})
        self.assertTrue(self.call(access, session, "ssh_project_mutate", mutate | {
            "path": "revoked.txt"})["isError"])
        self.assertFalse((remote.workspace / "revoked.txt").exists())
        self.assertTrue(self.call(access, session, "ssh_project_job", job)["isError"])
        result = self.call(access, session, "ssh_project", {
            "operation": "read", "project_id": "manuals", "path": "accepted.txt",
        })
        self.assertEqual(result["content"][0]["text"], "Explicit OAuth write\n")


if __name__ == "__main__":
    suite = unittest.TestSuite([
        OAuthSshOperations("test_writer_and_job_roles_can_be_revoked_without_losing_read"),
    ])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
