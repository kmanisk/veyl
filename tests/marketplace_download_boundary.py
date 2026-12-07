#!/usr/bin/env python3
"""Downloader boundary through actual paired local API and disposable listeners."""
import json
import socket
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import product_features as pf

class DownloaderBoundary(unittest.TestCase):
    def setUp(self):
        self.f=pf.ProductFeatures()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.f.start()
        self.headers=self.f.pair()
        self.before=self.f.config.read_bytes()
        self.listener=socket.socket()
        self.listener.bind(("127.0.0.1",0))
        self.listener.listen(8)
        self.listener.settimeout(.1)
        self.hits=[]
        self.stop=threading.Event()
        def accept():
            while not self.stop.is_set():
                try:
                    peer,_=self.listener.accept()
                except TimeoutError:
                    continue
                with peer:
                    self.hits.append(True)
        self.thread=threading.Thread(target=accept)
        self.thread.start()
        self.addCleanup(self.close_listener)

    def close_listener(self):
        self.stop.set()
        self.thread.join(2)
        self.listener.close()

    def attempt(self,**params):
        status,_,body=self.f.request(self.f.admin,"POST","/api/dashboard/marketplace/install",
            dict(id="download-check",kind="npm",package="demo",version="1.0.0",confirm=True,**params),**self.headers)
        self.assertEqual(status,200,body)
        op_id=json.loads(body)["op_id"]
        deadline=time.monotonic()+15
        while time.monotonic()<deadline:
            status,_,body=self.f.request(self.f.admin,"GET","/api/dashboard/marketplace/state",**self.headers)
            self.assertEqual(status,200,body)
            for op in json.loads(body)["operations"]:
                if op["op_id"]==op_id and op["done"]:
                    self.assertEqual(op["phase"],"failed",op)
                    self.assertEqual(self.f.config.read_bytes(),self.before)
                    return op["error"]
            time.sleep(.02)
        self.fail("Operation did not complete")
    def mirror(self,body=None,location=None):
        requests=[]
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*args):pass
            def do_GET(self):
                requests.append(self.path)
                if location:
                    self.send_response(302)
                    self.send_header("Location",location)
                    self.end_headers()
                else:
                    self.send_response(200)
                    self.send_header("Content-Length",str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
        server=ThreadingHTTPServer(("127.0.0.1",0),Handler)
        t=threading.Thread(target=server.serve_forever,daemon=True)
        t.start()
        self.addCleanup(lambda:(server.shutdown(),server.server_close(),t.join(2)))
        return f"http://127.0.0.1:{server.server_port}",requests

    def test_https_literal_and_name_denied_before_network(self):
        port=self.listener.getsockname()[1]
        for host in ("127.0.0.1","localhost","localhost.localdomain","127.1","2130706433","0x7f000001"):
            with self.subTest(host=host):
                err=self.attempt(registry_url=f"https://{host}:{port}")
                self.assertEqual(self.hits,[],host)
                self.assertIn("artifact",err.lower(),err)

    def test_metadata_cannot_select_another_loopback_origin(self):
        port=self.listener.getsockname()[1]
        for url in (f"http://127.0.0.1:{port}/x.tgz",f"https://127.0.0.1:{port}/x.tgz"):
            with self.subTest(url=url):
                meta=json.dumps({"name":"demo","version":"1.0.0","dist":{"tarball":url,"integrity":"sha512-"+"A"*86+"=="}}).encode()
                base,requests=self.mirror(body=meta)
                err=self.attempt(registry_url=base)
                self.assertEqual(requests,["/demo/1.0.0"])
                self.assertIn("artifact",err.lower(),err)
                self.assertEqual(self.hits,[])

    def test_explicit_local_redirect_is_not_followed(self):
        port=self.listener.getsockname()[1]
        base,requests=self.mirror(location=f"http://127.0.0.1:{port}/x.tgz")
        err=self.attempt(url=base+"/redirect.tgz",sha256="0"*64)
        self.assertEqual(requests,["/redirect.tgz"])
        self.assertIn("redirect",err.lower(),err)
        self.assertEqual(self.hits,[])

if __name__=="__main__":unittest.main(verbosity=2)
