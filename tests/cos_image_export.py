#!/usr/bin/env python3
"""Signed image export: local immutable bytes, workspace fence and crash hooks."""
import base64
import hashlib
import http.client
import json
import os
import signal
import struct
import zlib
import unittest
from unittest.mock import patch

import product_features as pf
import provider_turns as pt
from view_image import png, chunk

# Fixed tiny RGB 2x3 fixtures generated with a standard JPEG/WebP encoder.
JPEG=base64.b64decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAADAAIDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDx2iiiu04z/9k=")
WEBP=base64.b64decode("UklGRjAAAABXRUJQVlA4ICQAAABQAQCdASoCAAMAAUAmJQBOgC6gAP77LkvF3YjjJ4dVU9ffoAA=")
TOOL="save_image"


def args(path,data,**kw):
    return {"path":path,"data":base64.b64encode(data).decode(),**kw}


class ImageExport(unittest.TestCase):
    def setUp(self):
        self.p=p=pt.ProviderTurns()
        p.setUp()
        self.addCleanup(p.doCleanups)
        self.f=f=p.f
        f.stop(p.proc)
        for c in f.doc["clients"]:
            c["tools"]=sorted(set(c["tools"])|{TOOL,"usage"})
        f.write_config()
        p.proc=f.start()
        p.session,p.binding=p.connect()
        self.root=f.workspace

    def reject(self,a,turn=1):
        p=self.p
        p.number+=1
        message=p.message(TOOL,a,p.number)
        r=p.send(message,p.proof(message,p.number,turn))
        self.assertTrue(r["isError"],r)
        return r

    def test_formats_inline_and_file_usage(self):
        p=self.p
        total=0
        for ext,format,data,w,h in [("png","png",png(),1,1),("PNG","png",png(1024,1024,(b"\0"+b"\x12\x34\x56\xff"*1024)*1024),1024,1024)]:
            a=args("out."+ext,data)
            total+=len(json.dumps(a,separators=(",",":")).encode())
            result=p.signed(TOOL,a)
            self.assertEqual(result,{"path":"out."+ext,"format":format,"width":w,"height":h,
                "bytes":len(data),"sha256":hashlib.sha256(data).hexdigest()})
            self.assertEqual((self.root/("out."+ext)).read_bytes(),data)
        a={"path":"copy.png","source_path":"out.png"}
        total+=len(json.dumps(a,separators=(",",":")).encode())
        p.signed(TOOL,a)
        self.assertEqual((self.root/"copy.png").read_bytes(),png())
        usage=p.signed("usage",{})
        self.assertEqual(usage["unit"],"bytes")
        self.assertEqual(usage["session"]["argument_bytes"],total+2)
        self.assertEqual(usage["session"]["tool_calls"],4)
        self.assertEqual(usage["session"]["recorded_results"],3)
        self.assertEqual(p.git_bytes(),p.before_git)

    def test_overwrite_and_rollback(self):
        p=self.p
        target=self.root/"old.png"
        original=png(raw=b"\0\xff\x00\x00\xff")
        target.write_bytes(original)
        target.chmod(0o640)
        self.reject(args("old.png",png()))
        self.assertEqual(target.read_bytes(),original)
        p.signed(TOOL,args("old.png",png(),overwrite=True))
        self.assertEqual(target.read_bytes(),png())
        self.assertEqual(target.stat().st_mode&0o777,0o640)
        p.signed(TOOL,args("created.png",png()))
        rows=p.signed(pt.TOOL,{"action":"list"})["checkpoints"]
        self.assertEqual(len(rows),1)
        checkpoint=rows[0]["checkpoint"]
        preview=p.signed(pt.TOOL,{"action":"preview_tree","checkpoint":checkpoint},2)
        result=p.signed(pt.TOOL,{"action":"restore_tree","checkpoint":checkpoint,"expect":preview["revision"],"confirm":True},2)
        self.assertEqual(result["state"],"complete",result)
        self.assertEqual(target.read_bytes(),original)
        self.assertEqual(target.stat().st_mode&0o777,0o640)
        self.assertFalse((self.root/"created.png").exists())
        p.signed(pt.TOOL,{"action":"clear","checkpoint":checkpoint,"confirm":True},3)
        self.assertNotIn(checkpoint,[r["checkpoint"] for r in p.signed(pt.TOOL,{"action":"list"},3)["checkpoints"]])
        self.assertEqual(p.git_bytes(),p.before_git)

    def test_malformed_and_limits(self):
        p=self.p
        invalid=[args("bad.png",b"not image"),args("bad.png",png()[:-1]),args("bad.png",png()+b"x"),
            args("bad.png",png(4096,4096)),args("bad.png",png(20000,1)),args("bad.png",b"x"*(512*1024+1)),
            args("bad.png",JPEG),args("bad.jpg",JPEG[:-2]),args("bad.jpg",JPEG+b"x"),
            args("bad.webp",WEBP[:-1]),args("bad.webp",WEBP+b"x"),
            args("bad.gif",png()),{"path":"bad.png","data":"%%%"},{"path":"bad.png","data":None},
            {"path":"bad.png"},{"path":"bad.png","data":base64.b64encode(png()).decode(),"source_path":"a.txt"}]
        corrupt=bytearray(png());corrupt[-1]^=1
        invalid.append(args("bad.png",corrupt))
        invalid.append(args("bad.png",png()[:33]+chunk(b"acTL",b"\0\0\0\1\0\0\0\0")+png()[33:]))
        # Valid but unsupported formats and structurally repaired truncations
        # that the initial preview decoder incorrectly accepted.
        invalid += [args("bad.jpg",JPEG),args("bad.webp",WEBP)]
        scan=JPEG.index(bytes([255,218]))
        start=scan+2+int.from_bytes(JPEG[scan+2:scan+4],"big")
        invalid += [args("bad.jpg",JPEG[:n]+bytes([255,217])) for n in range(start,len(JPEG)-2)]
        compressed=zlib.compress(b"\0\x12\x34\x56\xff")
        invalid += [args("bad.png",png()[:33]+chunk(b"IDAT",compressed[:n])+chunk(b"IEND",b""))
                    for n in range(1,len(compressed))]
        invalid.append(args("bad.png",png()[:33]+chunk(b"IDAT",compressed+compressed[-4:])+chunk(b"IEND",b"")))
        bad_adler=compressed[:-1]+bytes([compressed[-1]^1])
        invalid.append(args("bad.png",png()[:33]+chunk(b"IDAT",bad_adler)+chunk(b"IEND",b"")))
        payload=WEBP[20:20+int.from_bytes(WEBP[16:20],"little")]
        for n in range(10,len(payload)):
            body=b"WEBPVP8 "+struct.pack("<I",n)+payload[:n]+(b"\0" if n%2 else b"")
            invalid.append(args("bad.webp",b"RIFF"+struct.pack("<I",len(body))+body))
        for a in invalid:
            with self.subTest(path=a["path"],size=len(str(a))):
                self.reject(a)
                self.assertFalse((self.root/a["path"]).exists())
        self.assertEqual(p.signed(pt.TOOL,{"action":"list"})["checkpoints"],[])
        self.assertEqual(p.a.read_bytes(),b"before a")

    def test_containment_and_existing_links(self):
        p=self.p
        outside=self.f.base/"outside.png"
        outside.write_bytes(png())
        link=self.root/"link.png"
        link.symlink_to(outside)
        hard=self.root/"hard.png"
        os.link(outside,hard)
        directory=self.root/"escape"
        directory.symlink_to(self.f.base,target_is_directory=True)
        for path in ("../outside.png",str(outside),"link.png","hard.png","escape/new.png",".git/config.png","missing/new.png"):
            self.reject(args(path,png(),overwrite=True))
            self.assertEqual(outside.read_bytes(),png())
        for source in ("../outside.png",str(outside),"link.png","hard.png","escape/outside.png"):
            self.reject({"path":"copy.png","source_path":source})
            self.assertFalse((self.root/"copy.png").exists())
        self.assertTrue(link.is_symlink())
        self.assertEqual(hard.stat().st_ino,outside.stat().st_ino)
        self.assertFalse((self.f.base/"new.png").exists())
        for path in (link,hard,directory):
            path.unlink()
        (self.root/".gitignore").write_text("ignored.png\n")
        self.reject(args("ignored.png",png()))
        self.assertFalse((self.root/"ignored.png").exists())
        p.signed(TOOL,args("allowed.png",png()))
        self.assertEqual((self.root/"allowed.png").read_bytes(),png())

    def test_provider_identity_and_checkpoint_isolation(self):
        p=self.p
        a=args("owned.png",png())
        msg=p.message(TOOL,a)
        proof=p.proof(msg,1)
        p.denied(p.send(msg))
        p.denied(p.send(msg,p.proof(msg,1,key=p.wrong_key)))
        other,binding=p.connect(pf.OTHER_TOKEN)
        p.denied(p.send(msg,proof,other,pf.OTHER_TOKEN))
        self.assertFalse((self.root/"owned.png").exists())
        p.signed(TOOL,a)
        checkpoint=p.signed(pt.TOOL,{"action":"list"})["checkpoints"][0]["checkpoint"]
        msg=p.message(pt.TOOL,{"action":"preview_tree","checkpoint":checkpoint})
        result=p.send(msg,p.proof(msg,1,binding=binding),other,pf.OTHER_TOKEN)
        self.assertTrue(result["isError"],result)
        msg=p.message("usage",{})
        result=p.send(msg,p.proof(msg,2,binding=binding),other,pf.OTHER_TOKEN)
        self.assertFalse(result["isError"],result)
        usage=json.loads(result["content"][0]["text"])
        self.assertEqual(usage["session"]["tool_calls"],2)
        self.assertLess(usage["session"]["argument_bytes"],len(json.dumps(a,separators=(",",":")).encode())+2)
        self.assertNotIn("checkpoint",usage["session"])
        self.assertEqual((self.root/"owned.png").read_bytes(),png())

    def test_explicit_grants(self):
        p=self.p
        self.f.stop(p.proc)
        self.f.doc["clients"][0]["tools"].remove("usage")
        self.f.write_config()
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        _,reply=self.f.rpc("tools/list",p.session)
        self.assertNotIn(TOOL,{t["name"] for t in reply["result"]["tools"]})
        msg=p.message(TOOL,args("denied.png",png()))
        p.denied(p.send(msg,p.proof(msg,1)))
        self.assertFalse((self.root/"denied.png").exists())

    def crash(self,point,published):
        p=self.p
        state=p.signed(pt.TOOL,{"action":"session_status"})
        self.f.stop(p.proc)
        with patch.dict(os.environ,{"VEYL_TEST_IMAGE_EXPORT_CRASH":point}):
            p.proc=self.f.start()
        p.session,p.binding=p.connect()
        recovered=p.signed(pt.TOOL,{"action":"recover_session","cursor":state["recovery_cursor"],"confirm":True},2)
        msg=p.message(TOOL,args("crash.png",png()),p.number+1)
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            p.send(msg,p.proof(msg,p.number+1,2))
        self.assertEqual(p.proc.wait(timeout=6),-signal.SIGKILL)
        target=self.root/"crash.png"
        self.assertEqual(target.exists(),published)
        if published:self.assertEqual(target.read_bytes(),png())
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        p.number+=1
        p.signed(pt.TOOL,{"action":"recover_session","cursor":recovered["recovery_cursor"],"confirm":True},3)
        self.assertEqual(list(self.root.glob(".mcp-stage-*")),[])
        rows=p.signed(pt.TOOL,{"action":"list"},3)["checkpoints"]
        self.assertEqual(len(rows),1)
        checkpoint=rows[0]["checkpoint"]
        preview=p.signed(pt.TOOL,{"action":"preview_tree","checkpoint":checkpoint},3)
        result=p.signed(pt.TOOL,{"action":"restore_tree","checkpoint":checkpoint,"expect":preview["revision"],"confirm":True},3)
        if published:
            self.assertEqual(result["state"],"complete",result)
        else:
            self.assertEqual(preview["changes"],[])
            self.assertEqual(result,{"confirmed":False,"paths":[],"undo_checkpoint":None})
        self.assertFalse(target.exists())
        self.assertEqual(p.git_bytes(),p.before_git)

    def test_crash_after_stage(self):self.crash("after_stage",False)
    def test_crash_after_link(self):self.crash("after_link",False)
    def test_crash_after_rename(self):self.crash("after_rename",True)
    def test_crash_after_publish(self):self.crash("after_publish",True)


if __name__=="__main__":
    if os.environ.get("VEYL_IMAGE_EXPORT_TEST_HOOK")!="1":
        for name in ("test_crash_after_stage","test_crash_after_link","test_crash_after_rename","test_crash_after_publish"):
            delattr(ImageExport,name)
    unittest.main(verbosity=2)
