#!/usr/bin/env python3
"""A removal must not publish while an admitted provider worker is live."""
import os
import subprocess
import threading
import time
import unittest

import plugin_lifecycle as lifecycle
import product_features as pf


class ActiveRemoval(lifecycle.Lifecycle):
    def test_remove_waits_for_admitted_worker_and_drops_grants(self):
        f = self.f
        # An existing admitted call may complete under its bounded lease.
        # The exclusive policy writer must not complete before that lease ends.
        self.assertIn('elif method == "tools/call":', lifecycle.PEER)
        self.script.write_text(lifecycle.PEER.replace(
            'elif method == "tools/call":',
            'elif method == "tools/call":\n        time.sleep(.9)'))
        self.register()
        self.cli("grant", "primary", "lazy", "probe")
        self.cli("enable", "lazy")
        f.start()
        session = f.connect()
        responses = []
        errors = []

        def request():
            try:
                responses.append(f.call("lazy__probe", {}, session))
            except Exception as exc:
                errors.append(exc)

        t = threading.Thread(target=request)
        t.start()
        try:
            deadline = time.monotonic() + 2
            while not self.matching():
                self.assertTrue(t.is_alive(), "request returned before worker observed")
                self.assertLess(time.monotonic(), deadline, "provider worker missing")
                time.sleep(.01)
            with subprocess.Popen([pf.BIN, "mcp-servers", "remove", "lazy",
                                   "--config", f.config], stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE) as operator:
                try:
                    time.sleep(.05)
                    self.assertTrue(self.matching(), "positive active-worker control")
                    self.assertIsNone(operator.poll(), "removal published with worker alive")
                    _, err = operator.communicate(timeout=5)
                    self.assertEqual(operator.returncode, 0, err)
                    self.assertFalse(self.matching(), "provider survived committed removal")
                finally:
                    if operator.poll() is None:
                        operator.kill()
                        operator.communicate(timeout=5)
        finally:
            t.join(timeout=6)
        self.assertFalse(t.is_alive())
        self.assertFalse(errors, errors)
        self.assertEqual(len(responses), 1)
        self.assertFalse(responses[0].get("isError", False), responses)
        self.rejected("status", "lazy")
        observed = self.observed.copy()
        reply = f.rpc("tools/call", session, params={
            "name": "lazy__probe", "arguments": {}})[1]
        self.assertNotIn("result", reply)
        self.assertEqual(reply["error"]["code"], -32602, reply)
        self.assertEqual(reply["error"]["message"], "Unknown tool name", reply)
        self.register()
        self.cli("enable", "lazy")
        reply = f.call("lazy__probe", {}, session)
        self.assertIs(reply["isError"], True, reply)
        self.assertEqual(reply["content"][0]["text"], "Upstream tool not granted")
        self.assertNotIn("lazy__probe", self.names(session))
        self.idle()
        self.assertEqual(self.observed, observed, "stale grant launched another worker")
        self.assertIn("VERIFY_RESULT=VALID", f.cli("audit", "verify"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
