#!/usr/bin/env python3
"""Persistent OAuth wire discovery and server-side host-request validation."""

import json
import os
import unittest

from global_authorization import c
from oauth_scoped_parity import ScopedParity


class HostDiscovery(unittest.TestCase):
    def setUp(self):
        self.fixture = f = ScopedParity()
        f.setUp()
        self.addCleanup(f.doCleanups)
        self.addCleanup(f.tearDown)
        f.prep(initial_mode="yolo", workspace_jobs=True)
        _, issued = f.pair("host discovery fixture")
        self.access = issued["access_token"]
        self.session = f.session(self.access)

    def catalog(self):
        f = self.fixture
        code, _, reply = f.rpc(f.mcp, c.HOST, self.access, "tools/list", session=self.session)
        self.assertEqual(code, 200, reply)
        return {t["name"]: t for t in reply["result"]["tools"]}

    def call(self, name, arguments, *, error=False):
        result = self.fixture.call(self.access, self.session, name, arguments)
        self.assertEqual(result["isError"], error, result)
        return result if error else json.loads(result["content"][0]["text"])

    def test_yolo_tools_have_discoverable_named_fields_and_strict_dispatch(self):
        catalog = self.catalog()
        for name in ("exec_command", "task_run"):
            with self.subTest(name=name):
                schema = catalog[name]["inputSchema"]
                self.assertEqual(schema["type"], "object")
                self.assertFalse(schema["additionalProperties"])
                self.assertFalse({"oneOf", "allOf", "anyOf"} & schema.keys())
                props = schema["properties"]
                self.assertEqual(props["privileged"]["type"], "boolean")
                self.assertIs(props["privileged"]["default"], False)
                self.assertIn("privileged=true", catalog[name]["description"])
                self.assertIn("argv", props)
                self.assertIn("command", props)
                for invalid in (
                    {"privileged": "true", "argv": ["/usr/bin/id", "-u"]},
                    {"privileged": True, "command": "id -u"},
                    {"privileged": True, "argv": ["/usr/bin/id", "-u"], "cwd": "/tmp"},
                    {"privileged": True, "argv": ["/usr/bin/id", "-u"], "cmd": "id -u"},
                ):
                    self.call(name, invalid, error=True)
                result = self.call(name, {"privileged": False, "argv": ["/usr/bin/id", "-u"],
                                          "timeout_seconds": 5})
                self.assertEqual(result["stdout"], f"{os.getuid()}\n")
                request = self.call(name, {"privileged": True, "argv": ["/usr/bin/id", "-u"]})
                self.assertEqual(request["local_approval"], "required")
                job = {"job_id": request["job_id"]}
                self.assertEqual(self.call("job_logs", job)["stdout"], "")
                self.assertEqual(self.call("job_cancel", job)["state"], "canceled")

    def test_persistent_oauth_downgrade_denies_host_job_selection(self):
        self.fixture.choose("standard")
        catalog = self.catalog()
        for name in ("exec_command", "task_run"):
            with self.subTest(name=name):
                self.assertNotIn("privileged", catalog[name]["inputSchema"]["properties"])
                self.call(name, {"privileged": True, "argv": ["/usr/bin/id", "-u"]}, error=True)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(HostDiscovery)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
