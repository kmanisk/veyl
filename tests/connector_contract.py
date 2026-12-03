#!/usr/bin/env python3
"""Independent MCP round trips for connector-facing text and edit forms."""
import json
import unittest

import product_features as product


class ConnectorContract(unittest.TestCase):
    def test_exact_utf8_and_both_discoverable_edit_forms(self):
        fixture = product.ProductFeatures()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        fixture.doc["policy_version"] = 4
        for client in fixture.doc["clients"]:
            client.update(mode="standard", disabled=False)
        fixture.doc["clients"][0]["tools"] = ["read_file", "edit_file"]
        fixture.write_config()
        path = fixture.workspace / "fidelity.txt"
        original = "  café\t雪\r\n\nemoji: 🌱  \n\n"
        path.write_bytes(original.encode("utf-8"))
        fixture.start()
        session = fixture.connect()
        read = fixture.call("read_file", {"path": path.name}, session)
        self.assertFalse(read.get("isError", False))
        self.assertEqual(read["content"][0]["text"].encode("utf-8"), path.read_bytes())
        _, listing = fixture.rpc("tools/list", session)
        schema = next(tool for tool in listing["result"]["tools"] if tool["name"] == "edit_file")
        self.assertIn("path, target and replacement", schema["description"])
        self.assertIn("path and edits", schema["description"])

        single = fixture.call("edit_file", {
            "path": path.name, "target": "café", "replacement": "CAFÉ",
        }, session)
        self.assertFalse(single.get("isError", False), single)
        batch = fixture.call("edit_file", {
            "path": path.name,
            "edits": [
                {"old_text": "CAFÉ", "new_text": "té"},
                {"old_text": "  té", "new_text": "tea"},
            ],
        }, session)
        self.assertFalse(batch.get("isError", False), batch)
        self.assertEqual(path.read_bytes(), original.replace("  café", "tea").encode("utf-8"))

    def test_opt_in_json_read_preserves_whitespace_and_scope(self):
        fixture = product.ProductFeatures()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        fixture.doc["policy_version"] = 4
        for client in fixture.doc["clients"]:
            client.update(mode="standard", disabled=False)
        fixture.doc["clients"][0]["tools"] = ["read_file"]
        fixture.write_config()
        path = fixture.workspace / "fidelity.txt"
        original = "  café\t雪\r\n\nemoji: 🌱  \n\n"
        path.write_bytes(original.encode("utf-8"))
        fixture.start()
        session = fixture.connect()
        _, listing = fixture.rpc("tools/list", session)
        schema = next(t for t in listing["result"]["tools"] if t["name"] == "read_file")
        self.assertEqual(schema["inputSchema"]["properties"].get("format", {}).get("enum"), ["text", "json"])
        for content in (original, "", " \t\n", "\n" * 65536):
            path.write_bytes(content.encode("utf-8"))
            raw = fixture.call("read_file", {"path": path.name}, session)
            self.assertFalse(raw.get("isError", False))
            self.assertEqual(raw["content"][0]["text"], content)
            result = fixture.call("read_file", {"path": path.name, "format": "json"}, session)
            self.assertFalse(result.get("isError", False), result)
            delivered = result["content"][0]["text"].strip()
            self.assertEqual(json.loads(delivered), {"text": content, "size_bytes": len(content.encode("utf-8"))})
        for invalid_bytes in (b"x" * 65537, b"\xff"):
            path.write_bytes(invalid_bytes)
            self.assertTrue(fixture.call("read_file", {"path": path.name, "format": "json"}, session).get("isError"))
        outside = fixture.base / "outside.txt"
        outside.write_text("OUTSIDE_FIXTURE")
        link = fixture.workspace / "outside-link"
        link.symlink_to(outside)
        path.write_bytes(b"valid\n")
        explicit_text = fixture.call("read_file", {"path": path.name, "format": "text"}, session)
        self.assertEqual(explicit_text["content"][0]["text"], "valid\n")
        for args in (
            {"path": "../outside.txt", "format": "json"},
            {"path": str(outside), "format": "json"},
            {"path": link.name, "format": "json"},
            {"path": path.name, "format": "unknown"},
            {"path": path.name, "format": None},
            {"path": path.name, "format": "json", "extra": True},
        ):
            denied = fixture.call("read_file", args, session)
            self.assertTrue(denied.get("isError"), args)
            self.assertNotIn("OUTSIDE_FIXTURE", json.dumps(denied))


if __name__ == "__main__":
    unittest.main(verbosity=2)
