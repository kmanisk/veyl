#!/usr/bin/env python3
"""Actual unpacked extension + native host + disposable HTTPS ChatGPT UI fixture.
The local test certificate and required host permission exist only in the test
profile. No provider account, external request or real model is involved.
"""
import base64
import hashlib
import http.server
import json
import os
from pathlib import Path
import secrets
import shutil
import ssl
import subprocess
import tempfile
import threading
import unittest
import uuid

import goal_browser_bridge as bridge
import product_features as product

DEST="aaaaaaaa-1111-4111-8111-111111111111"
USER="bbbbbbbb-2222-4222-8222-222222222222"
ASSISTANT="cccccccc-3333-4333-8333-333333333333"

PAGE="""<!doctype html><meta charset="utf-8"><body><main id="messages">INITIAL</main>
<form><textarea id="prompt-textarea"></textarea><button data-testid="send-button" disabled>Send</button></form>
<script>
const input=document.querySelector("#prompt-textarea"),button=document.querySelector('[data-testid="send-button"]');
input.addEventListener("input",()=>button.disabled=!input.value.trim());
function add(role,id,text,complete=false){
 const article=document.createElement("article"),node=document.createElement("div"),body=document.createElement("p");
 node.dataset.messageAuthorRole=role;node.dataset.messageId=id;
 body.className="whitespace-pre-wrap";body.textContent=text;node.append(body);article.append(node);
 if(complete){const copy=document.createElement("button");copy.dataset.testid="copy-turn-action-button";copy.textContent="Copy";article.append(copy);}
 messages.append(article);
}
document.querySelector("form").addEventListener("submit",async e=>{
 e.preventDefault();if(!input.value.trim()||button.disabled)return;
 const prompt=input.value,id=crypto.randomUUID(),path=location.pathname;
 if(path==="/")history.pushState({},"","/c/DESTINATION");
 add("user",id,prompt);input.value="";button.disabled=true;
 const stop=document.createElement("button");stop.dataset.testid="stop-button";document.body.append(stop);
 const r=await fetch("/fixture-turn",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({prompt,path,id})});
 if(!r.ok){const err=document.createElement("p");err.setAttribute("role","alert");err.textContent="Fixture rejected";document.body.append(err);return;}
 stop.remove();add("assistant",crypto.randomUUID(),"Verified fixture response",true);
});
</script></body>"""

class EndToEnd(unittest.TestCase):
    def test_actual_extension_automatic_compaction(self):
        self.integrated(False)

    def test_actual_project_rotation(self):
        self.integrated(True)

    def test_wrong_project_link_refuses_without_reservation(self):
        self.integrated(True, wrong_link=True)

    def test_generation_slot_transfers_through_project_rotation(self):
        self.integrated(True, generation_queue=True)

    def test_safe_reload_preserves_paused_enrollment_and_draft(self):
        self.integrated(True, safe_reload=True)

    def test_safe_reload_on_current_provider_shell_preserves_draft_and_budget(self):
        self.integrated(False, safe_reload="shell")

    def test_reopen_closed_standard_chat(self):
        self.integrated(False, safe_reopen=True)

    def test_reopen_closed_project_chat(self):
        self.integrated(True, safe_reopen=True)

    def test_reopen_closed_project_chat_in_background(self):
        self.integrated(True, safe_reopen=True, background_reopen=True)

    def test_pin_selection_through_actual_extension_and_native_host(self):
        self.integrated(True, pin_selection=True)

    def test_pin_selection_with_observed_provider_shell_and_multiline_choices(self):
        self.integrated(True, pin_selection="shell")

    def test_actual_extension_saves_latest_visible_turn_to_paired_dashboard(self):
        self.integrated(True, capture_transcript=True)

    def test_current_provider_shell_saves_visible_turn_key(self):
        self.integrated(True, capture_transcript="shell")

    def integrated(self, project, wrong_link=False, generation_queue=False, safe_reload=False, safe_reopen=False, background_reopen=False, pin_selection=False, capture_transcript=False):
        fixture=bridge.BrowserBridge()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        if generation_queue:
            f=fixture.f.f;headers=f.pair()
            code,_,body=f.request(f.admin,"POST","/api/dashboard/goal-browser",
                {"action":"set_generation_limit","generation_limit":1,"confirm":True},**headers)
            self.assertEqual(code,200,body)
        scope="g-p-"+"a"*32
        prefix="/g/"+scope+"-fixture" if project else ""
        source=prefix+"/c/"+fixture.conv
        home=prefix+"/project" if project else "/"
        if project:
            f=fixture.f.f
            headers=f.pair()
            status,_,body=f.request(f.admin,"POST","/api/dashboard/goal-browser",
                {"action":"arm","goal_id":fixture.goal["id"],"conversation":"https://chatgpt.com"+source,
                 "turns":2,"seconds":600,"compact_every":1,"confirm":True},**headers)
            self.assertEqual(status,200,body)
            self.assertEqual(fixture.cli("status")["project_scope"],scope)
        else:
            fixture.arm("2","--compact-every","1")
        base=Path(self.enterContext(tempfile.TemporaryDirectory(prefix="veyl-integrated-browser-")))
        cert,key=base/"cert.pem",base/"key.pem"
        subprocess.run(["openssl","req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN=chatgpt.com","-addext","subjectAltName=DNS:chatgpt.com","-keyout",key,"-out",cert],capture_output=True,check=True,timeout=10)
        pub=subprocess.check_output(["openssl","x509","-in",cert,"-pubkey","-noout"],timeout=5)
        der=subprocess.check_output(["openssl","pkey","-pubin","-outform","DER"],input=pub,timeout=5)
        pin=base64.b64encode(hashlib.sha256(der).digest()).decode()
        turns=[]
        loads=[]
        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self,*args):pass
            def do_GET(self):
                if self.path==source:
                    loads.append(self.path)
                    initial=f'<article><div data-message-author-role="user" data-message-id="{USER}">Initial fixture</div></article><article><div data-message-author-role="assistant" data-message-id="{ASSISTANT}">Ready</div><button data-testid="copy-turn-action-button">Copy</button></article>'
                    if capture_transcript:
                        initial = initial.replace("Initial fixture</div>", '<p class="whitespace-pre-wrap">Initial fixture λ</p></div>')
                        initial = initial.replace("Ready</div>", '<p class="markdown">Ready &lt;literal&gt;</p></div>')
                    if project:
                        link="/g/g-p-"+"b"*32+"/project" if wrong_link else home
                        initial=f'<nav><a href="{link}">Fixture project</a></nav>'+initial
                elif self.path==home:initial=""
                else:self.send_error(404);return
                page=PAGE.replace("INITIAL",initial).replace("DESTINATION",DEST)
                if project:
                    page=page.replace('if(path==="/")history.pushState({},"","/c/'+DEST+'");',
                        'if(path==='+json.dumps(home)+')history.pushState({},"",'+json.dumps(prefix+"/c/"+DEST)+');')
                page=page.encode()
                self.send_response(200);self.send_header("Content-Type","text/html; charset=utf-8");self.send_header("Content-Length",str(len(page)));self.end_headers();self.wfile.write(page)
            def do_POST(self):
                if self.path!="/fixture-turn":self.send_error(404);return
                try:
                    size=int(self.headers["Content-Length"])
                    if not 1<=size<=4096:raise ValueError("size")
                    data=json.loads(self.rfile.read(size))
                    if fixture.goal["id"] not in data["prompt"] or data["path"] not in (source,home):raise ValueError("scope")
                    turns.append(data)
                    fixture.fresh()
                except Exception:
                    self.send_error(400);return
                self.send_response(200);self.send_header("Content-Length","0");self.end_headers()
        server=http.server.ThreadingHTTPServer(("127.0.0.1",0),Handler)
        tls=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);tls.load_cert_chain(cert,key);server.socket=tls.wrap_socket(server.socket,server_side=True)
        thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        self.addCleanup(server.server_close);self.addCleanup(server.shutdown)
        extension=base/"extension";shutil.copytree(Path(__file__).resolve().parents[1]/"browser-extension",extension)
        manifest=extension/"manifest.json";value=json.loads(manifest.read_text())
        value["host_permissions"]=value.pop("optional_host_permissions");manifest.write_text(json.dumps(value))
        browser=os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave-origin")
        self.assertTrue(browser)
        script=Path(__file__).with_name("browser_extension_end_to_end.mjs")
        result=subprocess.run(["node",script,browser],input=json.dumps({"binary":str(product.BIN),"config":str(fixture.f.f.config),"conversation":fixture.conv,"goal":fixture.goal["id"],"destination":DEST,"extension":str(extension),"port":server.server_port,"pin":pin,"source":source,"project_scope":scope if project else None,"expect_park":wrong_link,"generation_queue":generation_queue,"safe_reload":safe_reload,"safe_reopen":safe_reopen,"background_reopen":background_reopen,"pin_selection":pin_selection,"capture_transcript":capture_transcript}),text=True,capture_output=True,timeout=75)
        self.assertEqual(result.returncode,0,result.stdout+"\n"+result.stderr)
        if capture_transcript:
            status = fixture.cli("status", fixture.conv)
            self.assertTrue(status["paused"])
            self.assertEqual(status["remaining"], 2)
            self.assertEqual(status["delivery"]["phase"], "ready")
            self.assertEqual(turns, [])
            f = fixture.f.f
            path = "/api/dashboard/goal-session/transcript?goal_id=" + fixture.goal["id"]
            code, _, body = f.request(f.admin, "GET", path, **f.pair())
            self.assertEqual(code, 200, body)
            captured = json.loads(body)["turns"]
            self.assertEqual(len(captured), 1)
            expected = ("Question", "Answer") if capture_transcript == "shell" else ("Initial fixture λ", "Ready <literal>")
            self.assertEqual((captured[0]["user_text"], captured[0]["assistant_text"]), expected)
            identity = "turn_key" if capture_transcript == "shell" else "message_pair"
            reference = DEST if capture_transcript == "shell" else ASSISTANT
            self.assertEqual(captured[0]["provider_identity"], identity)
            self.assertEqual(captured[0]["provider_reference"], reference)
            print(result.stdout, end="")
            return
        if pin_selection:
            state=fixture.cli("status",fixture.conv)
            expected_model = "Current test model" if pin_selection == "shell" else "Verified fixture"
            self.assertEqual(state["selection"],{"model":expected_model,"effort":"max"})
            self.assertEqual(state["project_scope"],scope)
            self.assertTrue(state["paused"])
            self.assertEqual(state["remaining"],2)
            self.assertEqual(turns,[])
            print(result.stdout,end="")
            return
        if safe_reopen:
            self.assertEqual(turns,[])
            self.assertEqual(loads,[source,source,source] if background_reopen else [source,source])
            state=fixture.cli("status",fixture.conv)
            self.assertTrue(state["paused"])
            self.assertEqual(state["remaining"],2)
            self.assertEqual(state["delivery"]["phase"],"ready")
            self.assertEqual(state.get("project_scope"),scope if project else None)
            print(result.stdout,end="")
            return
        if safe_reload:
            self.assertEqual(turns,[])
            self.assertEqual(loads,[source,source])
            state=fixture.cli("status",fixture.conv)
            self.assertTrue(state["paused"])
            self.assertEqual(state["remaining"],2)
            self.assertEqual(state["delivery"]["phase"],"ready")
            self.assertEqual(state.get("project_scope"),scope if project else None)
            print(result.stdout,end="")
            return
        if wrong_link:
            self.assertEqual([t["path"] for t in turns],[source])
            state=fixture.cli("status",fixture.conv)
            self.assertEqual(state["remaining"],1)
            self.assertEqual(state["delivery"]["phase"],"delivered")
            print(result.stdout,end="")
            return
        self.assertEqual([t["path"] for t in turns],[source,home])
        state=fixture.cli("status",DEST)
        if project:self.assertEqual(state["project_scope"],scope)
        self.assertEqual(state["goal"],fixture.goal["id"]);self.assertEqual(state["remaining"],0)
        self.assertEqual(state["delivery"]["phase"],"bootstrap_delivered")
        if generation_queue:self.assertNotIn("slot",state)
        print(result.stdout,end="")

if __name__=="__main__":
    unittest.main(verbosity=2)
