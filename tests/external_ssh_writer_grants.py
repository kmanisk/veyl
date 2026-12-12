#!/usr/bin/env python3
"""Explicit writer grants, split transport keys and scoped audit over real SSH."""
import hashlib
import json
import shutil
import unittest

import external_ssh_gateway as gateway
import product_features as product


class WriterGrants(gateway.SSHGateway):
    def prepare_writers(self):
        state = self.root / "mutation-state"
        state.mkdir(mode=0o700)
        self.audit = state / "audit.jsonl"
        self.audit.touch(mode=0o600)
        writer_key = self.private / "writer"
        shutil.copyfile(self.root / "wrong", writer_key)
        writer_key.chmod(0o600)
        remote = f"{self.settings['remote_veyl']} ssh-project serve --workspace {self.workspace}"
        (self.root / "authorized_keys").write_text(
            f'restrict,command="{remote}" ' + (self.root / "client.pub").read_text()
            + f'restrict,command="{remote} --write-audit {self.audit}" '
            + (self.root / "wrong.pub").read_text()
        )
        for client in self.gateway.doc["clients"]:
            client["tools"].append("ssh_project_mutate")
        self.entry["clients"] = ["primary", "secondary"]
        self.entry["writers"] = ["primary"]
        self.entry["write_identity_file"] = str(writer_key)
        self.entry["connection"]["write_audit"] = str(self.audit)

    def mutate(self, path, mutation, other=False):
        return self.gateway.call(
            "ssh_project_mutate", {"project_id": "manuals", "path": path, "mutation": mutation},
            self.other if other else self.owner, product.OTHER_TOKEN if other else product.TOKEN,
        )

    def discovered(self, other=False):
        return self.gateway.rpc(
            "tools/list", self.other if other else self.owner,
            product.OTHER_TOKEN if other else product.TOKEN, {},
        )[1]["result"]["tools"]

    def test_split_keys_enforce_explicit_assignment_and_live_revocation(self):
        self.prepare_writers()
        self.start_gateway()
        tools = {tool["name"]: tool for tool in self.discovered()}
        self.assertTrue(tools["ssh_project"]["annotations"]["readOnlyHint"])
        self.assertFalse(tools["ssh_project_mutate"]["annotations"]["readOnlyHint"])
        self.assertNotIn("ssh_project_mutate", [tool["name"] for tool in self.discovered(True)])
        content = "Managed SSH write\n"
        mutation = {"kind": "write", "content": content}
        self.assertTrue(self.mutate("forbidden.txt", mutation, True)["isError"])
        self.assertFalse((self.workspace / "forbidden.txt").exists())
        result = self.mutate("created.txt", mutation)
        self.assertFalse(result["isError"], result)
        self.assertEqual(json.loads(result["content"][0]["text"]),
                         {"sha256": hashlib.sha256(content.encode()).hexdigest()})
        self.assertEqual((self.workspace / "created.txt").read_text(), content)
        self.assertTrue(self.mutate("created.txt", mutation)["isError"])
        self.assertTrue(self.mutate("../outside.txt", mutation)["isError"])
        self.assertEqual((self.root / "outside.txt").read_text(), "OUTSIDE-SCOPE")
        self.assertGreaterEqual(len(self.audit.read_text().splitlines()), 4)
        self.entry["writers"] = []
        self.gateway.write_config()
        self.assertTrue(self.mutate("after-revoke.txt", mutation)["isError"])
        self.assertFalse((self.workspace / "after-revoke.txt").exists())
        reply = self.call({"operation": "read", "project_id": "manuals", "path": "created.txt"})
        self.assertEqual(reply["content"][0]["text"], content)

    def test_read_key_is_not_accepted_as_writer(self):
        self.prepare_writers()
        self.start_gateway()
        (self.private / "writer").write_bytes((self.private / "key").read_bytes())
        result = self.mutate("no-write.txt", {"kind": "write", "content": "denied"})
        self.assertTrue(result["isError"])
        self.assertFalse((self.workspace / "no-write.txt").exists())
        self.assertEqual(self.audit.read_bytes(), b"")


if __name__ == "__main__":
    unittest.main(defaultTest=[
        "WriterGrants.test_split_keys_enforce_explicit_assignment_and_live_revocation",
        "WriterGrants.test_read_key_is_not_accepted_as_writer",
    ], verbosity=2)
