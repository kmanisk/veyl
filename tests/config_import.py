#!/usr/bin/env python3
"""A3 inert configuration import; actual isolated native and HTTP MCP calls."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import unittest

import native_providers as fixture
import upstream_activity as activity

CANARY = "SYNTHETIC_SECRET_NEVER_PUBLISH_A3"

class ConfigImport(unittest.TestCase):
    def setUp(self):
        self.f = fixture.NativeProviders()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.source = Path(self.f.tmp.name) / "mcp.json"

    def write(self, entries, wrapper="mcpServers"):
        self.source.write_text(json.dumps({wrapper: entries}))
        self.source.chmod(0o600)

    def plan(self, entries=None, wrapper="mcpServers"):
        if entries is not None:
            self.write(entries, wrapper)
        result = self.f.cli("config-plan", self.source)
        self.assertTrue(result["inert"])
        self.assertTrue(result["requires_operator_approval"])
        self.assertNotIn(CANARY, json.dumps(result))
        return {entry["id"]:entry for entry in result["entries"]}

    def pair(self, entry):
        self.assertEqual(entry["status"], "ready")
        self.assertFalse(entry["enabled"])
        approval = entry["approval"]
        expected = hashlib.sha256(b"veyl-config-import-v1\0" + approval.encode()).hexdigest()
        self.assertEqual(entry["sha256"], expected)
        return [approval, expected]

    def apply(self, *entries, ok=True):
        return self.f.cli("config-import", *(arg for e in entries for arg in self.pair(e)), ok=ok)

    def servers(self):
        return json.loads(self.f.f.config.read_text()).get("mcp_servers", {})

    def test_preview_blocked_sources_and_formats(self):
        before = self.f.f.config.read_bytes()
        entries = {
            "native": {"command": str(self.f.first), "args":["mcp"], "env":{}},
            "remote": {"url":"https://example.invalid/mcp", "type":"http"},
            "runner": {"command":"npx", "args":["-y","package"]},
            "shell": {"command":"/usr/bin/bash", "args":[]},
            "secret-env": {"command":str(self.f.first), "env":{"TOKEN":CANARY}},
            "secret-header": {"url":"http://127.0.0.1:1234/mcp","headers":{"Authorization":CANARY}},
            "secret-arg": {"command":str(self.f.first), "args":[CANARY]},
            "secret-url": {"url":"http://127.0.0.1:1234/mcp?token="+CANARY},
            "unknown": {"command":str(self.f.first),"cwd":CANARY},
            "ambiguous": {"command":str(self.f.first),"url":"http://127.0.0.1:1234/mcp"},
            "type-mismatch": {"command":str(self.f.first),"type":"sse"},
            "script": {"command":str(self.source)},
            "invalid ID "+CANARY: {"command":str(self.f.first)},
        }
        for wrapper in ("mcpServers","servers","mcp_servers"):
            result = self.plan(entries, wrapper)
            self.assertEqual(result["native"]["status"],"ready")
            self.assertTrue(all(e["status"]=="blocked" for k,e in result.items() if k!="native"))
            self.assertEqual(len(result),len(entries)-1)
            self.pair(result["native"])
        self.assertEqual(self.f.f.config.read_bytes(),before)
        self.assertFalse((self.f.state/"native-versions").exists())
        self.assertFalse(self.f.marker.exists())

    def test_reviewed_https_requires_explicit_trust_and_pin(self):
        def remote(ip,trust="public",**extra):
            return dict(url="https://example.invalid/mcp",connect_ip=ip,trust=trust,**extra)
        entries={"public":remote("8.8.8.8"),"private":remote("127.0.0.1","private",private_ca=True),"metadata":remote("169.254.169.254","private"),"mapped":remote("::ffff:8.8.8.8"),"wrong-class":remote("192.168.0.1"),"public-ca":remote("8.8.8.8",private_ca=True),"inline-secret":remote("8.8.8.8",headers={"Authorization":CANARY}),"missing-trust":{"url":"https://example.invalid/mcp","connect_ip":"8.8.8.8"},"cross-origin-oauth":remote("8.8.8.8",oauth={"issuer":"https://other.invalid","authorization_endpoint":"https://other.invalid/authorize","token_endpoint":"https://other.invalid/token","token_connect_ip":"8.8.8.8","client_id":"registered","redirect_uri":"http://127.0.0.1:12345/oauth/callback","required_scopes":["read"]})}
        before=self.f.f.config.read_bytes();result=self.plan(entries)
        self.assertEqual(self.f.f.config.read_bytes(),before)
        self.assertEqual({k for k,v in result.items() if v["status"]=="ready"},{"public","private"})
        self.apply(result["public"],result["private"])
        for k in ("public","private"):
            s=self.servers()[k];self.assertFalse(s["enabled"]);self.assertEqual(s["remote_trust"],k)
        self.assertFalse(any("public" in c.get("allowed_servers",[]) or "private" in c.get("allowed_servers",[]) for c in json.loads(self.f.f.config.read_text())["clients"]))

    def test_invalid_file_and_duplicate_keys_fail_closed(self):
        self.write({"native":{"command":str(self.f.first)}})
        alias = self.source.with_name("alias.json")
        alias.symlink_to(self.source)
        self.f.cli("config-plan",alias,ok=False)
        alias.unlink()
        os.link(self.source,alias)
        self.f.cli("config-plan",self.source,ok=False)
        alias.unlink()
        self.source.chmod(0o666)
        self.f.cli("config-plan",self.source,ok=False)
        self.source.chmod(0o600)
        for raw in ('{"mcpServers":{"x":{"command":"a","command":"b"}}}',
                    '{"mcpServers":{},"servers":{}}',
                    '{"mcpServers":{"x":{},"x":{}}}',
                    '{"mcpServers":{'+','.join(f'"x{i}":{{}}' for i in range(33))+'}}',
                    " "*65537, '{"mcpServers":null}'):
            self.source.write_text(raw)
            self.f.cli("config-plan",self.source,ok=False)
        self.source.unlink()
        os.mkfifo(self.source,0o600)
        self.f.cli("config-plan",self.source,ok=False)

    def test_approval_atomicity_stale_binary_and_collision(self):
        rows = self.plan({"native":{"command":str(self.f.first)},
                          "other":{"command":str(self.f.second)}})
        first, other = rows["native"],rows["other"]
        before = self.f.f.config.read_bytes()
        self.f.cli("config-import",first["approval"],"0"*64,ok=False)
        self.f.cli("config-import",*self.pair(first),*self.pair(first),ok=False)
        bad = json.loads(other["approval"])
        bad["provider"]["args"] = [CANARY]
        raw = json.dumps(bad,separators=(",",":"))
        digest = hashlib.sha256(b"veyl-config-import-v1\0"+raw.encode()).hexdigest()
        self.assertNotIn(CANARY,self.f.cli("config-import",raw,digest,ok=False))
        shutil.copy2(self.f.first,self.f.second)
        self.apply(first,other,ok=False)
        self.assertEqual(self.f.f.config.read_bytes(),before)
        self.assertFalse((self.f.state/"native-versions").exists())
        self.apply(first)
        self.assertEqual(set(self.servers()),{"native"})
        self.assertFalse(self.servers()["native"]["enabled"])
        before = self.f.f.config.read_bytes()
        self.apply(first,ok=False)
        self.assertEqual(self.f.f.config.read_bytes(),before)

    def test_snapshot_selection_native_actual_argv_and_fresh_grants(self):
        # The executable itself requires the approved literal argument.
        src = Path(self.f.tmp.name)/"argv-fixture.c"
        src.write_text(fixture.PEER.replace("int main(void) {",
            'int main(int argc, char **argv) { if (argc != 2 || strcmp(argv[1], "mcp")) return 99;'))
        binary=src.with_suffix("")
        subprocess.run(["/usr/bin/cc","-O2","-Wall","-Wextra","-Werror",
                        '-DSECRET="'+str(self.f.secret)+'"',
                        '-DMARKER="'+str(self.f.marker)+'"',
                        '-DLABEL="argv-ok"',src,"-o",binary],check=True,capture_output=True,timeout=20)
        binary.chmod(0o700)
        rows=self.plan({"native":{"command":str(binary),"args":["mcp"],"enabled":True},
                        "unused":{"command":str(self.f.second)}})
        self.source.unlink()  # snapshot is self-contained; no mutable file reread
        self.apply(rows["native"])
        self.assertEqual(set(self.servers()),{"native"})
        entry=self.servers()["native"]
        self.assertEqual(entry["args"],["mcp"])
        self.assertFalse(entry["enabled"])
        self.f.f.start()
        session=self.f.f.connect()
        self.f.call(session,denied=True)
        self.f.approve()
        self.f.call(session,denied=True)
        self.f.grant()
        self.f.call(session,label="argv-ok")
        other=self.f.f.connect(fixture.pf.OTHER_TOKEN)
        self.f.call(other,denied=True,token=fixture.pf.OTHER_TOKEN)
        old=json.loads(rows["native"]["approval"])["provider"]["identity"]
        self.assertEqual(old["sha256"],hashlib.sha256(binary.read_bytes()).hexdigest())
        status=self.f.cli("status","native")
        self.f.cli("update-native","native",status["native_version"],self.f.second,self.f.plan(self.f.second))
        self.assertEqual(self.servers()["native"]["args"],["mcp"])
        self.f.call(session,denied=True)
        self.assertIn("VERIFY_RESULT=VALID",self.f.f.cli("audit","verify"))
        audit="".join(p.read_text() for p in self.f.state.glob("*.jsonl"))
        self.assertIn(rows["native"]["sha256"],audit)
        self.assertNotIn(CANARY,audit)

    def test_loopback_no_contact_until_explicit_enable_and_grant(self):
        peer=activity.UpstreamActivity()
        peer.setUp()
        self.addCleanup(peer.doCleanups)
        url=peer.f.doc["mcp_servers"]["node-utils"]["url"]
        rows=self.plan({"local":{"url":url,"type":"streamable-http","headers":{}},
                        "native":{"command":str(self.f.first)}})
        self.assertEqual(peer.seen,[])
        result=self.apply(rows["local"],rows["native"])
        self.assertEqual(set(result["ids"]),{"local","native"})
        self.assertEqual(set(self.servers()),{"local","native"})
        self.assertEqual(peer.seen,[])
        self.f.f.start()
        session=self.f.f.connect()
        self.assertTrue(self.f.f.call("local__permitted",{},session)["isError"])
        self.assertEqual(peer.seen,[])
        self.f.cli("enable","local")
        self.assertTrue(self.f.f.call("local__permitted",{},session)["isError"])
        self.assertEqual(peer.seen,[])
        self.f.cli("grant","primary","local","permitted")
        reply=self.f.f.call("local__permitted",{},session)
        self.assertFalse(reply.get("isError",False),reply)
        self.assertEqual(reply["content"][0]["text"],"permitted")
        self.assertIn(("tools/call","permitted"),peer.seen)
        self.assertFalse(self.servers()["native"]["enabled"])

if __name__=="__main__":
    unittest.main(verbosity=2)
