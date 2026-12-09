#!/usr/bin/env python3
"""Disposable real-gateway acceptance for opt-in retained audit history.

Run with the released or candidate executable as the first argument.
Uses the existing fake LocalAPI daemon, never the production state.
"""
import json
from pathlib import Path
import unittest
import time

from global_authorization import GlobalAuthorization
import connection_code as c


class RetainedHistory(GlobalAuthorization):
    former_limit = 32768
    enable_retention = True

    def document(self):
        doc = super().document()
        if not hasattr(self, "_configured_capacity"):
            self._configured_capacity = True
            doc["max_audit_dir_bytes"] = self.former_limit
            doc["max_audit_file_bytes"] = 4096
            if self.enable_retention:
                doc["audit_retain_history"] = True
        return doc

    def verified(self, anchor=None):
        args = ["audit", "verify", "--config", str(self.cfg), "--json"]
        if anchor is not None:
            args.extend(["--anchor", str(anchor)])
        result = self.run_cli(*args)
        return json.loads(result.stdout)

    def export(self):
        anchor = self.tmp / "before.anchor"
        self.run_cli("audit", "export-head", "--config", str(self.cfg),
                     "--out", str(anchor))
        return anchor

    def info(self, token, session):
        return self.rpc(self.mcp, c.HOST, token, "tools/call",
                        {"name": "system_info", "arguments": {}}, session=session)

    def stop_gateway(self):
        self.run_cli("down")
        self.assertEqual(self.process.wait(timeout=8), 0)

    def test_retention_crosses_cap_and_preserves_prefix_after_restart(self):
        self.prep(initial_mode="yolo", workspace_jobs=True)
        cid, first = self.pair("retained-owner")
        _, second = self.pair("retained-peer")
        token = first["access_token"]
        session = self.session(token)
        anchor = self.export()
        prior = self.verified(anchor)
        # Respect the real public ingress budget (60 requests / 10 s).
        # Count only successful calls; do not retry audit failures.
        completed = 0
        rate_limits = 0
        while completed < 100:
            status, _, payload = self.info(token, session)
            if status == 429:
                rate_limits += 1
                self.assertLessEqual(rate_limits, 3, "unexpected repeated rate limiting")
                time.sleep(10.1)
                continue
            self.assertEqual(status, 200, "retained history must not exhaust the former quota")
            self.assertFalse(payload["result"]["isError"], payload)
            completed += 1
        later = self.verified(anchor)
        self.assertGreater(later["bytes"], self.former_limit * 2)
        self.assertGreater(later["segments"], 2)
        self.assertGreater(later["sequence"], prior["sequence"])
        self.stop_gateway()
        self.restart(serve=True)
        fresh = self.refresh(cid, first["refresh_token"])["access_token"]
        self.expect_mode(fresh, self.session(fresh), "yolo")
        other = second["access_token"]
        self.expect_mode(other, self.session(other), "yolo")
        self.assertGreater(self.verified(anchor)["sequence"], later["sequence"])
        self.stop_gateway()
        # Removing an archived prefix must never turn it into a fresh ledger.
        log = Path(self.document()["audit_log"])
        archive = sorted(log.parent.glob(log.name + ".segment-*.jsonl"))[0]
        archive.rename(self.tmp / "removed-archive")
        self.run_cli("audit", "verify", "--config", str(self.cfg),
                     "--anchor", str(anchor), ok=False)

    def test_existing_oauth_binding_survives_retention_opt_in(self):
        self.enable_retention = False
        self.prep(initial_mode="yolo", workspace_jobs=True)
        cid, tokens = self.pair("existing-owner")
        token = tokens["access_token"]
        self.expect_mode(token, self.session(token), "yolo")
        anchor = self.export()
        self.stop_gateway()
        doc = self.document()
        doc["audit_retain_history"] = True
        self.cfg.write_text(json.dumps(doc))
        self.restart(serve=True)
        self.expect_mode(token, self.session(token), "yolo")
        fresh = self.refresh(cid, tokens["refresh_token"])["access_token"]
        self.expect_mode(fresh, self.session(fresh), "yolo")
        self.verified(anchor)

    def test_session_activity_does_not_exhaust_old_cap(self):
        self.enable_retention = False
        self.prep(initial_mode="yolo", workspace_jobs=True)
        _, tokens = self.pair("session-owner")
        token = tokens["access_token"]
        session = self.session(token)
        before = self.verified()
        for _ in range(12):
            status, _, reply = self.info(token, session)
            self.assertEqual(status, 200, reply)
            self.assertFalse(reply["result"]["isError"], reply)
        after = self.verified()
        self.assertEqual(after["sequence"], before["sequence"])
        self.assertEqual(after["bytes"], before["bytes"])
        self.assertLessEqual(after["bytes"], self.former_limit)


if __name__ == "__main__":
    # Do not rerun inherited global-authorization test cases here.
    suite = unittest.TestSuite(RetainedHistory(name) for name in (
        "test_retention_crosses_cap_and_preserves_prefix_after_restart",
        "test_existing_oauth_binding_survives_retention_opt_in",
        "test_session_activity_does_not_exhaust_old_cap",
    ))
    raise SystemExit(0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1)
