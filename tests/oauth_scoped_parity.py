#!/usr/bin/env python3
"""Disposable explicit OAuth YOLO upstream and TimeShift scope contract."""
import json
import os
from pathlib import Path
import unittest
from global_authorization import GlobalAuthorization
from upstream_workspace import PEER

class ScopedParity(GlobalAuthorization):
    def restart(self, env=None, serve=False):
        if not hasattr(self,"scope"):
            self.scope=self.workspace/"project"
            self.scope.mkdir(mode=0o700)
            self.sample=self.scope/"sample.txt"
            self.sample.write_text("original")
            self.outside=self.tmp/"outside.txt"
            self.outside.write_text("outside")
            (self.scope/".hidden").write_text("hidden")
            (self.scope/"escape").symlink_to(self.outside)
            doc=self.document()
            bundles=self.root/"upstream-bundles"
            bundles.mkdir(mode=0o700)
            doc["mcp_servers"]={}
            for name in ("rea","rust-anything"):
                bundle=bundles/name
                bundle.mkdir(mode=0o700)
                p=bundle/"server.py"
                p.write_text(PEER)
                p.chmod(0o600)
                doc["mcp_servers"][name]={"transport":"stdio","command":"/usr/bin/python3","args":["/upstream/bundle/server.py"],"runtime_bundle":True}
            self.cfg.write_text(json.dumps(doc))
            for name in ("rea","rust-anything"):
                self.run_cli("mcp-servers","oauth-workspace-folder",name,str(self.scope))
            self.run_cli("mcp-servers","oauth-timeshift","16")
            before=self.cfg.read_bytes()
            self.run_cli("mcp-servers","oauth-workspace-folder","rea",str(self.root),ok=False)
            self.assertEqual(self.cfg.read_bytes(),before)
        super().restart(env,serve)
    def test_scoped_tools_and_isolation(self):
        self.prep(initial_mode="yolo",workspace_jobs=True)
        cid,t=self.pair("scoped-fixture")
        other,ot=self.pair("second-fixture")
        access=t["access_token"]; sid=self.session(access)
        other_access=ot["access_token"]; other_sid=self.session(other_access)
        def call(name,args,ok=True,token=access,session=sid):
            r=self.call(token,session,name,args)
            self.assertEqual(not r.get("isError",False),ok,r)
            return json.loads(r["content"][0]["text"]) if ok else r
        result=call("rea__inspect_python_pyc",{"path":str(self.sample),"outside":str(self.outside)})
        self.assertEqual(result["content"],"original")
        self.assertEqual(result["path"],"/workspace/sample.txt")
        self.assertTrue(result["readonly"])
        self.assertFalse(result["outside_visible"])
        result=call("rust-anything__analyze",{"root":str(self.scope)})
        self.assertEqual(result["files"],["sample.txt"])
        self.assertTrue(result["readonly"])
        for path in (str(self.outside),".hidden","escape","../outside.txt"):
            call("rea__inspect_python_pyc",{"path":path},ok=False)
        self.assertEqual(self.sample.read_text(),"original")
        f=self.workspace/"edit.txt"
        f.write_text("first")
        path=str(f)
        call("edit_file",{"path":path,"target":"first","replacement":"second"})
        self.assertEqual(f.read_text(),"second")
        history=call("rewind",{"path":path,"action":"list"})
        self.assertEqual(len(history["checkpoints"]),1)
        cp=history["checkpoints"][0]["checkpoint"]
        self.assertEqual(call("rewind",{"path":path,"action":"list"},token=other_access,session=other_sid)["checkpoints"],[])
        call("rewind_restore",{"path":path,"checkpoint":cp,"confirm":True},ok=False,token=other_access,session=other_sid)
        call("rewind_restore",{"path":path,"checkpoint":cp,"confirm":False},ok=False)
        self.assertEqual(f.read_text(),"second")
        call("rewind_restore",{"path":path,"checkpoint":cp,"confirm":True})
        self.assertEqual(f.read_text(),"first")
        call("rewind",{"path":str(self.outside),"action":"list"},ok=False)
        self.run_cli("mcp-servers","oauth-timeshift","off",ok=False)
        self.run_cli("mcp-servers","oauth-unworkspace","rea",ok=False)
        self.choose("standard")
        call("rewind",{"path":path,"action":"list"},ok=False)
        call("rea__inspect_python_pyc",{"path":str(self.sample)},ok=False)
        self.choose("yolo")
        self.assertEqual(len(call("rewind",{"path":path,"action":"list"})["checkpoints"]),2)
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8),0)
        before=self.cfg.read_bytes()
        self.run_cli("mcp-servers","oauth-timeshift","off",ok=False)
        self.run_cli("mcp-servers","oauth-unworkspace","rea",ok=False)
        self.assertEqual(self.cfg.read_bytes(),before)
        self.restart(serve=True)
        fresh=self.refresh(cid,t["refresh_token"])["access_token"]
        new_sid=self.session(fresh)
        self.assertEqual(len(call("rewind",{"path":path,"action":"list"},token=fresh,session=new_sid)["checkpoints"]),2)
        self.assertEqual(call("rea__inspect_python_pyc",{"path":str(self.sample)},token=fresh,session=new_sid)["content"],"original")
        self.run_cli("audit","verify","--config",str(self.cfg))
        print("OAUTH_SCOPED_PARITY_PASS",flush=True)

if __name__=="__main__":
    suite=unittest.TestSuite([ScopedParity("test_scoped_tools_and_isolation")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
