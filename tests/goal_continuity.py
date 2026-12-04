#!/usr/bin/env python3
"""Phase 6B.1: durable context and fail-closed oversized handoffs."""
import json
import os
from pathlib import Path
import subprocess
import unittest

import goal_runner

ADAPTER = """#!/usr/bin/python3
import json, pathlib, sys
context = json.loads(''.join(sys.argv[1:]))
with pathlib.Path('turn-contexts.jsonl').open('a') as stream:
    stream.write(json.dumps(context) + '\\n')
criteria = context['acceptance_criteria']
plan = context['roadmap']
if context['iteration'] == 1:
    plan[0]['completed'] = True
    criteria[0]['evidence'] = 'First fixture verified'
    print(json.dumps({'progress':'First task done','roadmap':plan,
        'acceptance_criteria':criteria,'decisions':['Keep the approved design'],
        'findings':['A prior bug was reproduced'],'evidence':['First log retained']}))
else:
    plan[1]['completed'] = True
    criteria[1]['evidence'] = 'Second fixture verified'
    print(json.dumps({'progress':'Second task done','roadmap':plan,
        'acceptance_criteria':criteria}))
"""

class Continuity(unittest.TestCase):
    def setUp(self):
        # Reuse the existing disposable host and CLI fixture, not its tests.
        self.fixture = goal_runner.GoalRunner()
        self.addCleanup(self.fixture.doCleanups)
        self.fixture.setUp()
        self.fixture.adapter.write_text(ADAPTER)
        self.fixture.authorize()

    def json_cli(self, *args, data):
        f = self.fixture
        result = subprocess.run([goal_runner.BIN, *args], env=f.env,
                                input=json.dumps(data), capture_output=True,
                                text=True, timeout=15)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def create(self, name):
        return self.json_cli("goal","create",data={
            "description":name,"request_id":name,
            "acceptance_criteria":[{"description":"First check"},{"description":"Second check"}],
            "roadmap":[{"id":"first","description":"First task"},
                       {"id":"second","description":"Second task"}],
        })

    def test_prior_context_survives_explicit_controller_restart(self):
        f = self.fixture
        goal = self.create("continuity")
        first = json.loads(f.cli(*f.args(goal["id"]),"--iterations","1").stdout)
        self.assertEqual(first["state"], "paused")
        self.assertEqual(first["decisions"], ["Keep the approved design"])
        self.assertEqual(first["findings"], ["A prior bug was reproduced"])
        self.assertEqual(first["evidence"], ["First log retained"])
        second = json.loads(f.cli(*f.args(goal["id"],"retry"),"--iterations","1").stdout)
        contexts = [json.loads(line) for line in (f.workspace/"turn-contexts.jsonl").read_text().splitlines()]
        self.assertEqual(len(contexts), 2)
        for key in ("decisions","findings","evidence","blockers"):
            self.assertEqual(contexts[1].get(key), first[key], key)
        self.assertEqual(contexts[1]["acceptance_criteria"],first["acceptance_criteria"])
        self.assertEqual(contexts[1]["roadmap"],first["roadmap"])
        self.assertEqual(contexts[1]["iteration"], 2)
        self.assertEqual(second["state"], "completed")
        self.assertEqual(len(set(second["jobs"])),2)

    def test_oversized_context_is_durably_paused_before_dispatch(self):
        f = self.fixture
        goal = self.create("oversized")
        updated = self.json_cli("goal","update",data={
            "goal_id":goal["id"],"revision":goal["revision"],
            "findings":["雪"*300+str(i) for i in range(12)],
        })
        result = json.loads(f.cli(*f.args(goal["id"]),"--iterations","1").stdout)
        self.assertEqual(result["state"],"paused")
        self.assertIn("handoff exceeds 8 KB",result["execution"]["stop_reason"])
        self.assertEqual(result["jobs"],[])
        self.assertIsNone(result["execution"]["active"])
        self.assertEqual(result["findings"],updated["findings"])
        self.assertFalse((f.workspace/"turn-contexts.jsonl").exists())
        self.assertEqual(f.get(goal["id"]),result)

if __name__ == "__main__":
    unittest.main(verbosity=2)
