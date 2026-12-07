#!/usr/bin/env python3
"""Paired remote authority simulated through the real admin listener, no Tailscale changes."""
import json
import unittest
import product_features as pf

class RemoteDashboard(unittest.TestCase):
    def test_remote_cannot_read_or_mutate_new_extension_console(self):
        f=pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        authority="fixture.example.test.ts.net:8444"
        f.doc["tailscale_serve"]={"hostname":"fixture.example.test.ts.net","mcp_https_port":8443,"admin_https_port":8444}
        f.write_config()
        f.start()
        local=f.pair()
        code=f.cli("dashboard","pair").strip().removeprefix("PAIRING_TOKEN=")
        status,headers,body=f.request(f.admin,"POST","/api/dashboard/pair",{"pairing_token":code},
                                       Host=authority,Origin="https://"+authority)
        self.assertEqual(status,200,body)
        remote={"Host":authority,"Origin":"https://"+authority,
                "Cookie":headers["Set-Cookie"].split(";")[0],"X-CSRF-Token":json.loads(body)["csrf"]}
        # Prove a real authenticated remote session can access ordinary status.
        self.assertEqual(f.request(f.admin,"GET","/api/dashboard/status",**remote)[0],200)
        before=f.config.read_bytes()
        self.assertEqual(f.request(f.admin,"GET","/api/dashboard/extensions",**remote)[0],403)
        self.assertEqual(f.request(f.admin,"POST","/api/dashboard/extensions",
                         {"args":["provider","remove","anything"],"confirm":True},**remote)[0],403)
        self.assertEqual(f.request(f.admin,"POST","/api/dashboard/extensions",
                         {"args":["native","plan","/usr/bin/true"],"confirm":True},**remote)[0],403)
        self.assertEqual(f.request(f.admin,"GET","/api/dashboard/extensions",**dict(local,Host=authority))[0],401)
        self.assertEqual(f.request(f.admin,"GET","/api/dashboard/extensions",**local)[0],200)
        actions={"servers":{"action":"enable","id":"anything"},"skills":{"action":"enable","name":"anything"},"clients/grants":{"client":"primary"},"marketplace/install":{"id":"anything"},"marketplace/configure":{"id":"anything"},"marketplace/uninstall":{"id":"anything"},"marketplace/cancel":{"op_id":"anything"},"marketplace/recover":{}}
        for endpoint,body in actions.items():
            payload=dict(body,confirm=True)
            self.assertEqual(f.request(f.admin,"POST","/api/dashboard/"+endpoint,payload,**remote)[0],403,endpoint)
            self.assertEqual(f.request(f.admin,"POST","/api/dashboard/"+endpoint,payload,**dict(local,**{"X-Forwarded-For":"127.0.0.1"}))[0],403,endpoint)
        self.assertEqual(f.config.read_bytes(),before)

if __name__=="__main__":
    unittest.main(verbosity=2)
