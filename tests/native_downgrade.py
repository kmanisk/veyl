#!/usr/bin/env python3
"""Explicit, offline reversible downgrade of a disposable native state.
No production operations. Retain and verify all executable bytes first;
detach and purge via audited local commands, then verify actual old reader.
Reimport exact bytes disabled after upgrading again; grants never restored.
"""
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path
import unittest
import native_providers as fixture

class NativeDowngrade(unittest.TestCase):
    def test_offline_reversible_downgrade(self):
        f=fixture.NativeProviders()
        f.setUp()
        self.addCleanup(f.doCleanups)
        # Keep the historical reader pinned independently of production upgrades.
        old=Path(os.environ.get("VEYL_V120_BASELINE_BIN", str(Path.home()/".local/share/veyl-development/artifacts/release-1.2.0/veyl"))).resolve()
        self.assertEqual(hashlib.sha256(old.read_bytes()).hexdigest(),"3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3")
        candidate=fixture.pf.BIN
        v1,v2=f.plan(f.first),f.plan(f.second)
        f.cli("register-native","native",f.first,v1)
        f.approve()
        f.grant()
        f.cli("update-native","native",v1,f.second,v2)
        f.approve()
        f.grant()
        backup=Path(f.tmp.name)/"offline-archive"
        backup.mkdir(mode=0o700)
        retained=f.state/"native-versions"
        manifest={}
        for path in retained.iterdir():
            self.assertTrue(path.is_file() and not path.is_symlink())
            self.assertEqual(path.stat().st_mode & 0o777,0o500)
            out=backup/path.name
            shutil.copy2(path,out)
            digest=hashlib.sha256(path.read_bytes()).hexdigest()
            self.assertEqual(hashlib.sha256(out.read_bytes()).hexdigest(),digest)
            self.assertEqual(f.plan(out),path.name.rsplit("--",1)[1])
            manifest[path.name]=digest
        self.assertEqual(set(manifest),{f"native--{v1}",f"native--{v2}"})
        # Old reader rejects active metadata; even after detachment, mode 0500
        # in the new store is not recognized by old state checker.
        def oldcli(*args,ok=True):
            p=subprocess.run([old,*map(str,args),"--config",f.f.config],capture_output=True,text=True,timeout=15)
            self.assertEqual(p.returncode==0,ok,p.stderr)
            return p.stdout
        oldcli("mcp-servers","list",ok=False)
        f.cli("remove","native")
        self.assertNotIn("native",json.loads(f.f.config.read_text()).get("mcp_servers",{}))
        oldcli("state","check","--state-root",f.state,ok=False)
        for v in (v1,v2):
            self.assertEqual(f.plan(backup/f"native--{v}"),v)
            f.cli("purge-native","native",v)
        oldcli("state","check","--state-root",f.state)
        oldcli("mcp-servers","list")
        fixture.pf.BIN=old
        try:
            process=f.f.start()
            session=f.f.connect()
            _,denied=f.f.rpc('tools/call',session,fixture.pf.TOKEN,{'name':'native__echo','arguments':{}})
            self.assertTrue('error' in denied or denied.get('result',{}).get('isError'),denied)
            (f.f.workspace/"unchanged").write_text("old-reader-ok")
            result=f.f.call("read_file",{"path":"unchanged"},session)
            self.assertEqual(result["content"][0]["text"],"old-reader-ok")
            f.f.stop(process)
        finally:
            fixture.pf.BIN=candidate
        # Restore the archived first version, then the previously active one.
        f.cli("register-native","native",backup/f"native--{v1}",v1)
        f.cli("update-native","native",v1,backup/f"native--{v2}",v2)
        self.assertFalse(f.entry()["enabled"])
        self.assertEqual({p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in retained.iterdir()},manifest)
        f.f.start()
        session=f.f.connect()
        f.call(session,denied=True)
        f.approve()
        f.call(session,denied=True)
        f.grant()
        f.call(session,label="second")
        self.assertIn("VERIFY_RESULT=VALID",f.f.cli("audit","verify"))

if __name__=="__main__":
    unittest.main(verbosity=2)
