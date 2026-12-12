#!/usr/bin/env python3
"""Disposable browser fixture: no real ChatGPT account or external network."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import unittest

import goal_browser_bridge as bridge
import product_features as product


class BrowserCompanionFixture(unittest.TestCase):
    def test_controller_real_browser(self):
        self.controller_real_browser(False)

    def test_project_controller_real_browser(self):
        self.controller_real_browser(True)

    def test_real_browser_waits_for_generation_slot(self):
        self.controller_real_browser(False, generation_queue=True)

    def test_real_browser_recovers_exact_missing_receipt(self):
        self.controller_real_browser(False, recovery=True)

    def test_real_browser_recovers_missing_rotation_receipt(self):
        self.controller_real_browser(False, rotation_recovery=True)

    def test_real_browser_lists_choices_and_pins_current_selection(self):
        self.controller_real_browser(False, pin=True)

    def controller_real_browser(self, project, generation_queue=False, recovery=False, rotation_recovery=False, pin=False):
        fixture=bridge.BrowserBridge()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        blocker=None
        if generation_queue:
            f=fixture.f.f;headers=f.pair()
            code,_,body=f.request(f.admin,"POST","/api/dashboard/goal-browser",
                {"action":"set_generation_limit","generation_limit":1,"confirm":True},**headers)
            self.assertEqual(code,200,body)
            goal=fixture.f.call("goal_create",{"request_id":"generation-blocker","description":"Separate generation holder",
                "acceptance_criteria":[{"description":"Verify"}]})
            conv,user,assistant=bridge.uid(),bridge.uid(),bridge.uid()
            fixture.cli("arm",goal["id"],conv,"--turns","1","--seconds","600","--confirm")
            claim=fixture.native("claim",conversation=conv,user=user,assistant=assistant)
            self.assertEqual(claim["status"],"dispatch")
            self.assertEqual(fixture.native("check",conversation=conv,id=claim["id"])["status"],"authorized")
            received=bridge.uid()
            self.assertEqual(fixture.native("ack",conversation=conv,id=claim["id"],user=received)["status"],"acknowledged")
            blocker={"conversation":conv,"user":received,"assistant":bridge.uid()}
        rotation=None
        destination=None
        if rotation_recovery:
            ticket=fixture.cli("prepare",fixture.goal["id"],"--turns","2","--seconds","600","--confirm")["ticket"]
            rotation=fixture.native("launch",conversation=ticket)
            self.assertEqual(rotation["status"],"bootstrap_dispatch")
            self.assertEqual(fixture.native("bootstrap_check",conversation=ticket,id=rotation["id"])["status"],"authorized")
            destination=bridge.uid()
        elif project:
            f=fixture.f.f
            headers=f.pair()
            code,_,body=f.request(f.admin,"POST","/api/dashboard/goal-browser",
                {"action":"arm","goal_id":fixture.goal["id"],"conversation":"https://chatgpt.com/g/g-p-fixture/c/"+fixture.conv,
                 "turns":2,"seconds":600,"compact_every":None,"confirm":True},**headers)
            self.assertEqual(code,200,body)
        else:
            fixture.arm("2")
        lost=None
        if recovery:
            fixture.user="11111111-1111-4111-8111-111111111111"
            fixture.assistant="22222222-2222-4222-8222-222222222222"
            lost=fixture.claim()
            self.assertEqual(lost["status"],"dispatch")
            self.assertEqual(fixture.native("check",id=lost["id"])["status"],"authorized")
        browser=os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave-origin")
        if not browser:
            self.fail("Explicit test browser unavailable")
        script=Path(__file__).with_name("browser_companion_fixture.mjs")
        result=subprocess.run(["node",script,browser],input=json.dumps({
            "binary":str(product.BIN),"config":str(fixture.f.f.config),
             "conversation":destination or fixture.conv,"goal":fixture.goal["id"],"project":project,"blocker":blocker,"lost":lost,"rotation":rotation,"pin":pin}),
            text=True,capture_output=True,timeout=90)
        self.assertEqual(result.returncode,0,result.stdout+"\n"+result.stderr)
        state=fixture.cli("status",destination or fixture.conv)
        if pin:
            self.assertIn("visible catalog and exact paused pin",result.stdout)
            self.assertEqual(state["remaining"],2)
            self.assertTrue(state["paused"])
            self.assertEqual(state["selection"],{"model":"Fixture Model","effort":"max"})
            return
        if rotation_recovery:
            self.assertIn("exact missing rotation receipt recovered",result.stdout)
            self.assertEqual(state["remaining"],1)
            self.assertTrue(state["paused"])
            self.assertEqual(state["delivery"]["phase"],"bootstrap_delivered")
            print(result.stdout,end="")
            return
        if recovery:
            self.assertIn("exact missing receipt recovered",result.stdout)
            self.assertEqual(state["remaining"],1)
            self.assertTrue(state["paused"])
            self.assertEqual(state["delivery"]["phase"],"delivered")
            print(result.stdout,end="")
            return
        self.assertIn("two authorized sends",result.stdout)
        print(result.stdout,end="")
        if generation_queue:self.assertNotIn("slot",state)
        self.assertEqual(state["remaining"],0)
        self.assertEqual(state["delivery"]["phase"],"delivered")

    def test_actual_extension_native_registration(self):
        fixture=bridge.BrowserBridge()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        fixture.arm("2")
        goal=fixture.f.call("goal_create",{"request_id":"browser-popup-queue","description":"Prepared popup fixture",
            "acceptance_criteria":[{"description":"Verify"}]})
        prepared=fixture.cli("prepare",goal["id"],"--turns","2","--seconds","600","--confirm")
        browser=os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave-origin")
        if not browser:
            self.fail("Explicit test browser unavailable")
        script=Path(__file__).with_name("browser_native_registration.mjs")
        result=subprocess.run(["node",script,browser],input=json.dumps({
            "binary":str(product.BIN),"config":str(fixture.f.f.config),
            "conversation":fixture.conv,"goal":fixture.goal["id"],"ticket":prepared["ticket"]}),
            text=True,capture_output=True,timeout=90)
        self.assertEqual(result.returncode,0,result.stdout+"\n"+result.stderr)
        self.assertIn("actual browser native messaging",result.stdout)
        self.assertIn("actual browser native prepared queue",result.stdout)
        self.assertEqual(fixture.cli("status",prepared["ticket"])["remaining"],2)
        self.assertEqual(fixture.cli("status",prepared["ticket"])["delivery"]["phase"],"bootstrap_ready")
        print(result.stdout,end="")

    def test_fresh_chat_bootstrap(self):
        fixture=bridge.BrowserBridge()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        prepared=fixture.cli("prepare",fixture.goal["id"],"--turns","2","--seconds","600","--confirm")
        browser=os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave-origin")
        if not browser:
            self.fail("Explicit test browser unavailable")
        script=Path(__file__).with_name("browser_bootstrap_fixture.mjs")
        result=subprocess.run(["node",script,browser],input=json.dumps({
            "binary":str(product.BIN),"config":str(fixture.f.f.config),
            "ticket":prepared["ticket"],"goal":fixture.goal["id"]}),
            text=True,capture_output=True,timeout=90)
        self.assertEqual(result.returncode,0,result.stdout+"\n"+result.stderr)
        self.assertIn("budget-preserving Rust rebind",result.stdout)
        print(result.stdout,end="")


if __name__=="__main__":
    unittest.main(verbosity=2)
