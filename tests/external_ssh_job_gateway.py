#!/usr/bin/env python3
"""Test per-client gateway routing and the pinned remote job identity."""
import json
import shutil
import unittest

import external_ssh_gateway as gateway
import external_ssh_jobs as remote
import product_features as product


class GatewayJobs(gateway.SSHGateway):
    write_policy = remote.RemoteJobs.write_policy
    authorize_job_key = remote.RemoteJobs.authorize_job_key

    def setup_gateway_jobs(self):
        remote.RemoteJobs.configure_jobs(self)
        path = self.private / "jobs"
        shutil.copyfile(self.grant["identity_file"], path)
        path.chmod(0o600)
        self.entry["clients"] = ["primary", "secondary"]
        self.entry["job_clients"] = {"primary": self.grant | {"identity_file": str(path)}}
        self.gateway.doc["job_state_dir"] = str(self.gateway.base / "local-jobs")
        self.gateway.doc["job_profiles"] = {
            "local-check": {"executable": "/usr/bin/true", "args": [], "timeout_seconds": 4},
        }
        for client in self.gateway.doc["clients"]:
            client["tools"].append("ssh_project_job")
        self.gateway.doc["clients"][0]["tools"].append("job_start")
        self.start_gateway()

    def call_job(self, other=False, **command):
        return self.gateway.call(
            "ssh_project_job", {"project_id": "manuals", "job": command},
            self.other if other else self.owner, product.OTHER_TOKEN if other else product.TOKEN,
        )

    def test_discover_and_reconcile_only_with_live_job_grant(self):
        self.setup_gateway_jobs()
        row = self.decoded({"operation": "discover"})["projects"][0]
        self.assertTrue(row["jobs"])
        local = self.gateway.call("job_start", {"profile": "local-check", "request_id": "local-job"},
                                  self.owner)
        self.assertFalse(local["isError"], local)
        tools = self.gateway.rpc("tools/list", self.other, product.OTHER_TOKEN, {})[1]["result"]["tools"]
        self.assertNotIn("ssh_project_job", [tool["name"] for tool in tools])
        start = {"action": "start", "profile": "hello", "request_id": "gateway-ssh-job"}
        self.assertTrue(self.call_job(other=True, **start)["isError"])
        result = self.call_job(**start)
        self.assertFalse(result["isError"], result)
        identity = json.loads(result["content"][0]["text"])["job_id"]
        distinct = self.call_job(action="status", request_id=start["request_id"])
        self.assertFalse(distinct["isError"], distinct)
        self.assertEqual(json.loads(distinct["content"][0]["text"])["job_id"], identity)
        self.assertTrue(self.call_job(action="status", job_id=identity, other=True)["isError"])
        self.entry["job_clients"] = {}
        self.gateway.write_config()
        self.assertTrue(self.call_job(action="status", job_id=identity)["isError"])
        self.assertFalse(self.call({"operation": "read", "project_id": "manuals",
                                   "path": "hello.txt"})["isError"])

    def test_forced_endpoint_must_match_remote_identity_before_execution(self):
        self.setup_gateway_jobs()
        self.entry["job_clients"]["primary"]["client"] = "different-remote-operator"
        self.gateway.write_config()
        result = self.call_job(action="start", profile="hello", request_id="declined-by-peer")
        self.assertTrue(result["isError"], result)
        self.assertIn("endpoint identity", result["content"][0]["text"])
        self.assertNotIn("declined-by-peer", self.audit.read_text())
        self.assertFalse((self.config.parent / "jobs").exists())


if __name__ == "__main__":
    unittest.main(defaultTest=[
        "GatewayJobs.test_discover_and_reconcile_only_with_live_job_grant",
        "GatewayJobs.test_forced_endpoint_must_match_remote_identity_before_execution",
    ], verbosity=2)
