"""Native and OAuth atomic multi-edit parity contract; disposable data only."""
import hashlib
import unittest
from global_authorization import GlobalAuthorization

class BatchEdit(GlobalAuthorization):
    def test_oauth_atomic_edit(self):
        self.prep(initial_mode="yolo")
        _, tokens = self.pair("batch-edit-fixture")
        access = tokens["access_token"]
        session = self.session(access)
        file = self.workspace / "batch.txt"
        original = "alpha beta beta\ngamma\n"
        file.write_text(original)
        def call(**args):
            return self.call(access, session, "edit_file", {"path":str(file), **args})
        def digest(s):
            return hashlib.sha256(s.encode()).hexdigest()
        import json
        edits = [{"old_text":"alpha","new_text":"delta"}, {"old_text":"beta","new_text":"B","replace_all":True}]
        expected = "delta B B\ngamma\n"
        result=call(edits=edits,expected_sha256=digest(original),dry_run=True)
        self.assertFalse(result["isError"],result)
        self.assertEqual(json.loads(result["content"][0]["text"]),{"sha256":digest(expected),"dry_run":True})
        self.assertEqual(file.read_text(), original)
        for args in [
            {"edits":edits+[{"old_text":"not found","new_text":"!"}]},
            {"edits":[{"old_text":"beta","new_text":"B"}]},
            {"edits":edits,"expected_sha256":"0"*64},
            {"edits":edits,"dry_run":"false"},
            {"edits":[]},
            {"edits":edits,"target":"alpha","replacement":"wrong"},
            {"edits":[{"old_text":"alpha","new_text":"X"*65536}]},
            {"edits":[{"old_text":"alpha","new_text":"x","replace_all":"yes"}]},
        ]:
            result=call(**args)
            self.assertTrue(result["isError"],(args.keys(),result))
            self.assertEqual(file.read_text(),original)
        result=call(edits=edits,expected_sha256=digest(original))
        self.assertFalse(result["isError"],result)
        self.assertEqual(json.loads(result["content"][0]["text"])["sha256"],digest(expected))
        self.assertEqual(file.read_text(),expected)
        self.assertFalse(call(target="gamma",replacement="legacy")["isError"])
        self.assertEqual(file.read_text(),"delta B B\nlegacy\n")
        self.choose("standard")
        self.assertTrue(call(edits=[{"old_text":"delta","new_text":"denied"}])["isError"])
        self.assertEqual(file.read_text(),"delta B B\nlegacy\n")
        self.run_cli("audit","verify","--config",str(self.cfg))

if __name__=="__main__":
    suite=unittest.TestSuite([BatchEdit("test_oauth_atomic_edit")])
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
