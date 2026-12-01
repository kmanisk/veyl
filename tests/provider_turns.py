#!/usr/bin/env python3
"""Live authenticated provider evidence, using real Ed25519 test keypairs."""
import base64
import hashlib
import http.client
import json
import os
from pathlib import Path
import struct
import subprocess
import time
import unittest
from unittest.mock import patch

import product_features as pf

# RFC 8032 test-only public material. No gateway signing key is provisioned.
SEED = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
PUBLIC = bytes.fromhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
WRONG_SEED = bytes.fromhex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb")
DOMAIN = b"VEYL-PROVIDER-TURN-V1\0\0\0"
PROVIDER = hashlib.sha256(b"fixture-provider").digest()
OTHER_PROVIDER = hashlib.sha256(b"fixture-other-provider").digest()
OTHER_PUBLIC = bytes.fromhex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")
CONVERSATION = hashlib.sha256(b"fixture-conversation").digest()
HEADER = "Veyl-Provider-Evidence"
TOOL = "project_checkpoint"


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def unb64(data):
    return base64.urlsafe_b64decode(data + "=" * (-len(data) % 4))


class ProviderTurns(unittest.TestCase):
    def setUp(self):
        self.f = f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.doc["policy_version"] = 4
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False,
                          automatic_project_checkpoints=True,
                          provider_turn_keys={PROVIDER.hex(): PUBLIC.hex(), OTHER_PROVIDER.hex(): OTHER_PUBLIC.hex()},
                          tools=["read_file", "write_file", "apply_patch", "edit_file",
                                 "create_directory", TOOL, "rewind", "rewind_restore", "rewind_clear"])
        f.write_config()
        self.a = f.workspace / "a.txt"
        self.b = f.workspace / "b.txt"
        self.a.write_bytes(b"before a")
        self.b.write_bytes(b"before b")
        self.git("init", "-q")
        self.git("add", "a.txt", "b.txt")
        self.before_git = self.git_bytes()
        self.sign_input = f.base / "sign-input"
        self.key = f.base / "key.der"
        self.wrong_key = f.base / "wrong-key.der"
        for key, seed in [(self.key, SEED), (self.wrong_key, WRONG_SEED)]:
            key.write_bytes(bytes.fromhex("302e020100300506032b657004220420") + seed)
            key.chmod(0o600)
        self.proc = f.start()
        self.session, self.binding = self.connect()
        self.number = 0

    def git(self, *args):
        return subprocess.check_output(["/usr/bin/git", *args], cwd=self.f.workspace,
            env={"HOME": str(self.f.base), "PATH": "/usr/bin:/bin", "GIT_CONFIG_NOSYSTEM": "1"},
            stderr=subprocess.DEVNULL, timeout=5)

    def git_bytes(self):
        return tuple((self.f.workspace / ".git" / path).read_bytes() for path in ("index", "HEAD"))

    def connect(self, token=pf.TOKEN):
        headers, _ = self.f.rpc("initialize", None, token,
            {"protocolVersion":"2025-11-25", "capabilities":{},
             "clientInfo":{"name":"provider-fixture","version":"1"}})
        session = headers["Mcp-Session-Id"]
        challenge = headers.get("Veyl-Provider-Binding")
        self.assertIsNotNone(challenge)
        binding = unb64(challenge)
        self.assertEqual(len(binding), 88)
        self.assertEqual(binding[32:56], bytes.fromhex(session))
        self.f.rpc("notifications/initialized", session, token)
        return session, binding

    def message(self, name, args, rid=1):
        return {"jsonrpc":"2.0","id":rid,"method":"tools/call",
                "params":{"name":name,"arguments":args}}

    def proof(self, message, number, turn=1, *, binding=None, provider=PROVIDER,
              conversation=CONVERSATION, turn_id=None, key=None, issued=None, expires=None):
        binding = self.binding if binding is None else binding
        issued = int(time.time()) if issued is None else issued
        expires = issued + 30 if expires is None else expires
        turn_id = hashlib.sha256(f"turn-{turn}".encode()).digest() if turn_id is None else turn_id
        wire = (DOMAIN + binding + provider + conversation + turn_id
                + hashlib.sha256(json.dumps(message).encode()).digest()
                + struct.pack(">QQQQ", turn, number, issued, expires))
        self.assertEqual(len(wire), 272)
        self.sign_input.write_bytes(wire)
        signature = subprocess.check_output(
            ["/usr/bin/openssl","pkeyutl","-sign","-rawin","-keyform","DER",
             "-inkey",str(key or self.key),"-in",str(self.sign_input)], timeout=5)
        self.assertEqual(len(signature),64)
        return b64(wire + signature)

    def send(self, message, proof=None, session=None, token=pf.TOKEN):
        headers = {"Authorization":"Bearer "+token,
                   "Mcp-Session-Id":session or self.session}
        if proof is not None:
            headers[HEADER] = proof
        status, _, body = self.f.request(self.f.mcp,"POST","/mcp",message,**headers)
        self.assertEqual(status,200,body)
        return json.loads(body)["result"]

    def signed(self, name, args, turn=1):
        self.number += 1
        message = self.message(name,args,self.number)
        result = self.send(message,self.proof(message,self.number,turn))
        self.assertFalse(result["isError"],result)
        return json.loads(result["content"][0]["text"])

    def denied(self, result, code="PROVIDER_TURN_UNVERIFIED"):
        self.assertTrue(result["isError"],result)
        self.assertEqual(json.loads(result["content"][0]["text"])["code"],code)

    def write_message(self, content="changed"):
        return self.message("write_file",{"path":"a.txt","content":content,"overwrite":True})

    def test_positive_capture_reuse_new_turn_batch_restore(self):
        self.signed("write_file",{"path":"a.txt","content":"after a","overwrite":True})
        first = self.signed(TOOL,{"action":"list"})["checkpoints"]
        self.assertEqual(len(first),1)
        self.assertTrue(first[0]["request_id"].startswith("auto:"))
        checkpoint = first[0]["checkpoint"]
        self.signed("write_file",{"path":"b.txt","content":"after b","overwrite":True})
        self.assertEqual(self.signed(TOOL,{"action":"list"})["checkpoints"],first)
        self.signed("write_file",{"path":"a.txt","content":"turn two","overwrite":True},turn=2)
        rows = self.signed(TOOL,{"action":"list"},turn=2)["checkpoints"]
        self.assertEqual(len(rows),2)
        self.assertEqual(len({r["checkpoint"] for r in rows}),2)
        preview = self.signed(TOOL,{"action":"preview_tree","checkpoint":checkpoint},turn=2)
        restored = self.signed(TOOL,{"action":"restore_tree","checkpoint":checkpoint,
                    "expect":preview["revision"],"confirm":True},turn=2)
        self.assertEqual(restored["state"],"complete",restored)
        self.assertEqual(self.a.read_bytes(),b"before a")
        self.assertEqual(self.b.read_bytes(),b"before b")
        self.assertEqual(self.git_bytes(),self.before_git)
        # Undo and original checkpoint are not visible to another client.
        other,binding=self.connect(pf.OTHER_TOKEN)
        message=self.message(TOOL,{"action":"list"})
        result=self.send(message,self.proof(message,1,binding=binding),other,pf.OTHER_TOKEN)
        self.assertFalse(result["isError"],result)
        self.assertEqual(json.loads(result["content"][0]["text"])["checkpoints"],[])
        message=self.message(TOOL,{"action":"preview","checkpoint":checkpoint})
        self.assertTrue(self.send(message,self.proof(message,2,binding=binding),other,pf.OTHER_TOKEN)["isError"])

    def test_bad_evidence_does_not_mutate_or_consume_sequence(self):
        message = self.write_message()
        proof = self.proof(message,1)
        tampered = bytearray(unb64(proof))
        tampered[-1] ^= 1
        def identity(path):
            st = path.stat()
            return (st.st_dev,st.st_ino,st.st_mode,st.st_size,st.st_mtime_ns,st.st_ctime_ns)
        def snapshot():
            return (self.a.read_bytes(),self.b.read_bytes(),self.git_bytes(),
                    identity(self.a),identity(self.b))
        before = snapshot()
        for evidence in [None,b64(tampered),self.proof(message,1,key=self.wrong_key),
                self.proof(message,1,provider=bytes([8])*32),
                self.proof(message,1,issued=int(time.time())-60),
                self.proof(message,2)]:
            self.denied(self.send(message,evidence))
            self.assertEqual(snapshot(),before)
        self.denied(self.send(self.write_message("substituted body"),proof))
        self.assertEqual(snapshot(),before)
        other,binding=self.connect()
        self.denied(self.send(message,proof,other))
        self.assertEqual(snapshot(),before)
        other,binding=self.connect(pf.OTHER_TOKEN)
        self.denied(self.send(message,proof,other,pf.OTHER_TOKEN))
        self.assertEqual(snapshot(),before)
        self.assertFalse(self.send(message,proof)["isError"])
        self.assertEqual(self.a.read_bytes(),b"changed")
        after = snapshot()
        self.denied(self.send(message,proof))
        self.assertEqual(snapshot(),after)
        different = self.write_message("must not publish")
        self.denied(self.send(different,self.proof(different,2,conversation=bytes([7])*32)))
        self.assertEqual(snapshot(),after)
        self.denied(self.send(different,self.proof(different,2,turn_id=bytes([7])*32)))
        self.assertEqual(snapshot(),after)
        self.denied(self.send(different,self.proof(different,2,provider=OTHER_PROVIDER,key=self.wrong_key)))
        self.assertEqual(snapshot(),after)
        self.assertFalse(self.send(different,self.proof(different,2))["isError"])
        self.assertEqual(self.a.read_bytes(),b"must not publish")
        self.assertEqual(self.git_bytes(),self.before_git)

    def test_failed_capture_and_ignored_target_block_mutation(self):
        (self.f.workspace/"bad-link").symlink_to("a.txt")
        message=self.write_message()
        self.denied(self.send(message,self.proof(message,1)), "PROVIDER_CAPTURE_FAILED")
        self.assertEqual(self.a.read_bytes(),b"before a")
        self.assertEqual(self.b.read_bytes(),b"before b")
        self.assertEqual(self.git_bytes(),self.before_git)
        (self.f.workspace/"bad-link").unlink()
        (self.f.workspace/".gitignore").write_text("secret.txt\n")
        secret=self.f.workspace/"secret.txt"
        secret.write_text("keep")
        message=self.message("write_file",{"path":"secret.txt","content":"denied","overwrite":True})
        self.denied(self.send(message,self.proof(message,2)),"PROVIDER_CAPTURE_FAILED")
        self.assertEqual(secret.read_text(),"keep")
        self.assertEqual(self.a.read_bytes(),b"before a")
        self.assertEqual(self.b.read_bytes(),b"before b")
        self.assertEqual(self.git_bytes(),self.before_git)
        message=self.write_message()
        self.assertFalse(self.send(message,self.proof(message,3))["isError"])
        self.assertEqual(self.a.read_bytes(),b"changed")
        self.assertEqual(self.git_bytes(),self.before_git)

    def test_automatic_capture_refuses_aliased_and_oversize_index(self):
        index = self.f.workspace / ".git" / "index"
        alias = self.f.base / "index-alias"
        os.link(index, alias)
        message = self.write_message()
        self.denied(self.send(message,self.proof(message,1)),"PROVIDER_CAPTURE_FAILED")
        self.assertEqual(self.git_bytes(),self.before_git)
        self.assertEqual(self.a.read_bytes(),b"before a")
        self.assertEqual(self.b.read_bytes(),b"before b")
        self.assertEqual(alias.read_bytes(),self.before_git[0])
        alias.unlink()
        with index.open("r+b") as stream:
            stream.truncate(4 * 1024 * 1024 + 1)
        oversized = self.git_bytes()
        self.denied(self.send(message,self.proof(message,2)),"PROVIDER_CAPTURE_FAILED")
        self.assertEqual(self.git_bytes(),oversized)
        self.assertEqual(self.a.read_bytes(),b"before a")
        self.assertEqual(self.b.read_bytes(),b"before b")
        index.write_bytes(self.before_git[0])
        self.assertFalse(self.send(message,self.proof(message,3))["isError"])
        self.assertEqual(self.a.read_bytes(),b"changed")
        self.assertEqual(self.git_bytes(),self.before_git)

    def test_active_checkpoint_cannot_be_cleared(self):
        self.signed("write_file",{"path":"a.txt","content":"after a","overwrite":True})
        checkpoint=self.signed(TOOL,{"action":"list"})["checkpoints"][0]["checkpoint"]
        message=self.message(TOOL,{"action":"clear","checkpoint":checkpoint,"confirm":True})
        self.number+=1
        self.assertTrue(self.send(message,self.proof(message,self.number))["isError"])
        self.signed("write_file",{"path":"b.txt","content":"after b","overwrite":True})
        rows=self.signed(TOOL,{"action":"list"})["checkpoints"]
        self.assertEqual([r["checkpoint"] for r in rows],[checkpoint])

    def test_compact_resume_and_restart(self):
        self.signed("write_file", {"path":"a.txt","content":"handoff","overwrite":True})
        before = self.signed(TOOL, {"action":"list"})["checkpoints"]
        status = self.signed(TOOL, {"action":"session_status"})
        brief = "Continuation context only. " * 12
        compact = self.signed(TOOL, {"action":"compact_session","brief":brief,"confirm":True})
        cursor = compact["continuation_cursor"]
        next_number = self.number + 1
        dest, binding = self.connect()
        conv = hashlib.sha256(b"new conversation").digest()
        msg = self.message(TOOL, {"action":"resume_session","cursor":cursor,"confirm":True})
        proof = self.proof(msg,next_number,2,binding=binding,conversation=conv,
                           provider=OTHER_PROVIDER,key=self.wrong_key)
        self.denied(self.send(msg,proof,dest),"PROVIDER_MISMATCH")
        other, ob = self.connect(pf.OTHER_TOKEN)
        proof = self.proof(msg,next_number,2,binding=ob,conversation=conv)
        self.denied(self.send(msg,proof,other,pf.OTHER_TOKEN),"SESSION_ACCESS_DENIED")
        bad = bytearray(unb64(cursor))
        bad[-1] ^= 1
        forged = self.message(TOOL, {"action":"resume_session","cursor":b64(bad),"confirm":True})
        self.denied(self.send(forged,self.proof(forged,next_number,2,binding=binding,conversation=conv),dest),"CONTINUATION_INVALID")
        write = self.write_message("blocked during compact")
        self.denied(self.send(write,self.proof(write,next_number,2)),"CONTINUATION_PENDING")
        result = self.send(msg,self.proof(msg,next_number,2,binding=binding,conversation=conv),dest)
        self.assertFalse(result["isError"],result)
        resumed = json.loads(result["content"][0]["text"])
        self.assertEqual(resumed["session_id"],status["session_id"])
        self.assertEqual(resumed["brief"],brief)
        self.assertEqual(resumed["generation"],2)
        self.assertTrue(resumed["context_only"])
        self.assertEqual(resumed["handoff"]["source_conversation"],CONVERSATION.hex())
        self.denied(self.send(write,self.proof(write,next_number+1,2)))
        fresh, fb = self.connect()
        self.denied(self.send(msg,self.proof(msg,next_number+1,3,binding=fb,conversation=bytes([8])*32),fresh),"CONTINUATION_INVALID")
        listing = self.message(TOOL, {"action":"list"})
        res = self.send(listing,self.proof(listing,next_number+1,2,binding=binding,conversation=conv),dest)
        self.assertFalse(res["isError"],res)
        self.assertEqual(json.loads(res["content"][0]["text"])["checkpoints"],before)
        self.proc.terminate()
        self.proc.wait(timeout=10)
        self.proc = self.f.start()
        fresh, fb = self.connect()
        recover = self.message(TOOL, {"action":"recover_session","cursor":resumed["recovery_cursor"],"confirm":True})
        result = self.send(recover,self.proof(recover,next_number+2,3,binding=fb,conversation=conv),fresh)
        self.assertFalse(result["isError"],result)
        recovered = json.loads(result["content"][0]["text"])
        self.assertEqual(recovered["session_id"],status["session_id"])
        self.assertEqual(recovered["generation"],3)
        res = self.send(listing,self.proof(listing,next_number+3,3,binding=fb,conversation=conv),fresh)
        self.assertFalse(res["isError"],res)
        self.assertEqual(json.loads(res["content"][0]["text"])["checkpoints"],before)
        self.assertEqual(self.a.read_text(),"handoff")
        self.assertEqual(self.git_bytes(),self.before_git)

    def test_corrupt_registry_fails_closed(self):
        self.signed(TOOL, {"action":"session_status"})
        registry = list(self.f.base.rglob("provider-sessions/sessions.json"))
        self.assertEqual(len(registry),1)
        path = registry[0]
        old = path.read_bytes()
        envelope = json.loads(old)
        envelope["mac"][0] ^= 1
        path.write_text(json.dumps(envelope))
        corrupted = path.read_bytes()
        identity = path.stat()
        msg = self.write_message()
        self.denied(self.send(msg,self.proof(msg,2)),"PROVIDER_SESSION_STORAGE_UNAVAILABLE")
        self.assertEqual(self.a.read_bytes(),b"before a")
        self.assertEqual(path.read_bytes(),corrupted)
        self.assertEqual(path.stat().st_ino,identity.st_ino)
        self.assertEqual(path.stat().st_mtime_ns,identity.st_mtime_ns)
        path.write_bytes(old)
        self.assertFalse(self.send(msg,self.proof(msg,2))["isError"])

    def test_aborted_cursor_and_pending_restart(self):
        self.signed("write_file", {"path":"a.txt","content":"first turn","overwrite":True})
        before = self.signed(TOOL,{"action":"list"})["checkpoints"]
        brief = "Continuation context only. " * 12
        first = self.signed(TOOL,{"action":"compact_session","brief":brief,"confirm":True})
        self.signed(TOOL,{"action":"abort_session_handoff","confirm":True})
        second = self.signed(TOOL,{"action":"compact_session","brief":brief,"confirm":True})
        self.assertNotEqual(first["continuation_cursor"],second["continuation_cursor"])
        self.proc.terminate()
        self.proc.wait(timeout=10)
        self.proc = self.f.start()
        dest,binding = self.connect()
        conv = hashlib.sha256(b"pending restart destination").digest()
        number = self.number + 1
        path, = self.f.base.rglob("provider-sessions/sessions.json")
        state = path.read_bytes()
        identity = path.stat()
        msg = self.message(TOOL,{"action":"resume_session","cursor":first["continuation_cursor"],"confirm":True})
        self.denied(self.send(msg,self.proof(msg,number,2,binding=binding,conversation=conv),dest),"CONTINUATION_INVALID")
        self.assertEqual(path.read_bytes(),state)
        self.assertEqual(path.stat().st_ino,identity.st_ino)
        self.assertEqual(path.stat().st_mtime_ns,identity.st_mtime_ns)
        msg = self.message(TOOL,{"action":"resume_session","cursor":second["continuation_cursor"],"confirm":True})
        res = self.send(msg,self.proof(msg,number,2,binding=binding,conversation=conv),dest)
        self.assertFalse(res["isError"],res)
        resumed = json.loads(res["content"][0]["text"])
        self.assertEqual(resumed["session_id"],first["session_id"])
        self.assertEqual(resumed["provider_id"],first["provider_id"])
        self.assertEqual(resumed["turn_number"],2)
        self.assertEqual(resumed["request_number"],number)
        msg = self.message("write_file",{"path":"b.txt","content":"second turn","overwrite":True})
        res = self.send(msg,self.proof(msg,number+1,2,binding=binding,conversation=conv),dest)
        self.assertFalse(res["isError"],res)
        msg = self.message(TOOL,{"action":"list"})
        res = self.send(msg,self.proof(msg,number+2,2,binding=binding,conversation=conv),dest)
        self.assertFalse(res["isError"],res)
        rows = json.loads(res["content"][0]["text"])["checkpoints"]
        self.assertEqual(len(rows),2)
        self.assertIn(before[0],rows)
        self.assertEqual(self.a.read_bytes(),b"first turn")
        self.assertEqual(self.b.read_bytes(),b"second turn")
        self.assertEqual(self.git_bytes(),self.before_git)

    def test_crash_recovery(self):
        for point in ("mid_capture","after_capture"):
            with self.subTest(point=point):
                # Each hook uses a separate fixture, with no existing checkpoint.
                self.doCleanups()
                self.setUp()
                status = self.signed(TOOL, {"action":"session_status"})
                self.proc.terminate()
                self.proc.wait(timeout=10)
                # Reconnect once to recover the durable session before the crash.
                self.proc = self.f.start()
                session,binding = self.connect()
                msg = self.message(TOOL, {"action":"recover_session","cursor":status["recovery_cursor"],"confirm":True})
                res = self.send(msg,self.proof(msg,2,2,binding=binding),session)
                self.assertFalse(res["isError"],res)
                cursor = json.loads(res["content"][0]["text"])["recovery_cursor"]
                self.proc.terminate()
                self.proc.wait(timeout=10)
                with patch.dict(os.environ,{"VEYL_TEST_AUTO_CAPTURE_CRASH":point}):
                    self.proc = self.f.start()
                session,binding = self.connect()
                msg = self.message(TOOL, {"action":"recover_session","cursor":cursor,"confirm":True})
                res = self.send(msg,self.proof(msg,3,3,binding=binding),session)
                self.assertFalse(res["isError"],res)
                cursor = json.loads(res["content"][0]["text"])["recovery_cursor"]
                msg = self.write_message("must not publish")
                with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,AssertionError)):
                    self.send(msg,self.proof(msg,4,3,binding=binding),session)
                self.proc.wait(timeout=10)
                self.assertNotEqual(self.proc.returncode,0)
                self.assertEqual(self.a.read_bytes(),b"before a")
                self.assertEqual(self.b.read_bytes(),b"before b")
                self.proc = self.f.start()
                session,binding = self.connect()
                msg = self.message(TOOL, {"action":"recover_session","cursor":cursor,"confirm":True})
                res = self.send(msg,self.proof(msg,5,4,binding=binding),session)
                self.assertFalse(res["isError"],res)
                history = json.loads(res["content"][0]["text"])["history"]
                self.assertTrue(any(e["request"]==4 and e["outcome"]=="admitted" for e in history),history)
                msg = self.message(TOOL, {"action":"list"})
                res = self.send(msg,self.proof(msg,6,4,binding=binding),session)
                self.assertFalse(res["isError"],res)
                rows = json.loads(res["content"][0]["text"])["checkpoints"]
                self.assertEqual(len(rows),int(point=="after_capture"))
                self.assertEqual(list(self.f.base.rglob(".mcp-publish-*")),[])
                self.assertEqual(self.git_bytes(),self.before_git)

if __name__ == "__main__":
    if not os.environ.get("VEYL_PROVIDER_TURN_TEST_HOOK"):
        del ProviderTurns.test_crash_recovery
    unittest.main(verbosity=2)
