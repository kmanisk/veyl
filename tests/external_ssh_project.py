#!/usr/bin/env python3
"""Real disposable OpenSSH transport and scoped remote Veyl helper tests.
No host service, installed keys, sudo, public listener or real user data.
"""
import getpass
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import unittest

BIN=Path(os.environ["MCP_GATEWAY_BIN"]).resolve()

class SSHProject(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix="veyl-ssh-project-",dir=Path.home()/".local/share/veyl-development")
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)
        self.workspace=self.root/"workspace"
        self.workspace.mkdir(mode=0o700)
        (self.workspace/"hello.txt").write_text("External SSH fixture\n")
        (self.root/"outside.txt").write_text("OUTSIDE-SCOPE")
        (self.workspace/"link").symlink_to(self.root/"outside.txt")
        os.link(self.root/"outside.txt",self.workspace/"hardlink")
        os.mkfifo(self.workspace/"fifo")
        (self.workspace/"big").write_bytes(b"a"*65537)
        (self.workspace/"binary").write_bytes(b"\xff")
        for name in ("host","client","wrong"):
            subprocess.run(["/usr/bin/ssh-keygen","-q","-t","ed25519","-N","","-f",
                str(self.root/name)],check=True,timeout=5,capture_output=True)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1",0))
            self.port=sock.getsockname()[1]
        authorized=self.root/"authorized_keys"
        authorized.write_text("restrict "+(self.root/"client.pub").read_text())
        authorized.chmod(0o600)
        cfg=self.root/"sshd_config"
        cfg.write_text(f"""Port {self.port}
ListenAddress 127.0.0.1
HostKey {self.root}/host
PidFile {self.root}/sshd.pid
AuthorizedKeysFile {authorized}
PasswordAuthentication no
KbdInteractiveAuthentication no
PubkeyAuthentication yes
AuthenticationMethods publickey
UsePAM no
PermitRootLogin no
AllowUsers {getpass.getuser()}
AllowTcpForwarding no
AllowAgentForwarding no
X11Forwarding no
PermitTTY no
StrictModes yes
LogLevel VERBOSE
PerSourcePenalties no
""")
        log=(self.root/"sshd.log").open("wb")
        self.addCleanup(log.close)
        self.server=subprocess.Popen(["/usr/bin/sshd","-D","-e","-f",str(cfg)],
            stdout=subprocess.DEVNULL,stderr=log,start_new_session=True)
        self.addCleanup(self.stop)
        for _ in range(80):
            if self.server.poll() is not None:
                self.fail("Unprivileged sshd failed: "+(self.root/"sshd.log").read_text())
            try:
                with socket.create_connection(("127.0.0.1",self.port),timeout=.1):
                    break
            except OSError:time.sleep(.05)
        else:self.fail("Disposable sshd not listening")
        self.known=self.root/"known_hosts"
        self.known.write_text(f"[127.0.0.1]:{self.port} "+(self.root/"host.pub").read_text())
        self.known.chmod(0o600)
        self.project=self.root/"project.json"
        self.settings={"host":"127.0.0.1","user":getpass.getuser(),"port":self.port,
            "identity_file":str(self.root/"client"),"known_hosts_file":str(self.known),
            "remote_veyl":str(BIN),"workspace":str(self.workspace)}
        self.write_project()
    def stop(self):
        if self.server.poll() is None:
            self.server.terminate()
            try:self.server.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self.server.kill();self.server.wait(timeout=3)
    def write_project(self,**changes):
        self.project.write_text(json.dumps(self.settings|changes))
        self.project.chmod(0o600)
    def invoke(self,path,expected=True):
        result=subprocess.run([str(BIN),"ssh-project","read","--project",str(self.project),
            "--path",path],capture_output=True,timeout=20)
        if expected:
            self.assertEqual(result.returncode,0,(result.stderr,(self.root/"sshd.log").read_text()))
        else:
            self.assertNotEqual(result.returncode,0,result.stdout)
            self.assertEqual(result.stdout,b"")
        return result
    def test_real_ssh_read_and_scope(self):
        self.assertEqual(self.invoke("hello.txt").stdout,b"External SSH fixture\n")
        for path in ("../outside.txt","/etc/passwd","link","hardlink","fifo","big","binary","missing"):
            with self.subTest(path=path):self.invoke(path,False)
        # The file argument is only a JSON path, never a remote shell argument.
        literal="literal; touch SHOULD_NOT_EXIST"
        (self.workspace/literal).write_text("literal file")
        self.assertEqual(self.invoke(literal).stdout,b"literal file")
        self.assertFalse((self.workspace/"SHOULD_NOT_EXIST").exists())
        self.assertEqual((self.root/"outside.txt").read_text(),"OUTSIDE-SCOPE")
    def test_host_key_authentication_and_config_fencing(self):
        self.invoke("hello.txt")
        self.known.write_text(f"[127.0.0.1]:{self.port} "+(self.root/"wrong.pub").read_text())
        self.invoke("hello.txt",False)
        self.known.write_text(f"[127.0.0.1]:{self.port} "+(self.root/"host.pub").read_text())
        self.write_project(identity_file=str(self.root/"wrong"))
        self.invoke("hello.txt",False)
        self.write_project(host="-oProxyCommand=id")
        self.invoke("hello.txt",False)
        self.write_project(workspace=str(self.workspace)+";id")
        self.invoke("hello.txt",False)
        self.write_project()
        self.project.chmod(0o644)
        self.invoke("hello.txt",False)
        self.project.chmod(0o600)
        self.invoke("hello.txt")
    def test_read_only_mcp_session(self):
        requests=[
            {"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}},
            {"jsonrpc":"2.0","method":"notifications/initialized"},
            {"jsonrpc":"2.0","id":2,"method":"tools/list"},
            {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"read_file","arguments":{"path":"hello.txt"}}},
            {"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"read_file","arguments":{"path":"../outside.txt"}}},
            {"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"run_command","arguments":{"command":"id"}}},
            {"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"read_file","arguments":{"path":"hello.txt","workspace":"/"}}},
        ]
        result=subprocess.run([str(BIN),"ssh-project","mcp","--project",str(self.project)],
            input="".join(json.dumps(r)+"\n" for r in requests),text=True,capture_output=True,timeout=30)
        self.assertEqual(result.returncode,0,result.stderr)
        rows={r["id"]:r for r in map(json.loads,result.stdout.splitlines())}
        self.assertEqual([t["name"] for t in rows[2]["result"]["tools"]],["read_file"])
        self.assertFalse(rows[3]["result"]["isError"])
        self.assertEqual(rows[3]["result"]["content"][0]["text"],"External SSH fixture\n")
        for i in (4,5,6):
            self.assertTrue("error" in rows[i] or rows[i]["result"]["isError"],rows[i])
        self.assertNotIn("OUTSIDE-SCOPE",result.stdout)

if __name__=="__main__":unittest.main(verbosity=2)
