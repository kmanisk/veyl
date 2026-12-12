#!/usr/bin/env python3
"""Phase 6A: real adapter subprocess and existing durable runner; no model charges."""
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import unittest

ADAPTER = Path(os.environ["VEYL_CODEX_ADAPTER"]).resolve()
VEYL = Path(os.environ["MCP_GATEWAY_BIN"]).resolve()

FAKE_CODEX = r'''#!/usr/bin/python3
import json, os, pathlib, sys, time
args = sys.argv[1:]
assert args[:7] == ["--no-daemon", "-c", 'cli_auth_credentials_store="file"', "-a", "never", "exec", "--sandbox"], args
assert args[7:14] == ["workspace-write", "--ephemeral", "--ignore-user-config", "--color", "never", "--output-last-message", args[13]], args
assert args[14:] == ["-"], args
assert os.environ["CODEX_HOME"] == os.environ["HOME"]
assert "OPENAI_API_KEY" not in os.environ
assert "CODEX_TEST_SECRET" not in os.environ
assert pathlib.Path(args[13]).parent.parent == pathlib.Path(os.environ["CODEX_HOME"])
prompt = sys.stdin.read()
context = json.loads(prompt.split("VEYL CONTEXT JSON\n",1)[1])
with pathlib.Path("provider-attempts").open("a") as f:
    f.write(str(context["iteration"]) + "\n")
if context["objective"] == "provider failure":
    sys.exit(3)
if context["objective"] == "timeout":
    time.sleep(20)
    sys.exit(0)
if context["objective"] == "invalid result":
    pathlib.Path(args[13]).write_text("not json")
    sys.exit(0)
if context["objective"] == "oversized result":
    pathlib.Path(args[13]).write_text("x" * 16384)
    sys.exit(0)
if context["objective"] == "missing result":
    sys.exit(0)
if context["objective"] == "symlink result":
    pathlib.Path(args[13]).symlink_to(pathlib.Path.cwd() / "provider-attempts")
    sys.exit(0)
assert context["protocol"] == "veyl-goal-turn-v1"
if context["iteration"] == 1 and context["objective"] == "two turns":
    output = {"progress":"planned", "roadmap":[{"id":"work","description":"Check fixture","completed":False}]}
else:
    pathlib.Path("result.txt").write_text("verified\n")
    criteria = context.get("acceptance_criteria", [])
    for c in criteria:
        c["evidence"] = "Read result.txt and verified its bytes"
    output = {"progress":"verified", "roadmap":[{"id":"work","description":"Check fixture","completed":True}], "acceptance_criteria":criteria}
pathlib.Path(args[13]).write_text(json.dumps(output))
print("not the final model response", file=sys.stdout)
print("diagnostic output must not leak", file=sys.stderr)
'''

class AdapterTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="veyl-codex-adapter-")
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.workspace = self.base / "workspace"
        self.workspace.mkdir(mode=0o700)
        self.home = self.base / "codex-home"
        self.home.mkdir(mode=0o700)
        self.cli = self.base / "codex"
        self.cli.write_text(FAKE_CODEX)
        self.cli.chmod(0o700)
        self.sha = hashlib.sha256(self.cli.read_bytes()).hexdigest()
        self.args = [str(ADAPTER),"--codex",str(self.cli),"--sha256",self.sha,
                     "--home",str(self.home),"--timeout-seconds","10","--"]
        self.env = dict(os.environ, CODEX_TEST_SECRET="must-not-forward", OPENAI_API_KEY="fixture-not-a-real-key")

    def context(self, objective):
        return json.dumps({"protocol":"veyl-goal-turn-v1","goal_id":"a"*32,
                           "objective":objective,"iteration":1,"acceptance_criteria":[]})

    def invoke(self, objective, args=None, raw=None):
        context = self.context(objective) if raw is None else raw
        # Split at a nontrivial boundary, as Veyl does for actual turns.
        return subprocess.run([*(args or self.args),context[:37],context[37:]],
                              cwd=self.workspace,env=self.env,capture_output=True,
                              text=True,timeout=20)

    def test_success_and_no_ambient_credentials_or_console_output(self):
        result = self.invoke("Unicode café")
        self.assertEqual(result.returncode,0,result.stderr)
        value = json.loads(result.stdout)
        self.assertEqual(value["progress"],"verified")
        self.assertEqual((self.workspace/"provider-attempts").read_text(),"1\n")
        self.assertEqual((self.workspace/"result.txt").read_text(),"verified\n")
        self.assertEqual(list(self.home.iterdir()),[])
        self.assertEqual(result.stderr,"")

    def test_failed_uncertain_outputs_are_blockers_not_retries(self):
        for objective in ("provider failure","invalid result","oversized result",
                          "missing result","symlink result"):
            with self.subTest(objective=objective):
                result = self.invoke(objective)
                self.assertEqual(result.returncode,0,result.stderr)
                value = json.loads(result.stdout)
                self.assertTrue(value.get("blockers"),value)
                self.assertNotIn("acceptance_criteria",value)
        self.assertEqual((self.workspace/"provider-attempts").read_text().splitlines(),["1"]*5)
        self.assertEqual(list(self.home.iterdir()),[])

    def test_timeout_stops_provider_and_returns_blocker(self):
        args = self.args.copy()
        args[8] = "1"
        result = self.invoke("timeout", args)
        self.assertEqual(result.returncode, 0, result.stderr)
        value = json.loads(result.stdout)
        self.assertIn("timed out", value["blockers"][0])
        self.assertEqual((self.workspace / "provider-attempts").read_text(), "1\n")
        self.assertEqual(list(self.home.iterdir()), [])

    def test_authenticated_adapter_refuses_before_cli_spawn(self):
        args = [self.args[0], "--authenticated", *self.args[1:]]
        result = self.invoke("paid request", args)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("hard token and spend ceilings", json.loads(result.stdout)["blockers"][0])
        self.assertFalse((self.workspace / "provider-attempts").exists())
        self.assertEqual(list(self.home.iterdir()), [])

    def test_implicit_credentials_refused_before_cli_spawn(self):
        (self.home / "auth.json").write_text("synthetic credential fixture")
        result = self.invoke("implicit paid request")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Fixture provider home must be empty", json.loads(result.stdout)["blockers"][0])
        self.assertFalse((self.workspace / "provider-attempts").exists())

    def test_invalid_admission_never_spawns(self):
        bad = self.args.copy()
        bad[4] = "0"*64
        for args, raw in [(bad,None),(self.args,"{}"),(self.args,"x"*8001)]:
            result = self.invoke("unused",args,raw)
            self.assertEqual(result.returncode,0,result.stderr)
            self.assertTrue(json.loads(result.stdout).get("blockers"))
        self.home.chmod(0o755)
        result = self.invoke("unused")
        self.assertTrue(json.loads(result.stdout).get("blockers"))
        self.assertFalse((self.workspace/"provider-attempts").exists())

    def test_real_veyl_goal_controller_two_turns_and_stop(self):
        local = self.base / "veyl-home"
        local.mkdir(mode=0o700)
        env = dict(self.env, HOME=str(local), XDG_RUNTIME_DIR=str(self.base/"no-manager"))
        wrapper = self.base / "adapter"
        wrapper.write_text("#!/bin/sh\nexec " + shlex.join(self.args) + ' "$@"\n')
        wrapper.chmod(0o700)
        def cli(*args):
            r = subprocess.run([str(VEYL),*map(str,args)],env=env,capture_output=True,text=True,timeout=30)
            self.assertEqual(r.returncode,0,r.stderr)
            return r.stdout
        cli("init","--root",self.workspace)
        cli("mode","yolo","dev","--yes")
        for objective, expected, turns in (("two turns","completed",2),("provider failure","blocked",1)):
            goal = json.loads(cli("goal","create",objective,"--criterion","Verify fixture"))
            result = json.loads(cli("goal","run",goal["id"],"--runner",wrapper,
                                    "--confirm-runner","--iterations","4","--seconds","25",
                                    "--retries","0"))
            self.assertEqual(result["state"],expected,result)
            self.assertEqual(len(result["jobs"]),turns,result)
            self.assertEqual(len(set(result["jobs"])),turns)
            self.assertEqual(json.loads(cli("goal","get",goal["id"])),result)
        self.assertEqual((self.workspace/"provider-attempts").read_text(),"1\n2\n1\n")

if __name__ == "__main__":
    unittest.main(verbosity=2)
