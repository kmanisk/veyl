#!/usr/bin/env python3
"""Live removal/disconnect contract using disposable static/OAuth state."""
import json
import unittest
from global_authorization import GlobalAuthorization
import connection_code as c

class ClientLifecycle(GlobalAuthorization):
    def test_remove_and_disconnect(self):
        self.prep(initial_mode="yolo")
        cid, tokens = self.pair("Lifecycle fixture")
        other, other_tokens = self.pair("Other fixture")
        access = tokens["access_token"]
        session = self.session(access)
        other_access = other_tokens["access_token"]
        other_session = self.session(other_access)
        self.assertEqual(self.tool_json(access, session, "system_info", {})["effective_mode"], "yolo")
        before = self.document()
        self.run_cli("clients", "remove", "dev", "--yes", ok=False)
        self.run_cli("clients", "remove", "disabled", ok=False)
        self.assertEqual(self.document(), before)
        self.run_cli("clients", "remove", "disabled", "--yes")
        after = self.document()
        self.assertEqual(after["clients"], [c for c in before["clients"] if c["id"] != "disabled"])
        self.assertEqual({k:v for k,v in after.items() if k != "clients"},
                         {k:v for k,v in before.items() if k != "clients"})
        self.assertEqual(self.rpc(self.mcp, self.mcp, self.DISABLED, "initialize", via_tunnel=False)[0], 401)
        self.assertEqual(self.rpc(self.mcp, self.mcp, self.static, "initialize", {
            "protocolVersion":"2025-11-25", "capabilities":{}, "clientInfo":{"name":"still-active","version":"1"}}, via_tunnel=False)[0], 200)
        self.assertEqual(self.tool_json(access, session, "system_info", {})["effective_mode"], "yolo")
        self.assertEqual(self.tool_json(other_access, other_session, "system_info", {})["effective_mode"], "yolo")
        self.run_cli("audit", "verify", "--config", str(self.cfg))
        self.run_cli("disconnect", "Lifecycle fixture", ok=False)
        self.run_cli("disconnect", "Lifecycle fixture", "--yes")
        status, _, _ = self.rpc(self.mcp, c.HOST, access, "tools/list", session=session)
        self.assertIn(status, (401,403))
        self.refresh(cid, tokens["refresh_token"], status=400)
        self.assertEqual(self.tool_json(other_access, other_session, "system_info", {})["effective_mode"], "yolo")
        self.run_cli("audit", "verify", "--config", str(self.cfg))
        self.assertEqual(self.run_cli("mode").stdout.strip(), "Yolo")

if __name__ == "__main__":
    suite = unittest.TestSuite([ClientLifecycle("test_remove_and_disconnect")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
