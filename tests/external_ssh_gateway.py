#!/usr/bin/env python3
"""Real HTTP MCP sessions route only explicitly assigned SSH projects."""
import json
import shutil
import unittest

import external_ssh_project as ssh
import product_features as product

OTHER_TOKEN, TOKEN = product.OTHER_TOKEN, product.TOKEN


class SSHGateway(unittest.TestCase):
    stop = ssh.SSHProject.stop
    write_project = ssh.SSHProject.write_project

    def setUp(self):
        ssh.SSHProject.setUp(self)
        self.gateway = product.ProductFeatures()
        self.gateway.setUp()
        self.addCleanup(self.gateway.doCleanups)
        policy = self.gateway.doc
        policy["policy_version"] = 4
        for client in policy["clients"]:
            client.update(mode="standard", disabled=False)
            client["tools"].append("ssh_project")
        private = self.gateway.config.parent / "ssh-project-credentials"
        private.mkdir(mode=0o700)
        for filename, original in (("key", self.root / "client"), ("known", self.known)):
            path = private / filename
            shutil.copyfile(original, path)
            path.chmod(0o600)
        self.private = private
        self.entry = {
            "connection": self.settings | {"identity_file": str(private / "key"),
                                           "known_hosts_file": str(private / "known"),
                                           "inspect": True},
            "clients": ["primary"],
        }

    def start_gateway(self):
        self.gateway.doc["ssh_projects"] = {"manuals": self.entry}
        self.gateway.write_config()
        self.gateway.start()
        self.owner = self.gateway.connect(TOKEN)
        self.other = self.gateway.connect(OTHER_TOKEN)

    def call(self, arguments, *, other=False):
        return self.gateway.call("ssh_project", arguments, self.other if other else self.owner,
                                 OTHER_TOKEN if other else TOKEN)

    def decoded(self, args):
        result = self.call(args)
        self.assertFalse(result["isError"], result)
        return json.loads(result["content"][0]["text"])

    def test_explicit_grant_discovery_reads_and_revocation(self):
        self.start_gateway()
        self.assertEqual(self.decoded({"operation": "discover"}),
                         {"projects": [{"id": "manuals", "inspect": True}]})
        result = self.call({"operation": "read", "project_id": "manuals", "path": "hello.txt"})
        self.assertEqual(result["content"][0]["text"], "External SSH fixture\n")
        self.assertEqual(self.decoded({"operation": "stat", "project_id": "manuals", "path": "hello.txt"}),
                         {"kind": "file", "bytes": 21})
        for arguments in (
            {"operation": "read", "project_id": "manuals", "path": "../outside.txt"},
            {"operation": "read", "project_id": "manuals", "path": "hello.txt", "workspace": "/"},
            {"operation": "exec", "project_id": "manuals", "path": "hello.txt"},
        ):
            self.assertTrue(self.call(arguments)["isError"])
        foreign_tools = self.gateway.rpc("tools/list", self.other, OTHER_TOKEN, {})[1]
        self.assertNotIn("ssh_project", [t["name"] for t in foreign_tools["result"]["tools"]])
        self.assertTrue(self.call({"operation": "read", "project_id": "manuals", "path": "hello.txt"},
                                  other=True)["isError"])
        self.entry["clients"] = ["secondary"]
        self.gateway.write_config()
        self.assertTrue(self.call({"operation": "read", "project_id": "manuals", "path": "hello.txt"})["isError"])
        other = self.call({"operation": "read", "project_id": "manuals", "path": "hello.txt"}, other=True)
        self.assertEqual(other["content"][0]["text"], "External SSH fixture\n")

    def test_dashboard_catalog_redacts_connection_details(self):
        self.start_gateway()
        path = "/api/dashboard/ssh-projects"
        self.assertEqual(self.gateway.request(self.gateway.admin, "GET", path)[0], 401)
        headers = self.gateway.pair()
        status, _, raw = self.gateway.request(self.gateway.admin, "GET", path, **headers)
        self.assertEqual(status, 200, raw)
        self.assertEqual(json.loads(raw), {"projects": [
            {"id": "manuals", "inspect": True, "clients": ["primary"]},
        ]})
        self.assertNotIn(str(self.private).encode(), raw)
        self.assertNotIn(str(self.workspace).encode(), raw)

    def test_private_credential_file_replacement_fails_closed(self):
        self.start_gateway()
        (self.private / "key").chmod(0o644)
        self.assertTrue(self.call({"operation": "read", "project_id": "manuals",
                                  "path": "hello.txt"})["isError"])
        (self.private / "key").chmod(0o600)
        self.assertFalse(self.call({"operation": "read", "project_id": "manuals",
                                   "path": "hello.txt"})["isError"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
