#!/usr/bin/env python3
"""Bounded Git inspection over a real MCP HTTP session."""
import json
import os
from pathlib import Path
import subprocess
import unittest

import product_features as pf


class GitInspection(unittest.TestCase):
    def setUp(self):
        self.f = f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        self.root = f.workspace
        f.doc["policy_version"] = 4
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False, tools=["git_inspect"])
        f.write_config()
        self.git("init", "-q", "-b", "fixture")
        self.process = f.start()
        self.session = f.connect()

    def git(self, *args):
        subprocess.run(["/usr/bin/git", "-C", self.root, *args], check=True, capture_output=True,
                       env={"PATH":"/usr/bin:/bin", "GIT_CONFIG_GLOBAL":"/dev/null",
                            "GIT_CONFIG_NOSYSTEM":"1", "HOME":str(self.f.base)}, timeout=10)

    def call(self, operation):
        return self.f.call("git_inspect", {"operation":operation}, self.session)

    def output(self, operation):
        result = self.call(operation)
        self.assertFalse(result["isError"], result)
        return json.loads(result["content"][0]["text"])["output"]

    def commit(self):
        (self.root / ".gitignore").write_text("/target/\n")
        (self.root / "sample").write_text("before\n")
        self.git("add", "--", ".gitignore", "sample")
        self.git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                 "commit", "-qm", "isolated Git inspection")

    def test_unborn_staged_and_detached(self):
        self.assertEqual(self.output("info"), "true\nfixture\n")
        self.assertEqual(self.output("history"), "")
        self.assertEqual(self.output("diff"), "")
        self.assertIn("fixture", self.output("status"))
        (self.root / "staged").write_text("first line\n")
        self.git("add", "--", "staged")
        self.assertIn("+first line", self.output("diff"))
        self.commit()
        self.git("checkout", "--detach")
        self.assertEqual(self.output("info"), "true\nHEAD\n")

    def test_large_ignored_subtree_and_untracked_file(self):
        self.commit()
        cache = self.root / "target"
        cache.mkdir()
        with (cache / "large").open("wb") as file:
            file.truncate(96 * 1024 * 1024)
        for i in range(16_500):
            (cache / str(i)).touch()
        with (self.root / "untracked").open("wb") as file:
            file.truncate(96 * 1024 * 1024)
        (self.root / "sample").write_text("after\n")
        self.assertEqual(self.output("info"), "true\nfixture\n")
        self.assertIn("isolated Git inspection", self.output("history"))
        status = self.output("status")
        self.assertIn(" M sample", status)
        self.assertIn("?? untracked", status)
        self.assertNotIn("target", status)
        self.assertIn("+after", self.output("diff"))

    def test_diff_respects_untracked_and_git_local_attributes(self):
        self.commit()
        child = self.root / "child"
        child.mkdir()
        (child / "nested").write_text("old nested\n")
        self.git("add", "--", "child/nested")
        self.git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                 "commit", "-qm", "tracked nested file")
        (self.root / ".gitattributes").write_text("sample -diff\n")
        (self.root / "sample").write_text("after\n")
        (child / ".gitattributes").write_text("nested -diff\n")
        (child / "nested").write_text("new nested\n")
        self.assertEqual(self.output("diff").count("Binary files"), 2)
        (self.root / ".gitattributes").unlink()
        (child / ".gitattributes").unlink()
        (self.root / ".git/info/attributes").write_text("sample -diff\n")
        output = self.output("diff")
        self.assertEqual(output.count("Binary files"), 1)
        self.assertIn("+new nested", output)

    def test_git_metadata_and_path_sandbox(self):
        self.commit()
        (self.root / ".git/objects/info/alternates").write_text("/forbidden/unused\n")
        (self.root / ".git/config").write_text('[core]\nfsmonitor = /forbidden/executable\n')
        self.assertIn("isolated Git inspection", self.output("history"))
        hidden = self.f.base / "outside"
        hidden.write_text("outside Git snapshot canary\n")
        (self.root / "sample").unlink()
        os.link(hidden, self.root / "sample")
        self.assertTrue(self.call("diff")["isError"])
        self.assertTrue(self.f.call("git_inspect", {"path":"../", "operation":"info"},
                                    self.session)["isError"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
