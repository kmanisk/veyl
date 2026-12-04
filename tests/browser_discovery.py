#!/usr/bin/env python3
"""Native loopback CDP discovery with a private real Brave browser fixture."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread

BIN=Path(os.environ.get("MCP_GATEWAY_BIN","/candidate")).resolve()

def cli(port,confirm=True):
    args=[str(BIN),"platform","--browser-tabs","--port",str(port)]
    if confirm: args.append("--confirm-browser")
    return subprocess.run(args,capture_output=True,text=True,timeout=5)

@contextmanager
def private_profile():
    # Chromium descendants may write briefly after the parent exits. The
    # enclosing bwrap PID namespace and private tmpfs own their teardown.
    assert os.environ.get("VEYL_BROWSER_FIXTURE_ISOLATED")=="1"
    assert any(line.split()[4]=="/tmp" and line.split(" - ",1)[1].startswith("tmpfs ")
               for line in Path("/proc/self/mountinfo").read_text().splitlines())
    yield tempfile.mkdtemp(prefix="browser-fixture-",dir="/tmp")

def real_browser():
    with private_profile() as tmp:
        root=Path(tmp)
        profile=root/"profile"
        profile.mkdir(mode=0o700)
        log=root/"browser.log"
        env={"HOME":str(root),"XDG_CONFIG_HOME":str(root/"config"),"XDG_RUNTIME_DIR":str(root),"PATH":"/usr/bin","LC_ALL":"C.UTF-8"}
        browser="/opt/brave-origin-bin/brave"
        args=[browser,"--headless","--incognito","--ozone-platform=headless","--disable-gpu",
              "--disable-background-networking","--disable-component-update","--disable-extensions",
              "--no-proxy-server","--password-store=basic","--no-first-run","--no-default-browser-check",
              "--remote-debugging-port=0","--user-data-dir="+str(profile),"about:blank"]
        with log.open("wb") as stream:
            child=subprocess.Popen(args,env=env,stdout=stream,stderr=stream)
            try:
                deadline=time.monotonic()+15
                while time.monotonic()<deadline:
                    assert child.poll() is None,log.read_text()[-4000:]
                    try:
                        port=int((profile/"DevToolsActivePort").read_text().splitlines()[0])
                        break
                    except (FileNotFoundError,ValueError,IndexError): time.sleep(.05)
                else: raise AssertionError(log.read_text()[-4000:])
                # CDP listening can precede creation of the initial tab. Wait for
                # independent readiness evidence from this disposable endpoint.
                import urllib.request
                deadline=time.monotonic()+10
                while time.monotonic()<deadline:
                    assert child.poll() is None,log.read_text()[-4000:]
                    try:
                        with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list",timeout=1) as response:
                            targets=json.load(response)
                        if any(row.get("type")=="page" for row in targets): break
                    except OSError: pass
                    time.sleep(.05)
                else: raise AssertionError("Private browser never created its initial tab: "+log.read_text()[-2000:])
                result=cli(port)
                assert result.returncode==0,result.stderr
                data=json.loads(result.stdout)
                assert data["authority"]=="local_operator_only",data
                assert data["source"]=="operator_selected_cdp",data
                assert data["pages"],data
                assert all(set(row)=={"id","origin"} for row in data["pages"]),data
                assert any(row["origin"] is None for row in data["pages"]),data
                assert cli(port,False).returncode!=0
            finally:
                if child.poll() is None:
                    child.terminate()
                    try:child.wait(timeout=5)
                    except subprocess.TimeoutExpired:child.kill();child.wait(timeout=5)

class Discovery(unittest.TestCase):
    def test_real_private_browser(self):
        browser=Path("/opt/brave-origin-bin/brave")
        self.assertTrue(browser.is_file(),"Real browser required for positive acceptance")
        cmd=["/usr/bin/bwrap","--unshare-all","--die-with-parent","--new-session","--cap-drop","ALL",
             "--clearenv","--ro-bind","/usr","/usr","--symlink","usr/lib","/lib",
             "--symlink","usr/lib","/lib64","--proc","/proc","--dev","/dev",
             "--tmpfs","/tmp","--tmpfs","/run","--dir","/etc","--dir","/opt",
             "--ro-bind","/opt/brave-origin-bin","/opt/brave-origin-bin",
             "--setenv","HOME","/tmp","--setenv","PATH","/usr/bin",
             "--setenv","VEYL_BROWSER_FIXTURE_ISOLATED","1",
             "--ro-bind",str(BIN),"/candidate","--ro-bind",str(Path(__file__).resolve()),"/fixture.py",
             "--chdir","/tmp","/usr/bin/python3","-B","/fixture.py","--inside"]
        p=subprocess.run(cmd,capture_output=True,text=True,timeout=30)
        self.assertEqual(p.returncode,0,p.stderr)

    def test_fixed_route_and_redaction(self):
        requests=[]
        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                requests.append((self.path,self.headers.get("Authorization"),self.headers.get("Cookie")))
                body=json.dumps([{"id":"ABC","type":"page","url":"https://example.test/private?secret=hidden","title":"secret","webSocketDebuggerUrl":"ws://secret"}]).encode()
                self.send_response(200); self.send_header("Content-Length",str(len(body)));self.end_headers();self.wfile.write(body)
            def log_message(self,*args):pass
        with ThreadingHTTPServer(("127.0.0.1",0),Handler) as server:
            thread=Thread(target=server.serve_forever,daemon=True);thread.start()
            try:
                self.assertNotEqual(cli(server.server_port,False).returncode,0)
                self.assertEqual(requests,[])
                r=cli(server.server_port)
                self.assertEqual(r.returncode,0,r.stderr)
                self.assertEqual(json.loads(r.stdout)["pages"],[{"id":"ABC","origin":"https://example.test"}])
                self.assertEqual(requests,[("/json/list",None,None)])
            finally:server.shutdown();thread.join()

    def test_redirect_and_oversize_refused(self):
        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                if self.server.redirect:
                    self.send_response(302);self.send_header("Location","http://127.0.0.1:1/private");self.end_headers()
                else:
                    self.send_response(200);self.send_header("Content-Length",str(262145));self.end_headers()
                    try:self.wfile.write(b"x"*262145)
                    except (BrokenPipeError,ConnectionResetError):pass
            def log_message(self,*args):pass
        with ThreadingHTTPServer(("127.0.0.1",0),Handler) as server:
            thread=Thread(target=server.serve_forever,daemon=True);thread.start()
            try:
                for flag in (True,False):
                    server.redirect=flag
                    r=cli(server.server_port)
                    self.assertNotEqual(r.returncode,0,r.stdout)
                    self.assertEqual(r.stdout,"")
            finally:server.shutdown();thread.join()

if __name__=="__main__":
    if sys.argv[1:]==["--inside"]:real_browser()
    else:unittest.main(verbosity=2)
