#!/usr/bin/env python3
"""Interactive isolated extension acceptance. No real ChatGPT session or production state."""
import argparse
import base64
import hashlib
import http.server
import json
import os
from pathlib import Path
import shutil
import ssl
import struct
import subprocess
import tempfile
import threading


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary",type=Path,required=True)
    parser.add_argument("--browser",type=Path,default=Path("/usr/bin/brave-origin"))
    parser.add_argument("--check",action="store_true",help="Verify prepared fixture and native bundle without opening the browser")
    args=parser.parse_args()
    binary=args.binary.resolve(strict=True)
    os.environ["MCP_GATEWAY_BIN"]=str(binary)
    os.umask(0o077)
    import goal_browser_bridge as bridge
    from browser_extension_end_to_end import PAGE,DEST,USER,ASSISTANT
    fixture=bridge.BrowserBridge()
    fixture.setUp()
    server=None
    browser=None
    try:
        with tempfile.TemporaryDirectory(prefix="veyl-browser-preview-") as directory:
            base=Path(directory)
            fixture.arm("2","--compact-every","1")
            cert,key=base/"cert.pem",base/"key.pem"
            subprocess.run(["openssl","req","-x509","-newkey","rsa:2048","-nodes","-days","1",
                "-subj","/CN=chatgpt.com","-addext","subjectAltName=DNS:chatgpt.com","-keyout",key,"-out",cert],
                check=True,capture_output=True,timeout=10)
            pub=subprocess.check_output(["openssl","x509","-in",cert,"-pubkey","-noout"],timeout=5)
            der=subprocess.check_output(["openssl","pkey","-pubin","-outform","DER"],input=pub,timeout=5)
            pin=base64.b64encode(hashlib.sha256(der).digest()).decode()
            banner='<div style="font:18px system-ui;background:#1e293b;color:white;padding:16px"><strong>VEYL LOCAL TEST FIXTURE — NOT LIVE CHATGPT</strong><p>Open the Veyl Goal Companion extension. Click Start + allow fresh chats. The local fixture will simulate two model responses and durable MCP checkpoints. Inspect the popup after the new chat opens. No account or provider request is used.</p></div>'
            turns=[]
            lock=threading.Lock()
            class Handler(http.server.BaseHTTPRequestHandler):
                def log_message(self,*unused):pass
                def do_GET(self):
                    if self.path=="/c/"+fixture.conv:
                        initial=f'<article><div data-message-author-role="user" data-message-id="{USER}">Initial local test goal</div></article><article><div data-message-author-role="assistant" data-message-id="{ASSISTANT}">Ready for Veyl continuation</div><button data-testid="copy-turn-action-button">Copy</button></article>'
                    elif self.path=="/":initial=""
                    else:self.send_error(404);return
                    data=PAGE.replace("<head>", "<head><title>Veyl isolated browser preview</title>").replace("INITIAL",initial).replace("DESTINATION",DEST).replace("<body>","<body>"+banner).encode()
                    self.send_response(200);self.send_header("Content-Type","text/html; charset=utf-8");self.send_header("Content-Length",str(len(data)));self.end_headers();self.wfile.write(data)
                def do_POST(self):
                    if self.path!="/fixture-turn":self.send_error(404);return
                    try:
                        size=int(self.headers["Content-Length"])
                        if not 1<=size<=4096:raise ValueError("size")
                        data=json.loads(self.rfile.read(size))
                        with lock:
                            expected="/c/"+fixture.conv if not turns else "/"
                            if len(turns)>=2 or fixture.goal["id"] not in data["prompt"] or data["path"]!=expected:raise ValueError("scope")
                            fixture.fresh()
                            turns.append(data)
                            print("Local fixture received authorized turn",len(turns),"/ 2",flush=True)
                    except Exception:
                        self.send_error(400);return
                    self.send_response(200);self.send_header("Content-Length","0");self.end_headers()
            server=http.server.ThreadingHTTPServer(("127.0.0.1",0),Handler)
            tls=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);tls.load_cert_chain(cert,key);server.socket=tls.wrap_socket(server.socket,server_side=True)
            threading.Thread(target=server.serve_forever,daemon=True).start()
            extension=Path(__file__).resolve().parents[1]/"browser-extension"
            extid="".join(chr(97+int(x,16)) for x in hashlib.sha256(str(extension).encode()).hexdigest()[:32])
            bundle=fixture.cli("bundle",str(base/"bundle"),extid)
            env=dict(os.environ,HOME=str(base),XDG_CONFIG_HOME=str(base/"config"),XDG_CACHE_HOME=str(base/"cache"))
            for name in ("Brave-Origin","Brave-Browser"):
                host=base/"config"/"BraveSoftware"/name/"NativeMessagingHosts"
                host.mkdir(parents=True,mode=0o700)
                shutil.copyfile(bundle["manifest"],host/"org.veyl.goal_browser.json")
            data=json.dumps({"action":"status","conversation":fixture.conv}).encode()
            response=subprocess.check_output([bundle["wrapper"]],input=struct.pack("<I",len(data))+data,timeout=5)
            assert struct.unpack("<I",response[:4])[0]==len(response)-4
            assert json.loads(response[4:])["status"]=="armed"
            if args.check:
                print("PREVIEW_READY: isolated MCP goal, exact extension ID, private native host bundle, armed goal and native message verified")
                return
            if not env.get("WAYLAND_DISPLAY") and not env.get("DISPLAY"):
                raise RuntimeError("Launch the interactive preview from your desktop terminal; no graphical display is inherited")
            backend="wayland" if env.get("WAYLAND_DISPLAY") else "x11"
            command=[str(args.browser.resolve(strict=True)),"--new-window","--ozone-platform="+backend,
                "--disable-background-networking","--disable-component-update","--disable-sync","--no-proxy-server",
                f"--host-resolver-rules=MAP chatgpt.com 127.0.0.1:{server.server_port}, MAP * ~NOTFOUND, EXCLUDE localhost",
                "--ignore-certificate-errors-spki-list="+pin,"--password-store=basic","--no-first-run",
                "--no-default-browser-check","--disable-extensions-except="+str(extension),"--load-extension="+str(extension),
                "--user-data-dir="+str(base/"browser"),"https://chatgpt.com/c/"+fixture.conv]
            print("Disposable preview; no live ChatGPT login or production configuration.",flush=True)
            print("Extension ID:",extid,flush=True)
            print("Goal:",fixture.goal["id"],flush=True)
            print("Candidate dashboard: http://127.0.0.1:"+str(fixture.f.f.admin)+"/dashboard",flush=True)
            print("Native host and temporary profile:",base,flush=True)
            print("Click the Veyl Goal Companion extension and Start + allow fresh chats. Close the isolated browser or Ctrl+C to stop.",flush=True)
            browser=subprocess.Popen(command,env=env)
            try:browser.wait(timeout=900)
            except (KeyboardInterrupt,subprocess.TimeoutExpired):pass
            finally:
                if browser.poll() is None:
                    browser.terminate()
                    try:browser.wait(timeout=8)
                    except subprocess.TimeoutExpired:browser.kill();browser.wait(timeout=3)
    finally:
        if server is not None:
            server.shutdown();server.server_close()
        fixture.doCleanups()

if __name__=="__main__":
    main()
