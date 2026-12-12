#!/usr/bin/env python3
"""Exercise the actual native messaging binary against disposable MCP goals."""
import concurrent.futures
import fcntl
import os
import time
import json
import struct
import subprocess
import unittest
import uuid

import durable_goals as dg
import product_features as pf


def uid():
    return str(uuid.uuid4())


class BrowserBridge(unittest.TestCase):
    def setUp(self):
        self.f = dg.DurableGoals()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.goal = self.f.call("goal_create", {
            "request_id":"browser-bridge", "description":"Fixture goal",
            "acceptance_criteria":[{"description":"Check fixture"}],
            "roadmap":[{"id":"task","description":"Do work"}]})
        self.conv, self.user, self.assistant = uid(), uid(), uid()
        self.ref = {"goal_id":self.goal["id"]}

    def cli(self,*args,ok=True):
        r=subprocess.run([pf.BIN,"goal","browser",*args,"--config",self.f.f.config],
            capture_output=True,text=True,timeout=10)
        self.assertEqual(r.returncode==0,ok,r.stderr)
        return json.loads(r.stdout) if ok else r.stderr

    def raw(self,payload,ok=True):
        r=subprocess.run([pf.BIN,"goal","browser","native","--config",self.f.f.config],
            input=payload,capture_output=True,timeout=10)
        self.assertEqual(r.returncode==0,ok,r.stderr)
        if not ok:
            return r
        self.assertGreaterEqual(len(r.stdout),4)
        size,=struct.unpack("<I",r.stdout[:4])
        self.assertEqual(len(r.stdout),4+size)
        return json.loads(r.stdout[4:])

    def native(self,action,**fields):
        payload=json.dumps(dict(dict(conversation=self.conv,action=action),**fields)).encode()
        return self.raw(struct.pack("<I",len(payload))+payload)

    def arm(self,turns="3",*extra):
        return self.cli("arm",self.goal["id"],self.conv,"--turns",turns,"--seconds","600","--confirm",*extra)

    def claim(self,**kw):
        return self.native("claim",**dict(dict(user=self.user,assistant=self.assistant),**kw))

    def autonomy(self, operation):
        fixture = self.f.f
        status, _, body = fixture.request(fixture.admin, "POST", "/api/dashboard/goal-autonomy",
            {"operation": operation, "confirm": True}, **fixture.pair())
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body)["disabled"], operation == "disable")

    def test_global_stop_fences_browser_claims_across_restart_and_reenable(self):
        self.arm("2")
        claim = self.claim()
        self.assertEqual(claim["status"], "dispatch")
        self.assertEqual(claim["remaining"], 1)
        self.autonomy("disable")
        fixture = self.f.f
        self.f.gateway.kill()
        self.assertLess(self.f.gateway.wait(timeout=8), 0)
        self.f.gateway = fixture.start()
        denied = self.native("check", id=claim["id"])
        self.assertEqual(denied["status"], "autonomy_disabled")
        self.assertEqual(denied["remaining"], 1)
        self.autonomy("enable")
        self.assertEqual(self.native("check", id=claim["id"])["status"], "autonomy_epoch_changed")
        self.assertFalse(self.native("ack", id=claim["id"], user=uid())["ok"])
        self.assertEqual(self.cli("status", self.conv)["remaining"], 1)

    def test_global_stop_blocks_new_work_but_keeps_authorized_acknowledgements(self):
        self.arm("2")
        ticket_goal = self.f.call("goal_create", {
            "request_id": "second-browser-goal", "description": "Separate prepared goal",
            "acceptance_criteria": [{"description": "Check fixture"}],
        })
        ticket = self.cli("prepare", ticket_goal["id"], "--turns", "2", "--seconds", "600",
                          "--confirm")["ticket"]
        claim = self.claim()
        self.assertEqual(self.native("check", id=claim["id"])["status"], "authorized")
        self.autonomy("disable")
        listing = b'{"action":"prepared"}'
        self.assertEqual(self.raw(struct.pack("<I", len(listing)) + listing)["entries"], [])
        launch = self.native("launch", conversation=ticket)
        self.assertEqual((launch["status"], launch["remaining"]), ("autonomy_disabled", 2))
        received = uid()
        self.assertEqual(self.native("ack", id=claim["id"], user=received)["status"], "acknowledged")
        self.assertEqual(self.claim(user=received, assistant=uid())["status"], "autonomy_disabled")
        self.autonomy("enable")
        launched = self.native("launch", conversation=ticket)
        self.assertEqual(launched["status"], "bootstrap_dispatch")
        self.autonomy("disable")
        self.autonomy("enable")
        self.assertEqual(self.native("bootstrap_check", conversation=ticket, id=launched["id"])["status"],
                         "autonomy_epoch_changed")

    def test_malformed_autonomy_state_refuses_browser_dispatch_without_debit(self):
        self.arm("2")
        self.autonomy("enable")
        config = self.f.f.config
        autonomy = config.parent / ("." + config.name + ".goals") / "autonomy.json"
        data = autonomy.read_bytes()
        before = self.cli("status", self.conv)
        autonomy.write_text('{"version":1,"enabled":true,"epoch":"invalid"}')
        self.assertFalse(self.claim()["ok"])
        self.assertEqual(self.cli("status", self.conv), before)
        autonomy.write_bytes(data)
        claim = self.claim()
        self.assertEqual((claim["status"], claim["remaining"]), ("dispatch", 1))
        self.assertEqual(self.native("check", id=claim["id"])["status"], "authorized")

    def fresh(self,**kw):
        goal=self.f.call("goal_get",self.ref)
        return self.f.call("goal_update",dict(self.ref,revision=goal["revision"],
            progress="Verified fixture progress",
            handoff={"completed_work":"Work","outstanding_work":"Next task",
                     "test_results":"Fixture pass","next_action":"Continue"},
            **kw))

    def test_explicit_pin_update_is_paused_scoped_and_compare_and_swap(self):
        self.arm("2")
        empty={"model":None,"effort":None}
        selected={"model":"Reviewed model","effort":"high"}
        req={"selection":selected,"expected_selection":empty}
        self.assertEqual(self.native("pin_selection",**req)["status"],"selection_requires_paused")
        self.native("pause")
        before=self.cli("status",self.conv)
        self.assertFalse(self.native("pin_selection",**req,project_scope="g-p-"+"a"*32)["ok"])
        self.assertFalse(self.native("pin_selection",**dict(req,selection=empty))["ok"])
        changed=self.native("pin_selection",**req)
        self.assertEqual(changed["status"],"selection_pinned")
        self.assertEqual(changed["selection"],selected)
        self.assertTrue(changed["paused"])
        after=self.cli("status",self.conv)
        self.assertEqual(after,{**before,"selection":selected})
        self.assertEqual(self.native("pin_selection",**req),changed)
        replacement={"model":"Other reviewed model","effort":"medium"}
        self.assertEqual(self.native("pin_selection",selection=replacement,expected_selection=empty)["status"],
                         "selection_conflict")
        self.assertFalse(self.native("pin_selection",selection={"model":None,"effort":"medium"},
                                     expected_selection=selected)["ok"])
        self.assertEqual(self.native("status")["selection"],selected)
        self.assertEqual(self.native("resume")["status"],"armed")
        self.assertEqual(self.claim(selection=replacement)["status"],"provider_selection_changed")
        claim=self.claim(selection=selected)
        self.assertEqual(claim["status"],"dispatch")
        self.assertEqual(self.native("pause")["status"],"uncertain")
        self.assertEqual(self.native("pin_selection",selection=replacement,expected_selection=selected)["status"],
                         "selection_requires_paused")
        self.assertEqual(self.native("status")["selection"],selected)

    def test_exact_receipt_waits_for_transient_registry_lock(self):
        self.arm("2")
        first=self.claim()
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        config=self.f.f.config
        # Acquire the actual goal-directory lock, not an artificial
        # test-only rejection. Native ACK must wait without replaying Send.
        lock=os.open(config.parent/("."+config.name+".goals"),os.O_RDONLY|os.O_DIRECTORY)
        fcntl.flock(lock,fcntl.LOCK_EX)
        user=uid()
        request=json.dumps({"action":"ack","conversation":self.conv,"id":first["id"],"user":user}).encode()
        proc=subprocess.Popen([pf.BIN,"goal","browser","native","--config",config],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        try:
            proc.stdin.write(struct.pack("<I",len(request))+request)
            proc.stdin.flush()
            time.sleep(.12)
            early=proc.poll()
        finally:
            fcntl.flock(lock,fcntl.LOCK_UN);os.close(lock)
        out,err=proc.communicate(timeout=10)
        self.assertIsNone(early,"Receipt returned while registry lock was still held")
        self.assertEqual(proc.returncode,0,err)
        receipt=json.loads(out[4:])
        self.assertEqual(receipt["status"],"acknowledged")
        self.assertEqual(self.native("ack",id=first["id"],user=user),receipt)
        self.assertEqual(self.cli("status")["remaining"],1)

    def test_pause_after_authorization_acknowledge_and_restart(self):
        self.arm("3")
        first=self.claim()
        self.assertEqual(first["status"],"dispatch")
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        self.assertTrue(self.native("pause")["paused"])
        before=self.cli("status")
        self.assertEqual(self.native("resume")["status"],"uncertain")
        self.assertEqual(self.cli("status"),before)
        new_user=uid()
        ack=self.native("ack",id=first["id"],user=new_user)
        self.assertEqual(ack["status"],"acknowledged")
        self.assertTrue(ack["paused"])
        paused=self.cli("status")
        self.f.f.stop(self.f.gateway)
        self.f.gateway=self.f.f.start()
        self.f.session=self.f.f.connect()
        self.f.other=self.f.f.connect(pf.OTHER_TOKEN)
        self.assertEqual(self.native("status")["status"],"paused")
        self.assertEqual(self.cli("status"),paused)
        self.user,self.assistant=new_user,uid()
        self.fresh()
        self.assertEqual(self.claim()["status"],"paused")
        self.assertEqual(self.native("resume")["status"],"armed")
        self.assertEqual(self.cli("status"),dict(paused,paused=False))
        self.assertEqual(self.claim()["status"],"dispatch")
        self.assertEqual(self.cli("status")["remaining"],1)

    def test_delivery_requires_fresh_checkpoint_and_does_not_replay(self):
        self.assertEqual(self.native("status")["status"],"not_armed")
        self.assertEqual(self.arm()["status"],"armed")
        first=self.claim()
        self.assertEqual(first["status"],"dispatch")
        self.assertIn(self.goal["id"],first["prompt"])
        self.assertNotIn("Fixture goal",first["prompt"])
        self.assertEqual(self.claim()["status"],"uncertain")
        self.assertFalse(self.native("ack",id=first["id"],user=uid())["ok"])
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        self.assertEqual(self.native("check",id=first["id"])["status"],"denied")
        self.assertFalse(self.native("ack",id="a"*32,user=uid())["ok"])
        self.assertFalse(self.native("ack",id=first["id"],user=self.user)["ok"])
        new_user=uid()
        for _ in range(2):
            self.assertEqual(self.native("ack",id=first["id"],user=new_user)["status"],"acknowledged")
        self.user,self.assistant=new_user,uid()
        self.assertEqual(self.claim()["status"],"waiting_checkpoint")
        self.f.f.stop(self.f.gateway)
        self.f.gateway=self.f.f.start()
        self.f.session=self.f.f.connect()
        self.f.other=self.f.f.connect(pf.OTHER_TOKEN)
        self.assertEqual(self.claim()["status"],"waiting_checkpoint")
        self.fresh()
        second=self.claim()
        self.assertEqual(second["status"],"dispatch")
        self.assertNotEqual(first["id"],second["id"])
        self.assertEqual(self.cli("status")["remaining"],1)
        self.native("stop")
        self.assertEqual(self.native("check",id=second["id"])["status"],"denied")
        self.cli("arm",self.goal["id"],self.conv,"--turns","1","--seconds","600","--confirm",ok=False)
        self.assertEqual(self.arm("1","--ack-uncertain","--loop")["status"],"armed")
        self.assertIn("next substantial useful improvement",self.claim()["prompt"])

    def test_competing_claims_and_stop_on_user_move(self):
        self.arm()
        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            results=list(pool.map(lambda _:self.claim(),range(4)))
        sent=[r for r in results if r.get("status")=="dispatch"]
        self.assertEqual(len(sent),1,results)
        first=sent[0]
        self.assertFalse(self.native("status",conversation=uid())["ok"])
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        self.assertEqual(self.native("ack",id=first["id"],user=uid())["status"],"acknowledged")
        self.fresh()
        self.user,self.assistant=uid(),uid()
        self.assertEqual(self.claim()["status"],"user_moved")
        self.assertTrue(self.cli("status")["stopped"])
        self.assertEqual(self.claim()["status"],"stopped")

    def test_pause_policy_change_and_malformed_input(self):
        self.arm()
        first=self.claim()
        current=self.f.call("goal_get",self.ref)
        self.f.call("goal_pause",dict(self.ref,revision=current["revision"]))
        self.assertEqual(self.native("check",id=first["id"])["status"],"denied")
        self.cli("stop")
        paused=self.f.call("goal_get",self.ref)
        self.cli("arm",self.goal["id"],self.conv,"--turns","1","--seconds","600","--confirm","--ack-uncertain",ok=False)
        self.f.call("goal_resume",dict(self.ref,revision=paused["revision"]))
        self.arm("2","--ack-uncertain")
        self.f.f.stop(self.f.gateway)
        config=json.loads(self.f.f.config.read_text())
        config["clients"][1]["disabled"]=True
        self.f.f.config.write_text(json.dumps(config))
        self.assertEqual(self.claim()["status"],"policy_changed")
        self.raw(struct.pack("<I",8193),ok=False)
        self.raw(struct.pack("<I",9)+b"{}",ok=False)
        raw=b'{"action":"claim","action":"status","conversation":"'+self.conv.encode()+b'"}'
        self.assertFalse(self.raw(struct.pack("<I",len(raw))+raw)["ok"])
        self.assertFalse(self.native("claim",user="bad",assistant=self.assistant)["ok"])

    def test_budget_consumed_before_send_and_terminal_goal_blocks(self):
        self.arm("1")
        first=self.claim()
        self.assertEqual(first["remaining"],0)
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        self.user=uid()
        self.native("ack",id=first["id"],user=self.user)
        self.assistant=uid()
        self.fresh()
        self.assertEqual(self.claim()["status"],"exhausted")
        self.cli("stop")
        self.arm()
        goal=self.f.call("goal_get",self.ref)
        self.f.call("goal_cancel",dict(self.ref,revision=goal["revision"]))
        self.assertEqual(self.claim()["status"],"goal_not_actionable")

    def test_multiple_conversations_and_budget_preserving_rebind(self):
        self.arm("3")
        second=self.f.call("goal_create",{"request_id":"worker-browser","description":"Worker fixture",
            "acceptance_criteria":[{"description":"Check"}]})
        other=uid()
        self.cli("arm",second["id"],other,"--turns","2","--seconds","600","--confirm")
        conflict=uid()
        self.cli("arm",self.goal["id"],conflict,"--turns","2","--seconds","600","--confirm",ok=False)
        first=self.claim()
        worker=self.native("claim",conversation=other,user=uid(),assistant=uid())
        self.assertEqual(worker["status"],"dispatch")
        self.assertIn(second["id"],worker["prompt"])
        self.assertNotIn(self.goal["id"],worker["prompt"])
        self.assertFalse(self.native("check",conversation=other,id=first["id"])["status"]=="authorized")
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        self.native("ack",id=first["id"],user=uid())
        self.fresh()
        old=self.cli("status",self.conv)
        self.cli("rebind",self.conv,conflict,"--confirm",ok=False)
        self.cli("stop",self.conv)
        self.cli("rebind",self.conv,conflict,"--confirm")
        moved=self.cli("status",conflict)
        self.assertEqual(moved["remaining"],old["remaining"])
        self.assertEqual(moved["deadline"],old["deadline"])
        self.assertEqual(moved["goal"],old["goal"])
        self.assertEqual(moved["delivery"]["phase"],"ready")
        self.assertEqual(self.native("status")["status"],"goal_moved")
        self.assertEqual(self.native("claim",conversation=conflict,user=uid(),assistant=uid())["status"],"dispatch")
        self.assertEqual(self.cli("status",other)["delivery"]["phase"],"claimed")
        self.cli("stop")
        self.assertTrue(all(e["stopped"] for e in self.cli("status")["entries"].values()))

    def test_native_host_bundle_exact_origin_and_no_install(self):
        from pathlib import Path
        out=self.f.f.base/"bundle with 'quotes'"
        ext="a"*32
        result=self.cli("bundle",str(out),ext)
        self.assertFalse(result["installed"])
        manifest=json.loads(Path(result["manifest"]).read_text())
        self.assertEqual(manifest["allowed_origins"],["chrome-extension://"+ext+"/"])
        self.assertEqual(manifest["path"],result["wrapper"])
        self.assertEqual(out.stat().st_mode & 0o777,0o700)
        self.assertEqual(Path(result["wrapper"]).stat().st_mode & 0o777,0o700)
        self.arm()
        req=json.dumps({"action":"status","conversation":self.conv}).encode()
        frame=struct.pack("<I",len(req))+req
        r=subprocess.run([result["wrapper"],"untrusted-browser-argument"],input=frame,capture_output=True,timeout=5)
        self.assertEqual(r.returncode,0,r.stderr)
        self.assertEqual(json.loads(r.stdout[4:])["status"],"armed")
        self.cli("bundle",str(out),ext,ok=False)
        self.cli("bundle",str(out)+"2","invalid",ok=False)


    def test_prepared_goal_bootstrap_and_recovery(self):
        prepared=self.cli("prepare",self.goal["id"],"--turns","3","--seconds","600","--confirm")
        self.assertEqual(prepared["status"],"prepared")
        ticket=prepared["ticket"]
        self.assertEqual(self.native("status",conversation=ticket)["status"],"prepared")
        self.assertEqual(self.native("claim",conversation=ticket,user=self.user,assistant=self.assistant)["status"],"prepared")
        first=self.native("launch",conversation=ticket)
        self.assertEqual(first["status"],"bootstrap_dispatch")
        self.assertEqual(first["remaining"],2)
        self.assertIn(self.goal["id"],first["prompt"])
        self.assertEqual(self.native("launch",conversation=ticket)["status"],"not_prepared")
        self.assertEqual(self.native("check",conversation=ticket,id=first["id"])["status"],"denied")
        destination,user=uid(),uid()
        self.assertFalse(self.native("bootstrap_ack",conversation=ticket,id=first["id"],destination=destination,user=user)["ok"])
        self.assertEqual(self.native("bootstrap_check",conversation=ticket,id=first["id"])["status"],"authorized")
        self.assertEqual(self.native("bootstrap_check",conversation=ticket,id=first["id"])["status"],"denied")
        self.f.f.stop(self.f.gateway)
        self.f.gateway=self.f.f.start()
        self.f.session=self.f.f.connect()
        self.f.other=self.f.f.connect(pf.OTHER_TOKEN)
        self.assertEqual(self.native("status",conversation=ticket)["status"],"uncertain")
        for _ in range(2):
            self.assertEqual(self.native("bootstrap_ack",conversation=ticket,id=first["id"],destination=destination,user=user)["status"],"acknowledged")
        self.assertEqual(self.native("status",conversation=ticket)["status"],"goal_moved")
        self.assertFalse(self.native("bootstrap_ack",conversation=ticket,id=first["id"],destination=uid(),user=user)["ok"])
        state=self.cli("status",destination)
        self.assertEqual(state["deadline"],prepared["deadline"])
        self.assertEqual(state["remaining"],2)
        self.assertEqual(state["goal"],self.goal["id"])
        self.assertEqual(self.native("claim",conversation=destination,user=user,assistant=uid())["status"],"waiting_checkpoint")
        self.fresh()
        self.assertEqual(self.native("claim",conversation=destination,user=user,assistant=uid())["status"],"dispatch")

    def test_automatic_compaction_consumes_original_budget(self):
        self.arm("3","--compact-every","1")
        first=self.claim()
        self.assertEqual(first["status"],"dispatch")
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        self.user,self.assistant=uid(),uid()
        self.native("ack",id=first["id"],user=self.user)
        self.assertEqual(self.claim()["status"],"waiting_checkpoint")
        self.fresh()
        before=self.cli("status")
        for request in ({}, {"fresh_chat_authorized":False}):
            denied=self.claim(**request)
            self.assertEqual(denied["status"],"fresh_chat_permission_required")
            self.assertEqual(denied["remaining"],2)
            self.assertEqual(self.cli("status"),before)
            self.assertEqual(self.native("status")["status"],"armed")
        rotation=self.claim(fresh_chat_authorized=True)
        self.assertEqual(rotation["status"],"bootstrap_dispatch")
        self.assertEqual(rotation["remaining"],1)
        self.assertEqual(self.native("bootstrap_check",id=rotation["id"])["status"],"authorized")
        dst,user=uid(),uid()
        self.assertEqual(self.native("bootstrap_ack",id=rotation["id"],destination=dst,user=user)["status"],"acknowledged")
        self.assertEqual(self.cli("status",dst)["since_compact"],0)
        self.assertEqual(self.cli("status",dst)["deadline"],rotation["deadline"])
        self.assertEqual(self.native("status")["status"],"goal_moved")

    def test_selection_survives_native_restart_rotation_and_rejects_drift(self):
        self.arm("4","--compact-every","1")
        pin={"model":"Fixture Model","effort":"high"}
        initial=self.cli("status")
        for invalid in ({"model":"bad\nlabel","effort":"high"},{"model":"A","effort":"invalid"},{"model":"A","effort":None,"extra":True}):
            self.assertFalse(self.claim(selection=invalid)["ok"])
            self.assertEqual(self.cli("status"),initial)
        first=self.claim(selection=pin)
        self.assertEqual(first["status"],"dispatch")
        self.assertEqual(first["selection"],pin)
        self.assertEqual(self.native("check",id=first["id"])["status"],"authorized")
        self.user,self.assistant=uid(),uid()
        self.native("ack",id=first["id"],user=self.user)
        self.f.f.stop(self.f.gateway)
        self.f.gateway=self.f.f.start()
        self.f.session=self.f.f.connect()
        self.f.other=self.f.f.connect(pf.OTHER_TOKEN)
        self.fresh()
        self.assertEqual(self.native("status")["selection"],pin)
        before=self.cli("status")
        for change in ({}, {"selection":{"model":"Other","effort":"high"}},{"selection":{"model":"Fixture Model","effort":None}}):
            r=self.claim(fresh_chat_authorized=True,**change)
            self.assertEqual(r["status"],"provider_selection_changed")
            self.assertEqual(self.cli("status"),before)
        rotation=self.claim(selection=pin,fresh_chat_authorized=True)
        self.assertEqual(rotation["status"],"bootstrap_dispatch")
        self.assertEqual(rotation["selection"],pin)
        self.assertEqual(self.native("bootstrap_check",id=rotation["id"])["status"],"authorized")
        dst,user=uid(),uid()
        self.assertEqual(self.native("bootstrap_ack",id=rotation["id"],destination=dst,user=user)["status"],"acknowledged")
        self.assertEqual(self.native("status",conversation=dst)["selection"],pin)
        self.assertEqual(self.cli("status",dst)["selection"],pin)
        goal=self.f.call("goal_get",self.ref)
        self.f.call("goal_update",dict(self.ref,revision=goal["revision"],
            progress="Verified destination progress",
            handoff={"completed_work":"Destination work","outstanding_work":"Next",
                     "test_results":"Destination pass","next_action":"Continue destination"}))
        before=self.cli("status",dst)
        self.assertEqual(self.native("claim",conversation=dst,user=user,assistant=uid())["status"],"provider_selection_changed")
        self.assertEqual(self.cli("status",dst),before)
        self.assertEqual(self.native("claim",conversation=dst,user=user,assistant=uid(),selection=pin)["status"],"dispatch")

    def test_compaction_requires_checkpoint_and_stop_does_not_rearm(self):
        self.arm("3")
        self.assertEqual(self.native("compact",user=self.user,assistant=self.assistant)["status"],"waiting_checkpoint")
        self.fresh()
        before=self.cli("status")
        denied=self.native("compact",user=self.user,assistant=self.assistant)
        self.assertEqual(denied["status"],"fresh_chat_permission_required")
        self.assertEqual(self.cli("status"),before)
        first=self.native("compact",user=self.user,assistant=self.assistant,fresh_chat_authorized=True)
        self.assertEqual(first["status"],"bootstrap_dispatch")
        self.assertEqual(self.native("bootstrap_check",id=first["id"])["status"],"authorized")
        self.native("stop")
        dst=uid()
        self.assertEqual(self.native("bootstrap_ack",id=first["id"],destination=dst,user=uid())["status"],"acknowledged")
        self.assertTrue(self.cli("status",dst)["stopped"])
        self.assertEqual(self.native("status",conversation=dst)["status"],"stopped")

    def test_bootstrap_policy_and_revision_recheck(self):
        self.arm()
        self.fresh()
        rotation=self.native("compact",user=self.user,assistant=self.assistant,fresh_chat_authorized=True)
        self.assertEqual(rotation["status"],"bootstrap_dispatch")
        goal=self.f.call("goal_get",self.ref)
        self.f.call("goal_pause",dict(self.ref,revision=goal["revision"]))
        self.assertEqual(self.native("bootstrap_check",id=rotation["id"])["status"],"denied")
        self.assertFalse(self.native("bootstrap_ack",id=rotation["id"],destination=uid(),user=uid())["ok"])
        self.assertEqual(self.native("status")["status"],"uncertain")


    def test_prepared_queue_is_read_only_and_excludes_unavailable(self):
        def queue(**fields):
            payload=json.dumps(dict(action="prepared",**fields)).encode()
            return self.raw(struct.pack("<I",len(payload))+payload)
        self.assertEqual(queue()["entries"],[])
        prepared=self.cli("prepare",self.goal["id"],"--turns","3","--seconds","600","--confirm")
        ticket=prepared["ticket"]
        before=self.cli("status",ticket)
        for _ in range(2):
            items=queue()["entries"]
            self.assertEqual(items,[dict(goal_id=self.goal["id"],ticket=ticket,remaining=3,deadline=before["deadline"])])
            self.assertEqual(self.cli("status",ticket),before)
        self.assertFalse(queue(conversation=ticket)["ok"])
        goal=self.f.call("goal_get",self.ref)
        self.f.call("goal_pause",dict(self.ref,revision=goal["revision"]))
        self.assertEqual(queue()["entries"],[])
        goal=self.f.call("goal_get",self.ref)
        self.f.call("goal_resume",dict(self.ref,revision=goal["revision"]))
        self.assertEqual(len(queue()["entries"]),1)
        self.assertEqual(self.native("launch",conversation=ticket)["status"],"bootstrap_dispatch")
        self.assertEqual(queue()["entries"],[])
        other=self.f.call("goal_create",{"request_id":"queue-second","description":"Second fixture goal",
            "acceptance_criteria":[{"description":"Check"}]})
        second=self.cli("prepare",other["id"],"--turns","2","--seconds","600","--confirm")
        self.assertEqual([item["goal_id"] for item in queue()["entries"]],[other["id"]])
        self.cli("stop",second["ticket"])
        self.assertEqual(queue()["entries"],[])
        malformed=b'{"action":"prepared","action":"prepared"}'
        self.assertFalse(self.raw(struct.pack("<I",len(malformed))+malformed)["ok"])


if __name__=="__main__":
    unittest.main(verbosity=2)
