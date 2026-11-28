"""Real isolated unified-service updater: active-job refusal, upgrade, rollback."""
import hashlib
import http.client
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess as sp
import sys
import time

base=Path(sys.argv[1])
candidate=Path(sys.argv[2]).resolve()
previous=Path(sys.argv[3]).resolve()
home=base/"home"
assert Path.home()==home and os.environ["XDG_RUNTIME_DIR"]==str(base/"run")
assert os.environ["DBUS_SESSION_BUS_ADDRESS"].startswith("unix:path=/tmp/")
assert os.environ["SYSTEMD_UNIT_PATH"]==f"{base}/units:{home}/.config/systemd/user"
bindir=home/".local/bin"
bindir.mkdir(mode=0o700,parents=True)
installed=bindir/"veyl"
shutil.copy2(previous,installed)
for name in ("mcp-gateway","veyl-monitor"):
    (bindir/name).symlink_to("veyl")
workspace=base/"workspace"
workspace.mkdir(mode=0o700)
state=home/".local/state/veyl"
state.mkdir(mode=0o700,parents=True)
for sub in ("audit","jobs","skills"): (state/sub).mkdir(mode=0o700)
audit=state/"audit/events.jsonl"
audit.touch(mode=0o600)
bearer="b5"*32
cfg=state/"clients.json"
cfg.write_text(json.dumps({"policy_version":4,"default_mode":"standard","audit_log":str(audit),
    "job_state_dir":str(state/"jobs"),"skills_dir":str(state/"skills"),"admin_listen":"127.0.0.1:0",
    "job_profiles":{"sleep":{"executable":"/usr/bin/sleep","args":["25"],"timeout_seconds":30}},
    "clients":[{"id":"update-probe","root":str(workspace),"mode":"standard","disabled":False,
        "token_sha256":hashlib.sha256(bearer.encode()).hexdigest(),"expires_at_unix_seconds":int(time.time())+600,
        "tools":["read_file","job_start","job_status","job_cancel"]}]}))
cfg.chmod(0o600)
initial=cfg.read_bytes()
with socket.socket() as s:
    s.bind(("127.0.0.1",0)); port=s.getsockname()[1]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def bundle(dir,exe):
    dir.mkdir(mode=0o700)
    shutil.copy2(exe,dir/"veyl")
    (dir/"SHA256SUMS").write_text(f"{sha(dir/'veyl')}  veyl\n")
    return dir
good=bundle(base/"good",candidate)
def cli(exe,*args,ok=True,timeout=50):
    r=sp.run([exe,*args],capture_output=True,text=True,timeout=timeout)
    assert (r.returncode==0)==ok,(args,r.stdout,r.stderr)
    return r
def unit():
    s=sp.check_output(["systemctl","--user","show","--property=ActiveState,MainPID","veyl.service"],text=True,timeout=4)
    return dict(line.split("=",1) for line in s.splitlines())
def rpc(method,params=None,session=None):
    h={"Authorization":"Bearer "+bearer,"Content-Type":"application/json"}
    body={"jsonrpc":"2.0","method":method}
    if params is not None: body["params"]=params
    if not method.startswith("notifications/"):body["id"]=1
    if session:h["Mcp-Session-Id"]=session
    conn=http.client.HTTPConnection("127.0.0.1",port,timeout=3)
    try:
        conn.request("POST","/mcp",json.dumps(body),h)
        r=conn.getresponse(); raw=r.read()
        assert r.status in (200,202),(r.status,raw)
        return r.getheader("Mcp-Session-Id"),json.loads(raw) if raw else None
    finally:conn.close()
def connect():
    end=time.monotonic()+8
    while time.monotonic()<end:
        try:
            sid,_=rpc("initialize",{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"update-test","version":"1"}})
            assert sid
            rpc("notifications/initialized",{},sid)
            return sid
        except OSError:time.sleep(.1)
    raise AssertionError("Listener not ready")
def tool(sid,name,args):
    _,res=rpc("tools/call",{"name":name,"arguments":args},sid)
    assert not res["result"].get("isError"),res
    return json.loads(res["result"]["content"][0]["text"])
log=(base/"nested-manager.log").open("wb")
mgr=sp.Popen(["/usr/lib/systemd/systemd","--user","--unit=veyl-test.target"],stdout=log,stderr=log)
try:
    for _ in range(40):
        assert mgr.poll() is None
        if sp.run(["systemctl","--user","show","--property=SystemState"],capture_output=True,timeout=2).returncode==0:break
        time.sleep(.15)
    else:raise AssertionError("Private manager unavailable")
    cli(installed,"service","install","--listen",f"127.0.0.1:{port}")
    cli(installed,"service","enable","--now")
    sid=connect(); before=unit()["MainPID"]; old=sha(installed)
    assert old==sha(previous)
    job=tool(sid,"job_start",{"profile":"sleep"})["job_id"]
    blocked=cli(good/"veyl","update","--from-dir",str(good),ok=False)
    assert "active or uncertain jobs" in blocked.stderr,(blocked.stdout,blocked.stderr)
    assert unit()["MainPID"]==before and sha(installed)==old
    assert tool(sid,"job_cancel",{"job_id":job})["state"]=="canceled"
    print("ACTIVE_JOB_REFUSAL_PASS",flush=True)
    # A drop-in must be rejected before any service or binary mutation.
    unitdir=home/".config/systemd/user/veyl.service.d"
    unitdir.mkdir(mode=0o700)
    override=unitdir/"test.conf"
    override.write_text("[Service]\nTimeoutStopSec=21s\n")
    sp.run(["systemctl","--user","daemon-reload"],check=True,timeout=5)
    rejected=cli(good/"veyl","update","--from-dir",str(good),ok=False)
    assert unit()["MainPID"]==before and sha(installed)==old
    override.unlink(); unitdir.rmdir()
    sp.run(["systemctl","--user","daemon-reload"],check=True,timeout=5)
    print("OVERRIDDEN_UNIT_REFUSAL_PASS",flush=True)
    done=cli(good/"veyl","update","--from-dir",str(good))
    print(done.stdout,flush=True)
    assert sha(installed)==sha(candidate)
    assert unit()["ActiveState"]=="active" and unit()["MainPID"] not in ("0",before)
    assert cfg.read_bytes()==initial
    for name in ("veyl","mcp-gateway","veyl-monitor"):
        assert cli(bindir/name,"--version").stdout.split()[0]==name
    sid=connect()
    assert tool(sid,"job_status",{"job_id":job})["state"]=="canceled"
    assert not (home/".veyl-update-backups/active.json").exists()
    print("UNIFIED_LIVE_UPDATE_CUSTOM_PORT_PASS",flush=True)
    # A deliberately broken but version-compatible ELF fails only at startup.
    c=base/"broken.c"; stub=base/"broken-exe"
    version=cli(candidate,"--version").stdout.split()[1]
    fmt=cli(candidate,"--persistent-format").stdout.strip()
    c.write_text('#include <stdio.h>\n#include <string.h>\nint main(int argc,char**argv){const char*n=strrchr(argv[0],47);n=n?n+1:argv[0];if(argc==2&&!strcmp(argv[1],"--version")){printf("%s '+version+'\\n",n);return 0;}if(argc==2&&!strcmp(argv[1],"--persistent-format")){puts("'+fmt+'");return 0;}return 1;}')
    sp.run(["/usr/bin/cc","-O2",str(c),"-o",str(stub)],check=True,timeout=15)
    bad=bundle(base/"bad",stub)
    fail=cli(installed,"update","--from-dir",str(bad),ok=False,timeout=70)
    assert "previous binaries restored" in fail.stderr,(fail.stdout,fail.stderr)
    assert sha(installed)==sha(candidate) and unit()["ActiveState"]=="active"
    assert cfg.read_bytes()==initial and not (home/".veyl-update-backups/active.json").exists()
    sid=connect()
    assert tool(sid,"job_status",{"job_id":job})["state"]=="canceled"
    cli(installed,"audit","verify","--config",str(cfg))
    print("UNIFIED_AUTOMATIC_ROLLBACK_PASS",flush=True)
finally:
    if mgr.poll() is None:
        sp.run(["systemctl","--user","stop","veyl.service"],capture_output=True,timeout=25)
        mgr.terminate()
        try:mgr.wait(timeout=5)
        except sp.TimeoutExpired:mgr.kill();mgr.wait(timeout=3)
    log.close()
