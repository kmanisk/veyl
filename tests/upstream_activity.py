#!/usr/bin/env python3
"""Metadata-safe upstream activity and explicit managed allowlist gates."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import socket
import threading
import time
import unittest

import product_features as pf

CANARY = "PRIVATE_FIXTURE_RESPONSE_NOT_ACTIVITY"
TOOLS = ("permitted", "ungranted_check", "secondary_only", "fail", "slow", "transport")

class UpstreamActivity(unittest.TestCase):
    def setUp(self):
        self.f = f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        self.seen = seen = []

        class Peer(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                method = req["method"]
                name = req.get("params", {}).get("name")
                seen.append((method, name))
                if "id" not in req:
                    self.send_response(202)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                if method == "initialize":
                    result = {"protocolVersion":"2025-11-25","capabilities":{"tools":{}},
                              "serverInfo":{"name":"fixture","version":"1"}}
                elif method == "tools/list":
                    result = {"tools":[{"name":n,"inputSchema":{"type":"object"}} for n in TOOLS]}
                elif method == "tools/call":
                    if name == "slow":
                        time.sleep(2.5)
                    if name == "transport":
                        self.connection.shutdown(socket.SHUT_RDWR)
                        self.connection.close()
                        return
                    result = {"content":[{"type":"text","text":CANARY if name=="fail" else name}],
                              "isError":name=="fail"}
                else:
                    result = {}
                body = json.dumps({"jsonrpc":"2.0","id":req["id"],"result":result}).encode()
                try:
                    self.send_response(200)
                    self.send_header("Content-Type","application/json")
                    self.send_header("Content-Length",str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                except (BrokenPipeError, ConnectionResetError):
                    pass

        peer = ThreadingHTTPServer(("127.0.0.1",0),Peer)
        thread = threading.Thread(target=peer.serve_forever,daemon=True)
        thread.start()
        self.addCleanup(peer.server_close)
        self.addCleanup(thread.join,3)
        self.addCleanup(peer.shutdown)
        f.doc["policy_version"]=4
        f.doc["mcp_servers"]={"node-utils":{"transport":"http","url":f"http://127.0.0.1:{peer.server_port}/mcp"}}
        for c, allowed in zip(f.doc["clients"], (["permitted","fail","slow","transport"],["secondary_only"])):
            c.update(mode="standard",disabled=False,allowed_servers=["node-utils"],
                     allowed_server_tools={"node-utils":allowed})
        f.write_config()

    def connect(self):
        self.f.start()
        self.session = self.f.connect()
        self.other = self.f.connect(pf.OTHER_TOKEN)

    def call(self, name, args=None, other=False):
        return self.f.call(name,args or {},self.other if other else self.session,
                           pf.OTHER_TOKEN if other else pf.TOKEN)

    def names(self, other=False):
        _, result = self.f.rpc("tools/list",self.other if other else self.session,
                               pf.OTHER_TOKEN if other else pf.TOKEN)
        return {t["name"] for t in result["result"]["tools"]}

    def denied(self, name, args=None, other=False):
        before = list(self.seen)
        self.assertTrue(self.call(name,args,other)["isError"],name)
        self.assertEqual(self.seen,before,"denied request reached provider")

    def test_standard_exact_allowlist(self):
        self.connect()
        names = self.names()
        self.assertIn("node-utils__permitted", names)
        self.assertNotIn("node-utils__ungranted_check",names)
        self.assertNotIn("node-utils__secondary_only",names)
        self.assertIn("node-utils__secondary_only",self.names(other=True))
        for name in ("node-utils__ungranted_check","node-utils__secondary_only","ungranted_check"):
            self.denied(name)
        self.denied("mcp_servers_call",{"name":"node-utils__ungranted_check","arguments":{}})
        self.denied("node-utils__permitted",other=True)
        self.assertFalse(self.call("node-utils__permitted")["isError"])
        self.assertFalse(self.call("mcp_servers_call",{"name":"node-utils__permitted","arguments":{}})["isError"])
        self.assertFalse(self.call("node-utils__secondary_only",other=True)["isError"])
        self.f.cli("mcp-servers","revoke","primary","node-utils","permitted")
        self.assertIn("node-utils__permitted",names) # previously advertised
        self.denied("node-utils__permitted")
        self.denied("mcp_servers_call",{"name":"node-utils__permitted","arguments":{}})
        self.assertNotIn("node-utils__permitted",self.names())
        self.assertFalse(self.call("node-utils__secondary_only",other=True)["isError"])

    def test_yolo_explicit_grants(self):
        self.f.cli("mode","yolo","primary","--confirm-native")
        self.connect()
        # Mode approval does not by itself widen explicitly configured static upstream grants.
        self.denied("node-utils__ungranted_check")
        self.assertFalse(self.call("node-utils__permitted")["isError"])
        self.f.cli("mcp-servers", "revoke", "primary", "node-utils", "permitted")
        self.denied("node-utils__permitted")
        self.denied("mcp_servers_call", {"name": "node-utils__permitted", "arguments": {}})
        self.assertNotIn("node-utils__permitted", self.names())

    def test_explicit_server_wide_legacy_policy(self):
        self.f.doc["clients"][0].pop("allowed_server_tools")
        self.f.write_config()
        self.f.cli("mode","yolo","primary","--confirm-native")
        self.connect()
        self.assertIn("node-utils__ungranted_check",self.names())
        self.assertFalse(self.call("node-utils__ungranted_check")["isError"])
        self.denied("node-utils__ungranted_check",other=True)

    def test_metadata_attribution(self):
        self.connect()
        headers = self.f.pair()
        self.assertFalse(self.call("node-utils__permitted")["isError"])
        self.assertTrue(self.call("mcp_servers_call",{"name":"node-utils__fail","arguments":{"path":CANARY}})["isError"])
        self.denied("node-utils__"+CANARY)
        self.assertTrue(self.call("node-utils__slow")["isError"])
        self.assertTrue(self.call("node-utils__transport")["isError"])
        status,_,body=self.f.request(self.f.admin,"GET","/api/dashboard/activity",**headers)
        self.assertEqual(status,200,body)
        value=json.loads(body)
        self.assertNotIn(CANARY,json.dumps(value))
        self.assertEqual(value["active_calls"],0)
        records={row["tool"]:row for row in value["events"]}
        for tool,state,reason in (
            ("node-utils__permitted","success",None),
            ("node-utils__fail","failure","Provider reported an error; inspect its result"),
            ("node-utils__<unverified>","failure","Upstream tool not granted"),
            ("node-utils__slow","timed_out","Upstream call timed out"),
            ("node-utils__transport","failure","Upstream rejected the call or became unavailable"),
        ):
            self.assertEqual(records[tool]["status"],state,records)
            self.assertEqual(records[tool].get("reason"),reason,records)
            self.assertEqual(records[tool]["target_summary"],"Upstream MCP access")
        self.assertIn("VERIFY_RESULT=VALID",self.f.cli("audit","verify"))

if __name__=="__main__":
    unittest.main(verbosity=2)
