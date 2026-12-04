#!/usr/bin/env python3
"""Real private Sway observation; no messages to the host GUI."""
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest
import wayland_operator as prior

def observe(env):
    result = subprocess.run(["/candidate","platform","--desktop-observe"],env=env,capture_output=True,text=True,timeout=5)
    return result

def checked_report(env):
    status = original_report(env)
    result = observe(env)
    if status["sway"] != "available":
        assert result.returncode != 0, result.stdout
        assert not result.stdout, result.stdout
    else:
        assert result.returncode == 0,result.stderr
        data = json.loads(result.stdout)
        assert set(data) == {"authority","outputs","workspaces"},data
        assert data["authority"] == "local_operator_only"
        assert data["outputs"], data
        assert any(o["active"] and o["rect"]["width"] == 640 and o["rect"]["height"] == 480 for o in data["outputs"]),data
        assert data["workspaces"],data
        for o in data["outputs"]:
            assert set(o) == {"name","active","rect"},o
        for w in data["workspaces"]:
            assert set(w) == {"num","focused","visible","output","rect"},w
        assert any(w["focused"] for w in data["workspaces"]),data
        assert not any(x in result.stdout + result.stderr for x in ("/run/","/tmp/","CANARY")),result.stdout
    return status

original_report = prior.report

class DesktopObservation(unittest.TestCase):
    def fixture(self,case):
        script=Path(__file__).resolve()
        cmd=["/usr/bin/bwrap","--unshare-all","--die-with-parent","--new-session",
             "--cap-drop","ALL","--clearenv","--ro-bind","/usr","/usr",
             "--symlink","usr/lib","/lib","--symlink","usr/lib","/lib64",
             "--proc","/proc","--dev","/dev","--tmpfs","/tmp","--tmpfs","/run",
             "--dir","/etc","--setenv","HOME","/tmp","--setenv","PATH","/usr/bin",
             "--ro-bind",str(prior.BIN),"/candidate",
             "--ro-bind",str(script),"/fixture.py",
             "--ro-bind",str(script.with_name("wayland_operator.py")),"/wayland_operator.py",
             "--chdir","/tmp","/usr/bin/python3","-B","/fixture.py","--inside",case]
        result=subprocess.run(cmd,capture_output=True,text=True,timeout=45)
        self.assertEqual(result.returncode,0,result.stderr)

    def test_no_display(self): self.fixture("headless")
    def test_untrusted_peer(self): self.fixture("fake")
    def test_bounded_backlog(self): self.fixture("backlog")
    def test_real_private_sway(self): self.fixture("sway")

if __name__ == "__main__":
    if len(sys.argv)==3 and sys.argv[1]=="--inside":
        prior.report=checked_report
        prior.inside(sys.argv[2])
    else:
        unittest.main(verbosity=2)
