#!/usr/bin/env python3
"""Offline shared-to-dedicated migration: real OAuth, job/goal ownership,
foreign route denial and recovery on both policy publication sides."""
import copy
import json
import re
import socket
import time
import unittest
import urllib.parse
from pathlib import Path

import shared_oauth as shared
import unified_lifecycle_e2e as u

class DedicatedMigration(shared.SharedOAuth):
    def authorize(self, mcp, admin, authority, issuer, mode):
        resource=issuer+"/mcp"
        callback="https://client.example/cb"
        def req(method,path,body=None,headers=None):
            return self.proxy_request(mcp,authority,method,path,body,headers)
        status,_,body=req("POST","/oauth/register",json.dumps({
            "client_name":"Migration fixture","redirect_uris":[callback],
            "token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"],
            "response_types":["code"],"scope":"mcp"}),{"Content-Type":"application/json"})
        self.assertEqual(status,201,body)
        cid=json.loads(body)["client_id"]
        verifier="dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
        query=urllib.parse.urlencode({"client_id":cid,"redirect_uri":callback,"resource":resource,
            "scope":"mcp","code_challenge":u.pkce_s256(verifier),"code_challenge_method":"S256",
            "response_type":"code"})
        status,_,body=req("GET","/oauth/authorize?"+query)
        self.assertEqual(status,200,body)
        handle=re.search(r'id="request">([^<]+)<',body.decode()).group(1)
        cookie,csrf=self.pair_dashboard(admin)
        status,info=self.dashboard_oauth(admin,cookie,csrf,{"action":"inspect","request":handle})
        self.assertEqual(status,200,info)
        self.assertEqual(info["mode"],mode)
        status,result=self.dashboard_oauth(admin,cookie,csrf,{"action":"approve","request":handle,
            "confirm":True,"client_id":cid,"redirect_uri":callback,"resource":resource,
            "local_client":info["local_client"],"mode":mode,"scope_fingerprint":info["scope_fingerprint"]})
        self.assertEqual(status,200,result)
        status,headers,_=req("GET","/oauth/authorize?request="+urllib.parse.quote(handle))
        self.assertEqual(status,303)
        code=urllib.parse.parse_qs(urllib.parse.urlparse(next(v for k,v in headers.items() if k.lower()=="location")).query)["code"][0]
        status,_,body=req("POST","/oauth/token",urllib.parse.urlencode({
            "grant_type":"authorization_code","code":code,"client_id":cid,"redirect_uri":callback,
            "resource":resource,"code_verifier":verifier}),{"Content-Type":"application/x-www-form-urlencoded"})
        self.assertEqual(status,200,body)
        return cid,json.loads(body)

    def connect(self,mcp,authority,token):
        status,sid,body=self.rpc(mcp,authority,token,"initialize",{
            "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"migration","version":"1"}})
        self.assertEqual(status,200,body)
        self.assertIsNotNone(sid)
        self.rpc(mcp,authority,token,"notifications/initialized",session=sid)
        return sid

    def tool(self,mcp,authority,token,sid,name,args,ok=True):
        status,_,body=self.rpc(mcp,authority,token,"tools/call",{"name":name,"arguments":args},session=sid)
        self.assertEqual(status,200,body)
        result=body["result"]
        self.assertEqual(result["isError"],not ok,result)
        return result["content"][0]["text"]

    def test_active_issuer_migration(self):
        self.exercise(10000)

    def test_preferred_8443_migration(self):
        self.exercise(8443)

    def exercise(self, port):
        fk,sock=self.start_fake_tailscale()
        fk.allow_shared=True
        blocked = 8443 if port == 10000 else 10000
        if port == 8443:
            with fk.lock:
                fk.state["TCP"]["10000"]=fk.state["TCP"].pop("8443")
                fk.state["Web"][u.funnel.HOST+":10000"]=fk.state["Web"].pop(u.funnel.HOST+":8443")
                fk.initial=copy.deepcopy(fk.state)
        before=fk.snapshot()
        host=u.funnel.HOST
        self.run_cli("mode","yolo","--yes")
        listen="127.0.0.1:"+str(shared.reserved_free_port())
        p,mcp,admin,_=self.start_bg("up","--root",str(self.workspace),"--tailscale","--funnel-port","443",
            "--funnel-socket",str(sock),"--listen",listen,"--no-ui")
        old_cid,old_tokens=self.authorize(mcp,admin,host,"https://"+host+"/veyl-oauth","yolo")
        old_access=old_tokens["access_token"]
        sid=self.connect(mcp,host,old_access)
        goal=json.loads(self.tool(mcp,host,old_access,sid,"goal_create",{
            "description":"Preserve original owner","acceptance_criteria":[{"description":"Observe old job"}],
            "request_id":"old-goal"}))
        job=json.loads(self.tool(mcp,host,old_access,sid,"exec_command",{
            "command":"printf old-owner","timeout_seconds":5,"request_id":"old-job"}))
        self.assertEqual(job["exit_code"],0,job)
        self.assertEqual(job["stdout"],"old-owner")
        goal=json.loads(self.tool(mcp,host,old_access,sid,"goal_update",{
            "goal_id":goal["id"],"revision":goal["revision"],"jobs":[job["job_id"]]}))
        cmd=("serve","migrate-dedicated-oauth","--funnel-port",str(port),"--funnel-socket",str(sock))
        self.run_cli(*cmd,"--yes",ok=False)
        active=json.loads(self.tool(mcp,host,old_access,sid,"task_run",{
            "command":"sleep 4; printf finished","wait_seconds":0,
            "timeout_seconds":12,"request_id":"active-job"}))
        self.run_cli("down")
        self.assertEqual(p.wait(timeout=8),0)
        root=self.home/".local/state/veyl"
        cfg=root/"clients.json"
        old_bytes=cfg.read_bytes()
        old_policy=json.loads(old_bytes)
        old_registry=Path(old_policy["oauth"]["state_dir"])/"oauth-state.json"
        original=json.loads(old_registry.read_bytes())["payload"]
        self.assertGreater(len(original["families"]),0)
        goal_path=root/".clients.json.goals/goals.json"
        goal_bytes=goal_path.read_bytes()
        receipt=Path(old_policy["job_state_dir"])/job["job_id"]/"receipt.json"
        receipt_bytes=receipt.read_bytes()
        active_receipt=Path(old_policy["job_state_dir"])/active["job_id"]/"receipt.json"
        refused=self.run_cli(*cmd,"--yes",ok=False)
        self.assertIn("active or uncertain jobs",refused.stderr)
        self.assertEqual(cfg.read_bytes(),old_bytes)
        self.assertFalse((root/f"clients.pre-dedicated-{port}.json").exists())
        deadline=time.monotonic()+10
        while json.loads(active_receipt.read_bytes())["state"] in ("starting","running"):
            self.assertLess(time.monotonic(),deadline)
            time.sleep(.05)
        final_active=json.loads(active_receipt.read_bytes())
        self.assertEqual(final_active["exit_code"],0,final_active)
        active_bytes=active_receipt.read_bytes()
        self.run_cli(*cmd,ok=False)
        self.assertEqual(cfg.read_bytes(),old_bytes)
        # The other dedicated port is occupied by unrelated fixture config.
        self.run_cli("serve","migrate-dedicated-oauth","--funnel-port",str(blocked),
            "--funnel-socket",str(sock),"--yes",ok=False)
        self.assertEqual(cfg.read_bytes(),old_bytes)
        disabled_before=fk.snapshot()
        # Foreign route must fail closed, and retry with restored owned
        # tombstones must recover without discarding authorization history.
        with fk.lock:
            fk.state["Web"][host+":443"]["Handlers"][shared.SHARED_PATHS[0]]={"Text":"foreign"}
        foreign=fk.snapshot()
        self.run_cli(*cmd,"--yes",ok=False)
        self.assertEqual(fk.snapshot(),foreign)
        self.assertEqual(cfg.read_bytes(),old_bytes)
        marker=root/".clients.json.policy-pending"
        self.assertEqual(marker.read_text(),f"@dedicated-oauth-{port}")
        self.run_cli("serve","--local",ok=False)
        with fk.lock:
            fk.state=copy.deepcopy(disabled_before)
        self.run_cli(*cmd,"--yes")
        new_bytes=cfg.read_bytes()
        expected=copy.deepcopy(old_policy)
        expected["tailscale_serve"]["mcp_https_port"]=port
        expected["oauth"]["state_dir"]=str(root/f"oauth-dedicated-{port}")
        self.assertEqual(json.loads(new_bytes),expected)
        self.assertEqual((root/f"clients.pre-dedicated-{port}.json").read_bytes(),old_bytes)
        self.assertFalse(marker.exists())
        retired=json.loads(old_registry.read_bytes())["payload"]
        self.assertEqual(retired["registry"],original["registry"])
        self.assertEqual(retired["families"],[])
        self.assertEqual(retired["audit"][:-1],original["audit"])
        self.assertEqual(retired["audit"][-1]["operation"],"revoke")
        self.assertEqual(goal_path.read_bytes(),goal_bytes)
        self.assertEqual(receipt.read_bytes(),receipt_bytes)
        self.assert_routes_disabled(fk)
        # Simulate both interruption states using only synthetic test state.
        for phase in ("before","after"):
            with self.subTest(phase=phase):
                cfg.write_bytes(old_bytes if phase=="before" else new_bytes)
                marker.write_text(f"@dedicated-oauth-{port}"); marker.chmod(0o600)
                self.run_cli("serve","--local",ok=False)
                self.run_cli(*cmd,"--yes")
                self.assertEqual(cfg.read_bytes(),new_bytes)
                self.assertFalse(marker.exists())
                self.assertEqual(json.loads(old_registry.read_bytes())["payload"]["families"],[])
        self.assertEqual(goal_path.read_bytes(),goal_bytes)
        self.assertEqual(receipt.read_bytes(),receipt_bytes)
        # FakeDaemon's shared-only CAS mode must be disabled now; real
        # tailscaled supports both independent route types.
        fk.allow_shared=False
        p2,mcp2,admin2,_=self.start_bg("serve","--funnel-socket",str(sock))
        authority=host+":"+str(port)
        self.assertEqual(self.rpc(mcp2,authority,old_access,"initialize")[0],401)
        status,_,_=self.proxy_request(mcp2,authority,"POST","/oauth/token",urllib.parse.urlencode({
            "grant_type":"refresh_token","refresh_token":old_tokens["refresh_token"],
            "client_id":old_cid,"resource":"https://"+authority+"/mcp"}),
            {"Content-Type":"application/x-www-form-urlencoded"})
        self.assertGreaterEqual(status,400)
        new_cid,new_tokens=self.authorize(mcp2,admin2,authority,"https://"+authority,"yolo")
        self.assertNotEqual(new_cid,old_cid)
        token=new_tokens["access_token"]
        new_sid=self.connect(mcp2,authority,token)
        self.assertEqual(self.tool(mcp2,authority,token,new_sid,"read_file",{"path":"hello.txt"}),"workspace-hello")
        self.tool(mcp2,authority,token,new_sid,"goal_get",{"goal_id":goal["id"]},ok=False)
        self.tool(mcp2,authority,token,new_sid,"job_status",{"job_id":job["job_id"]},ok=False)
        local=json.loads(self.run_cli("goal","get",goal["id"],"--config",str(cfg)).stdout)
        self.assertEqual(local["id"],goal["id"])
        self.assertEqual(local["revision"],goal["revision"])
        self.assertEqual(receipt.read_bytes(),receipt_bytes)
        self.assertEqual(active_receipt.read_bytes(),active_bytes)
        self.run_cli("down")
        self.assertEqual(p2.wait(timeout=8),0)
        after=fk.snapshot()
        for path in shared.SHARED_PATHS:
            after["Web"][host+":443"]["Handlers"].pop(path,None)
        self.assertEqual(after,before)

if __name__=="__main__":
    suite=unittest.TestSuite(DedicatedMigration(name) for name in ("test_active_issuer_migration","test_preferred_8443_migration"))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
