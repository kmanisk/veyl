#!/usr/bin/env python3
"""Disposable HTTPS authorization-code/PKCE and refresh peer."""
import base64
import hashlib
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import select
import socket
import ssl
import subprocess
import threading
import time
import unittest
from urllib.parse import parse_qs, urlencode, urlsplit
import product_features as pf


class OAuthScopes(pf.ProductFeatures):
    def test_scope_upgrade_rotation_and_isolation(self):
        ca, leaf, key, csr = (self.base / name for name in ("ca.pem", "leaf.pem", "leaf.key", "leaf.csr"))
        extensions = self.base / "extensions"
        extensions.write_text("subjectAltName=DNS:veyl.fixture\nextendedKeyUsage=serverAuth\n")
        def openssl(*args):
            subprocess.run(["openssl", *args], check=True, timeout=8,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd=self.base)
        openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-subj", "/CN=Fixture CA",
                "-keyout", "ca.key", "-out", ca)
        openssl("req", "-new", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=veyl.fixture",
                "-keyout", key, "-out", csr)
        openssl("x509", "-req", "-in", csr, "-CA", ca, "-CAkey", "ca.key", "-CAcreateserial",
                "-days", "1", "-extfile", extensions, "-out", leaf)
        grants, tokens, refreshes, seen, exchanges, dispatched = {}, {}, {}, [], [], []
        mode = ["ok"]
        class Peer(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass
            def reply(self, status, obj=None):
                body = b"" if obj is None else json.dumps(obj).encode()
                self.send_response(status)
                self.send_header("Content-Length", str(len(body)))
                if obj is not None:
                    self.send_header("Content-Type", "application/json")
                self.end_headers()
                self.wfile.write(body)
            def do_POST(self):
                body = self.rfile.read(int(self.headers["Content-Length"]))
                if self.path == "/token":
                    form = {k:v[0] for k,v in parse_qs(body.decode()).items()}
                    exchanges.append(form["grant_type"])
                    if self.headers.get("Authorization") or form.get("client_id") != "registered" or form.get("resource") != resource:
                        return self.reply(400, {"error":"invalid_request"})
                    if form["grant_type"] == "authorization_code":
                        grant = grants.pop(form.get("code"), None)
                        if grant is None or form.get("redirect_uri") != redirect:
                            return self.reply(400, {"error":"invalid_grant"})
                        scope, challenge = grant
                        proof = base64.urlsafe_b64encode(hashlib.sha256(form.get("code_verifier","").encode()).digest()).decode().rstrip("=")
                        if challenge != proof:
                            return self.reply(400, {"error":"invalid_grant"})
                    elif form["grant_type"] == "refresh_token":
                        scope = form.get("scope")
                        if form.get("refresh_token") not in refreshes:
                            return self.reply(400, {"error":"invalid_grant"})
                    else:
                        return self.reply(400, {"error":"invalid_request"})
                    if mode[0] == "error":
                        return self.reply(400, {"error":"invalid_grant"})
                    if mode[0] == "downgrade":
                        scope = "read"
                    access = f"SYNTHETIC_ACCESS_{len(tokens)}"
                    refresh = f"SYNTHETIC_REFRESH_{len(refreshes)}"
                    tokens[access] = scope
                    refreshes[refresh] = scope
                    return self.reply(200, {"token_type":"Bearer","access_token":access,"refresh_token":refresh + ("\n" if mode[0] == "malformed_refresh" else ""),
                                           "scope":scope,"expires_in":3600})
                if self.path != "/mcp":
                    return self.reply(404)
                seen.append(self.headers.get("Authorization",""))
                if seen[-1].removeprefix("Bearer ") not in tokens:
                    return self.reply(401)
                req = json.loads(body)
                method = req["method"]
                if method == "tools/call":
                    dispatched.append(req["params"]["name"])
                if method == "notifications/initialized":
                    return self.reply(202)
                value = {
                    "initialize":{"protocolVersion":"2025-11-25","capabilities":{"tools":{}},
                                  "serverInfo":{"name":"OAuth fixture","version":"1"}},
                    "tools/list":{"tools":[{"name":"hello","inputSchema":{"type":"object"}}]},
                    "tools/call":{"content":[{"type":"text","text":"verified"}]},
                }[method]
                return self.reply(200, {"jsonrpc":"2.0","id":req["id"],"result":value})
        server = ThreadingHTTPServer(("127.0.0.1", 0), Peer)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(leaf,key)
        server.socket = context.wrap_socket(server.socket,server_side=True)
        self.addCleanup(server.server_close)
        worker = threading.Thread(target=server.serve_forever,daemon=True)
        worker.start()
        self.addCleanup(worker.join, 3)
        self.addCleanup(server.shutdown)
        issuer = f"https://veyl.fixture:{server.server_port}"
        resource = issuer + "/mcp"
        with socket.socket() as port:
            port.bind(("127.0.0.1",0))
            redirect = f"http://127.0.0.1:{port.getsockname()[1]}/oauth/callback"
        cert = self.base / ".mcp-upstream-oauth.ca.pem"
        cert.write_bytes(ca.read_bytes())
        cert.chmod(0o600)
        self.doc["mcp_servers"] = {"oauth":{"transport":"http","url":resource,
            "connect_ip":"127.0.0.1","private_ca":True,
            "oauth":{"issuer":issuer,"authorization_endpoint":issuer+"/authorize",
            "token_endpoint":issuer+"/token","token_connect_ip":"127.0.0.1",
            "client_id":"registered","redirect_uri":redirect,"required_scopes":["read"]}}}
        for client in self.doc["clients"]:
            client["allowed_servers"] = ["oauth"]
            client["allowed_server_tools"] = {"oauth":["hello"]}
        # Preserve exact per-tool grants for the secondary client; exercise the
        # compatibility alias resolver only with an explicitly server-wide grant.
        del self.doc["clients"][0]["allowed_server_tools"]
        self.write_config()
        def invoke(op):
            return [pf.BIN,"mcp-servers",op,"oauth","primary","--config",self.config]
        def signin(expected, cancel=False, bad_state=False, bad_issuer=False, bad_pkce=False):
            proc = subprocess.Popen(invoke("oauth-signin"), stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                    text=True, env=dict(os.environ,HOME=str(self.base)))
            try:
                self.assertTrue(select.select([proc.stdout],[],[],8)[0],"authorization URL not emitted")
                line=proc.stdout.readline().strip()
                self.assertTrue(line.startswith("AUTHORIZATION_URL="),line)
                query={k:v[0] for k,v in parse_qs(urlsplit(line.split("=",1)[1]).query).items()}
                self.assertEqual(query["redirect_uri"],redirect)
                self.assertEqual(query["code_challenge_method"],"S256")
                self.assertEqual(set(query["scope"].split()),set(expected))
                code="fixture-code-"+str(time.monotonic_ns())
                grants[code]=(query["scope"], "wrong" if bad_pkce else query["code_challenge"])
                def cb(state, iss, **fields):
                    u=urlsplit(redirect)
                    conn=http.client.HTTPConnection(u.hostname,u.port,timeout=4)
                    try:
                        conn.request("GET",u.path+"?"+urlencode(dict(fields,state=state,iss=iss)))
                        r=conn.getresponse()
                        r.read()
                        return r.status
                    finally:
                        conn.close()
                if bad_state:
                    self.assertEqual(cb("wrong",issuer,code=code),400)
                    self.assertIsNone(proc.poll())
                if bad_issuer:
                    self.assertEqual(cb(query["state"],issuer+"/wrong",code=code),400)
                    self.assertIsNone(proc.poll())
                self.assertEqual(cb(query["state"],issuer,**({"error":"access_denied"} if cancel else {"code":code})),
                                 400 if cancel else 200)
                out,err=proc.communicate(timeout=12)
                return proc.returncode,out,err
            finally:
                self.stop(proc)
                proc.stdout.close()
                proc.stderr.close()
        def call(session, token=pf.TOKEN):
            return self.call("oauth__hello",{},session,token)
        def alias(session, token=pf.TOKEN):
            return self.call("mcp_servers_call",{"name":"hello","arguments":{}},session,token)
        def insufficient(result):
            self.assertTrue(result["isError"],result)
            self.assertEqual(json.loads(result["content"][0]["text"]),{
                "code":"SCOPE_REAUTHORIZATION_REQUIRED",
                "message":"Upstream OAuth credentials are missing, expired or insufficient. Complete local operator reauthorization.",
            })
        gateway=self.start()
        session=self.connect()
        insufficient(call(session))
        insufficient(alias(session))
        self.assertEqual(seen,[])
        self.assertEqual(dispatched,[])
        result=signin(["read"],bad_state=True,bad_issuer=True)
        self.assertEqual(result[0],0,result)
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        self.assertEqual(alias(session)["content"][0]["text"],"verified")
        path,=self.base.glob(".mcp-upstream-oauth.oauth-*")
        def credential_state():
            data=path.read_bytes()
            st=path.stat()
            return (data,st.st_dev,st.st_ino,st.st_uid,st.st_gid,st.st_mode,st.st_size,st.st_mtime_ns,st.st_ctime_ns)
        old=credential_state()
        self.assertEqual(path.stat().st_mode & 0o777,0o600)
        count=len(seen)
        other=self.connect(pf.OTHER_TOKEN)
        insufficient(call(other,pf.OTHER_TOKEN))
        self.assertEqual(alias(other,pf.OTHER_TOKEN),{
            "isError":True,"content":[{"type":"text","text":"Use a granted namespaced upstream tool"}],
        })
        self.assertEqual(len(seen),count)
        result=signin(["read"],cancel=True,bad_state=True,bad_issuer=True)
        self.assertNotEqual(result[0],0,result)
        self.assertEqual(credential_state(),old)
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        result=signin(["read"],bad_pkce=True)
        self.assertNotEqual(result[0],0,result)
        self.assertEqual(credential_state(),old)
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        mode[0]="error"
        self.assertNotEqual(subprocess.run(invoke("oauth-refresh"),capture_output=True,timeout=10).returncode,0)
        self.assertEqual(credential_state(),old)
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        mode[0]="malformed_refresh"
        self.assertNotEqual(subprocess.run(invoke("oauth-refresh"),capture_output=True,timeout=10).returncode,0)
        self.assertEqual(credential_state(),old)
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        mode[0]="ok"
        self.assertEqual(subprocess.run(invoke("oauth-refresh"),capture_output=True,timeout=10).returncode,0)
        self.assertNotEqual(credential_state()[0],old[0])
        self.assertNotEqual(credential_state()[2],old[2])
        self.assertEqual(path.stat().st_mode & 0o777,0o600)
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        old=credential_state()
        self.stop(gateway)
        self.doc["mcp_servers"]["oauth"]["oauth"]["required_scopes"]=["read","write"]
        self.write_config()
        gateway=self.start()
        session=self.connect()
        count=len(seen)
        insufficient(call(session))
        insufficient(alias(session))
        self.assertEqual(len(seen),count)
        mode[0]="downgrade"
        result=signin(["read","write"])
        self.assertNotEqual(result[0],0,result)
        self.assertEqual(credential_state(),old)
        insufficient(call(session))
        mode[0]="ok"
        result=signin(["read","write"])
        self.assertEqual(result[0],0,result)
        self.assertEqual(json.loads(path.read_text())["scopes"],["read","write"])
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        self.stop(gateway)
        gateway=self.start()
        session=self.connect()
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        self.assertEqual(alias(session)["content"][0]["text"],"verified")
        # A second server without credentials could implement the same alias.
        # Do not fall back to the already discovered server or dispatch a call.
        self.stop(gateway)
        self.doc["mcp_servers"]["zother"]=self.doc["mcp_servers"]["oauth"]
        self.doc["clients"][0]["allowed_servers"].append("zother")
        self.write_config()
        self.start()
        session=self.connect()
        count=len(dispatched)
        insufficient(alias(session))
        self.assertEqual(len(dispatched),count)
        self.assertEqual(call(session)["content"][0]["text"],"verified")
        self.assertNotIn("SYNTHETIC_ACCESS_",self.audit.read_text())
        self.assertNotIn("SYNTHETIC_REFRESH_",self.audit.read_text())


if __name__ == "__main__":
    suite=unittest.TestSuite([OAuthScopes("test_scope_upgrade_rotation_and_isolation")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
