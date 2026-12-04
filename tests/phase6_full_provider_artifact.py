#!/usr/bin/env python3
"""Retrieve exact provider-signed workspace artifacts over MCP."""
import base64
import hashlib
import unittest

import cos_image_export as ie
import provider_revocation as pr


class ProviderArtifact(unittest.TestCase):
    cli = pr.Revocation.cli
    revoke_args = pr.Revocation.revoke_args

    def setUp(self):
        self.t = t = ie.pt.ProviderTurns()
        self.addCleanup(t.doCleanups)
        t.setUp()
        self.f = f = t.f
        f.stop(t.proc)
        for client in f.doc["clients"]:
            client["tools"].append("view_image")
        f.write_config()
        t.proc = f.start()
        t.session, t.binding = t.connect()
        self.client = hashlib.sha256(b"primary").hexdigest()

    def message(self, name, contents, digest=None):
        self.t.number += 1
        return self.t.message("view_image", {
            "path": name,
            "provider_artifact_sha256": digest or hashlib.sha256(contents).hexdigest(),
        }, self.t.number)

    def retrieve(self, name, contents, digest=None):
        message = self.message(name, contents, digest)
        return self.t.send(message, self.t.proof(message, self.t.number))

    def test_authentic_png_jpeg_webp_transport(self):
        for extension, mime, data in [("png", "png", ie.png()), ("jpeg", "jpeg", ie.JPEG),
                                      ("webp", "webp", ie.WEBP)]:
            name = f"artifact.{extension}"
            (self.f.workspace / name).write_bytes(data)
            result = self.retrieve(name, data)
            self.assertFalse(result["isError"], result)
            image, = result["content"]
            self.assertEqual(image["type"], "image")
            self.assertEqual(image["mimeType"], f"image/{mime}")
            self.assertEqual(base64.b64decode(image["data"], validate=True), data)

    def test_untrusted_receipts_and_artifact_bytes(self):
        data = ie.png()
        (self.f.workspace / "image.png").write_bytes(data)
        message = self.message("image.png", data)
        self.assertTrue(self.t.send(message)["isError"])
        forged = self.t.proof(message, self.t.number, key=self.t.wrong_key)
        self.assertTrue(self.t.send(message, forged)["isError"])
        foreign, _ = self.t.connect(ie.pf.OTHER_TOKEN)
        proof = self.t.proof(message, self.t.number)
        self.assertTrue(self.t.send(message, proof, foreign, ie.pf.OTHER_TOKEN)["isError"])
        self.assertTrue(self.retrieve("image.png", data, "0" * 64)["isError"])
        (self.f.workspace / "alias").symlink_to("image.png")
        self.assertTrue(self.retrieve("alias", data)["isError"])
        self.assertTrue(self.retrieve("http://127.0.0.1/image.png", data)["isError"])
        for contents in (b"invalid image", data + b"x" * (512 * 1024)):
            (self.f.workspace / "bad.png").write_bytes(contents)
            self.assertTrue(self.retrieve("bad.png", contents)["isError"])

    def test_revocation_prevents_bound_retrieval(self):
        data = ie.png()
        (self.f.workspace / "image.png").write_bytes(data)
        status = self.t.signed(ie.pt.TOOL, {"action": "session_status"})
        self.cli(*self.revoke_args(status), "--confirm")
        self.assertTrue(self.retrieve("image.png", data)["isError"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
