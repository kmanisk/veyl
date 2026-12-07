#!/usr/bin/env python3
"""One authenticated family and stable core discovery across explicit local mode changes."""
import copy
import http.client
import json
import os
import pty
import select
import subprocess
import time
import unittest
import connection_code as c

class PersistentMode(c.ConnectionCode):
    def pair(self, name, verifier):
        cid = self.register(name)
        status, _, page = self.request("GET", self.authorize_path(cid, verifier, name))
        self.assertEqual(status, 200)
        handle = self.short_code(page)
        r = self.connect_terminal(handle)
        self.assertEqual(r.returncode, 0, r.stderr)
        return cid, self.exchange(cid, self.finish(handle, name), verifier)

    def inventory(self, access, session):
        st, _, body = self.rpc(self.mcp, c.HOST, access, "tools/list", session=session)
        self.assertEqual(st, 200, body)
        return body["result"]["tools"]

    def expected_yolo_inventory(self, standard):
        # Stable discovery means stable tool identities and unchanged schemas
        # except for the documented mode-dependent command capabilities.
        # Derive the *entire* expected YOLO catalog from Standard, not from
        # observed YOLO output, so unexpected drift still fails the test.
        expected = copy.deepcopy(standard)
        commands = {t["name"]: t for t in expected
                    if t["name"] in ("exec_command", "task_run")}
        self.assertEqual(set(commands), {"exec_command", "task_run"})
        for name, tool in commands.items():
            props = tool["inputSchema"]["properties"]
            self.assertNotIn("privileged", props)
            tool["description"] = (
                "Start a supervised host-user command, or submit explicit argv with "
                "privileged=true for local OS authentication and per-command approval. "
                "Poll the job ID for status, logs and cancellation. Availability and "
                "execution scope depend on current local permissions; use system_info for effective mode."
            )
            props["argv"]["description"] = (
                "Explicit program and arguments. Supply argv or command. Privileged jobs require argv."
            )
            props["command"]["description"] = (
                "Shell command for ordinary host-user execution. Supply command or argv."
            )
            props["privileged"] = {
                "type": "boolean", "default": False,
                "description": (
                    "Set true to request a locally approved host job. Use argv with an absolute "
                    "executable under /usr. The working directory is /. Omit command, cmd, cmds, "
                    "ephemeral_worktree and head_tail. The returned job waits for veyl host-job "
                    "approve in a local terminal."
                ),
            }
            if name == "task_run":
                self.assertEqual(tool["inputSchema"].pop("oneOf"),
                                 [{"required": ["command"]}, {"required": ["argv"]}])
                self.assertEqual(props["cwd"], {"enum": ["."], "type": "string"})
                self.assertEqual(props["ephemeral_worktree"],
                                 {"const": False, "default": False, "type": "boolean"})
                props["cwd"] = {"description": "Host path, absolute or relative to the approved default workspace",
                                "type": "string"}
                props["ephemeral_worktree"] = {
                    "default": False, "description": "Run the task in a disposable isolated Git worktree",
                    "type": "boolean",
                }
                self.assertEqual(props["cpu_percent"].pop("default"), 100)
                self.assertEqual(props["cpu_percent"]["maximum"], 100)
                self.assertEqual(props["memory_bytes"].pop("default"), 268435456)
                self.assertEqual(props["memory_bytes"]["maximum"], 268435456)
                for key, maximum in (("cpu_percent", 1600), ("memory_bytes", 17179869184)):
                    props[key]["maximum"] = maximum
                    props[key]["description"] = "Omit to use the native policy without this resource limit."
                self.assertEqual(props["timeout_seconds"]["default"], 120)
                self.assertEqual(props["timeout_seconds"]["maximum"], 300)
                props["timeout_seconds"].update(default=86400, maximum=86400)
                self.assertEqual(props["wait_seconds"],
                                 {"default": 2, "maximum": 2, "minimum": 0, "type": "integer"})
        return expected

    def result_json(self, token, session, name, args):
        r = self.call(token, session, name, args)
        self.assertFalse(r["isError"], r)
        return json.loads(r["content"][0]["text"])

    def terminal_connect(self, code, answer, success):
        master, slave=pty.openpty()
        process=subprocess.Popen([self.BIN,"connect",code],env=self.env,stdin=slave,stdout=slave,stderr=slave)
        os.close(slave)
        try:
            output=b""
            deadline=time.monotonic()+5
            while b"[y/N]" not in output:
                remaining=deadline-time.monotonic()
                self.assertGreater(remaining,0,output)
                self.assertTrue(select.select([master],[],[],remaining)[0],output)
                output+=os.read(master,4096)
            os.write(master,answer.encode()+b"\n")
            self.assertEqual(process.wait(timeout=8)==0,success,output)
            while select.select([master],[],[],0)[0]:
                try:
                    data=os.read(master,4096)
                except OSError:
                    break
                if not data:
                    break
                output+=data
            if success:
                self.assertIn(b"Connection approved (yolo).",output)
                self.assertNotIn(b"Return to ChatGPT",output)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=5)
            os.close(master)

    answer="y"

    def test_pairing_confirmations(self):
        # One disposable gateway per answer: do not disable public rate limits
        # or accidentally turn an authentication test into a rate-limit test.
        self.run_cli("yolo","--yes")
        self.start_gateway()
        verifier="z"*43
        answer=self.answer
        with self.subTest(answer=answer):
            cid=self.register("confirmation")
            status,_,page=self.request("GET",self.authorize_path(cid,verifier,"confirmation"))
            self.assertEqual(status,200)
            handle=self.short_code(page)
            accepted=answer not in ("n","")
            self.terminal_connect(handle,answer,accepted)
            if not accepted:
                self.assertEqual(self.request("GET","/oauth/authorize?status="+c.hashlib.sha256(handle.encode()).hexdigest())[0],204)
                return
            tokens=self.exchange(cid,self.finish(handle,"confirmation"),verifier)
            access=tokens["access_token"]
            session=self.session(access)
            self.assertEqual(self.result_json(access,session,"system_info",{})["effective_mode"],"yolo")

    def test_switch_without_repair(self):
        self.run_cli("init", "--root", str(self.workspace))
        root=self.home/".local/state/veyl"
        cfg=root/"clients.json"
        doc=json.loads(cfg.read_text())
        doc["admin_listen"]="127.0.0.1:0"
        doc["workspace"]=str(self.workspace)
        doc["default_mode"]="standard"
        doc["oauth"]={"enabled":True,"state_dir":str(root/"oauth"),
                      "local_client":"veyl-oauth","workspace_jobs":True}
        doc["tailscale_serve"]={"hostname":c.HOST,"mcp_https_port":443,"admin_https_port":9443}
        doc["job_profiles"]={"short":{"executable":"/usr/bin/printf","args":["bounded"],"timeout_seconds":10},
                             "extended":{"executable":"/usr/bin/printf","args":["extended"],"timeout_seconds":500,"extended_runtime":True}}
        cfg.write_text(json.dumps(doc))
        self.env["XDG_RUNTIME_DIR"]=f"/run/user/{os.getuid()}"
        self.start_gateway()
        cid, tokens = self.pair("first", "a"*43)
        other, second = self.pair("second", "b"*43)
        access = tokens["access_token"]
        session = self.session(access)
        other_access = second["access_token"]
        other_session = self.session(other_access)
        initial = self.inventory(access, session)
        names = {t["name"] for t in initial}
        self.assertIn("system_info", names)
        self.assertIn("exec_command", names)
        self.assertIn("run_command", names)
        def mode(token, sid, expected):
            info = self.result_json(token, sid, "system_info", {})
            self.assertEqual(info["effective_mode"], expected, info)
            self.assertEqual(info["workspace"], str(self.workspace))
            self.assertIn("system_info", info["authorized_tools"])
        mode(access, session, "standard")
        denied = {"argv":["/usr/bin/printf","native-canary"],"cwd":str(self.outside.parent)}
        self.assertTrue(self.call(access, session, "run_command", denied)["isError"])
        self.assertTrue(self.call(access, session, "exec_command", denied)["isError"])
        self.assertTrue(self.call(access, session, "read_file", {"path":str(self.outside)})["isError"])
        self.run_cli("mode","yolo",cid,ok=False)
        mode(access, session, "standard")
        # An unredeemed approval must not inherit the new mode.
        st,_,page=self.request("GET",self.authorize_path(cid,"c"*43,"pending"))
        self.assertEqual(st,200)
        pending=self.short_code(page)
        r=self.run_cli("mode","yolo",cid,"--confirm-native")
        self.assertIn("YOLO activated",r.stdout)
        self.assertNotIn("reauthorization",r.stdout)
        self.assertNotEqual(self.connect_terminal(pending).returncode,0)
        expected_yolo = self.expected_yolo_inventory(initial)
        self.assertEqual(expected_yolo,self.inventory(access,session))
        mode(access,session,"yolo")
        self.assertEqual(initial,self.inventory(other_access,other_session))
        mode(other_access,other_session,"standard")
        self.assertTrue(self.call(other_access,other_session,"run_command",denied)["isError"])
        outside=self.call(access,session,"read_file",{"path":str(self.outside)})
        self.assertFalse(outside["isError"],outside)
        # The fixture's parent also contains the private policy and is
        # intentionally protected from inspection. Use an unrelated sibling.
        native_dir=self.tmp/"native-inspection"
        native_dir.mkdir(mode=0o700)
        native_file=native_dir/"probe.txt"
        native_file.write_text("native-inspection-canary")
        listing=self.result_json(access,session,"list_directory",{"path":str(native_dir)})
        self.assertEqual(os.path.normpath(listing["path"]),str(native_dir))
        self.assertIn(str(native_file),[item["path"] for item in listing["entries"]])
        metadata=self.result_json(access,session,"file_info",{"path":str(native_file)})
        self.assertEqual(metadata["path"],str(native_file))
        self.assertEqual(metadata["type"],"file")
        found=self.result_json(access,session,"search_files",{"path":str(native_dir),"query":native_file.name})
        self.assertIn(str(native_file),[item["path"] for item in found["matches"]])
        self.assertTrue(self.call(access,session,"list_directory",{"path":str(self.outside.parent)})["isError"])
        self.assertTrue(self.call(access,session,"list_directory",{"path":str(root)})["isError"])
        self.assertTrue(self.call(other_access,other_session,"list_directory",{"path":str(native_dir)})["isError"])
        receipt=self.result_json(access,session,"run_command",denied)
        self.assertEqual(receipt["execution_mode"],"yolo",receipt)
        self.assertEqual(receipt["exit_code"],0,receipt)
        self.assertEqual(receipt["stdout"],"native-canary",receipt)
        job=receipt["job_id"]
        goal=self.result_json(access,session,"goal_create",{"request_id":"mode-goal","description":"Verify persistent mode and job","acceptance_criteria":[{"description":"Verify native command output"}],"roadmap":[{"id":"verify","description":"Verify output"}]})
        gid={"goal_id":goal["id"]}
        progressed=self.result_json(access,session,"goal_update",dict(gid,revision=goal["revision"],state="running",jobs=[job]))
        checkpoint=self.result_json(access,session,"goal_checkpoint",dict(gid,revision=progressed["revision"],handoff={"completed_work":"Command executed","outstanding_work":"Check output","test_results":"Exit zero","next_action":"Verify job logs","jobs":[job]}))
        self.assertTrue(self.call(other_access,other_session,"goal_get",gid)["isError"])
        self.assertTrue(self.call(other_access,other_session,"job_status",{"job_id":job})["isError"])
        self.run_cli("mode","standard",cid)
        mode(access,session,"standard")
        self.assertEqual(initial,self.inventory(access,session))
        self.assertTrue(self.call(access,session,"run_command",denied)["isError"])
        self.assertTrue(self.call(access,session,"read_file",{"path":str(self.outside)})["isError"])
        self.assertTrue(self.call(access,session,"list_directory",{"path":str(native_dir)})["isError"])
        self.assertEqual(self.result_json(access,session,"job_status",{"job_id":job})["job_id"],job)
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8),0)
        self.run_cli("mode","yolo",cid,"--confirm-native")
        self.process,self.mcp,_,_=self.start_bg(*self.command)
        refreshed=self.refresh(cid,tokens["refresh_token"])
        access=refreshed["access_token"]
        session=self.session(access)
        mode(access,session,"yolo")
        self.assertEqual(expected_yolo,self.inventory(access,session))
        self.assertEqual(self.result_json(access,session,"job_status",{"job_id":job})["job_id"],job)
        self.assertEqual(self.result_json(access,session,"goal_get",gid)["revision"],checkpoint["revision"])
        completed=self.result_json(access,session,"goal_update",dict(gid,revision=checkpoint["revision"],roadmap=[{"id":"verify","description":"Verify output","completed":True}],acceptance_criteria=[{"description":"Verify native command output","evidence":"Native canary stdout and exit zero verified"}]))
        final=self.result_json(access,session,"goal_complete",dict(gid,revision=completed["revision"]))
        self.assertEqual(final["state"],"completed")
        self.run_cli("standard")
        mode(access,session,"standard")
        mode(other_access,self.session(other_access),"standard")
        r=self.run_cli("yolo","--yes")
        self.assertIn("YOLO activated",r.stdout)
        self.assertNotIn("reauthorization",r.stdout)
        mode(access,session,"yolo")
        other_session=self.session(other_access)
        mode(other_access,other_session,"yolo")
        self.assertTrue(self.call(other_access,other_session,"job_status",{"job_id":job})["isError"])
        # The local dashboard global action must change existing families,
        # not merely the default preference for new connections.
        admin=json.loads(self.run_cli("status","--json").stdout)["runtime_details"]["admin_listen"]
        cookie,csrf=self.pair_dashboard(admin)
        for target in ("standard","yolo"):
            connection=http.client.HTTPConnection(admin,timeout=10)
            try:
                connection.request("POST","/api/dashboard/clients/mode",
                    json.dumps({"action":"default","mode":target,"confirm":True}),
                    {"Host":admin,"Origin":"http://"+admin,"Cookie":cookie,
                     "X-CSRF-Token":csrf,"Content-Type":"application/json"})
                response=connection.getresponse()
                self.assertEqual(response.status,200,response.read())
            finally:
                connection.close()
            mode(access,session,target)
            mode(other_access,other_session,target)
            policy=json.loads(cfg.read_text())
            self.assertEqual(policy["default_mode"],target)
            self.assertTrue(all(client["mode"]==target for client in policy["clients"] if not client.get("disabled")))
        self.run_cli("clients","revoke",cid,"--yes")
        self.assertEqual(self.rpc(self.mcp,c.HOST,access,"tools/list",session=session)[0],401)
        self.refresh(cid,refreshed["refresh_token"],400)

if __name__=="__main__":
    suite=unittest.TestSuite([PersistentMode("test_switch_without_repair")])
    for answer in ("y","Y","yes","Yes","YES","yolo","YOLO","n",""):
        case=PersistentMode("test_pairing_confirmations")
        case.answer=answer
        suite.addTest(case)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
