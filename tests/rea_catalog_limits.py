#!/usr/bin/env python3
"""REA discovery compatibility, unchanged generic/public bounds."""
import json
import unittest
from pathlib import Path
import product_features as pf

class CatalogLimits(unittest.TestCase):
    def setUp(self):
        self.f=pf.ProductFeatures()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        root=self.f.base/"upstream-bundles"
        root.mkdir(mode=0o700)
        self.paths={}
        for name,count in (("rea",51),("generic",51)):
            bundle=root/name
            bundle.mkdir(mode=0o700)
            script=bundle/"server.mjs"
            script.write_text('''import {createInterface} from "node:readline";
for await(const line of createInterface({input:process.stdin})){
 const q=JSON.parse(line);if(q.id===undefined)continue;
 const result=q.method==="initialize"?{protocolVersion:"2025-11-25",capabilities:{tools:{}},serverInfo:{name:"fixture",version:"1"}}:q.method==="tools/list"?{tools:Array.from({length:COUNT},(_,i)=>({name:"tool_"+i,inputSchema:{type:"object"}}))}:{content:[{type:"text",text:q.params.name}]};
 console.log(JSON.stringify({jsonrpc:"2.0",id:q.id,result}));
}'''.replace("COUNT",str(count)))
            script.chmod(0o600)
            self.paths[name]=script
            self.f.cli("mcp-servers","add-bundle",name,"/usr/bin/node","/upstream/bundle/server.mjs")
        self.f.doc=json.loads(self.f.config.read_text())
        self.f.doc["clients"][0].update(allowed_servers=["rea","generic"],allowed_server_tools={"rea":["tool_50"],"generic":["tool_50"]})
        self.f.write_config()

    def probe(self,name):
        return json.loads(self.f.cli("mcp-servers","probe",name))

    def test_catalog_limits_and_grants(self):
        self.assertEqual(self.probe("rea")["health"],"ready")
        self.assertEqual(len(self.probe("rea")["tools"]),51)
        self.assertEqual(self.probe("generic")["health"],"unavailable")
        self.f.start()
        session=self.f.connect()
        _,reply=self.f.rpc("tools/list",session,pf.TOKEN)
        self.assertEqual({t["name"] for t in reply["result"]["tools"] if "__" in t["name"]},{"rea__tool_50"})
        reply=self.f.call("rea__tool_50",{},session)
        self.assertFalse(reply.get("isError",False),reply)
        self.assertEqual(reply["content"][0]["text"],"tool_50")
        self.assertTrue(self.f.call("rea__tool_49",{},session)["isError"])
        # 65 valid tools still fail closed for the REA-specific budget.
        source=self.paths["rea"]
        source.write_text(source.read_text().replace("length:51","length:65"))
        self.assertEqual(self.probe("rea")["health"],"unavailable")

if __name__=="__main__":
    unittest.main(verbosity=2)
