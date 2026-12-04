#!/usr/bin/env python3
"""Window projection and explicit local screenshot using a private real compositor."""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import time
import unittest
import wayland_operator as prior

original_report=prior.report
tested_window=False

def cli(env,*args):
    return subprocess.run(["/candidate","platform",*args],env=env,capture_output=True,timeout=8)

def reject(env,*args):
    p=cli(env,*args)
    assert p.returncode!=0 and not p.stdout,(args,p.returncode,p.stderr)

def checked_report(env):
    global tested_window
    status=original_report(env)
    if status["sway"]!="available":
        reject(env,"--desktop-windows")
        reject(env,"--desktop-screenshot","--output","HEADLESS-1","--confirm-capture")
        return status
    if tested_window: return status
    tested_window=True
    with open("/tmp/foot.log","wb") as log:
        # Explicitly scoped to this namespace's authenticated private Wayland
        # endpoint; no host session environment or inherited display socket.
        child=subprocess.Popen(["/usr/bin/foot","--app-id=veyl-fixture","--title=CANARY-private-title",
            "--","/usr/bin/sleep","30"],env=dict(env,TERM="xterm-256color"),stdout=log,stderr=log)
        try:
            until=time.monotonic()+8
            while time.monotonic()<until:
                assert child.poll() is None,Path("/tmp/foot.log").read_text()
                tree=subprocess.run(["/usr/bin/swaymsg","-t","get_tree","-r"],env=env,capture_output=True,text=True,timeout=2)
                if tree.returncode==0 and '"veyl-fixture"' in tree.stdout: break
                time.sleep(.05)
            else: raise AssertionError("Private terminal not mapped: "+Path("/tmp/foot.log").read_text())
            result=cli(env,"--desktop-windows")
            assert result.returncode==0,result.stderr
            row=json.loads(result.stdout)
            assert set(row)=={"authority","windows"} and row["authority"]=="local_operator_only",row
            windows=[w for w in row["windows"] if w["app_id"]=="veyl-fixture"]
            assert len(windows)==1, row
            assert set(windows[0])=={"id","workspace","app_id","focused","floating","rect"},windows
            assert windows[0]["focused"] and windows[0]["rect"]["width"]>0,windows
            assert b"CANARY" not in result.stdout and b"/tmp/" not in result.stdout
            reject(env,"--desktop-screenshot","--output","HEADLESS-1")
            reject(env,"--desktop-screenshot","--output","not-an-output","--confirm-capture")
            reject(dict(env,SWAYSOCK="/tmp/CANARY"),"--desktop-screenshot","--output","HEADLESS-1","--confirm-capture")
            result=cli(env,"--desktop-screenshot","--output","HEADLESS-1","--confirm-capture")
            assert result.returncode==0,result.stderr
            assert result.stdout.startswith(b"\x89PNG\r\n\x1a\n")
            assert struct.unpack(">II",result.stdout[16:24])==(640,480)
            assert result.stdout.endswith(b"IEND\xaeB\x60\x82")
            assert len(result.stdout)<=16*1024*1024
        finally: prior.stop(child)
    return status

class Capture(unittest.TestCase):
    def fixture(self,case):
        script=Path(__file__).resolve()
        cmd=["/usr/bin/bwrap","--unshare-all","--die-with-parent","--new-session","--cap-drop","ALL","--clearenv",
             "--ro-bind","/usr","/usr","--symlink","usr/lib","/lib","--symlink","usr/lib","/lib64",
             "--proc","/proc","--dev","/dev","--tmpfs","/tmp","--tmpfs","/run","--dir","/etc",
             "--setenv","HOME","/tmp","--setenv","PATH","/usr/bin",
             "--ro-bind",str(prior.BIN),"/candidate",
             "--ro-bind",str(script),"/fixture.py",
             "--ro-bind",str(script.with_name("wayland_operator.py")),"/wayland_operator.py",
             "--chdir","/tmp","/usr/bin/python3","-B","/fixture.py","--inside",case]
        result=subprocess.run(cmd,capture_output=True,text=True,timeout=55)
        self.assertEqual(result.returncode,0,result.stderr)

    def test_real_window_and_screenshot(self): self.fixture("sway")
    def test_headless_refusal(self): self.fixture("headless")
    def test_fake_peer_refusal(self): self.fixture("fake")
    def test_backlog_refusal(self): self.fixture("backlog")

if __name__=="__main__":
    if len(sys.argv)==3 and sys.argv[1]=="--inside":
        prior.report=checked_report
        prior.inside(sys.argv[2])
    else: unittest.main(verbosity=2)
