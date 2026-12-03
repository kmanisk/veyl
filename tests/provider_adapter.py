#!/usr/bin/env python3
"""V1 reference adapter: independent process, real signed HTTP admission."""
import hashlib
import json
import os
from pathlib import Path
import select
import struct
import subprocess
import time
import unittest

import cos_commands as cc
import product_features as pf
import provider_turns as pt

MAGIC = b"VYADPT01"
CAPABILITY = b"\x01"
MAX_BODY = 1_048_576
FIXTURE = Path(os.environ["VEYL_ADAPTER_FIXTURE"]).resolve()
FIXTURE_SHA = os.environ["VEYL_ADAPTER_FIXTURE_SHA256"]


class Adapter(pt.ProviderTurns):
    def setUp(self):
        self.f = f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        self.key = f.base / "adapter.der"
        self.wrong_key = f.base / "wrong.der"
        self.sign_input = f.base / "sign-input"
        def new_key(path):
            subprocess.run(["/usr/bin/openssl", "genpkey", "-algorithm", "ED25519",
                            "-outform", "DER", "-out", path], check=True,
                           capture_output=True, timeout=5)
            path.chmod(0o600)
            public = subprocess.check_output(
                ["/usr/bin/openssl", "pkey", "-inform", "DER", "-in", path,
                 "-pubout", "-outform", "DER"], timeout=5)
            self.assertEqual(public[:12], bytes.fromhex("302a300506032b6570032100"))
            self.assertEqual(len(public), 44)
            return public[12:].hex()
        public = new_key(self.key)
        other_public = new_key(self.wrong_key)
        self.assertNotEqual(public, other_public)
        for client in f.doc["clients"]:
            client.update(mode="standard", disabled=False,
                          automatic_project_checkpoints=True,
                          provider_turn_keys={pt.PROVIDER.hex(): public,
                                              pt.OTHER_PROVIDER.hex(): other_public},
                          tools=["read_file", "write_file", pt.TOOL, "rewind",
                                 "rewind_restore", "rewind_clear", "usage", "exec"])
        cc.configure(f)
        self.a = f.workspace / "a.txt"
        self.b = f.workspace / "b.txt"
        self.a.write_bytes(b"before a")
        self.b.write_bytes(b"before b")
        self.git("init", "-q")
        self.git("add", "a.txt", "b.txt")
        self.before_git = self.git_bytes()
        self.proc = f.start()
        self.session, self.binding = self.connect()
        self.number = 0

    def command(self, key=None):
        # No host HOME, gateway state, workspace, credentials or network.
        with FIXTURE.open("rb") as stream:
            self.assertEqual(hashlib.file_digest(stream, "sha256").hexdigest(), FIXTURE_SHA)
        return ["/usr/bin/bwrap", "--unshare-all", "--unshare-user",
                "--unshare-net", "--unshare-pid", "--die-with-parent",
                "--new-session", "--cap-drop", "ALL", "--clearenv",
                "--ro-bind", "/usr", "/usr", "--symlink", "usr/lib", "/lib",
                "--symlink", "usr/lib", "/lib64", "--proc", "/proc",
                "--dev", "/dev", "--tmpfs", "/tmp",
                "--ro-bind", str(FIXTURE), "/adapter",
                "--ro-bind", str(key or self.key), "/key.der",
                "--chdir", "/tmp", "/adapter"]

    def claims(self, body, number=1, turn=1, **kw):
        issued = kw.get("issued", int(time.time()))
        return (pt.DOMAIN + kw.get("binding", self.binding)
                + kw.get("provider", pt.PROVIDER) + kw.get("conversation", pt.CONVERSATION)
                + kw.get("turn_id", hashlib.sha256(f"turn-{turn}".encode()).digest())
                + hashlib.sha256(body).digest()
                + struct.pack(">QQQQ", turn, number, issued, kw.get("expires", issued+30)))

    def frame(self, body, number=1, turn=1, **kw):
        wire = self.claims(body, number, turn, **kw)
        self.assertEqual(len(wire), 272)
        return MAGIC + CAPABILITY + wire + struct.pack(">I", len(body)) + body

    def invoke(self, frame, key=None):
        # communicate owns the pipes, enforces a deadline and reaps on timeout.
        with subprocess.Popen(self.command(key), stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            try:
                out, err = child.communicate(frame, timeout=3)
            except subprocess.TimeoutExpired:
                child.kill()
                child.communicate(timeout=3)
                raise
            self.assertEqual(child.returncode, 0, err)
            self.assertEqual(out[:8], MAGIC, err)
            self.assertEqual(err, b"")
            self.assertLessEqual(len(out), 346)
            return out

    @staticmethod
    def identities():
        rows = {}
        for entry in Path("/proc").iterdir():
            if not entry.name.isdecimal():
                continue
            try:
                fields = (entry / "stat").read_text().rsplit(")", 1)[1].split()
                rows[int(entry.name)] = (int(fields[1]), int(fields[19]))
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                pass
        return rows

    def descendants(self, pid):
        rows = self.identities()
        parents = {pid}
        found = {}
        while True:
            added = {p: stamp for p, (parent, stamp) in rows.items()
                     if parent in parents and p not in parents}
            if not added:
                return found
            parents.update(added)
            found.update(added)

    def proof(self, message, number, turn=1, **kw):
        body = json.dumps(message).encode()
        frame = self.frame(body, number, turn, **kw)
        result = self.invoke(frame, kw.get("key"))
        self.assertEqual(result[:10], MAGIC + b"\x00\x01", result[:10])
        self.assertEqual(len(result), 346)
        self.assertEqual(result[10:282], frame[9:281])
        return pt.b64(result[10:])

    def snapshot(self):
        return (self.a.read_bytes(), self.b.read_bytes(), self.git_bytes(),
                tuple((p.stat().st_ino, p.stat().st_mtime_ns, p.stat().st_ctime_ns)
                      for p in (self.a, self.b)))

    def test_adapter_capture_restore_and_usage(self):
        # Reuse the established positive filesystem/Git oracle with the
        # separate Rust signer rather than the original OpenSSL signer.
        super().test_positive_capture_reuse_new_turn_batch_restore()
        report = self.signed("usage", {}, turn=2)
        self.assertEqual(report["unit"], "bytes")
        self.assertIsNone(report["provider_tokens"])
        self.assertGreater(report["session"]["tool_calls"], 0)
        self.assertEqual(self.a.read_bytes(), b"before a")
        self.assertEqual(self.b.read_bytes(), b"before b")
        self.assertEqual(self.git_bytes(), self.before_git)

    def test_wire_refusals_and_no_effect(self):
        msg = self.write_message()
        body = json.dumps(msg).encode()
        good = self.frame(body)
        before = self.snapshot()
        for name, frame, status in [
            ("version", b"VYADPT02" + good[8:], 1),
            ("unknown capability", good[:8] + b"\x03" + good[9:], 2),
            ("zero capability", good[:8] + b"\x00" + good[9:], 2),
            ("trailing field", good + b"x", 3),
            ("truncated", good[:-1], 3),
            ("empty body", good[:281] + struct.pack(">I", 0), 4),
            ("over limit", good[:281] + struct.pack(">I", MAX_BODY+1), 4),
            ("body substituted", good[:-1] + b"x", 5),
            ("wrong provider", self.frame(body, provider=b"x"*32), 5),
            ("expired", self.frame(body, issued=int(time.time())-60), 5),
            ("future", self.frame(body, issued=int(time.time())+60), 5),
            ("excess validity", self.frame(body, expires=int(time.time())+60), 5),
            ("zero binding", self.frame(body, binding=bytes(88)), 5),
            ("zero sequence", self.frame(body, number=0), 5),
        ]:
            with self.subTest(name=name):
                self.assertEqual(self.invoke(frame), MAGIC + bytes([status, 0]))
                self.assertEqual(self.snapshot(), before)
        # Positive boundary control: exactly the supported maximum, without
        # dispatching the synthetic body to the gateway.
        boundary = self.frame(b"x" * MAX_BODY)
        result = self.invoke(boundary)
        self.assertEqual(result[:10], MAGIC + b"\x00\x01")
        self.assertEqual(result[10:282], boundary[9:281])
        self.assertEqual(len(result), 346)
        invalid_key = self.f.base / "invalid.der"
        invalid_key.write_bytes(b"x" * 49)
        invalid_key.chmod(0o600)
        self.assertEqual(self.invoke(good, invalid_key), MAGIC + b"\x06\x00")
        self.assertEqual(self.snapshot(), before)
        self.denied(self.send(msg))  # no unsigned fallback at the gateway
        self.assertEqual(self.snapshot(), before)
        self.assertFalse(self.send(msg, self.proof(msg, 1))["isError"])
        self.assertEqual(self.a.read_bytes(), b"changed")

    def test_gateway_fence_independent_of_adapter(self):
        msg = self.write_message()
        proof = self.proof(msg, 1)
        bad = bytearray(pt.unb64(proof))
        bad[-1] ^= 1
        before = self.snapshot()
        # Independently signed malicious claims must also fail, even though
        # the reference adapter would refuse them.
        for evidence in (None, pt.b64(bad), self.proof(msg, 1, key=self.wrong_key),
                         super().proof(msg, 1, provider=b"x"*32),
                         super().proof(msg, 1, issued=int(time.time())-60),
                         self.proof(msg, 2)):
            self.denied(self.send(msg, evidence))
            self.assertEqual(self.snapshot(), before)
        self.denied(self.send(self.write_message("different"), proof))
        for token in (pf.TOKEN, pf.OTHER_TOKEN):
            session, _ = self.connect(token)
            self.denied(self.send(msg, proof, session, token))
        self.assertEqual(self.snapshot(), before)
        self.assertFalse(self.send(msg, proof)["isError"])
        after = self.snapshot()
        self.denied(self.send(msg, proof))
        for kw in ({"conversation": b"x"*32}, {"turn_id": b"x"*32}):
            self.denied(self.send(msg, self.proof(msg, 2, **kw)))
            self.assertEqual(self.snapshot(), after)
        self.assertFalse(self.send(msg, self.proof(msg, 2))["isError"])

    def test_revocation_and_nested_denial(self):
        before = self.snapshot()
        msg = self.message("exec", {"steps": [
            {"tool":"write_file","arguments":{"path":"a.txt","content":"denied","overwrite":True}},
            {"tool":"exec","arguments":{"steps":[]}}]})
        result = self.send(msg, self.proof(msg, 1))
        self.assertTrue(result["isError"], result)
        self.assertEqual(json.loads(result["content"][0]["text"])["code"], "CODE_MODE_TOOL_DENIED")
        self.assertEqual(self.snapshot(), before)
        direct = self.write_message("revoked")
        evidence = self.proof(direct, 2)
        self.f.doc["clients"][0]["tools"].remove("write_file")
        self.f.write_config()
        self.assertTrue(self.send(direct, evidence)["isError"])
        self.assertEqual(self.snapshot(), before)
        self.f.stop(self.proc)
        self.proc = self.f.start()
        self.session, self.binding = self.connect()
        # Fresh authentic evidence does not restore the removed grant.
        self.assertTrue(self.send(direct, self.proof(direct, 1))["isError"])
        self.assertEqual(self.snapshot(), before)

    def test_key_revocation_and_sandbox_boundary(self):
        # Same sandbox configuration as signer, independently inspect from
        # inside. No gateway or credential directory is mounted.
        host_net = os.readlink("/proc/self/ns/net")
        cmd = self.command()[:-1] + ["/usr/bin/sh", "-c",
            'test ! -e "$1" && test ! -e "$2" && test ! -e "$3" && '
            'test -r /key.der && test -x /adapter && '
            'test ! -e /run/user && test -z "${HOME-}" && '
            'grep -q "^CapEff:[[:space:]]*0000000000000000$" /proc/self/status && '
            'grep -q "^NoNewPrivs:[[:space:]]*1$" /proc/self/status && '
            'readlink /proc/self/ns/net', "fixture", str(self.f.config),
            str(self.f.workspace), str(self.f.audit)]
        out = subprocess.check_output(cmd, timeout=3, text=True).strip()
        self.assertRegex(out, r"^net:\[\d+\]$")
        self.assertNotEqual(out, host_net)
        # The original key is valid before replacement and the signed
        # request has not yet consumed a sequence. Revoke only the key;
        # leave write_file granted so denial cannot be attributed to that.
        before = self.snapshot()
        msg = self.write_message("old key")
        evidence = self.proof(msg, 1)
        keys = self.f.doc["clients"][0]["provider_turn_keys"]
        keys[pt.PROVIDER.hex()] = keys[pt.OTHER_PROVIDER.hex()]
        self.f.write_config()
        # Duplicate anchors are an invalid policy, not a valid rotation.
        status, _, body = self.f.request(self.f.mcp, "POST", "/mcp", msg,
            **{"Authorization": "Bearer " + pf.TOKEN,
               "Mcp-Session-Id": self.session, pt.HEADER: evidence})
        self.assertEqual(status, 503)
        self.assertEqual(body, b"Authorization state unavailable or restart required")
        self.assertEqual(self.snapshot(), before)
        del keys[pt.OTHER_PROVIDER.hex()]
        self.f.write_config()
        # A valid replacement must also invalidate the old session proof.
        self.denied(self.send(msg, evidence))
        self.assertEqual(self.snapshot(), before)
        self.f.stop(self.proc)
        self.proc = self.f.start()
        self.session, self.binding = self.connect()
        self.denied(self.send(msg, self.proof(msg, 1)))
        self.assertEqual(self.snapshot(), before)
        self.assertFalse(self.send(msg, self.proof(msg, 1, key=self.wrong_key))["isError"])
        self.assertEqual(self.a.read_bytes(), b"old key")

    def test_timeout_disconnect_and_cleanup(self):
        msg = self.write_message()
        frame = self.frame(json.dumps(msg).encode())
        before = self.snapshot()
        # EOF in the middle of a frame is a typed refusal.
        self.assertEqual(self.invoke(frame[:40]), MAGIC + b"\x03\x00")
        # Keep stdin open: the adapter must wait for EOF and must never sign
        # a prefix as a complete operation. Kill only the owned sandbox.
        with subprocess.Popen(self.command(), stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            owned = {}
            try:
                child.stdin.write(frame)
                child.stdin.flush()
                deadline = time.monotonic() + 1
                while not owned and time.monotonic() < deadline:
                    owned = self.descendants(child.pid)
                    time.sleep(.01)
                self.assertTrue(owned, "no sandbox descendants observed")
                with self.assertRaises(subprocess.TimeoutExpired):
                    child.wait(timeout=.2)
                self.assertIsNone(child.poll())
                self.assertFalse(select.select([child.stdout], [], [], 0)[0],
                                 "fixture emitted a proof without EOF")
                owned.update(self.descendants(child.pid))
            finally:
                # Do not close stdin while the sandbox may still sign. Wait
                # for the exact owned process identities to disappear first.
                child.kill()
                child.wait(timeout=3)
                deadline = time.monotonic() + 3
                while True:
                    rows = self.identities()
                    surviving = {pid: stamp for pid, stamp in owned.items()
                                 if pid in rows and rows[pid][1] == stamp}
                    if not surviving or time.monotonic() >= deadline:
                        break
                    time.sleep(.02)
                out, _ = child.communicate(timeout=3)
            self.assertEqual(surviving, {})
            self.assertEqual(out, b"")
            self.assertIsNotNone(child.returncode)
        self.assertEqual(self.snapshot(), before)
        # The sequence is still available; neither failed exchange dispatched.
        self.assertFalse(self.send(msg, self.proof(msg, 1))["isError"])


if __name__ == "__main__":
    names = ["test_adapter_capture_restore_and_usage", "test_wire_refusals_and_no_effect",
             "test_gateway_fence_independent_of_adapter", "test_revocation_and_nested_denial",
             "test_key_revocation_and_sandbox_boundary", "test_timeout_disconnect_and_cleanup"]
    suite = unittest.TestSuite(Adapter(name) for name in names)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())