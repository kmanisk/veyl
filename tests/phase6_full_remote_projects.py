#!/usr/bin/env python3
"""Only explicitly scoped projects are discoverable and readable by each client."""
import json
import os
import unittest

import product_features as pf


class Projects(unittest.TestCase):
    def setUp(self):
        self.f = f = pf.ProductFeatures()
        self.addCleanup(f.doCleanups)
        f.setUp()
        self.project = f.base / "project"
        self.project.mkdir(mode=0o700)
        (self.project / "README.md").write_text("approved project fixture\n")
        (f.workspace / "outside.txt").write_text("outside fixture\n")
        (self.project / "alias").symlink_to(f.workspace / "outside.txt")
        os.link(f.workspace / "outside.txt", self.project / "hardlink")
        f.doc["policy_version"] = 4
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False,
                          tools=["read_file", "project_context", "list_directory"])
        f.doc["clients"][0]["extra_roots"] = [str(self.project)]
        f.write_config()
        self.process = f.start()
        self.primary = f.connect()
        self.secondary = f.connect(pf.OTHER_TOKEN)

    def call(self, tool, args, foreign=False):
        return self.f.call(tool, args, self.secondary if foreign else self.primary,
                           pf.OTHER_TOKEN if foreign else pf.TOKEN)

    def test_project_registry_operations_and_cross_client_denial(self):
        primary = self.call("project_context", {"discover_projects": True})
        foreign = self.call("project_context", {"discover_projects": True}, foreign=True)
        self.assertEqual(json.loads(primary["content"][0]["text"])["projects"], [str(self.project)])
        self.assertEqual(json.loads(foreign["content"][0]["text"])["projects"], [])
        readme = str(self.project / "README.md")
        result = self.call("read_file", {"path": readme})
        self.assertFalse(result["isError"], result)
        self.assertIn("approved project fixture", result["content"][0]["text"])
        for tool, path in [("project_context", self.project), ("list_directory", self.project),
                           ("read_file", self.project / "README.md")]:
            with self.subTest(tool=tool):
                self.assertTrue(self.call(tool, {"path": str(path)}, foreign=True)["isError"])
                self.assertFalse(self.call(tool, {"path": str(path)})["isError"])
        for suffix in ("alias", "hardlink", "../workspace/outside.txt"):
            self.assertTrue(self.call("read_file", {"path": f"{self.project}/{suffix}"})["isError"])

    def test_revoking_root_denies_discovery_and_operations_after_restart(self):
        self.f.stop(self.process)
        self.f.doc["clients"][0]["extra_roots"] = []
        self.f.write_config()
        self.f.start()
        self.primary = self.f.connect()
        listing = self.call("project_context", {"discover_projects": True})
        self.assertEqual(json.loads(listing["content"][0]["text"])["projects"], [])
        self.assertTrue(self.call("read_file", {"path": str(self.project / "README.md")})["isError"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
