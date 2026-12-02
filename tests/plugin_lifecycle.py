#!/usr/bin/env python3
"""Phase 3A-1 local lifecycle: no automatic plugin launch or grants."""
import json
import os
from pathlib import Path
import secrets
import subprocess
import threading
import time
import unittest

import product_features as pf

PEER = """
import json, secrets, sys, time
# A minimum startup interval makes any launch observable by the host monitor.
time.sleep(.25)
instance = secrets.token_hex(16)
for line in sys.stdin:
    request = json.loads(line)
    if "id" not in request:
        continue
    method = request["method"]
    if method == "initialize":
        result = {"protocolVersion":"2025-11-25","capabilities":{"tools":{}},
                  "serverInfo":{"name":"lifecycle-fixture","version":"1"}}
    elif method == "tools/list":
        result = {"tools":[{"name":"probe","inputSchema":{"type":"object"}}]}
    elif method == "tools/call":
        result = {"content":[{"type":"text","text":instance}]}
    else:
        result = {}
    print(json.dumps({"jsonrpc":"2.0","id":request["id"],"result":result}),flush=True)
"""


class Lifecycle(unittest.TestCase):
    def setUp(self):
        self.f = f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        self.script = f.base / "peer.py"
        self.script.write_text(PEER)
        self.marker = "veyl-phase3-" + secrets.token_hex(16)
        self.observed = set()
        self.done = threading.Event()
        self.monitor = threading.Thread(target=self.watch)
        self.monitor.start()
        self.addCleanup(self.stop_monitor)

    def matching(self):
        found = set()
        for entry in Path("/proc").iterdir():
            if not entry.name.isdecimal():
                continue
            try:
                cmd = (entry/"cmdline").read_bytes().split(b"\0")
                if b"/upstream/server.py" in cmd and self.marker.encode() in cmd and b"--" not in cmd:
                    found.add((entry.name, (entry/"stat").read_text().rsplit(")", 1)[1].split()[19]))
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                pass
        return found

    def watch(self):
        while not self.done.is_set():
            self.observed.update(self.matching())
            self.done.wait(.01)

    def stop_monitor(self):
        self.done.set()
        self.monitor.join(2)
        self.assertFalse(self.monitor.is_alive())

    def cli(self, *args):
        return json.loads(self.f.cli("mcp-servers", *args))

    def register(self):
        return self.cli("register-stdio", "lazy", "/usr/bin/python3", self.script, self.marker)

    def names(self, session, token=pf.TOKEN):
        return {r["name"] for r in self.f.rpc("tools/list",session,token)[1]["result"]["tools"]}

    def idle(self):
        deadline = time.monotonic() + 1
        while self.matching() and time.monotonic() < deadline:
            time.sleep(.015)
        self.assertFalse(self.matching(), "resident provider process")

    def test_registration_and_lazy_lifecycle(self):
        f = self.f
        self.register()
        self.assertFalse(self.cli("status","lazy")["enabled"])
        self.assertFalse(json.loads(f.config.read_text())["mcp_servers"]["lazy"]["enabled"])
        self.assertEqual(self.cli("probe","lazy")["health"],"disabled")
        f.start()
        primary, secondary = f.connect(), f.connect(pf.OTHER_TOKEN)
        self.assertNotIn("lazy__probe",self.names(primary))
        self.cli("grant","primary","lazy","probe")
        self.assertTrue(f.call("lazy__probe",{},primary)["isError"])
        self.cli("enable","lazy")
        self.assertTrue(self.cli("status","lazy")["enabled"])
        self.assertNotIn("lazy__probe",self.names(secondary,pf.OTHER_TOKEN))
        self.assertTrue(f.call("lazy__probe",{},secondary,pf.OTHER_TOKEN)["isError"])
        self.assertFalse(self.observed, "provider launched without admitted demand")
        first = f.call("lazy__probe",{},primary)
        self.assertFalse(first.get("isError",False),first)
        self.assertTrue(self.observed, "positive control did not observe worker")
        self.idle()
        second = f.call("lazy__probe",{},primary)
        self.assertFalse(second.get("isError",False),second)
        self.assertNotEqual(first["content"][0]["text"],second["content"][0]["text"])
        self.idle()
        self.cli("disable","lazy")
        self.assertTrue(f.call("lazy__probe",{},primary)["isError"])
        self.cli("remove","lazy")
        self.register()
        self.cli("enable","lazy")
        self.assertTrue(f.call("lazy__probe",{},primary)["isError"])
        self.assertNotIn("lazy__probe",self.names(primary))
        self.idle()
        self.assertIn("VERIFY_RESULT=VALID", f.cli("audit","verify"))
        raw = f.audit.read_text()
        records = [json.loads(line) for line in raw.splitlines()]
        admin = [r for r in records if r.get("tool") == "upstream_admin"]
        expected = [
            ("register-stdio", "success"), ("grant", "success"),
            ("enable", "success"), ("disable", "success"),
            ("remove", "success"), ("register-stdio", "success"),
            ("enable", "success"),
        ]
        self.assertEqual([(r["operation"],r["phase"]) for r in admin
                          if r["operation"] != "probe" and r["phase"] == "success"],
                         expected)
        for operation in {op for op,_ in expected}:
            self.assertIn((operation,"intent"),
                          [(r["operation"],r["phase"]) for r in admin])
        self.assertTrue(all(r["principal"] == "local_operator" for r in admin))
        for canary in (self.marker, str(self.script), pf.TOKEN, pf.OTHER_TOKEN):
            self.assertNotIn(canary, raw)

    def rejected(self,*args):
        r = subprocess.run([pf.BIN,"mcp-servers",*map(str,args),"--config",self.f.config],
                           capture_output=True,text=True,timeout=5)
        self.assertNotEqual(r.returncode,0,r.stdout)

    def test_invalid_duplicate_and_unknown_registration(self):
        self.register()
        before = self.f.config.read_bytes()
        self.rejected("register-stdio","lazy","/usr/bin/python3",self.script)
        self.rejected("register-stdio","bad","relative")
        self.rejected("status","missing")
        self.assertEqual(self.f.config.read_bytes(),before)
        self.assertFalse(self.observed)
        self.idle()

    def test_interrupted_registration_recovery(self):
        import hashlib
        f = self.f
        args = ["register-stdio", "lazy", "/usr/bin/python3", str(self.script), self.marker]
        marker = f.config.with_name(".clients.json.policy-pending")
        before = f.config.read_bytes()
        self.register()
        published = f.config.read_bytes()
        for state in (before, published):
            f.config.write_bytes(state)
            marker.write_text("upstream:" + hashlib.sha256(
                json.dumps(args, separators=(",", ":")).encode()).hexdigest())
            marker.chmod(0o600)
            self.rejected("status", "lazy")
            self.rejected("enable", "lazy")
            r = subprocess.run([pf.BIN, "http", "--listen", "127.0.0.1:0",
                                "--config", f.config], capture_output=True,
                               text=True, timeout=5)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("Interrupted policy update", r.stderr)
            self.register()
            self.assertFalse(marker.exists())
            self.assertFalse(self.cli("status", "lazy")["enabled"])
            self.assertFalse(self.observed)
            self.assertIn("VERIFY_RESULT=VALID", f.cli("audit", "verify"))
        f.config.write_bytes(published)
        document = json.loads(published)
        document["mcp_servers"]["lazy"]["unknown_plugin_field"] = True
        f.config.write_text(json.dumps(document))
        self.rejected("status", "lazy")
        self.assertFalse(self.observed)

    def test_audit_unavailable_registration_denied(self):
        f = self.f
        self.register()
        before = f.config.read_bytes()
        f.audit.chmod(0o400)
        try:
            self.rejected("register-stdio", "denied", "/usr/bin/python3", self.script)
            self.assertEqual(f.config.read_bytes(), before)
            self.assertFalse(self.observed)
        finally:
            f.audit.chmod(0o600)
        self.assertIn("VERIFY_RESULT=VALID", f.cli("audit", "verify"))

    def test_legacy_registration_compatibility(self):
        self.cli("add-stdio","legacy","/usr/bin/python3",self.script,self.marker)
        self.assertTrue(self.cli("status","legacy")["enabled"])
        self.assertFalse(self.observed)


if __name__ == "__main__":
    unittest.main(verbosity=2)
