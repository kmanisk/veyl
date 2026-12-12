#!/usr/bin/env python3
"""Owner-scoped goal status SSE over the real OAuth MCP listener."""
import http.client
import time
import unittest

from connection_code import HOST
from dashboard_live_events import LiveEvents
from global_authorization import GlobalAuthorization


class OAuthGoalEventStream(GlobalAuthorization):
    frame = LiveEvents.frame
    until = LiveEvents.until

    def open_stream(self, token, session, goal, *, cursor=None, expected=200):
        connection = http.client.HTTPConnection(self.mcp, timeout=8)
        self.addCleanup(connection.close)
        headers = {"Host": HOST, "Accept": "text/event-stream", "Veyl-Goal-Id": goal}
        if token:
            headers["Authorization"] = "Bearer " + token
        if session:
            headers["Mcp-Session-Id"] = session
        if cursor is not None:
            headers["Last-Event-ID"] = cursor
        headers.update({"X-Forwarded-Proto": "https", "X-Forwarded-For": "203.0.113.42",
                        "X-Forwarded-Host": HOST, "Tailscale-Funnel-Request": "?1"})
        connection.request("GET", "/mcp", headers=headers)
        response = connection.getresponse()
        self.addCleanup(response.close)
        self.assertEqual(response.status, expected, response.read() if response.status != 200 else "")
        if expected == 200:
            self.assertEqual(response.headers["Content-Type"], "text/event-stream; charset=utf-8")
            self.assertEqual(response.headers["Cache-Control"], "no-store")
        return connection, response

    def test_unrelated_goal_writes_do_not_emit_stream_frames(self):
        self.prep(initial_mode="standard", workspace_jobs=True)
        _, owner = self.pair("stream owner")
        _, other = self.pair("independent writer")
        access = owner["access_token"]
        other_access = other["access_token"]
        session = self.session(access)
        other_session = self.session(other_access)

        def create(token, session_id, request_id):
            return self.tool_json(token, session_id, "goal_create", {
                "description": "Fixture",
                "request_id": request_id,
                "acceptance_criteria": [{"description": "Fixture criterion"}],
            })

        goal = create(access, session, "watch-owner")
        foreign = create(other_access, other_session, "watch-foreign")
        _, response = self.open_stream(access, session, goal["id"])
        self.assertEqual(self.until(response, "goal_state")["id"], str(goal["revision"]))
        start = time.monotonic()
        self.tool_json(other_access, other_session, "goal_pause", {
            "goal_id": foreign["id"], "revision": foreign["revision"],
        })
        self.assertEqual(response.readline(32769), b": heartbeat\n")
        self.assertGreaterEqual(time.monotonic() - start, 3.5,
                                "An unrelated goal write triggered a heartbeat")
        self.assertEqual(response.readline(32769), b"\n")
        self.process.terminate()
        self.assertEqual(self.until(response, "end")["data"]["reason"], "shutdown")
        self.assertEqual(self.process.wait(timeout=8), 0)

    def test_goal_stream_owner_resume_capacity_and_revocation(self):
        self.prep(initial_mode="standard", workspace_jobs=True)
        owner_id, owner = self.pair("goal event owner")
        _, other = self.pair("goal event foreign owner")
        token = owner["access_token"]
        session = self.session(token)
        foreign = other["access_token"]
        foreign_session = self.session(foreign)
        goal = self.tool_json(token, session, "goal_create", {
            "description": "Private fixture text",
            "request_id": "goal-event-owner",
            "acceptance_criteria": [{"description": "Private acceptance text"}],
        })
        goal_id = goal["id"]
        self.open_stream(None, None, goal_id, expected=401)
        self.open_stream(token, None, goal_id, expected=400)
        self.open_stream(foreign, session, goal_id, expected=403)
        self.open_stream(foreign, foreign_session, goal_id, expected=404)
        self.open_stream(token, session, goal_id, cursor="01", expected=400)
        self.open_stream(token, session, goal_id, cursor=str(goal["revision"] + 1), expected=409)

        conn, response = self.open_stream(token, session, goal_id)
        initial = self.until(response, "goal_state")
        self.assertEqual(initial["id"], str(goal["revision"]))
        self.assertEqual(set(initial["data"]), {"goal_id", "state", "updated_at"})
        self.assertEqual(initial["data"]["goal_id"], goal_id)

        conn2, response2 = self.open_stream(token, session, goal_id)
        self.until(response2, "goal_state")
        self.open_stream(token, session, goal_id, expected=503)
        response2.close()
        conn2.close()

        start = time.monotonic()
        paused = self.tool_json(token, session, "goal_pause",
                                {"goal_id": goal_id, "revision": goal["revision"]})
        event = self.until(response, "goal_state")
        self.assertEqual(event["id"], str(paused["revision"]))
        self.assertEqual(event["data"]["state"], "paused")
        self.assertLess(time.monotonic() - start, 4.0, "publication did not wake the stream")
        response.close()
        conn.close()

        resumed = self.tool_json(token, session, "goal_resume",
                                 {"goal_id": goal_id, "revision": paused["revision"]})
        cancelled = self.tool_json(token, session, "goal_cancel",
                                   {"goal_id": goal_id, "revision": resumed["revision"]})
        renewed = self.refresh(owner_id, owner["refresh_token"])["access_token"]
        reconnect = self.session(renewed)
        conn, response = self.open_stream(renewed, reconnect, goal_id, cursor=event["id"])
        self.assertEqual(self.until(response, "history_gap")["data"], {
            "after": event["id"], "current": str(cancelled["revision"]),
        })
        terminal = self.until(response, "goal_state")
        self.assertEqual(terminal["data"]["state"], "cancelled")
        response.close()
        conn.close()

        conn, response = self.open_stream(renewed, reconnect, goal_id, cursor=terminal["id"])
        self.assertEqual(response.readline(32769), b": heartbeat\n")
        self.assertEqual(response.readline(32769), b"\n")
        self.run_cli("clients", "revoke", owner_id, "--yes")
        self.assertEqual(self.until(response, "end")["data"]["reason"], "revoked")
        self.assertIsNone(self.frame(response))


if __name__ == "__main__":
    suite = unittest.TestSuite([
        OAuthGoalEventStream("test_goal_stream_owner_resume_capacity_and_revocation"),
        OAuthGoalEventStream("test_unrelated_goal_writes_do_not_emit_stream_frames"),
    ])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
