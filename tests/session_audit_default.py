#!/usr/bin/env python3
"""Privacy acceptance: ordinary read-only activity must not accumulate on disk.

Use a disposable gateway, real OAuth sessions and the real audit CLI.
The durable security journal may retain authorization/recovery evidence.
No production state or locked independent suite is modified.
"""
import json
from pathlib import Path
import unittest

from audit_retained_history import RetainedHistory
import connection_code as c


class SessionAudit(RetainedHistory):
    former_limit = 1024 * 1024
    retention = None
    enable_retention = False

    def document(self):
        doc = super().document()
        if self.retention is not None:
            doc["audit_retain_history"] = self.retention
        else:
            doc.pop("audit_retain_history", None)
        return doc

    def read_calls(self, token, sessions):
        for session in sessions:
            for _ in range(3):
                status, _, reply = self.info(token, session)
                self.assertEqual(status, 200, reply)
                self.assertFalse(reply["result"]["isError"], reply)

    def exercise_job_observations(self, retention):
        self.retention = retention
        self.prep(initial_mode="yolo", workspace_jobs=True)
        _, tokens = self.pair("job-privacy-fixture")
        token = tokens["access_token"]
        session = self.session(token)
        job = self.expect_mode(token, session, "yolo")
        receipt = self.tool_json(token, session, "job_status", {"job_id": job})
        self.assertEqual(receipt["state"], "completed")
        self.assertEqual(receipt["exit_code"], 0)
        before = self.verified()
        for _ in range(3):
            self.assertEqual(self.tool_json(token, session, "job_status",
                                            {"job_id": job})["job_id"], job)
            self.tool_json(token, session, "job_logs", {"job_id": job})
            self.assertEqual(self.tool_json(token, session, "job_wait",
                                            {"job_id": job, "timeout_seconds": 0})["state"], "completed")
            self.tool_json(token, session, "list_jobs", {})
        after = self.verified()
        # Job recovery is still durable; polling a terminal receipt must not
        # duplicate its contents in the security ledger in session mode.
        self.stop_gateway()
        self.restart(serve=True)
        session = self.session(token)
        self.assertEqual(self.tool_json(token, session, "job_status",
                                        {"job_id": job})["exit_code"], 0)
        self.verified()
        if retention:
            self.assertGreater(after["sequence"], before["sequence"])
        else:
            self.assertEqual(after["sequence"], before["sequence"])
            self.assertEqual(after["bytes"], before["bytes"])

    def test_default_job_observations_not_persisted(self):
        self.exercise_job_observations(None)

    def test_full_history_keeps_job_observations(self):
        self.exercise_job_observations(True)

    def exercise_job_lifecycle(self, retention):
        self.retention = retention
        self.prep(initial_mode="yolo", workspace_jobs=True)
        cid, tokens = self.pair("receipt-privacy-fixture")
        token = tokens["access_token"]
        session = self.session(token)
        before = self.verified()
        result = self.tool_json(token, session, "exec_command", self.native_args())
        self.assertEqual(result["stdout"], "authorization-canary")
        job = result["job_id"]
        status = self.tool_json(token, session, "job_status", {"job_id": job})
        self.assertEqual(status["state"], "completed")
        self.assertEqual(status["exit_code"], 0)
        after = self.verified()
        if retention:
            self.assertGreater(after["sequence"], before["sequence"])
        else:
            self.assertEqual(after["sequence"], before["sequence"])
            self.assertEqual(after["bytes"], before["bytes"])
        # The separately signed recovery receipt must survive losing the
        # protocol session and restarting the gateway.
        self.stop_gateway()
        self.restart(serve=True)
        fresh = self.refresh(cid, tokens["refresh_token"])["access_token"]
        status = self.tool_json(fresh, self.session(fresh), "job_status", {"job_id": job})
        self.assertEqual(status["job_id"], job)
        self.assertEqual(status["state"], "completed")
        self.assertEqual(status["exit_code"], 0)
        self.verified()

    def test_default_job_lifecycle_uses_signed_receipt_not_history(self):
        self.exercise_job_lifecycle(None)

    def test_full_history_keeps_job_lifecycle(self):
        self.exercise_job_lifecycle(True)

    def exercise_file_lifecycle(self, retention):
        self.retention = retention
        self.prep(initial_mode="yolo", workspace_jobs=True)
        _, tokens = self.pair("file-privacy-fixture")
        token = tokens["access_token"]
        session = self.session(token)
        path = self.workspace / "session-privacy-canary.txt"
        before = self.verified()
        result = self.call(token, session, "write_file",
                           {"path": str(path), "content": "privacy-canary", "overwrite": False})
        self.assertFalse(result["isError"], result)
        self.assertEqual(path.read_text(), "privacy-canary")
        after = self.verified()
        if retention:
            self.assertGreater(after["sequence"], before["sequence"])
        else:
            self.assertEqual(after["sequence"], before["sequence"])
            self.assertEqual(after["bytes"], before["bytes"])
            head = json.loads(Path(str(self.audit) + ".head").read_bytes())
            self.assertEqual(head["version"], 2)
        self.stop_gateway()
        self.restart(serve=True)
        self.assertEqual(path.read_text(), "privacy-canary")
        self.verified()

    def test_default_file_lifecycle_is_not_history(self):
        self.exercise_file_lifecycle(None)

    def test_full_history_keeps_file_lifecycle(self):
        self.exercise_file_lifecycle(True)

    def exercise(self, retention):
        self.retention = retention
        self.prep(initial_mode="yolo", workspace_jobs=True)
        cid, tokens = self.pair("privacy-fixture")
        token = tokens["access_token"]
        sessions = (self.session(token), self.session(token))
        self.assertNotEqual(*sessions)
        before = self.verified()
        self.read_calls(token, sessions)
        after = self.verified()
        self.stop_gateway()
        self.restart(serve=True)
        fresh = self.refresh(cid, tokens["refresh_token"])["access_token"]
        session = self.session(fresh)
        self.assertNotIn(session, sessions)
        status, _, reply = self.info(fresh, session)
        self.assertEqual(status, 200, reply)
        self.assertFalse(reply["result"]["isError"], reply)
        self.verified()
        return before, after

    def test_absent_setting_is_session_only(self):
        before, after = self.exercise(None)
        self.assertEqual(after["sequence"], before["sequence"],
                         "Default read-only session calls persisted activity")
        self.assertEqual(after["bytes"], before["bytes"])

    def test_explicit_false_is_session_only(self):
        before, after = self.exercise(False)
        self.assertEqual(after["sequence"], before["sequence"],
                         "Explicit false persisted read-only activity")
        self.assertEqual(after["bytes"], before["bytes"])

    def test_explicit_true_keeps_durable_history(self):
        before, after = self.exercise(True)
        self.assertGreater(after["sequence"], before["sequence"])
        self.assertGreater(after["bytes"], before["bytes"])


if __name__ == "__main__":
    tests = ("test_absent_setting_is_session_only",
             "test_explicit_false_is_session_only",
             "test_explicit_true_keeps_durable_history",
             "test_default_job_observations_not_persisted",
             "test_full_history_keeps_job_observations",
             "test_default_job_lifecycle_uses_signed_receipt_not_history",
             "test_full_history_keeps_job_lifecycle",
             "test_default_file_lifecycle_is_not_history",
             "test_full_history_keeps_file_lifecycle")
    suite = unittest.TestSuite(SessionAudit(name) for name in tests)
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
