#!/usr/bin/env python3
"""Dedicated port selection and repeatable issuer changes without shared ingress."""
import copy
import json
import unittest
import urllib.parse
from pathlib import Path

import dedicated_issuer_migration as d

class IndependentPorts(d.DedicatedMigration):
    def test_repeatable_independent_port_changes(self):
        fk,sock=self.start_fake_tailscale()
        host=d.u.funnel.HOST
        with fk.lock:
            fk.state["TCP"].pop("8443")
            fk.state["Web"].pop(host+":8443")
            fk.initial=copy.deepcopy(fk.state)
        before=fk.snapshot()
        self.run_cli("mode","yolo","--yes")
        p,mcp,admin,_=self.start_bg("up","--root",str(self.workspace),"--tailscale",
            "--public-port","8443","--funnel-socket",str(sock),"--no-ui")
        cfg=self.home/".local/state/veyl/clients.json"
        policy=json.loads(cfg.read_bytes())
        old_state=Path(policy["oauth"]["state_dir"])
        old_cid,tokens=self.authorize(mcp,admin,host+":8443","https://"+host+":8443","yolo")
        sid=self.connect(mcp,host+":8443",tokens["access_token"])
        self.assertEqual(self.tool(mcp,host+":8443",tokens["access_token"],sid,"read_file",{"path":"hello.txt"}),"workspace-hello")
        self.run_cli("serve","change-funnel-port","--public-port","10000","--funnel-socket",str(sock),"--yes",ok=False)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        old_bytes=cfg.read_bytes()
        cmd=("serve","change-funnel-port","--funnel-socket",str(sock),"--public-port")
        self.run_cli(*cmd,"443","--yes",ok=False)
        self.run_cli(*cmd,"8443","--yes",ok=False)
        self.run_cli(*cmd,"10000",ok=False)
        self.assertEqual(cfg.read_bytes(),old_bytes)
        self.assertEqual(fk.snapshot(),before)
        self.run_cli(*cmd,"10000","--yes")
        new=json.loads(cfg.read_bytes())
        self.assertEqual(new["tailscale_serve"]["mcp_https_port"],10000)
        self.assertEqual(new["clients"],policy["clients"])
        self.assertEqual(new["default_mode"],policy["default_mode"])
        self.assertEqual(json.loads((old_state/"oauth-state.json").read_bytes())["payload"]["families"],[])
        self.assertEqual(fk.snapshot(),before)
        # The new registry is not initialized yet: even then, an explicit
        # runtime override must not change the saved issuer or publish a route.
        self.run_cli("serve","--funnel-port","8443","--funnel-socket",str(sock),ok=False)
        self.assertEqual(fk.snapshot(),before)
        self.assertFalse((Path(new["oauth"]["state_dir"])/"oauth-state.json").exists())
        p,mcp,admin,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.assertEqual(self.rpc(mcp,host+":10000",tokens["access_token"],"initialize")[0],401)
        status,_,_=self.proxy_request(mcp,host+":10000","POST","/oauth/token",urllib.parse.urlencode({
            "grant_type":"refresh_token","refresh_token":tokens["refresh_token"],"client_id":old_cid,
            "resource":"https://"+host+":10000/mcp"}),{"Content-Type":"application/x-www-form-urlencoded"})
        self.assertGreaterEqual(status,400)
        cid2,tokens2=self.authorize(mcp,admin,host+":10000","https://"+host+":10000","yolo")
        self.assertNotEqual(cid2,old_cid)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        self.run_cli(*cmd,"8443","--yes")
        p,mcp,admin,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.assertEqual(self.rpc(mcp,host+":8443",tokens["access_token"],"initialize")[0],401)
        self.assertEqual(self.rpc(mcp,host+":8443",tokens2["access_token"],"initialize")[0],401)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        self.run_cli(*cmd,"10000","--yes")
        third=json.loads(cfg.read_bytes())
        self.assertNotEqual(third["oauth"]["state_dir"],new["oauth"]["state_dir"])
        p,mcp,admin,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.assertEqual(self.rpc(mcp,host+":10000",tokens2["access_token"],"initialize")[0],401)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        self.assertEqual(fk.snapshot(),before)
        self.assertEqual(len(list(cfg.parent.glob("clients.pre-port-*.json"))),3)
    def test_exclusive_443(self):
        fk,sock=self.start_fake_tailscale()
        host=d.u.funnel.HOST
        before=fk.snapshot()
        result=self.run_cli("up","--root",str(self.workspace),"--tailscale","--public-port","443",
            "--funnel-socket",str(sock),"--no-ui",ok=False)
        self.assertIn("unoccupied dedicated Funnel port",result.stderr)
        self.assertEqual(fk.snapshot(),before)
        self.assertEqual(fk.posts,0)
        with fk.lock:
            fk.state["TCP"].pop("443")
            fk.state["Web"].pop(host+":443")
            fk.state["AllowFunnel"].pop(host+":443")
        before=fk.snapshot()
        p,mcp,admin,_=self.start_bg("up","--root",str(self.workspace),"--tailscale","--public-port","443",
            "--funnel-socket",str(sock),"--no-ui")
        live=fk.snapshot()
        self.assertEqual(live["TCP"],before["TCP"])
        self.assertEqual(live["Web"],before["Web"])
        own=set(live["Foreground"])-set(before["Foreground"])
        self.assertEqual(len(own),1)
        self.assertEqual(live["Foreground"][own.pop()]["Web"][host+":443"]["Handlers"]["/"]["Proxy"],"http://"+mcp)
        status,_,raw=self.proxy_request(mcp,host,"GET","/.well-known/oauth-authorization-server")
        self.assertEqual(status,200,raw)
        self.assertEqual(json.loads(raw)["issuer"],"https://"+host)
        p.kill()
        p.wait(timeout=8)
        import time
        deadline=time.monotonic()+5
        while fk.snapshot()!=before:
            self.assertLess(time.monotonic(),deadline)
            time.sleep(.025)
        p,mcp,admin,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        self.assertEqual(fk.snapshot(),before)
        cmd=("serve","change-funnel-port","--funnel-socket",str(sock),"--public-port")
        self.run_cli(*cmd,"10000","--yes")
        p,mcp,admin,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.assertEqual(self.proxy_request(mcp,host+":10000","GET","/.well-known/oauth-authorization-server")[0],200)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        self.run_cli(*cmd,"443","--yes")
        p,mcp,admin,_=self.start_bg("serve","--funnel-socket",str(sock))
        status,_,raw=self.proxy_request(mcp,host,"GET","/.well-known/oauth-authorization-server")
        self.assertEqual(status,200,raw)
        self.assertEqual(json.loads(raw)["issuer"],"https://"+host)
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        # Boot on 10000 so issuer registry exists, seed retired Veyl-only :443 tombstones (no BridgeDev /),
        # and verify change-funnel-port --public-port 443 cleans only Veyl tombstones.
        self.run_cli("serve","change-funnel-port","--public-port","10000","--funnel-socket",str(sock),"--yes")
        p_init,_,_,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.run_cli("down")
        self.assertEqual(p_init.wait(timeout=8),0)
        orig_handler = fk.RequestHandlerClass
        class CleanServeHandler(orig_handler):
            def do_POST(h):
                s = h.server
                if h.path == d.u.funnel.API and getattr(s, "allow_serve_clear", False):
                    data = json.loads(h.rfile.read(int(h.headers["Content-Length"])))
                    with s.lock:
                        s.posts += 1
                        if h.headers.get("If-Match") != f'"{s.revision}"':
                            h.send_json(412, {})
                            return
                        s.state = data
                        s.revision += 1
                        h.send_json(200, {})
                    return
                super().do_POST()
        fk.RequestHandlerClass = CleanServeHandler
        fk.allow_serve_clear = True
        with fk.lock:
            fk.state["TCP"]["443"]={"HTTPS":True}
            fk.state["Web"][host+":443"]={"Handlers":{
                "/veyl/":{"Text":"Veyl public MCP disabled"},
                "/veyl-oauth/":{"Text":"Veyl OAuth MCP disabled"},
                "/veyl-oauth/.well-known/veyl-serve":{"Text":"Veyl shared OAuth route " + "a"*32},
                "/.well-known/oauth-protected-resource/veyl-oauth/mcp":{"Text":"Veyl OAuth MCP disabled"},
                "/.well-known/oauth-authorization-server/veyl-oauth":{"Text":"Veyl OAuth MCP disabled"},
            }}
            fk.state["AllowFunnel"][host+":443"]=True
        self.run_cli("serve","change-funnel-port","--public-port","443","--funnel-socket",str(sock),"--yes")
        fk.allow_serve_clear = False
        fk.RequestHandlerClass = orig_handler
        self.assertNotIn(host+":443",fk.snapshot()["Web"])
        # Verify BridgeDev `/` is still refused and never touched!
        p_tomb,_,_,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.run_cli("down")
        self.assertEqual(p_tomb.wait(timeout=8),0)
        self.run_cli("serve","change-funnel-port","--public-port","10000","--funnel-socket",str(sock),"--yes")
        p_init2,_,_,_=self.start_bg("serve","--funnel-socket",str(sock))
        self.run_cli("down")
        self.assertEqual(p_init2.wait(timeout=8),0)
        with fk.lock:
            fk.state["TCP"]["443"]={"HTTPS":True}
            fk.state["Web"][host+":443"]={"Handlers":{"/":{"Proxy":"http://127.0.0.1:3000"}}}
            fk.state["AllowFunnel"][host+":443"]=True
        self.run_cli("serve","change-funnel-port","--public-port","443","--funnel-socket",str(sock),"--yes",ok=False)
        self.assertEqual(fk.snapshot()["Web"][host+":443"]["Handlers"]["/"],{"Proxy":"http://127.0.0.1:3000"})
        with fk.lock:
            fk.state["TCP"].pop("443", None)
            fk.state["Web"].pop(host+":443", None)
            fk.state["AllowFunnel"].pop(host+":443", None)
        self.assertEqual(fk.snapshot(),before)

if __name__=="__main__":
    suite=unittest.TestSuite(IndependentPorts(n) for n in ("test_repeatable_independent_port_changes","test_exclusive_443"))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
