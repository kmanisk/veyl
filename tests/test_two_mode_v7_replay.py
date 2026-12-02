#!/usr/bin/env python3
"""Candidate-side V7 replay integrity tests, not acceptance assertions."""
import hashlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import replay_two_mode_v7 as v7


class Registry(unittest.TestCase):
    def setUp(self):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        self.root = Path(holder.name).resolve()
        self.fixture = self.root / "fixture"
        self.fixture.mkdir()
        self.registry = self.root / "SHA256SUMS"
        self.pins = {}
        for name in v7.V7_PINS:
            p = self.fixture / name
            p.write_bytes(name.encode())
            self.pins[name] = hashlib.sha256(p.read_bytes()).hexdigest()
        self.addCleanup(patch.stopall)
        patch.object(v7, "V7_PINS", self.pins).start()
        self.registry.write_text("".join(f"{sha}  {self.fixture / name}\n"
                                         for name, sha in self.pins.items()))

    def test_exact_registry(self):
        v7.verify_registry(self.registry, self.fixture)

    def test_mutated_test_fails(self):
        (self.fixture / "locked_two_mode_v7.py").write_text("changed")
        with self.assertRaisesRegex(ValueError, "Unexpected pinned input"):
            v7.verify_registry(self.registry, self.fixture)

    def test_duplicate_registry_entry_fails(self):
        line = self.registry.read_text().splitlines()[0]
        self.registry.write_text(line + "\n" + line + "\n")
        with self.assertRaisesRegex(ValueError, "registry does not match"):
            v7.verify_registry(self.registry, self.fixture)

    def test_malformed_registry_entry_fails(self):
        self.registry.write_text(self.registry.read_text().splitlines()[0] + "\n" * 2)
        with self.assertRaises(ValueError):
            v7.verify_registry(self.registry, self.fixture)

    def test_replacement_path_fails(self):
        self.registry.write_text(self.registry.read_text().replace(str(self.fixture), "/other"))
        with self.assertRaisesRegex(ValueError, "registry does not match"):
            v7.verify_registry(self.registry, self.fixture)

    def test_symlink_fails(self):
        name = self.fixture / "gate_fixture.py"
        target = self.root / name.name
        name.rename(target)
        name.symlink_to(target)
        with self.assertRaisesRegex(ValueError, "Unexpected pinned input"):
            v7.verify_registry(self.registry, self.fixture)


if __name__ == "__main__":
    unittest.main(verbosity=2)
