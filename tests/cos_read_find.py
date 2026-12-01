#!/usr/bin/env python3
"""Source-derived wire fixtures: CoS 7b1bfad tools-core.ts, read-backend.ts, search.ts.

No CoS runtime or existing tests are modified. Golden timestamp/elapsed fields
are separated from stable output, never guessed.
"""
import json
import base64
import datetime
import subprocess
import os
import re
import sys
import unittest

import product_features as pf
from view_image import png, chunk


class Compatibility(unittest.TestCase):
    def setUp(self):
        self.f = pf.ProductFeatures()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        f = self.f
        f.doc["policy_version"] = 4
        for c in f.doc["clients"]:
            c.update(mode="standard", disabled=False)
        f.doc["clients"][0]["tools"] = ["read", "find", "read_file", "search_files", "list_directory", "file_info", "view_image"]
        f.doc["clients"][1]["tools"] = ["read_file"]
        f.write_config()
        self.root = f.workspace
        (self.root / "notes.txt").write_bytes(b"Alpha\r\nbeta\nGAMMA\n")
        (self.root / "src").mkdir()
        (self.root / "src" / "a.rs").write_text("alpha\nBeta\n")
        (self.root / "target").mkdir()
        (self.root / "target" / "hidden.rs").write_text("alpha\n")
        (self.root / "utf16.txt").write_bytes("one\n\u03bb\n".encode("utf-16"))
        (self.root / "binary").write_bytes(b"a\x00b")
        (self.root / "invalid.txt").write_bytes(b"good\n\xff\n")
        (self.root / "long.txt").write_bytes(b"x" * 20 + b"\n")
        (self.root / "big.txt").write_bytes(b"x\n" * (3 * 1024 * 1024))
        (self.root / "outside").symlink_to(f.base)
        (f.base / "private").write_text("SYNTHETIC_ESCAPE")
        (self.root / "link").symlink_to(f.base / "private")
        os.link(f.base / "private", self.root / "hard")
        self.gateway = f.start()
        self.session = f.connect()
        self.other = f.connect(pf.OTHER_TOKEN)

    def call(self, name, args):
        return self.f.call(name,args,self.session)

    def text(self,name,args):
        result=self.call(name,args)
        self.assertNotIn("isError",result,result)
        self.assertEqual(set(result),{"content"})
        self.assertEqual(result["content"][0]["type"],"text")
        return result["content"][0]["text"]

    def error(self,name,args,expected):
        self.assertEqual(self.call(name,args),{
            "content":[{"type":"text","text":expected}],"isError":True
        })

    def test_catalog_and_legacy_grants(self):
        tools={t["name"]:t for t in self.f.rpc("tools/list",self.session)[1]["result"]["tools"]}
        self.assertEqual(tools["read"]["inputSchema"],{
            "type":"object","properties":{
                "paths":{"type":"array","minItems":1,"maxItems":20,"items":{"type":"string","minLength":1,"maxLength":4096}},
                "start_line":{"type":"integer","minimum":1,"maximum":100000000},
                "end_line":{"type":"integer","minimum":1,"maximum":100000000},
                "max_bytes":{"type":"integer","minimum":1,"maximum":524288}},
            "required":["paths"],"additionalProperties":False})
        self.assertEqual(tools["find"]["inputSchema"],{
            "type":"object","properties":{
                "query":{"type":"string","maxLength":1000},
                "path":{"type":"string","minLength":1,"maxLength":4096},
                "mode":{"type":"string","enum":["name","content"]},
                "include":{"type":"string","maxLength":200},
                "exclude":{"type":"array","maxItems":50,"items":{"type":"string","minLength":1,"maxLength":100}},
                "case_sensitive":{"type":"boolean"},"regex":{"type":"boolean"},
                "max_results":{"type":"integer","minimum":1,"maximum":500}},
            "required":["query"],"additionalProperties":False})
        for name in ("read","find"):
            self.assertEqual(tools[name]["annotations"],{
                "readOnlyHint":True,"destructiveHint":False,"idempotentHint":True,"openWorldHint":False})
        secondary={t["name"] for t in self.f.rpc("tools/list",self.other,pf.OTHER_TOKEN)[1]["result"]["tools"]}
        self.assertNotIn("read",secondary)
        self.assertNotIn("find",secondary)
        self.assertEqual(self.f.call("read",{"paths":["notes.txt"]},self.other,pf.OTHER_TOKEN),{
            "content":[{"type":"text","text":"Not authorized or capability unavailable"}],"isError":True})
        self.assertEqual(self.call("write_file",{"path":"notes.txt","content":"changed","overwrite":True}),{
            "content":[{"type":"text","text":"Not authorized or capability unavailable"}],"isError":True})
        self.assertEqual((self.root/"notes.txt").read_bytes(),b"Alpha\r\nbeta\nGAMMA\n")

    def test_read_numbered_ranges_and_caps(self):
        text=self.text("read",{"paths":["/workspace/notes.txt"],"start_line":2,"end_line":2})
        self.assertRegex(text,r"^--- /workspace/notes\.txt — lines 2-2 of 3, 18 B, modified [^\n]+ ---\n2\tbeta\n\(more lines follow — continue from line 3\)$")
        text=self.text("read",{"paths":["notes.txt:1-1","notes.txt:3"],"start_line":2})
        self.assertRegex(text,r"lines 1-1 of 3,[^\n]+\n1\tAlpha")
        self.assertRegex(text,r"lines 3-3 of 3,[^\n]+\n3\tGAMMA$")
        text=self.text("read",{"paths":["notes.txt"],"max_bytes":7})
        self.assertRegex(text,r"lines 1-1 of 3,[^\n]+\n1\tAlpha\n\(output cap reached; continue from line 2 or raise max_bytes up to 524288\)$")
        self.error("read",{"paths":["long.txt"],"max_bytes":3},
            "--- long.txt — ERROR ---\nLine 1 is larger than max_bytes=3. Increase max_bytes (up to 524288) or use exec_command to transform it.")
        self.assertRegex(self.text("read",{"paths":["notes.txt"],"start_line":9}),r"no lines in that range; the file has 3")
        self.assertRegex(self.text("read",{"paths":["utf16.txt:2-2"]}),r"lines 2-2 of 2,[^\n]+\n2\tλ$")
        self.assertRegex(self.text("read",{"paths":["big.txt:1-1"]}),r"lines 1-1, 6\.0 MB,[^\n]+\n1\tx\n\(more lines follow — continue from line 2\)$")
        for name in ("binary","invalid.txt"):
            text=self.text("read",{"paths":[name]})
            self.assertIn("binary: true\nBinary file, so its bytes are not returned.",text)
            self.assertNotIn("good",text)

    def test_read_directory_glob_and_partial(self):
        self.assertEqual(self.text("read",{"paths":["/"]}),"--- / — 1 entry, one level ---\nd workspace")
        self.assertEqual(self.text("read",{"paths":["src"]}),"--- /workspace/src — 1 entry, one level ---\nf a.rs  11 B")
        text=self.text("read",{"paths":["**/*.rs"]})
        self.assertIn("/workspace/src/a.rs",text)
        self.assertNotIn("/workspace/target/hidden.rs",text)
        text=self.text("read",{"paths":["link","notes.txt:2"]})
        self.assertIn("PATH_DENIED:",text)
        self.assertIn("2\tbeta",text)
        self.assertNotIn("SYNTHETIC_ESCAPE",text)
        for raw in ("outside/private","hard","link"):
            self.error("read",{"paths":[raw]},f"--- {raw} — ERROR ---\nPATH_DENIED: path is outside the approved workspace or is an unsafe alias")
        self.error("read",{"paths":["../private"]},'--- ../private — ERROR ---\nPath traversal ("..") is not allowed')
        self.error("read",{"paths":["/etc/passwd"]},'--- /etc/passwd — ERROR ---\nNative path "/etc/passwd" is not inside an approved folder. Approved roots: /workspace')

    def test_find_filters_and_exact_single_file(self):
        self.assertEqual(self.text("find",{"query":"beta","path":"notes.txt","mode":"content"}),
            "1 matches\n/workspace/notes.txt:2: beta")
        self.assertEqual(self.text("find",{"query":"beta","path":"notes.txt","mode":"content","case_sensitive":True}),
            "1 matches\n/workspace/notes.txt:2: beta")
        self.assertEqual(self.text("find",{"query":"BETA","path":"notes.txt","mode":"content","case_sensitive":True}),"No matches")
        self.assertEqual(self.text("find",{"query":"NOTE","path":"notes.txt"}),"1 matches\n/workspace/notes.txt")
        self.assertEqual(self.text("find",{"query":"NOTE","path":"notes.txt","include":"*.rs"}),"No matches")
        text=self.text("find",{"query":"alpha","mode":"content","include":"**/*.rs"})
        self.assertRegex(text,r"^1 matches\n/workspace/src/a\.rs:1: alpha\n\nfiles_scanned: \d+\nelapsed_ms: \d+\nresults_returned: 1\ncontent_file_limit: 2\.0 MB$")
        text=self.text("find",{"query":"alpha","mode":"content","include":"*.rs","exclude":[]})
        self.assertIn("/workspace/target/hidden.rs:1: alpha",text)
        self.assertIn("/workspace/src/a.rs:1: alpha",text)
        self.assertIn("results_returned: 2",text)
        text=self.text("find",{"query":"rs","max_results":1,"exclude":[]})
        self.assertIn("results_returned: 1\ntruncated: limit",text)
        self.assertEqual(self.text("find",{"query":"^G[A-Z]+$","path":"notes.txt","mode":"content","regex":True,"case_sensitive":True}),
            "1 matches\n/workspace/notes.txt:3: GAMMA")
        self.error("find",{"query":"x","path":"big.txt","mode":"content"},
            "File was not searched: content search skips files over 2.0 MB. Narrow it with read start_line/end_line, or use exec_command when command execution is available.")
        for raw in ("outside/private","hard","link"):
            self.error("find",{"query":"x","path":raw},"PATH_DENIED: path is outside the approved workspace or is an unsafe alias")
        self.error("find",{"query":"x","path":"../private"},'Path traversal ("..") is not allowed')
        self.error("find",{"query":"x","path":"/etc/passwd"},'Native path "/etc/passwd" is not inside an approved folder. Approved roots: /workspace')
        self.assertNotIn("SYNTHETIC_ESCAPE",self.text("find",{"query":"SYNTHETIC_ESCAPE","mode":"content"}))

    def test_invalid_wire_fields(self):
        for name,args,reason in [
            ("read",{"paths":["notes.txt"],"offset":0},"Unknown argument field"),
            ("read",{"paths":[]},"paths must contain 1–20 strings"),
            ("read",{"paths":["notes.txt"],"start_line":0},"Integer field outside allowed bounds"),
            ("read",{"paths":["notes.txt"],"max_bytes":524289},"Integer field outside allowed bounds"),
            ("read",{"paths":["notes.txt"],"end_line":1.5},"Integer field outside allowed bounds"),
            ("read",{"paths":[False]},"Invalid path string"),
            ("find",{"query":"x","depth":2},"Unknown argument field"),
            ("find",{"query":"  "},"query must contain non-whitespace text"),
            ("find",{"query":"x","max_results":501},"Integer field outside allowed bounds"),
            ("find",{"query":"x","regex":True},"regex=true is only valid with mode=content"),
            ("find",{"query":"x","case_sensitive":1},"Expected boolean field"),
            ("find",{"query":"x","exclude":["x*y"]},"exclude entries must be folder names with at most one trailing * prefix wildcard"),
        ]:
            self.error(name,args,"INVALID_ARGUMENTS: "+reason)

    def test_nested_glob_depth_and_missing_parent(self):
        sub=self.root/"src"/"sub"
        sub.mkdir()
        (sub/"fixture.txt").write_text("nested-fixture\n")
        self.assertIn("nested-fixture",self.text("read",{"paths":["src/*/fixture.txt"]}))
        self.assertIn("--- /workspace/src/sub — 1 entry, one level ---",self.text("read",{"paths":["src/s*"]}))
        self.error("read",{"paths":["/workspace/src/missing.txt"]},
            "--- /workspace/src/missing.txt — ERROR ---\nNot found: /workspace/src/missing.txt\nThe nearest existing folder is /workspace/src; it contains: d sub, f a.rs")
        deep=self.root/"depth"
        deep.mkdir()
        for n in range(65):
            deep=deep/"d"
            deep.mkdir()
            if n==63:
                (deep/"boundary.txt").write_text("depth64\n")
        (deep/"boundary.txt").write_text("depth65\n")
        text=self.text("read",{"paths":["depth/**/boundary.txt"]})
        self.assertIn("depth64",text)
        self.assertNotIn("depth65",text)
        self.assertIn("glob scan stopped",text)

    def test_regex_empty_and_integral_numbers(self):
        (self.root/"empty").mkdir()
        self.error("find",{"query":"[","path":"empty","mode":"content","regex":True},"ripgrep search failed (exit 2)")
        self.assertIn("No matches",self.text("find",{"query":"x","path":"empty","mode":"content","regex":True}))
        self.assertIn("1\tAlpha",self.text("read",{"paths":["/WORKSPACE/notes.txt"],"start_line":1.0,"end_line":1.0,"max_bytes":512.0}))
        self.assertEqual(self.text("find",{"query":"beta","path":"notes.txt","mode":"content","max_results":1.0}),"1 matches\n/workspace/notes.txt:2: beta")
        self.assertEqual(self.text("read",{"paths":[" // "]}),"--- / — 1 entry, one level ---\nd workspace")
        self.error("find",{"query":"x","path":"/"},"Path is empty. Use an approved virtual root such as /<root>/file.txt.")
        self.error("find",{"query":"x","path":"missing.txt"},"Not found: /workspace/missing.txt")
        self.error("read",{"paths":["src/./a.rs"]},"--- src/./a.rs — ERROR ---\nPath contains an empty segment")

    def test_original_image_and_animation(self):
        data=png()[:-12]+chunk(b"tEXt",b"Comment\0original")+png()[-12:]
        (self.root/"original.png").write_bytes(data)
        frame=bytes.fromhex("2c0000000001000100000202440100")
        gif=bytes.fromhex("47494638396101000100800000000000ffffff")+frame+frame+b"\x3b"
        (self.root/"animation.gif").write_bytes(gif)
        result=self.call("read",{"paths":["original.png","animation.gif"]})
        self.assertNotIn("isError",result,result)
        self.assertEqual([(x["mimeType"],base64.b64decode(x["data"],validate=True)) for x in result["content"][1:]],
            [("image/png",data),("image/gif",gif)])
        (self.root/"corrupt.png").write_bytes(data[:-1]+bytes([data[-1]^1]))
        self.error("read",{"paths":["corrupt.png"]},"--- corrupt.png — ERROR ---\nunable to process image: invalid or unsupported image data")
        with (self.root/"oversized.png").open("wb") as image:
            image.truncate(7*1024*1024)
        self.error("read",{"paths":["oversized.png"]},"--- oversized.png — ERROR ---\nunable to read image at `/workspace/oversized.png`: image is too large to return (7.0 MB; limit 6.0 MB)")

    def test_metadata_only_and_find_command_visibility(self):
        self.f.stop(self.gateway)
        primary=self.f.doc["clients"][0]
        primary["tools"]=["read","file_info","find","search_files","run_command"]
        state=self.f.base/"private-state"
        state.mkdir(mode=0o700)
        jobs=state/"jobs"
        jobs.mkdir(mode=0o700)
        self.f.config=state/"clients.json"
        self.f.audit=state/"audit.jsonl"
        self.f.audit.touch(mode=0o600)
        self.f.doc.update(audit_log=str(self.f.audit),job_state_dir=str(jobs),
            job_profiles={"probe":{"executable":"/usr/bin/true","args":[],
                "timeout_seconds":8,"max_output_bytes":128}})
        self.f.write_config()
        self.gateway=self.f.start()
        self.session=self.f.connect()
        text=self.text("read",{"paths":["notes.txt"]})
        self.assertIn("(file contents need the Read files permission)",text)
        self.assertNotIn("Alpha",text)
        self.assertIn("\nbinary: false\nlines: 3\n",text)
        birth=subprocess.check_output(["/usr/bin/stat","-c","%w",str(self.root/"notes.txt")],text=True,env=dict(os.environ,TZ="UTC")).strip()
        if birth!="-":
            date,clock,offset=birth.split()
            expected=date+"T"+clock[:12]+"Z"
            self.assertEqual(offset,"+0000")
        else:
            st=(self.root/"notes.txt").stat()
            expected=datetime.datetime.fromtimestamp(st.st_ctime_ns//1_000_000_000,datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.")+f"{st.st_ctime_ns%1_000_000_000//1_000_000:03}Z"
        self.assertIn("\ncreated: "+expected+"\n",text)
        self.error("read",{"paths":["src"]},"--- src — ERROR ---\nTOOL_DISABLED: listing folders needs the Browse folders permission.")
        self.error("find",{"query":"x"},"Not authorized or capability unavailable")


def old_control():
    """A separate baseline process, using unchanged legacy grants."""
    f=pf.ProductFeatures()
    f.setUp()
    try:
        f.start()
        session=f.connect()
        tools={t["name"] for t in f.rpc("tools/list",session)[1]["result"]["tools"]}
        assert "read" not in tools and "find" not in tools
        for name,args in [("read",{"paths":["notes.txt"]}),("find",{"query":"x"})]:
            reply=f.rpc("tools/call",session,params={"name":name,"arguments":args})[1]
            assert "error" in reply and reply["error"]["code"] == -32602,reply
        print("OLD_BINARY_READ_FIND_ABSENT")
    finally:
        f.doCleanups()


if __name__=="__main__":
    if sys.argv[1:]==["--old-control"]:
        old_control()
    else:
        unittest.main()
