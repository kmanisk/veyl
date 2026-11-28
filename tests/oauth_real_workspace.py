#!/usr/bin/env python3
"""Real installed providers, disposable copy and explicitly pinned host folder."""
import hashlib
import json
import os
from pathlib import Path
import py_compile
import subprocess
import unittest
import zipfile
from global_authorization import GlobalAuthorization
BUNDLES=Path(os.environ["VEYL_UPSTREAM_BUNDLES"]).resolve()

class RealWorkspace(GlobalAuthorization):
    def restart(self, env=None, serve=False):
        if not hasattr(self,"scope"):
            self.scope=self.workspace/"project"
            self.scope.mkdir(mode=0o700)
            self.source=self.scope/"canary.py"
            self.source.write_text("def veyl_oauth_workspace_canary(n):\n    return n + 2\n")
            self.artifact=self.scope/"canary.pyc"
            py_compile.compile(str(self.source),cfile=str(self.artifact),dfile="canary.py",doraise=True)
            self.artifact.chmod(0o600)
            self.pom=self.scope/"pom.xml"
            self.pom.write_text('<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion><groupId>org.veyl</groupId><artifactId>veyl-metadata-canary</artifactId><version>1.2.3</version></project>')
            self.nupkg=self.scope/"canary.nupkg"
            with zipfile.ZipFile(self.nupkg,"w") as z:
                z.writestr("canary.nuspec",'<package><metadata><id>Veyl.Metadata.Canary</id><version>1.2.3</version><authors>fixture</authors><description>fixture</description></metadata></package>')
            self.outside=self.tmp/"outside.pyc"
            self.outside.write_bytes(self.artifact.read_bytes())
            doc=self.document()
            bundles=self.root/"upstream-bundles"
            bundles.mkdir(mode=0o700)
            for name in ("rea","rust-anything"):
                subprocess.run(["cp","-a","--reflink=auto",str(BUNDLES/name),str(bundles/name)],check=True,timeout=30)
            doc["mcp_servers"]={
                "rea":{"transport":"stdio","command":"/usr/bin/env","args":["REA_MCP_TOOL_FAMILIES=artifact,session","/usr/bin/node","/upstream/bundle/scripts/rea.mjs","mcp"],"enabled":True,"runtime_bundle":True},
                "rust-anything":{"transport":"stdio","command":str(bundles/"rust-anything/bin/rust-anything"),"args":["mcp"],"enabled":True,"runtime_bundle":True}
            }
            self.cfg.write_text(json.dumps(doc))
            for name in ("rea","rust-anything"):
                self.run_cli("mcp-servers","oauth-workspace-folder",name,str(self.scope))
        super().restart(env,serve)
    def test_real_host_inputs(self):
        self.prep(initial_mode="yolo",workspace_jobs=True)
        _,t=self.pair("real-provider-workspace")
        access=t["access_token"]; sid=self.session(access)
        original=self.artifact.read_bytes()
        def call(name,args):
            result=self.call(access,sid,name,args)
            self.assertFalse(result.get("isError",False),result)
            return result
        result=call("rea__inspect_python_pyc",{"path":str(self.artifact),"detail":"complete"})
        self.assertIn("veyl_oauth_workspace_canary",json.dumps(result))
        before=self.call(access,sid,"rea__inspect_maven_gradle_metadata",{"path":str(self.pom)})
        self.assertTrue(before.get("isError",False),before)
        self.run_cli("mcp-servers","oauth-workspace-folder","rea",str(self.scope),"metadata","--reauthorize","--yes")
        denied_old=self.call(access,sid,"rea__inspect_maven_gradle_metadata",{"path":str(self.pom)})
        self.assertTrue(denied_old.get("isError",False),denied_old)
        _,new=self.pair("expanded-artifact-workspace")
        access=new["access_token"];sid=self.session(access)
        digest=hashlib.sha256(self.pom.read_bytes()).hexdigest()
        result=call("rea__inspect_maven_gradle_metadata",{"path":str(self.pom)})
        self.assertIn("veyl-metadata-canary",json.dumps(result))
        self.assertIn(digest,json.dumps(result))
        result=call("rea__inspect_nuget_nupkg",{"path":str(self.nupkg)})
        self.assertIn("Veyl.Metadata.Canary",json.dumps(result))
        self.assertIn(hashlib.sha256(self.nupkg.read_bytes()).hexdigest(),json.dumps(result))
        result=call("rust-anything__analyze",{"root":str(self.scope),"lang":"python"})
        self.assertIn("canary.py",json.dumps(result))
        self.assertEqual(self.artifact.read_bytes(),original)
        denied=self.call(access,sid,"rea__inspect_python_pyc",{"path":str(self.outside),"detail":"complete"})
        self.assertTrue(denied.get("isError",False),denied)
        old=self.scope.with_name("old-project")
        self.scope.rename(old)
        self.scope.mkdir(mode=0o700)
        self.artifact.write_bytes(original)
        denied=self.call(access,sid,"rea__inspect_python_pyc",{"path":str(self.artifact),"detail":"complete"})
        self.assertTrue(denied.get("isError",False),denied)
        self.run_cli("audit","verify","--config",str(self.cfg))
        print("REAL_REA_AND_RUST_ANYTHING_OAUTH_WORKSPACE_PASS",flush=True)

if __name__=="__main__":
    suite=unittest.TestSuite([RealWorkspace("test_real_host_inputs")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
