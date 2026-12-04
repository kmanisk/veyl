#!/usr/bin/env python3
"""Local operator revocation of signed provider sessions (no real credentials)."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import subprocess
import unittest

import provider_turns as pt

class Revocation(unittest.TestCase):
    def setUp(self):
        self.t = t = pt.ProviderTurns()
        self.addCleanup(t.doCleanups)
        t.setUp()
        self.f = t.f
        self.client = hashlib.sha256(b"primary").hexdigest()

    def cli(self, *args, ok=True):
        result = subprocess.run([str(pt.pf.BIN), "provider-sessions", *args,
                                 "--config", str(self.f.config)],
                                env=dict(os.environ, HOME=str(self.f.base)),
                                capture_output=True, text=True, timeout=8)
        if ok:
            self.assertEqual(result.returncode, 0, result.stderr)
            return json.loads(result.stdout)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        return result.stderr

    def revoke_args(self, status, generation=None, client=None):
        return ("revoke", "--client", client or self.client, "--session", status["session_id"],
                "--generation", str(generation if generation is not None else status["generation"]))

    def registry(self):
        path, = self.f.base.rglob("provider-sessions/sessions.json")
        return path.read_bytes()

    def test_local_confirmation_stale_generation_and_durable_revocation(self):
        t = self.t
        status = t.signed(pt.TOOL, {"action":"session_status"})
        before = self.registry()
        rows = self.cli("list")["sessions"]
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["session_id"], status["session_id"])
        self.assertEqual(rows[0]["client"], self.client)
        self.assertIsNone(rows[0]["revoked_at"])
        self.cli(*self.revoke_args(status), ok=False)
        self.cli(*self.revoke_args(status, generation=99), "--confirm", ok=False)
        self.cli(*self.revoke_args(status, client="f"*64), "--confirm", ok=False)
        self.assertEqual(self.registry(), before)
        # An unrelated conversation remains operational.
        other, ob = t.connect()
        conv = hashlib.sha256(b"unrelated revocation fixture").digest()
        msg = t.message(pt.TOOL, {"action":"session_status"})
        active = t.send(msg, t.proof(msg, 1, binding=ob, conversation=conv), other)
        self.assertFalse(active["isError"], active)
        # Exact source identity, then revoke while the compact cursor is pending.
        compact = t.signed(pt.TOOL, {"action":"compact_session","brief":"Reviewed context only. "*15,"confirm":True})
        response = self.cli(*self.revoke_args(compact), "--confirm")
        self.assertEqual(response["state"], "revoked")
        self.assertGreater(response["revoked_at"], 0)
        revoked = self.registry()
        self.assertEqual(self.cli(*self.revoke_args(compact), "--confirm"), response)
        self.assertEqual(self.registry(), revoked)
        number = t.number+1
        write = t.write_message("must not mutate")
        t.denied(t.send(write, t.proof(write,number,2)), "SESSION_REVOKED")
        dest, binding = t.connect()
        new_conv = hashlib.sha256(b"revoked destination").digest()
        resume = t.message(pt.TOOL, {"action":"resume_session","cursor":compact["continuation_cursor"],"confirm":True})
        t.denied(t.send(resume,t.proof(resume,number,2,binding=binding,conversation=new_conv),dest),"SESSION_REVOKED")
        recover = t.message(pt.TOOL, {"action":"recover_session","cursor":status["recovery_cursor"],"confirm":True})
        t.denied(t.send(recover,t.proof(recover,number,2,binding=binding),dest),"SESSION_REVOKED")
        # Fresh transport and request 1 cannot resurrect the revoked conversation.
        t.denied(t.send(msg,t.proof(msg,1,binding=binding),dest))
        self.assertEqual(self.registry(),revoked)
        self.assertEqual(t.a.read_bytes(),b"before a")
        self.assertEqual(t.git_bytes(),t.before_git)
        # The other, unrevoked session advances normally.
        res = t.send(msg,t.proof(msg,2,binding=ob,conversation=conv),other)
        self.assertFalse(res["isError"],res)
        # Restart must not erase the tombstone.
        self.f.stop(t.proc)
        t.proc = self.f.start()
        dest,binding = t.connect()
        t.denied(t.send(recover,t.proof(recover,number,2,binding=binding),dest),"SESSION_REVOKED")
        t.denied(t.send(msg,t.proof(msg,1,binding=binding),dest))
        rows = self.cli("list")["sessions"]
        self.assertEqual(next(x for x in rows if x["session_id"]==status["session_id"])["revoked_at"],response["revoked_at"])
        # The original bearer/grants are not revoked. New distinct conversation works.
        dest,binding = t.connect()
        res = t.send(msg,t.proof(msg,1,binding=binding,conversation=new_conv),dest)
        self.assertFalse(res["isError"],res)
        self.assertIn("provider_session_revoke",self.f.audit.read_text())

    def test_rebound_generation_and_busy_registry(self):
        t = self.t
        original = t.signed(pt.TOOL, {"action":"session_status"})
        dest,binding = t.connect()
        msg = t.message(pt.TOOL, {"action":"recover_session","cursor":original["recovery_cursor"],"confirm":True})
        reply = t.send(msg,t.proof(msg,2,2,binding=binding),dest)
        self.assertFalse(reply["isError"],reply)
        rebound = json.loads(reply["content"][0]["text"])
        self.assertEqual(rebound["generation"],original["generation"]+1)
        before = self.registry()
        self.cli(*self.revoke_args(original),"--confirm",ok=False)
        self.assertEqual(self.registry(),before)
        path, = self.f.base.rglob("provider-sessions/sessions.json")
        fd = os.open(path.parent,os.O_RDONLY|os.O_DIRECTORY)
        try:
            fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB)
            self.cli(*self.revoke_args(rebound),"--confirm",ok=False)
            self.assertEqual(self.registry(),before)
        finally:
            os.close(fd)
        response = self.cli(*self.revoke_args(rebound),"--confirm")
        self.assertEqual(response["state"],"revoked")
        write = t.write_message("must not mutate")
        t.denied(t.send(write,t.proof(write,3,2,binding=binding),dest),"SESSION_REVOKED")
        self.assertEqual(t.a.read_bytes(),b"before a")

    def test_previous_executable_cannot_reopen_revoked_session(self):
        # The old strict reader rejects the additive tombstone. This checks
        # fail-closed behavior, NOT backward-compatible rollback.
        from unittest.mock import patch
        baseline = Path(os.environ["VEYL_PREVIOUS_BIN"]).resolve()
        self.assertNotEqual(baseline,pt.pf.BIN)
        t = self.t
        status = t.signed(pt.TOOL,{"action":"session_status"})
        self.cli(*self.revoke_args(status),"--confirm")
        before = self.registry()
        self.f.stop(t.proc)
        with patch.object(pt.pf,"BIN",baseline):
            old = self.f.start()
            dest,binding = t.connect()
            msg = t.message(pt.TOOL,{"action":"recover_session","cursor":status["recovery_cursor"],"confirm":True})
            t.denied(t.send(msg,t.proof(msg,2,2,binding=binding),dest),"PROVIDER_SESSION_STORAGE_UNAVAILABLE")
            self.f.stop(old)
        self.assertEqual(self.registry(),before)
        self.assertEqual(t.a.read_bytes(),b"before a")
        t.proc = self.f.start()
        dest,binding = t.connect()
        t.denied(t.send(msg,t.proof(msg,2,2,binding=binding),dest),"SESSION_REVOKED")

if __name__ == "__main__":
    unittest.main(verbosity=2)
