#!/usr/bin/env python3
"""Read-only real user bus probe through a disposable authenticated gateway."""
import json,os,shutil,subprocess,sys,unittest
from pathlib import Path
from global_authorization import GlobalAuthorization
class SessionEnvironment(GlobalAuthorization):
    def test_user_bus(self):
        self.prep(initial_mode="yolo",workspace_jobs=True)
        _, issued=self.pair("session environment fixture")
        access=issued["access_token"]; session=self.session(access)
        runtime=f"/run/user/{os.getuid()}"
        expected=[runtime,f"unix:path={runtime}/bus"]
        def call(argv):
            result=self.tool_json(access,session,"exec_command",{"argv":argv,"timeout_seconds":5})
            return result
        with self.subTest(shell="direct"):
            result=call(["/usr/bin/printenv","XDG_RUNTIME_DIR","DBUS_SESSION_BUS_ADDRESS"])
            self.assertEqual(result["exit_code"],0,result)
            self.assertEqual(result["stdout"].splitlines(),expected)
        for shell in ("sh","bash","fish","zsh"):
            path=shutil.which(shell)
            if not path:
                print("SHELL_UNAVAILABLE",shell,flush=True)
                continue
            with self.subTest(shell=shell):
                args=([path,"--no-config","-c"] if shell=="fish" else [path,"-f","-c"] if shell=="zsh" else [path,"-c"])
                result=call(args+["/usr/bin/systemctl --user show veyl.service -p ActiveState --value"])
                self.assertEqual(result["exit_code"],0,result)
                self.assertEqual(result["stdout"],"active\n")
        self.choose("standard")
        denied=self.call(access,session,"exec_command",{"argv":["/usr/bin/systemctl","--user","show","veyl.service"]})
        self.assertTrue(denied["isError"],denied)
if __name__=="__main__":
    SessionEnvironment.BIN=GlobalAuthorization.BIN
    result=unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite([SessionEnvironment("test_user_bus")]))
    raise SystemExit(not result.wasSuccessful())
