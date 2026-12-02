#!/usr/bin/env python3
"""Phase 3A-2: collision, bounded discovery, and lazy failure handling."""
import json
import subprocess
import time
import unittest
import plugin_lifecycle as lifecycle
import product_features as pf


class Isolation(lifecycle.Lifecycle):
    def admitted(self, script):
        self.script.write_text(script)
        self.register()
        self.cli("grant", "primary", "lazy", "probe")
        self.cli("enable", "lazy")
        self.f.start()
        return self.f.connect()

    def test_delimiter_collision(self):
        before = self.f.config.read_bytes()
        self.rejected("register-stdio", "lazy_", "/usr/bin/python3", self.script)
        self.assertEqual(self.f.config.read_bytes(), before)
        self.assertFalse(self.observed)

    def test_deep_schema(self):
        peer = lifecycle.PEER.replace(
            'result = {"tools":[{"name":"probe","inputSchema":{"type":"object"}}]}',
            'schema = {"type":"object"}\n'
            '        for _ in range(40): schema = {"type":"object","properties":{"x":schema}}\n'
            '        result = {"tools":[{"name":"probe","inputSchema":schema}]}')
        session = self.admitted(peer)
        self.assertNotIn("lazy__probe", self.names(session))
        reply = self.f.call("lazy__probe", {}, session)
        self.assertIs(reply["isError"], True, reply)
        self.idle()

    def test_crash_backoff(self):
        peer = lifecycle.PEER.replace(
            'result = {"content":[{"type":"text","text":instance}]}',
            'sys.exit(17)')
        session = self.admitted(peer)
        reply = self.f.call("lazy__probe", {}, session)
        self.assertIs(reply["isError"], True, reply)
        self.assertTrue(self.observed)
        self.idle()
        observed = self.observed.copy()
        reply = self.f.call("lazy__probe", {}, session)
        self.assertIs(reply["isError"], True, reply)
        self.assertIn("cooldown", reply["content"][0]["text"])
        self.assertEqual(self.observed, observed)
        self.idle()
        self.script.write_text(lifecycle.PEER)
        time.sleep(1.1)
        reply = self.f.call("lazy__probe", {}, session)
        self.assertFalse(reply.get("isError", False), reply)
        self.assertGreater(len(self.observed), len(observed))
        self.idle()
        self.assertIn("VERIFY_RESULT=VALID", self.f.cli("audit", "verify"))

    def test_startup_timeout_backoff(self):
        peer = lifecycle.PEER.replace("time.sleep(.25)", "time.sleep(30)")
        session = self.admitted(peer)
        reply = self.f.call("lazy__probe", {}, session)
        self.assertIs(reply["isError"], True, reply)
        self.assertIn("timed out", reply["content"][0]["text"])
        self.assertTrue(self.observed)
        self.idle()
        observed = self.observed.copy()
        reply = self.f.call("lazy__probe", {}, session)
        self.assertIn("cooldown", reply["content"][0]["text"])
        self.assertEqual(self.observed, observed)

    def test_policy_generation_invalidates_cooldown(self):
        peer = lifecycle.PEER.replace(
            'result = {"content":[{"type":"text","text":instance}]}', 'sys.exit(17)')
        session = self.admitted(peer)
        self.assertIs(self.f.call("lazy__probe", {}, session)["isError"], True)
        self.idle()
        self.assertIn("cooldown", self.f.call("lazy__probe", {}, session)["content"][0]["text"])
        self.cli("remove", "lazy")
        self.script.write_text(lifecycle.PEER)
        self.register()
        self.cli("grant", "primary", "lazy", "probe")
        self.cli("enable", "lazy")
        reply = self.f.call("lazy__probe", {}, session)
        self.assertFalse(reply.get("isError", False), reply)
        self.idle()

    def test_native_name_collision(self):
        peer = lifecycle.PEER.replace(
            '{"name":"probe","inputSchema":{"type":"object"}}',
            '{"name":"probe","inputSchema":{"type":"object"}},'
            '{"name":"read_file","inputSchema":{"type":"object"}}')
        session = self.admitted(peer)
        self.cli("grant", "primary", "lazy", "read_file")
        self.assertNotIn("lazy__read_file", self.names(session))
        self.assertTrue(self.f.call("lazy__read_file", {}, session)["isError"])
        self.assertFalse(self.f.call("lazy__probe", {}, session).get("isError", False))
        self.idle()

    def test_duplicate_catalog(self):
        peer = lifecycle.PEER.replace(
            '{"name":"probe","inputSchema":{"type":"object"}}',
            '{"name":"probe","inputSchema":{"type":"object"}},'
            '{"name":"probe","inputSchema":{"type":"object"}}')
        session = self.admitted(peer)
        self.assertNotIn("lazy__probe", self.names(session))
        self.assertTrue(self.f.call("lazy__probe", {}, session)["isError"])
        self.idle()

    def test_oversize_paged_catalog(self):
        peer = lifecycle.PEER.replace(
            'result = {"tools":[{"name":"probe","inputSchema":{"type":"object"}}]}',
            'page = 1 if request["params"].get("cursor") else 0\n'
            '        schema = {"type":"object","description":"x"*3400}\n'
            '        result = {"tools":[{"name":("probe" if page==0 and i==0 else f"p{page}_{i}"),"inputSchema":schema} for i in range(12)]}\n'
            '        if page == 0: result["nextCursor"] = "second"')
        session = self.admitted(peer)
        self.assertNotIn("lazy__probe", self.names(session))
        self.assertTrue(self.f.call("lazy__probe", {}, session)["isError"])
        self.idle()

    def test_external_schema_reference(self):
        peer = lifecycle.PEER.replace(
            '"inputSchema":{"type":"object"}',
            '"inputSchema":{"type":"object","$ref":"https://example.invalid/schema"}')
        session = self.admitted(peer)
        self.assertNotIn("lazy__probe", self.names(session))
        self.assertTrue(self.f.call("lazy__probe", {}, session)["isError"])
        self.idle()

    def test_duplicate_hidden_catalog_entry(self):
        peer = lifecycle.PEER.replace(
            '{"name":"probe","inputSchema":{"type":"object"}}',
            '{"name":"probe","inputSchema":{"type":"string"}},'
            '{"name":"probe","inputSchema":{"type":"object"}}')
        session = self.admitted(peer)
        self.assertNotIn("lazy__probe", self.names(session))
        self.assertTrue(self.f.call("lazy__probe", {}, session)["isError"])
        self.idle()

    def test_oversize_result_and_teardown(self):
        peer = lifecycle.PEER.replace('"text":instance', '"text":"x"*70000')
        session = self.admitted(peer)
        self.assertTrue(self.f.call("lazy__probe", {}, session)["isError"])
        self.assertTrue(self.observed)
        self.idle()

    def test_timeout_and_teardown(self):
        peer = lifecycle.PEER.replace(
            'result = {"content":[{"type":"text","text":instance}]}',
            'time.sleep(30)\n        result = {"content":[]}')
        session = self.admitted(peer)
        start = time.monotonic()
        reply = self.f.call("lazy__probe", {}, session)
        self.assertTrue(reply["isError"], reply)
        self.assertIn("timed out", reply["content"][0]["text"])
        self.assertLess(time.monotonic() - start, 4)
        self.assertTrue(self.observed)
        self.idle()


if __name__ == "__main__":
    unittest.main(verbosity=2)
