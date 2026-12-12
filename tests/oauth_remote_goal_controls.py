#!/usr/bin/env python3
"""Remote goal controls over the signed Standard OAuth MCP transport."""
import unittest
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier

from connection_code import HOST
from global_authorization import GlobalAuthorization


class RemoteGoalControls(GlobalAuthorization):
    def test_pause_resume_cancel_replay_isolation_refresh_and_revocation(self):
        self.prep(initial_mode="standard", workspace_jobs=True)
        owner, credentials = self.pair("operator goal fixture")
        _, foreign = self.pair("independent goal fixture")
        access = credentials["access_token"]
        session = self.session(access)
        foreign_access = foreign["access_token"]
        foreign_session = self.session(foreign_access)
        goal = self.tool_json(access, session, "goal_create", {
            "request_id": "remote-control-fixture", "description": "Control fixture",
            "acceptance_criteria": [{"description": "Independent authenticated control"}],
        })
        target = {"goal_id": goal["id"]}
        exact = target | {"revision": goal["revision"]}
        for action in ("goal_get", "goal_pause", "goal_resume", "goal_cancel"):
            args = target if action == "goal_get" else exact
            self.assertTrue(self.call(foreign_access, foreign_session, action, args)["isError"])
        barrier = Barrier(2)
        def pause(_):
            barrier.wait(timeout=4)
            return self.call(access, session, "goal_pause", exact)
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(pause, range(2)))
        self.assertEqual(sum(not row["isError"] for row in results), 1)
        self.assertTrue(self.call(access, session, "goal_resume", exact)["isError"])
        paused = self.tool_json(access, session, "goal_get", target)
        self.assertEqual(paused["state"], "paused")
        self.assertEqual(paused["revision"], goal["revision"] + 1)
        refreshed = self.refresh(owner, credentials["refresh_token"])["access_token"]
        renewed = self.session(refreshed)
        resumed = self.tool_json(refreshed, renewed, "goal_resume",
                                 target | {"revision": paused["revision"]})
        self.assertEqual(resumed["state"], "running")
        cancelled = self.tool_json(refreshed, renewed, "goal_cancel",
                                   target | {"revision": resumed["revision"]})
        self.assertEqual(cancelled["state"], "cancelled")
        self.assertTrue(self.call(refreshed, renewed, "goal_resume",
                                  target | {"revision": cancelled["revision"]})["isError"])
        self.run_cli("clients", "revoke", owner, "--yes")
        response = self.rpc(self.mcp, HOST, refreshed, "tools/call",
                            {"name": "goal_get", "arguments": target}, session=renewed)
        self.assertEqual(response[0], 401)


if __name__ == "__main__":
    suite = unittest.TestSuite([
        RemoteGoalControls("test_pause_resume_cancel_replay_isolation_refresh_and_revocation"),
    ])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
