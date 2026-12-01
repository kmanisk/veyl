#!/usr/bin/env python3
"""Provider-session plan, finish, local usage and read-only registry contracts."""
import http.client
import json
import os
import signal
import time
from pathlib import Path
import unittest
from unittest.mock import patch

import cos_commands as cc
import product_features as pf
import provider_turns as pt

TOOLS = {"update_plan", "session_finish", "usage", "agents"}


class Sessions(cc.Assertions, unittest.TestCase):
    def setUp(self):
        self.p = p = pt.ProviderTurns()
        p.setUp()
        self.addCleanup(p.doCleanups)
        self.f = f = p.f
        f.stop(p.proc)
        cc.configure(f)
        for c in f.doc["clients"]:
            c["tools"] = sorted(set(c["tools"]) | TOOLS | {"batch_read"})
        f.write_config()
        p.proc = f.start()
        p.session, p.binding = p.connect()

    def ok(self, name, args, turn=1):
        return self.p.signed(name, args, turn)

    def reject(self, name, args, code, turn=1, proof_kwargs=None):
        p = self.p
        msg = p.message(name, args, p.number + 1)
        proof = p.proof(msg, p.number + 1, turn, **(proof_kwargs or {}))
        p.denied(p.send(msg, proof), code)

    def restart(self, cursor, turn=2, consumed=0):
        p = self.p
        self.f.stop(p.proc)
        p.proc = self.f.start()
        p.session, p.binding = p.connect()
        p.number += consumed
        return self.ok(pt.TOOL, {"action":"recover_session","cursor":cursor,"confirm":True},turn)

    def test_plan_identity_validation_and_recovery(self):
        p = self.p
        initial = {"explanation":" approach ","plan":[{"step":" first ","status":"in_progress"},{"step":"second","status":"pending"}]}
        msg = p.message("update_plan", initial)
        p.denied(p.send(msg))
        p.denied(p.send(msg,p.proof(msg,1,key=p.wrong_key)))
        plan = self.ok("update_plan",initial)
        self.assertEqual(plan["plan"]["plan"],[{"step":"first","status":"in_progress"},{"step":"second","status":"pending"}])
        self.assertEqual(plan["plan"]["explanation"],"approach")
        for invalid in [
            {"plan":[{"step":"bad","status":"running"}]},
            {"plan":[{"step":"a","status":"in_progress"},{"step":"b","status":"in_progress"}]},
            {"plan":[{"step":"a","status":"pending","details":None}]},
            {"plan":[{"step":"x"*161,"status":"pending"}]},
            {"plan":[],"session_id":plan["session_id"]},
        ]:
            self.reject("update_plan",invalid,"CONTINUATION_INVALID_ARGUMENTS")
        # A correctly signed foreign client must not recover or replace the
        # primary client's actual durable plan, even with its recovery cursor.
        other,binding=p.connect(pf.OTHER_TOKEN)
        recover=p.message(pt.TOOL,{"action":"recover_session","cursor":plan["recovery_cursor"],"confirm":True})
        p.denied(p.send(recover,p.proof(recover,p.number+1,2,binding=binding),other,pf.OTHER_TOKEN),"SESSION_ACCESS_DENIED")
        foreign=p.message("update_plan",{"plan":[{"step":"foreign","status":"completed"}]})
        result=p.send(foreign,p.proof(foreign,1,binding=binding),other,pf.OTHER_TOKEN)
        self.assertFalse(result["isError"],result)
        foreign_plan=json.loads(result["content"][0]["text"])
        self.assertNotEqual(foreign_plan["session_id"],plan["session_id"])
        self.assertEqual(foreign_plan["plan"]["plan"],[{"step":"foreign","status":"completed"}])
        after = self.ok(pt.TOOL,{"action":"session_status"})
        self.assertEqual(after["plan"],plan["plan"])
        recovered = self.restart(after["recovery_cursor"])
        self.assertEqual(recovered["session_id"],plan["session_id"])
        self.assertEqual(recovered["plan"],plan["plan"])
        self.assertEqual(self.ok("update_plan",{"plan":[]},2)["plan"],{"plan":[]})

    def test_finish_stops_child_and_is_terminal(self):
        p = self.p
        def process_identities():
            result={}
            for proc in Path("/proc").iterdir():
                if not proc.name.isdecimal():
                    continue
                try:
                    fields=(proc/"stat").read_text().rsplit(")",1)[1].split()
                    result[int(proc.name)]=(int(fields[1]),int(fields[19]))
                except (FileNotFoundError,ProcessLookupError,PermissionError):
                    continue
            return result

        def descendants():
            identities=process_identities()
            parents={p.proc.pid}
            owned={}
            while True:
                added={pid:stamp for pid,(parent,stamp) in identities.items()
                       if parent in parents and pid not in parents}
                if not added:
                    return owned
                owned.update(added)
                parents.update(added)

        baseline=descendants()
        tag = "veyl-cos-finish-" + self.f.base.name
        child_tag=tag+"-child"
        p.number += 1
        msg = p.message("exec_command",{"cmd":"(sleep 4; printf late > a.txt) & bash -c 'exec -a "+child_tag+" /usr/bin/sleep 60' & exec -a "+tag+" /usr/bin/sleep 60","yield_time_ms":500})
        cmd = self.structured(p.send(msg,p.proof(msg,p.number)))
        self.live(tag)
        self.live(child_tag)
        owned={pid:stamp for pid,stamp in descendants().items() if baseline.get(pid)!=stamp}
        tagged={int(proc.name) for marker in (tag,child_tag) for proc in cc.processes(marker)}
        self.assertTrue(tagged.issubset(owned),(tagged,owned))
        self.assertGreaterEqual(len(owned),2,owned)
        completion = self.ok("session_finish",{"summary":"done"})
        self.gone(tag)
        self.gone(child_tag)
        # Check exact process identities (including zombies), not only argv
        # markers, so a renamed child or orphan cannot satisfy the assertion.
        def survivors():
            current=process_identities()
            return {pid:stamp for pid,stamp in owned.items()
                    if pid in current and current[pid][1]==stamp}
        deadline=time.monotonic()+5
        while survivors() and time.monotonic()<deadline:
            time.sleep(.05)
        self.assertEqual(survivors(),{})
        self.assertEqual({pid:stamp for pid,stamp in descendants().items()
                          if baseline.get(pid)!=stamp},{})
        self.assertEqual(completion["completion"]["summary"],"done")
        self.reject("write_file",{"path":"a.txt","content":"denied","overwrite":True},"SESSION_FINISHED")
        self.reject("update_plan",{"plan":[]},"SESSION_FINISHED")
        self.reject("session_finish",{"summary":"different"},"SESSION_FINISHED")
        self.reject("write_stdin",{"session_id":cmd["session_id"]},"SESSION_FINISHED")
        self.assertEqual(self.ok("agents",{"action":"status"})["sessions"][0]["state"],"finished")
        recovered = self.restart(completion["recovery_cursor"])
        self.assertEqual(recovered["completion"],completion["completion"])
        self.reject("write_file",{"path":"a.txt","content":"denied","overwrite":True},"SESSION_FINISHED",2)
        self.assertEqual(p.a.read_bytes(),b"before a")

    def test_usage_bytes_and_registry_isolated(self):
        p = self.p
        self.ok("update_plan",{"plan":[]})
        msg = p.message("read_file",{"path":"a.txt"},2)
        r = p.send(msg,p.proof(msg,2))
        self.assertFalse(r["isError"],r)
        self.assertEqual(r["content"][0]["text"],"before a")
        p.number = 2
        report = self.ok("usage",{})
        self.assertEqual(report["unit"],"bytes")
        self.assertIsNone(report["provider_tokens"])
        self.assertEqual(report["session"]["tool_calls"],3)
        self.assertEqual(report["session"]["argument_bytes"],len(b'{"plan":[]}')+len(b'{"path":"a.txt"}')+2)
        self.assertEqual(report["session"]["recorded_results"],2)
        self.assertGreater(report["session"]["result_bytes"],len(b"before a"))
        self.assertEqual(report["client_sessions"],1)
        own = self.ok("agents",{"action":"status"})
        self.assertFalse(own["delegation_enabled"])
        self.assertEqual([s["session_id"] for s in own["sessions"]],[report["session_id"]])
        for action in ("spawn","message","finish","delegate"):
            self.reject("agents",{"action":action},"CONTINUATION_INVALID_ARGUMENTS")
        self.reject("agents",{"action":"status","session_id":report["session_id"]},"CONTINUATION_INVALID_ARGUMENTS")
        other,binding=p.connect(pf.OTHER_TOKEN)
        msg=p.message("usage",{})
        result=p.send(msg,p.proof(msg,1,binding=binding),other,pf.OTHER_TOKEN)
        self.assertFalse(result["isError"],result)
        foreign=json.loads(result["content"][0]["text"])
        self.assertNotEqual(foreign["session_id"],report["session_id"])
        self.assertEqual(foreign["session"]["tool_calls"],1)
        self.assertEqual(foreign["client_sessions"],1)
        msg=p.message("agents",{"action":"status"})
        result=p.send(msg,p.proof(msg,2,binding=binding),other,pf.OTHER_TOKEN)
        self.assertFalse(result["isError"],result)
        self.assertEqual([s["session_id"] for s in json.loads(result["content"][0]["text"])["sessions"]],[foreign["session_id"]])

    def test_signed_batch_counted_once(self):
        p=self.p
        msg=p.message("batch_read",{"calls":[{"name":"read_file","arguments":{"path":"a.txt"}},{"name":"read_file","arguments":{"path":"b.txt"}}]})
        result=p.send(msg,p.proof(msg,1))
        self.assertFalse(result["isError"],result)
        rows=json.loads(result["content"][0]["text"])
        self.assertEqual(rows["returned"],2)
        self.assertEqual([r["result"]["content"][0]["text"] for r in rows["results"]],["before a","before b"])
        p.number=1
        report=self.ok("usage",{})
        self.assertEqual(report["session"]["tool_calls"],2)
        self.assertEqual(report["session"]["recorded_results"],1)

    def test_grants_required_and_no_spawn(self):
        p=self.p
        self.f.stop(p.proc)
        self.f.doc["clients"][0]["tools"] = sorted(set(self.f.doc["clients"][0]["tools"])-TOOLS)
        self.f.write_config()
        p.proc=self.f.start()
        p.session,p.binding=p.connect()
        _,reply=self.f.rpc("tools/list",p.session)
        self.assertFalse(TOOLS & {t["name"] for t in reply["result"]["tools"]})
        for name,args in [("update_plan",{"plan":[]}),("session_finish",{"summary":"done"}),("usage",{}),("agents",{"action":"status"})]:
            msg=p.message(name,args)
            p.denied(p.send(msg,p.proof(msg,1)))

    def crash_plan(self, point, published):
        p=self.p
        initial=self.ok("update_plan",{"plan":[{"step":"old","status":"pending"}]})
        self.f.stop(p.proc)
        with patch.dict(os.environ,{"VEYL_TEST_PROVIDER_SESSION_CRASH":point}):
            p.proc=self.f.start()
        p.session,p.binding=p.connect()
        recovered=self.ok(pt.TOOL,{"action":"recover_session","cursor":initial["recovery_cursor"],"confirm":True},2)
        msg=p.message("update_plan",{"plan":[{"step":"new","status":"completed"}]},p.number+1)
        with self.assertRaises((http.client.RemoteDisconnected,ConnectionResetError,BrokenPipeError)):
            p.send(msg,p.proof(msg,p.number+1,2))
        self.assertEqual(p.proc.wait(timeout=6),-signal.SIGKILL)
        state=self.restart(recovered["recovery_cursor"],turn=3,consumed=int(published))
        self.assertEqual(state["plan"]["plan"][0]["step"],"new" if published else "old")
        self.assertEqual(state["plan"]["plan"][0]["status"],"completed" if published else "pending")

    @unittest.skipUnless(os.environ.get("VEYL_COS_SESSION_TEST_HOOK")=="1","explicit crash probe")
    def test_plan_crash_before_publish(self):
        self.crash_plan("after_stage",False)

    @unittest.skipUnless(os.environ.get("VEYL_COS_SESSION_TEST_HOOK")=="1","explicit crash probe")
    def test_plan_crash_after_publish(self):
        self.crash_plan("after_publish",True)


if __name__=="__main__":
    unittest.main()
