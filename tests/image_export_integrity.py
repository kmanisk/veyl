#!/usr/bin/env python3
"""Signed image export can bind exact asset bytes, not merely a pathname."""
import hashlib
import unittest
import cos_image_export as ie

class ImageIntegrity(unittest.TestCase):
    def setUp(self):
        self.f = f = ie.ImageExport()
        self.addCleanup(f.doCleanups)
        f.setUp()
        self.p = f.p
        self.root = f.root

    def test_exact_digest_inline_and_local_source(self):
        original = ie.png()
        digest = hashlib.sha256(original).hexdigest()
        first = self.p.signed(ie.TOOL, ie.args("original.png", original, expected_sha256=digest))
        self.assertEqual(first["sha256"],digest)
        second = self.p.signed(ie.TOOL, {"path":"copy.png","source_path":"original.png","expected_sha256":digest})
        self.assertEqual(second["sha256"],digest)
        self.assertEqual((self.root/"copy.png").read_bytes(),original)

    def test_source_replaced_since_observation(self):
        original = ie.png()
        replacement = ie.png(raw=b"\0\xff\x00\x00\xff")
        digest = hashlib.sha256(original).hexdigest()
        source = self.root/"source.png"
        source.write_bytes(original)
        source.write_bytes(replacement)
        old = self.root/"existing.png"
        old.write_bytes(original)
        before = (old.read_bytes(),old.stat().st_ino)
        self.f.reject({"path":"existing.png","source_path":"source.png","expected_sha256":digest,"overwrite":True})
        self.assertEqual((old.read_bytes(),old.stat().st_ino),before)
        self.assertEqual(source.read_bytes(),replacement)
        self.assertEqual(self.p.signed(ie.pt.TOOL,{"action":"list"})["checkpoints"],[])

    def test_bad_digest_never_publishes(self):
        original = ie.png()
        for digest in ("0"*64,"A"*64,"a"*63,"x"*64,"",None,123):
            with self.subTest(digest=digest):
                self.f.reject(ie.args("bad.png",original,expected_sha256=digest))
                self.assertFalse((self.root/"bad.png").exists())
        self.assertEqual(self.p.signed(ie.pt.TOOL,{"action":"list"})["checkpoints"],[])

if __name__ == "__main__":
    unittest.main(verbosity=2)
