#!/usr/bin/env python3
"""Reviewed package lock lifecycle with actual npm pack / uv offline resolution."""
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import unittest
import product_features as pf
from marketplace_install import make_tgz, make_whl

NODE = '''import {createInterface} from "node:readline";
import {value} from "mini-dep";
import {existsSync} from "node:fs";
if (existsSync(PRIVATE_PATH)) process.exit(91);
for await(const line of createInterface({input:process.stdin})){
 const q=JSON.parse(line);if(q.id===undefined)continue;
 const result=q.method==="initialize"?{protocolVersion:"2025-11-25",capabilities:{tools:{}},serverInfo:{name:"fixture",version:"1"}}:q.method==="tools/list"?{tools:[{name:"echo",inputSchema:{type:"object"}}]}:{content:[{type:"text",text:value+"-VERSION"}]};
 console.log(JSON.stringify({jsonrpc:"2.0",id:q.id,result}));
}
'''
PY = '''import json,sys,os,socket
from mini_dep import value
def main():
    assert not os.path.exists(PRIVATE_PATH)
    try:
        socket.socket()
        raise AssertionError("network allowed")
    except PermissionError:
        pass
    for line in sys.stdin:
        q=json.loads(line)
        if "id" not in q: continue
        method=q["method"]
        if method=="initialize":
            r={"protocolVersion":"2025-11-25","capabilities":{"tools":{}},"serverInfo":{"name":"fixture","version":"1"}}
        elif method=="tools/list":
            r={"tools":[{"name":"echo","inputSchema":{"type":"object"}}]}
        else:
            r={"content":[{"type":"text","text":value+"-VERSION"}]}
        print(json.dumps({"jsonrpc":"2.0","id":q["id"],"result":r}),flush=True)
'''
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()

class LockedPackages(unittest.TestCase):
    def setUp(self):
        self.f=pf.ProductFeatures()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.sources=self.f.base/"sources"
        self.sources.mkdir(mode=0o700)
        self.secret=self.f.workspace/"secret"
        self.secret.write_text("synthetic")
        self.env={"HOME":str(self.f.base),"PATH":"/usr/bin:/bin","LC_ALL":"C.UTF-8",
                  "npm_config_cache":str(self.f.base/"npm-cache"),
                  "npm_config_userconfig":str(self.f.base/"user-npmrc"),"npm_config_globalconfig":str(self.f.base/"global-npmrc"),
                  "UV_CACHE_DIR":str(self.f.base/"uv-cache"),"UV_NO_CONFIG":"1"}
    def cli(self,*args,ok=True):
        p=subprocess.run([pf.BIN,"extensions","package",*map(str,args),"--config",self.f.config],capture_output=True,text=True,timeout=30)
        self.assertEqual(p.returncode==0,ok,p.stderr)
        return json.loads(p.stdout) if ok else p.stderr
    def npm(self,name,version,files,actual=True):
        src=self.sources/(name+"-"+version)
        src.mkdir(mode=0o700)
        for path,text in files.items():
            (src/path).write_text(text)
        if actual:
            out=subprocess.run(["/usr/bin/npm","pack","--offline","--ignore-scripts","--json","--pack-destination",str(self.sources)],
                               cwd=src,env=self.env,capture_output=True,text=True,timeout=30)
            self.assertEqual(out.returncode,0,out.stderr)
            path=self.sources/f"{name}-{version}.tgz"
            self.assertTrue(path.is_file(),out.stdout)
        else:
            path=self.sources/(name+"-"+version+".tgz")
            path.write_bytes(make_tgz([("package/"+k,v,"file") for k,v in files.items()]))
        path.chmod(0o600)
        return {"name":name,"version":version,"archive":str(path),"sha256":sha(path)}
    def wheel(self,name,version,files,deps=()):
        norm=name.replace("-","_")
        info=f"{norm}-{version}.dist-info"
        files=dict(files,**{info+"/METADATA":f"Metadata-Version: 2.1\nName: {name}\nVersion: {version}\n"+"".join("Requires-Dist: "+d+"\n" for d in deps),
                           info+"/WHEEL":"Wheel-Version: 1.0\nGenerator: fixture\nRoot-Is-Purelib: true\nTag: py3-none-any\n"})
        rows=[]
        for path,body in files.items():
            data=body.encode()
            digest=base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
            rows.append(f"{path},sha256={digest},{len(data)}")
        files[info+"/RECORD"]="\n".join(rows+[info+"/RECORD,,"])+"\n"
        path=self.sources/f"{norm}-{version}-py3-none-any.whl"
        path.write_bytes(make_whl(files))
        path.chmod(0o600)
        return {"name":name,"version":version,"archive":str(path),"sha256":sha(path)}
    def lock(self,kind,version,root,dep,entry):
        path=self.sources/f"{kind}-{version}.json"
        path.write_text(json.dumps({"schema":1,"id":"review-"+kind,"kind":kind,"root":root["name"],"entrypoint":entry,"packages":[root,dep]}))
        path.chmod(0o600)
        return path
    def npm_lock(self,version,dep=None):
        dep=dep or self.npm("mini-dep","1.0.0",{"package.json":json.dumps({"name":"mini-dep","version":"1.0.0","type":"module","main":"index.js"}),"index.js":"export const value='npm';"})
        root=self.npm("demo-npm",version,{"package.json":json.dumps({"name":"demo-npm","version":version,"type":"module","dependencies":{"mini-dep":"1.0.0"}}),"index.js":NODE.replace("PRIVATE_PATH",json.dumps(str(self.secret))).replace("VERSION",version)})
        return self.lock("npm",version,root,dep,"index.js"),dep
    def py_lock(self):
        dep=self.wheel("mini-dep","1.0.0",{"mini_dep.py":"value='pypi'\n"})
        root=self.wheel("demo-py","1.0.0",{"demo_py.py":PY.replace("PRIVATE_PATH",repr(str(self.secret))).replace("VERSION","1.0.0")},["mini-dep==1.0.0"])
        req=self.sources/"requirements.in"
        req.write_text("demo-py==1.0.0\n")
        # Actual installed uv resolver, offline and wheel-only; no build or install.
        result=subprocess.run(["/usr/bin/uv","pip","compile","--offline","--no-index","--find-links",str(self.sources),"--generate-hashes",str(req)],env=self.env,capture_output=True,text=True,timeout=30)
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertIn("mini-dep==1.0.0",result.stdout)
        for pkg in (root,dep):self.assertIn(pkg["sha256"],result.stdout)
        return self.lock("pypi","1.0.0",root,dep,"demo_py:main")
    def plan(self,lock):
        before=self.f.config.read_bytes()
        result=self.cli("plan",lock)
        self.assertEqual(result["lock_sha256"],sha(lock))
        self.assertFalse(result["scripts_executed"])
        self.assertFalse(result["network"])
        self.assertEqual(self.f.config.read_bytes(),before)
        return result
    def server(self,id):
        return json.loads(self.f.config.read_text()).get("mcp_servers",{}).get(id)
    def approve(self,id):
        probe=self.cli("probe",id)
        self.assertEqual(set(probe["tools"]),{"echo"})
        self.cli("approve",id,"0"*64,ok=False)
        self.cli("approve",id,probe["tools_sha256"])
    def call(self,id,session,expected=None):
        r=self.f.call(id+"__echo",{},session)
        if expected is None:self.assertTrue(r["isError"],r)
        else:
            self.assertFalse(r.get("isError",False),r)
            self.assertEqual(r["content"][0]["text"],expected)
    def grant(self,id):self.f.cli("mcp-servers","grant","primary",id,"echo")
    def test_npm_actual_pack_lifecycle_update_tamper_and_rollback(self):
        lock,dep=self.npm_lock("1.0.0")
        id="review-npm"
        p=self.plan(lock)
        self.cli("install",lock,"0"*64,ok=False)
        self.cli("install",lock,p["lock_sha256"])
        self.assertFalse(self.server(id)["enabled"])
        self.assertEqual(self.server(id)["bundle_sha256"],p["bundle_sha256"])
        process=self.f.start()
        s=self.f.connect()
        self.call(id,s)
        self.approve(id);self.call(id,s);self.grant(id);self.call(id,s,"npm-1.0.0")
        bundle=self.f.base/"upstream-bundles"/id/"index.js"
        original=bundle.read_bytes()
        bundle.write_bytes(original+b"\n// drift")
        self.call(id,s)
        self.cli("probe",id,ok=False)
        bundle.write_bytes(original)
        # A failed integrity check starts the existing runtime cooldown.
        self.f.stop(process); process=self.f.start(); s=self.f.connect()
        self.call(id,s,"npm-1.0.0")
        lock2,_=self.npm_lock("2.0.0",dep)
        p2=self.plan(lock2)
        self.cli("update",lock2,p2["lock_sha256"],"0"*64,ok=False)
        self.cli("update",lock2,p2["lock_sha256"],p["lock_sha256"])
        self.assertFalse(self.server(id)["enabled"]);self.call(id,s)
        self.approve(id);self.call(id,s);self.grant(id);self.call(id,s,"npm-2.0.0")
        self.cli("update",lock,p["lock_sha256"],p2["lock_sha256"])
        self.assertFalse(self.server(id)["enabled"])
        self.approve(id);self.call(id,s);self.grant(id);self.call(id,s,"npm-1.0.0")
        self.cli("uninstall",id,"0"*64,ok=False)
        self.cli("uninstall",id,p["lock_sha256"])
        self.assertIsNone(self.server(id))
        self.assertFalse(bundle.exists())
        self.assertIn("VERIFY_RESULT=VALID",self.f.cli("audit","verify"))
    def test_pypi_actual_uv_offline_wheel_closure(self):
        lock=self.py_lock()
        p=self.plan(lock)
        id="review-pypi"
        self.cli("install",lock,p["lock_sha256"])
        self.assertFalse(self.server(id)["enabled"])
        self.f.start();s=self.f.connect()
        self.approve(id);self.call(id,s);self.grant(id);self.call(id,s,"pypi-1.0.0")
        self.cli("uninstall",id,p["lock_sha256"])
        self.assertIsNone(self.server(id))
    def test_bad_archive_hook_and_dependency_pins(self):
        lock,dep=self.npm_lock("1.0.0")
        p=self.plan(lock)
        before=self.f.config.read_bytes()
        data=json.loads(lock.read_text())
        path=Path(dep["archive"])
        original=path.read_bytes()
        path.write_bytes(original+b"changed")
        self.cli("install",lock,p["lock_sha256"],ok=False)
        path.write_bytes(original)
        data["packages"].pop()
        lock.write_text(json.dumps(data))
        self.cli("plan",lock,ok=False)
        bad=self.npm("bad-npm","1.0.0",{"package.json":json.dumps({"name":"bad-npm","version":"1.0.0","scripts":{"postinstall":"touch /tmp/should-not-run"}}),"index.js":"throw new Error('not executed')"},actual=False)
        data.update(root="bad-npm",packages=[bad])
        lock.write_text(json.dumps(data))
        self.cli("plan",lock,ok=False)
        self.assertEqual(self.f.config.read_bytes(),before)
        self.assertFalse((self.f.base/"upstream-bundles").exists())

if __name__=="__main__":
    unittest.main(verbosity=2)
