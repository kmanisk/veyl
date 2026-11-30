#!/usr/bin/env python3
"""Real HTTP MCP image transport, explicit grant, path and decode controls."""
import base64
import json
import os
from pathlib import Path
import struct
import subprocess
import unittest
import zlib

import product_features as product

def chunk(kind, content):
    return struct.pack(">I", len(content)) + kind + content + struct.pack(">I", zlib.crc32(kind+content))

def png(w=1,h=1,raw=b"\x00\x12\x34\x56\xff"):
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB",w,h,8,6,0,0,0)) + chunk(b"IDAT",zlib.compress(raw)) + chunk(b"IEND",b"")

def check_pixel(data):
    assert data.startswith(b"\x89PNG\r\n\x1a\n")
    pos=8
    idat=[]
    dims=None
    while pos<len(data):
        n,kind=struct.unpack(">I4s",data[pos:pos+8])
        content=data[pos+8:pos+8+n]
        assert zlib.crc32(kind+content)==struct.unpack(">I",data[pos+8+n:pos+12+n])[0]
        if kind==b"IHDR":
            dims=struct.unpack(">IIBBBBB",content)
        elif kind==b"IDAT":
            idat.append(content)
        elif kind==b"IEND":
            assert pos+12+n==len(data)
        else:
            assert kind in (b"sRGB",b"gAMA"), kind
        pos+=12+n
    assert dims==(1,1,8,6,0,0,0),dims
    raw=zlib.decompress(b"".join(idat))
    assert len(raw)==5 and raw[0] in range(5)
    assert raw[1:]==b"\x12\x34\x56\xff",raw

class Images(unittest.TestCase):
    def setUp(self):
        self.f=f=product.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc.update(policy_version=4)
        f.doc["clients"][0].update(mode="standard",disabled=False,tools=["view_image"])
        f.doc["clients"][1].update(mode="standard",disabled=False,tools=["read_file"])
        f.write_config()
        self.gateway=f.start()
        self.session=f.connect()
        self.other=f.connect(product.OTHER_TOKEN)
        self.path=f.workspace/"picture.png"
        self.path.write_bytes(png())

    def call(self,path,**extra):
        return self.f.call("view_image",dict(path=path,**extra),self.session)

    def test_native_image_content_and_grants(self):
        f=self.f
        self.assertEqual({t["name"] for t in f.rpc("tools/list",self.session)[1]["result"]["tools"]},{"view_image"})
        self.assertEqual({t["name"] for t in f.rpc("tools/list",self.other,product.OTHER_TOKEN)[1]["result"]["tools"]},{"read_file"})
        response=self.call("picture.png")
        self.assertFalse(response["isError"],response)
        self.assertEqual(len(response["content"]),1)
        content=response["content"][0]
        self.assertEqual(content["type"],"image")
        self.assertEqual(content["mimeType"],"image/png")
        check_pixel(base64.b64decode(content["data"],validate=True))
        self.assertTrue(f.call("view_image",{"path":"picture.png"},self.other,product.OTHER_TOKEN)["isError"])
        self.assertTrue(f.call("read_file",{"path":"picture.png"},self.session)["isError"])
        self.assertTrue(self.call("picture.png",extra="unexpected")["isError"])

    def test_scope_and_invalid_inputs_fail_closed(self):
        f=self.f
        outside=f.base/"outside.png"
        outside.write_bytes(png())
        (f.workspace/"symlink.png").symlink_to(outside)
        os.link(outside,f.workspace/"hardlink.png")
        os.mkfifo(f.workspace/"pipe.png",0o600)
        (f.workspace/"directory.png").mkdir()
        (f.workspace/"invalid.png").write_bytes(b"\x89PNG\r\n\x1a\n")
        (f.workspace/"too-many-pixels.png").write_bytes(png(4096,4096))
        with (f.workspace/"large.png").open("wb") as handle:
            handle.truncate(4*1024*1024+1)
        for path in ("../outside.png",str(outside),"symlink.png","hardlink.png","pipe.png",
                     "directory.png","invalid.png","too-many-pixels.png","large.png","missing.png",""):
            with self.subTest(path=path):
                result=self.call(path)
                self.assertTrue(result["isError"],result)
                self.assertTrue(all(item["type"]=="text" for item in result["content"]))
        check_pixel(base64.b64decode(self.call("picture.png")["content"][0]["data"]))

    def test_trace_redacts_image_and_config_revocation(self):
        f=self.f
        headers=f.pair()
        self.assertEqual(f.request(f.admin,"POST","/api/dashboard/trace",
            {"enabled":True,"confirm":True},**headers)[0],200)
        response=self.call("picture.png")
        self.assertFalse(response["isError"],response)
        events=json.loads(f.request(f.admin,"GET","/api/dashboard/trace",**headers)[2])["events"]
        self.assertEqual(len(events),1,events)
        self.assertEqual(events[0]["target_preview"],"picture.png")
        self.assertNotIn("response",events[0])
        self.assertNotIn(response["content"][0]["data"],json.dumps(events))
        f.doc["clients"][0]["tools"]=["read_file"]
        f.write_config()
        self.assertTrue(self.call("picture.png")["isError"])

    def test_worker_output_is_actual_image_and_rejects_input(self):
        result=subprocess.run([product.BIN,"--image-view-worker"],input=png(),capture_output=True,timeout=5)
        self.assertEqual(result.returncode,0,result.stderr)
        check_pixel(result.stdout)
        for data in (b"not an image",png(4096,4096),b"x"*(4*1024*1024+1)):
            result=subprocess.run([product.BIN,"--image-view-worker"],input=data,capture_output=True,timeout=5)
            self.assertNotEqual(result.returncode,0)
            self.assertEqual(result.stdout,b"")

if __name__=="__main__":
    unittest.main(verbosity=2)
