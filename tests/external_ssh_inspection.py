#!/usr/bin/env python3
"""Exercise optional workspace inspection through real OpenSSH."""
import json
import subprocess
import unittest

from external_ssh_project import BIN, SSHProject


class SSHInspection(unittest.TestCase):
    setUp = SSHProject.setUp
    stop = SSHProject.stop
    write_project = SSHProject.write_project

    def invoke(self, operation, path, success=True):
        result = subprocess.run(
            [BIN, "ssh-project", operation, "--project", self.project, "--path", path],
            capture_output=True, timeout=20,
        )
        self.assertEqual(result.returncode == 0, success, result.stderr)
        self.assertEqual(bool(result.stdout), success)
        return json.loads(result.stdout) if success else result.stderr

    def test_list_and_stat_enforce_project_boundary(self):
        self.write_project(inspect=True)
        (self.workspace / "sub").mkdir()
        (self.workspace / "sub" / "inside").write_text("ok")
        (self.workspace / "writable").write_text("no")
        (self.workspace / "writable").chmod(0o666)
        (self.workspace / "directory-link").symlink_to(self.root, target_is_directory=True)

        root = self.invoke("list", ".")
        self.assertEqual([item["name"] for item in root["entries"]],
                         ["big", "binary", "hello.txt", "sub"])
        self.assertFalse(root["truncated"])
        nested = self.invoke("list", "sub")
        self.assertEqual(nested["entries"], [{"name": "inside", "metadata": {"kind": "file", "bytes": 2}}])
        self.assertEqual(self.invoke("stat", "sub/inside"), {"kind": "file", "bytes": 2})
        self.assertEqual(self.invoke("stat", "."), {"kind": "directory"})
        for path in ("../outside.txt", "/etc", "./sub", "link", "directory-link",
                     "directory-link/outside.txt", "hardlink", "fifo", "writable"):
            with self.subTest(path=path):
                self.invoke("stat", path, success=False)
        self.invoke("list", "hello.txt", success=False)

    def test_inspection_requires_opt_in_and_limits_listing(self):
        self.invoke("list", ".", success=False)
        self.invoke("stat", "hello.txt", success=False)
        self.write_project(inspect=True)
        folder = self.workspace / "large"
        folder.mkdir()
        for i in range(140):
            (folder / f"entry-{i:03}").touch()
        result = self.invoke("list", "large")
        self.assertEqual(len(result["entries"]), 128)
        self.assertTrue(result["truncated"])
        names = [row["name"] for row in result["entries"]]
        self.assertEqual(names, sorted(set(names)))

    def test_only_enabled_inspection_tools_accept_exact_paths(self):
        self.write_project(inspect=True)
        requests = [
            {"id": 1, "method": "initialize", "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "fixture", "version": "1"}}},
            {"method": "notifications/initialized"},
            {"id": 2, "method": "tools/list"},
        ]
        for name, args in [
            ("list_directory", {"path": "."}),
            ("get_file_info", {"path": "hello.txt"}),
            ("list_directory", {"path": ".", "workspace": "/"}),
            ("exec_command", {"argv": ["/usr/bin/true"]}),
        ]:
            requests.append({"id": len(requests), "method": "tools/call",
                             "params": {"name": name, "arguments": args}})
        result = subprocess.run(
            [BIN, "ssh-project", "mcp", "--project", self.project], text=True,
            input="".join(json.dumps({"jsonrpc": "2.0", **r}) + "\n" for r in requests),
            capture_output=True, timeout=30, check=True,
        )
        rows = {row["id"]: row for row in map(json.loads, result.stdout.splitlines())}
        self.assertEqual([t["name"] for t in rows[2]["result"]["tools"]],
                         ["read_file", "list_directory", "get_file_info"])
        self.assertTrue(json.loads(rows[3]["result"]["content"][0]["text"])["entries"])
        self.assertEqual(json.loads(rows[4]["result"]["content"][0]["text"]),
                         {"kind": "file", "bytes": 21})
        for i in (5, 6):
            self.assertTrue("error" in rows[i] or rows[i]["result"]["isError"], rows[i])


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(SSHInspection)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
