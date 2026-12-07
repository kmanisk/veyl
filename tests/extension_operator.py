#!/usr/bin/env python3
"""Unified local operator API, CLI parity and real MCP lifecycle fixtures."""
import http.client
import json
import os
from pathlib import Path
import subprocess
import unittest

import config_import as fixture

class ExtensionOperator(unittest.TestCase):
    def setUp(self):
        self.f = fixture.ConfigImport()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.n = self.f.f
        self.p = self.n.f
        self.p.start()
        self.headers = self.p.pair()
        self.path = "/api/dashboard/extensions"
        self.session = self.p.connect()
        self.skill = Path(self.n.tmp.name) / "demo"
        self.skill.mkdir(mode=0o700)
        (self.skill/"SKILL.md").write_text("---\nname: demo\ndescription: Operator fixture\n---\nRead references/help.md.\n")
        (self.skill/"references").mkdir()
        (self.skill/"references/help.md").write_text("operator resource")

    def cli(self,*args,ok=True):
        proc=subprocess.run([fixture.fixture.pf.BIN,"extensions",*map(str,args),"--config",self.p.config],
                            capture_output=True,text=True,timeout=15)
        self.assertEqual(proc.returncode==0,ok,proc.stderr)
        return json.loads(proc.stdout) if ok else proc.stderr

    def request(self,method,body=None,headers=None,path=None):
        return self.p.request(self.p.admin,method,path or self.path,body,
                              **(self.headers if headers is None else headers))

    def action(self,*args,status=200):
        code,_,data=self.request("POST",{"args":list(map(str,args)),"confirm":True})
        self.assertEqual(code,status,data)
        return json.loads(data) if code==200 else data

    def inventory(self):
        code,_,data=self.request("GET")
        self.assertEqual(code,200,data)
        result=json.loads(data)
        self.assertEqual(result,self.cli("list"))
        return result

    def test_security_boundary(self):
        before=self.p.config.read_bytes()
        args=["skill","plan",str(self.skill)]
        self.assertEqual(self.request("GET",headers={})[0],401)
        self.assertEqual(self.request("GET",headers={"Cookie":self.headers["Cookie"]})[0],403)
        self.assertEqual(self.request("GET",headers=dict(self.headers,**{"X-Forwarded-For":"127.0.0.1"}))[0],403)
        self.assertEqual(self.request("GET",path=self.path+"?unexpected=1")[0],403)
        self.assertEqual(self.request("POST",{"args":args,"confirm":False})[0],403)
        self.assertEqual(self.request("POST",{"args":args,"confirm":True},dict(self.headers,Origin="https://invalid.example"))[0],403)
        self.assertEqual(self.request("POST",{"args":args,"confirm":True},dict(self.headers,**{"X-Forwarded-Proto":"https"}))[0],403)
        self.assertEqual(self.request("POST",{"args":args,"confirm":True,"extra":"x"})[0],400)
        for invalid in (["provider","add-stdio","bad","/usr/bin/true"],["skill","import",str(self.skill)],
                        ["native","register","bad"],["config","plan",str(self.skill),"extra"]):
            self.action(*invalid,status=400)
            self.cli(*invalid,ok=False)
        conn=http.client.HTTPConnection("127.0.0.1",self.p.admin,timeout=5)
        try:
            conn.request("POST",self.path,'{"confirm":false,"confirm":true,"args":["skill","plan","/tmp"]}',
                         headers=dict(self.headers,**{"Content-Type":"application/json"}))
            self.assertEqual(conn.getresponse().status,400)
        finally: conn.close()
        self.assertEqual(self.p.config.read_bytes(),before)
        self.assertFalse((self.p.skills/".veyl-managed").exists())
        self.assertEqual(self.inventory()["providers"],[])

    def test_skill_ui_cli_lifecycle(self):
        plan=self.action("skill","plan",self.skill)
        self.assertEqual(plan,self.cli("skill","plan",self.skill))
        version=plan["receipt"]["sha256"]
        before=self.p.config.read_bytes()
        self.action("skill","install",self.skill,"0"*64,status=400)
        self.assertEqual(self.p.config.read_bytes(),before)
        self.action("skill","install",self.skill,version)
        row=self.inventory()["skills"][0]
        self.assertEqual(row["sha256"],version)
        self.assertFalse(row["enabled"])
        self.assertTrue(self.p.call("skills_read",{"name":"demo"},self.session)["isError"])
        self.action("skill","enable","demo")
        self.cli("skill","grant","primary","demo")
        result=self.p.call("skills_read",{"name":"demo","path":"references/help.md"},self.session)
        self.assertEqual(result["content"][0]["text"],"operator resource")
        self.assertEqual(self.action("skill","read","demo","references/help.md")["document"],"operator resource")
        (self.skill/"references/help.md").write_text("new resource")
        new=self.action("skill","plan",self.skill)["receipt"]["sha256"]
        self.action("skill","diff","demo",version,self.skill)
        self.action("skill","update",self.skill,version,new)
        self.assertTrue(self.p.call("skills_read",{"name":"demo"},self.session)["isError"])
        self.cli("skill","rollback","demo",new,version)
        self.action("skill","remove","demo",version)
        self.action("skill","purge","demo",new)
        self.assertEqual(self.inventory()["skills"],[])
        self.assertIn("VERIFY_RESULT=VALID",self.p.cli("audit","verify"))

    def test_native_and_config_lifecycle(self):
        plan=self.action("native","plan",self.n.first)
        self.assertEqual(plan,self.cli("native","plan",self.n.first))
        self.action("native","register","native",self.n.first,plan["version"])
        row=self.inventory()["providers"][0]
        self.assertEqual(row["native_version"],plan["version"])
        self.assertFalse(row["enabled"])
        self.n.call(self.session,denied=True)
        self.action("provider","enable","native",status=400)
        probe=self.action("native","probe","native")
        self.assertIn("echo",probe["tools"])
        self.action("native","approve","native","0"*64,status=400)
        self.action("native","approve","native",probe["tools_sha256"])
        self.n.call(self.session,denied=True)
        self.action("provider","grant","primary","native","echo")
        self.n.call(self.session,label="first")
        self.action("provider","disable","native")
        self.n.call(self.session,denied=True)
        self.f.write({"other":{"command":str(self.n.second)},"blocked":{"command":"npx","args":["-y","bad"]}})
        config_plan=self.action("config","plan",self.f.source)
        self.assertEqual(config_plan,self.cli("config","plan",self.f.source))
        other=next(e for e in config_plan["entries"] if e["id"]=="other")
        self.f.source.unlink()
        self.action("config","import",other["approval"],other["sha256"])
        self.assertEqual({r["id"] for r in self.inventory()["providers"]},{"native","other"})
        self.assertTrue(all(not r["enabled"] for r in self.inventory()["providers"]))
        self.action("provider","remove","native")
        self.action("native","purge","native",plan["version"])
        self.assertIn("VERIFY_RESULT=VALID",self.p.cli("audit","verify"))

    def test_real_browser_review_and_selection(self):
        # A fresh one-use pairing token and isolated headless browser profile.
        # No token is placed on the browser command line or printed.
        browser=os.environ.get("VEYL_TEST_BROWSER","/opt/helium-browser-bin/helium")
        self.assertTrue(Path(browser).is_file(), "Chromium-family fixture browser unavailable")
        token=self.p.cli("dashboard","pair").strip().removeprefix("PAIRING_TOKEN=")
        self.assertEqual(len(token),48)
        self.f.write({"alpha":{"url":"http://127.0.0.1:12345/mcp"},"beta":{"url":"http://127.0.0.1:12346/mcp"}})
        data={"url":f"http://127.0.0.1:{self.p.admin}/dashboard/login#pair={token}",
              "native":str(self.n.first),"skill":str(self.skill),"config":str(self.f.source)}
        result=subprocess.run(["node",Path(__file__).with_name("extension_operator_browser.mjs"),browser],
                              input=json.dumps(data),text=True,capture_output=True,timeout=100)
        self.assertEqual(result.returncode,0,result.stderr[-3000:])
        self.assertIn("EXTENSION_BROWSER_REVIEW_SELECTION_LIFECYCLE_PASS",result.stdout)
        print(result.stdout.strip())
        self.n.call(self.session,label="first")
        self.assertEqual(set(self.f.servers()),{"native","alpha"})
        self.assertFalse(self.f.servers()["alpha"]["enabled"])
        self.assertIn("VERIFY_RESULT=VALID",self.p.cli("audit","verify"))

if __name__=="__main__":
    unittest.main(verbosity=2)
