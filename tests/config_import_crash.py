#!/usr/bin/env python3
"""A3 multi-provider policy transaction, real SIGKILL before/after publication."""
import json
import unittest
import config_import as fixture
import native_provider_crash as crash

class ConfigImportCrash(unittest.TestCase):
    def exercise(self, phase):
        f = fixture.ConfigImport()
        f.setUp()
        self.addCleanup(f.doCleanups)
        rows = f.plan({"native":{"command":str(f.f.first),"args":["mcp"]},
                       "other":{"command":str(f.f.second)},
                       "local":{"url":"http://127.0.0.1:12345/mcp"}})
        args = ["config-import", *f.pair(rows["native"]), *f.pair(rows["other"]), *f.pair(rows["local"])]
        crash.NativeCrash().crash(f.f, phase, *args)
        before = f.servers()
        self.assertEqual(set(before), set() if phase=="before_publish" else set(rows))
        f.source.unlink()
        f.f.first.unlink()
        f.f.second.unlink()
        f.f.cli(*args)
        after=f.servers()
        self.assertEqual(set(after),set(rows))
        self.assertTrue(all(not entry["enabled"] for entry in after.values()))
        if before:
            self.assertEqual(after,before)
        doc=json.loads(f.f.f.config.read_text())
        self.assertTrue(all(not c.get("allowed_servers") for c in doc["clients"]))
        f.f.approve()
        f.f.grant()
        f.f.f.start()
        f.f.call(f.f.f.connect(),label="first")
        self.assertIn("VERIFY_RESULT=VALID",f.f.f.cli("audit","verify"))

    def test_before_publish(self):
        self.exercise("before_publish")

    def test_after_publish(self):
        self.exercise("after_publish")

if __name__=="__main__":
    unittest.main(verbosity=2)
