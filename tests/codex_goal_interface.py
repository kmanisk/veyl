#!/usr/bin/env python3
"""Credential-free CLI interface check. Never invoke login or a model turn."""
from pathlib import Path
import subprocess
import tempfile


def main():
    with tempfile.TemporaryDirectory(prefix="veyl-codex-interface-") as fixture:
        env = {"HOME": fixture, "CODEX_HOME": fixture, "PATH": "/usr/bin:/bin", "LC_ALL": "C"}
        def invoke(*args):
            return subprocess.run(
                ["/usr/bin/codex", *args], cwd=fixture, env=env,
                stdin=subprocess.DEVNULL, capture_output=True, text=True,
                check=True, timeout=10,
            ).stdout

        version = invoke("--version").strip()
        assert version == "codex-cli 0.175.0", version
        root_help = invoke("--help")
        for flag in ("--no-daemon", "--ask-for-approval"):
            assert flag in root_help, flag
        help_text = invoke("exec", "--help")
        for flag in ("--sandbox", "--ephemeral", "--ignore-user-config", "--output-last-message", "--json"):
            assert flag in help_text, flag
        assert "workspace-write" in help_text
        # This records the observed interface, not an assertion about hidden
        # config keys or what the remote subscription backend can enforce.
        assert not any(flag in help_text for flag in (
            "--max-input-tokens", "--max-output-tokens", "--max-total-tokens", "--max-spend",
        ))
        assert not (Path(fixture) / "auth.json").exists()
        print(f"{version}: required interface present; no listed hard budget flags")


if __name__ == "__main__":
    main()
