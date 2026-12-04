#!/usr/bin/env python3
"""Codex login-status CLI compatibility and config-free private-home boundary."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class ProviderCliCompatibility(unittest.TestCase):
    def test_strict_login_argv_and_config_rejection(self):
        adapter = Path(os.environ["VEYL_CODEX_ADAPTER"]).resolve()
        with tempfile.TemporaryDirectory(prefix="veyl-login-argv-") as td:
            root = Path(td).resolve()
            home = root / "private-provider"
            marker = root / "invoked"
            fake = root / "codex"
            expected = ["-c", 'cli_auth_credentials_store="file"', "--no-daemon", "login", "status"]
            fake.write_text(
                "#!/usr/bin/python3\n"
                "import os, pathlib, sys\n"
                f"assert sys.argv[1:] == {expected!r}, sys.argv\n"
                f"assert os.environ['HOME'] == os.environ['CODEX_HOME'] == {str(home)!r}\n"
                "assert 'OPENAI_API_KEY' not in os.environ\n"
                f"with pathlib.Path({str(marker)!r}).open('a') as f: f.write('login status\\n')\n"
            )
            fake.chmod(0o700)
            digest = hashlib.sha256(fake.read_bytes()).hexdigest()

            def invoke(*args):
                return subprocess.run(
                    [adapter, *args], cwd=root, timeout=15, capture_output=True,
                    env=dict(os.environ, OPENAI_API_KEY="test-only"),
                )

            made = invoke("--provision-home", home, "--confirm")
            self.assertEqual(made.returncode, 0, made.stderr)
            args = ("--preflight", fake, digest, home)
            good = invoke(*args)
            self.assertEqual(good.returncode, 0, good.stderr)
            self.assertEqual(json.loads(good.stdout), {"status": "ready"})
            self.assertEqual(marker.read_text(), "login status\n")
            config = home / "config.toml"
            config.write_text('cli_auth_credentials_store = "keyring"\n')
            denied = invoke(*args)
            self.assertNotEqual(denied.returncode, 0)
            self.assertIn(b"config-free", denied.stderr)
            self.assertEqual(marker.read_text(), "login status\n")
            config.unlink()
            config.symlink_to(root / "does-not-exist")
            denied = invoke(*args)
            self.assertNotEqual(denied.returncode, 0)
            self.assertIn(b"config-free", denied.stderr)
            self.assertEqual(marker.read_text(), "login status\n")


if __name__ == "__main__":
    unittest.main(verbosity=2)
