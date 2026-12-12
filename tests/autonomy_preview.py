#!/usr/bin/env python3
"""On-demand loopback preview for personal acceptance. No production state."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import time

from goal_supervisor import ADAPTER


def sha(value):
    return hashlib.sha256(value).hexdigest()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary",type=Path,required=True)
    parser.add_argument("--check",action="store_true",help="Start, seed, validate, then exit")
    args=parser.parse_args()
    binary=args.binary.resolve(strict=True)
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="veyl-autonomy-preview-", delete=args.check) as tmp:
        base=Path(tmp)
        workspace=base/"workspace"
        workspace.mkdir(mode=0o700)
        audit=base/"audit"
        audit.mkdir(mode=0o700)
        (audit/"audit.jsonl").touch(mode=0o600)
        config=base/"clients.json"
        adapter=base/"fixture-adapter"
        adapter.write_text(ADAPTER)
        adapter.chmod(0o700)
        # No inherited provider credentials, production configuration or
        # custom native-sudo opt-in. Retain only the local manager endpoint.
        env={"HOME":str(base),"PATH":"/usr/bin:/bin","LANG":"C.UTF-8",
             "XDG_RUNTIME_DIR":os.environ.get("XDG_RUNTIME_DIR",f"/run/user/{os.getuid()}")}
        tokens={name:secrets.token_hex(32) for name in ("preview-owner","preview-reviewer")}
        expires=int(time.time())+3600
        config.write_text(json.dumps({
            "policy_version":4,"audit_log":str(audit/"audit.jsonl"),
            "admin_listen":"127.0.0.1:0","job_state_dir":str(base/"jobs"),
            "job_profiles":{"check":{"executable":"/usr/bin/cat","args":["expected.txt"],"timeout_seconds":4}},
            "clients":[{"id":name,"root":str(workspace),"token_sha256":sha(token.encode()),
                "expires_at_unix_seconds":expires,"mode":"standard","disabled":False,
                "tools":(["goal_"+n for n in ("create","get","list","update","checkpoint","next","pause","resume","complete","cancel")]
                         if name=="preview-owner" else ["review_run","job_status","job_logs","job_wait","list_jobs"])}
                for name,token in tokens.items()]
        }))
        config.chmod(0o600)
        for name,token in tokens.items():
            (base/(name+".bearer")).write_text(token+"\n")
        def cli(*argv,body=None):
            return subprocess.run([binary,*argv,"--config",config],env=env,input=body,text=True,
                capture_output=True,check=True,timeout=15).stdout.strip()
        (workspace/"expected.txt").write_text("fixture verified\n")
        (workspace/".gitignore").write_text("managed-attempts\n")
        for cmd in [["git","init","-q"],["git","add","expected.txt",".gitignore"],
                    ["git","-c","user.name=Preview","-c","user.email=preview@example.invalid","commit","-qm","fixture"]]:
            subprocess.run(cmd,cwd=workspace,env=env,check=True,timeout=10)
        cli("mode","yolo","preview-owner","--confirm-native")
        goals=[]
        for description in ("two turns preview","ask operator preview","wait cancellation preview"):
            goals.append(json.loads(cli("goal","create","--client","preview-owner",body=json.dumps({
                "description":description,"request_id":description,"require_review":True,
                "acceptance_criteria":[{"description":"Independent check passes"}]}))))
        with (base/"gateway.log").open("w+") as log:
            process=subprocess.Popen([binary,"http","--listen","127.0.0.1:0","--config",config],
                env=env,stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=log)
            try:
                for _ in range(200):
                    if process.poll() is not None:
                        raise RuntimeError("Isolated preview exited; inspect gateway startup")
                    trace=(base/"gateway.log").read_text()
                    admin=re.search(r"ADMIN_HTTP_LISTEN=127\.0\.0\.1:(\d+)",trace)
                    mcp=re.search(r"MCP_HTTP_LISTEN=127\.0\.0\.1:(\d+)",trace)
                    if admin and mcp: break
                    time.sleep(.05)
                else: raise RuntimeError("Isolated preview did not become ready")
                if args.check:
                    import urllib.request
                    with urllib.request.urlopen(f"http://127.0.0.1:{admin[1]}/dashboard/login",timeout=5) as response:
                        assert response.status==200
                    assert len(json.loads(cli("goal","list"))["goals"])==3
                    print("PREVIEW_READY: three disposable goals, loopback admin/MCP, no production state")
                    return
                print("Open:",f"http://127.0.0.1:{admin[1]}/dashboard",flush=True)
                print("Pairing code:",cli("dashboard","pair").removeprefix("PAIRING_TOKEN="),flush=True)
                print("Goals → select a fixture → Start autonomous run",flush=True)
                print("Approved absolute executable:",adapter,flush=True)
                print("Exact SHA-256:",sha(adapter.read_bytes()),flush=True)
                print("For operator question answer exactly: Use verified fixture",flush=True)
                print("Temporary state:",base,flush=True)
                print("Review check profile: check; reviewer: preview-reviewer",flush=True)
                print("Disable autonomy before Ctrl+C. Manual preview state is preserved under the printed temporary directory. No provider charges.",flush=True)
                while process.poll() is None:
                    time.sleep(1)
            except KeyboardInterrupt:
                pass
            finally:
                if process.poll() is None:
                    process.terminate()
                    try: process.wait(timeout=8)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait(timeout=3)

if __name__=="__main__":
    main()
