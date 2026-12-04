#!/usr/bin/env python3
"""Dedicated provider-home provisioning and subprocess preflight boundaries."""
import hashlib
import os
from pathlib import Path
import stat
import subprocess
import tempfile
import unittest


@unittest.skipUnless(os.environ.get("VEYL_CODEX_ADAPTER"), "requires the adapter example binary")
class ProviderHome(unittest.TestCase):
    def test_provision_existing_alias_and_wrong_mode(self):
        adapter = Path(os.environ["VEYL_CODEX_ADAPTER"]).resolve()
        with tempfile.TemporaryDirectory(prefix="veyl-private-provider-") as temporary:
            root = Path(temporary).resolve()
            home = root / "provider"
            fake = root / "codex-fixture"
            attempts = root / "attempts"
            fake.write_text(
                "#!/usr/bin/python3\n"
                "import os, pathlib, sys\n"
                "assert os.environ['HOME'] == os.environ['CODEX_HOME']\n"
                "assert 'OPENAI_API_KEY' not in os.environ\n"
                "assert sys.argv[-2:] == ['login', 'status']\n"
                "assert 'cli_auth_credentials_store=\\\"file\\\"' in sys.argv\n"
                f"with pathlib.Path({str(attempts)!r}).open('a') as f: f.write('checked\\n')\n"
                "sys.exit(7)\n"
            )
            fake.chmod(0o700)
            digest = hashlib.sha256(fake.read_bytes()).hexdigest()

            def invoke(*args):
                return subprocess.run(
                    [adapter, *args], cwd=root, timeout=15, capture_output=True,
                    env=dict(os.environ, HOME=str(root), OPENAI_API_KEY="fixture-only"),
                )

            self.assertNotEqual(invoke("--provision-home", home).returncode, 0)
            self.assertFalse(home.exists())
            created = invoke("--provision-home", home, "--confirm")
            self.assertEqual(created.returncode, 0, created.stderr)
            self.assertEqual(stat.S_IMODE(home.stat().st_mode), 0o700)
            self.assertNotEqual(invoke("--provision-home", home, "--confirm").returncode, 0)
            alias = root / "alias"
            alias.symlink_to(home, target_is_directory=True)
            for rejected in (alias, root / ".codex"):
                self.assertNotEqual(invoke("--preflight", fake, digest, rejected).returncode, 0)
            home.chmod(0o750)
            self.assertNotEqual(invoke("--preflight", fake, digest, home).returncode, 0)
            self.assertEqual(stat.S_IMODE(home.stat().st_mode), 0o750)
            self.assertFalse(attempts.exists())
            home.chmod(0o700)
            result = invoke("--preflight", fake, digest, home)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b"sign in", result.stderr)
            self.assertEqual(attempts.read_text(), "checked\n")


if __name__ == "__main__":
    unittest.main(verbosity=2)
