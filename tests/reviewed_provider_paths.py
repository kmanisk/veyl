#!/usr/bin/env python3
"""Pinned real-provider path regressions; requires reviewed installed bundle copies."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import unittest

import product_features as pf

BUNDLES = Path(os.environ["VEYL_TEST_PROVIDER_BUNDLES"])
PINS = {
    "rea/scripts/rea.mjs": "029dbe9918c9af46f724915f255c94712b53afb8707a829fea35527a4d6a5576",
    "rust-anything/bin/rust-anything": "d23895d41e1b70202170ebea3733e63cd2f1a3f650f1ccc15c9b61232474ed8b",
}

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

class ReviewedPaths(unittest.TestCase):
    def setUp(self):
        self.f = f = pf.ProductFeatures()
        f.setUp()
        self.addCleanup(f.doCleanups)
        state = f.base / "state"
        state.mkdir(mode=0o700)
        f.config = state / "clients.json"
        f.doc["policy_version"] = 4
        for path, expected in PINS.items():
            self.assertEqual(digest(BUNDLES / path), expected)
        bundles = state / "upstream-bundles"
        bundles.mkdir(mode=0o700)
        for name in ("rea", "rust-anything"):
            subprocess.run(["cp", "-a", "--reflink=auto", BUNDLES / name, bundles / name],
                           check=True, timeout=30)
        f.doc["mcp_servers"] = {
            "rea": {"transport":"stdio", "command":"/usr/bin/env",
                    "args":["REA_MCP_TOOL_FAMILIES=artifact","/usr/bin/node","/upstream/bundle/scripts/rea.mjs","mcp"], "runtime_bundle":True},
            "rust-anything": {"transport":"stdio","command":str(bundles/"rust-anything/bin/rust-anything"),
                              "args":["mcp"],"runtime_bundle":True},
        }
        self.scope = f.workspace / "approved"
        self.scope.mkdir()
        self.outside = f.workspace / "outside"
        self.outside.mkdir()
        for c in f.doc["clients"]:
            c.update(mode="standard", disabled=False, allowed_servers=["rea","rust-anything"],
                     allowed_server_tools={"rea":["inspect_sqlite_database"],"rust-anything":["analyze","map"]})
        f.doc["clients"][0]["upstream_workspace_roots"] = {name:str(self.scope) for name in ("rea","rust-anything")}
        f.write_config()
        f.start()
        self.session = f.connect()
        self.other = f.connect(token=pf.OTHER_TOKEN)

    def call(self, name, args, other=False):
        return self.f.call(name, args, self.other if other else self.session,
                           token=pf.OTHER_TOKEN if other else pf.TOKEN)

    def test_sqlite_wal_and_isolation(self):
        db = self.scope / "sample.db"
        wal = self.scope / "sample.db-wal"
        conn = sqlite3.connect(db)
        self.addCleanup(conn.close)
        conn.execute("pragma journal_mode=wal")
        conn.execute("pragma wal_autocheckpoint=0")
        conn.execute("create table demo(value text)")
        conn.execute("insert into demo values ('VEYL_WAL_ROW')")
        conn.commit()
        before = digest(db), digest(wal)
        for path in (str(db), "sample.db", "/workspace/sample.db"):
            result = self.call("rea__inspect_sqlite_database", {"path":path,"table":"demo"})
            self.assertFalse(result.get("isError",False), result)
            value = result["structuredContent"]["normalized_result"]
            self.assertEqual(value["rows"]["values"][0][0]["value"],"VEYL_WAL_ROW")
            self.assertEqual((value["artifact"]["sha256"],value["wal"]["sha256"]), before)
        self.assertEqual((digest(db),digest(wal)),before)
        outside = self.outside / "external.db"
        shutil.copyfile(db,outside)
        (self.scope/"alias.db").symlink_to(outside)
        os.link(outside,self.scope/"linked.db")
        for path in (str(outside), "../outside/external.db", "alias.db", "linked.db"):
            self.assertTrue(self.call("rea__inspect_sqlite_database",{"path":path}).get("isError"),path)
        self.assertTrue(self.call("rea__inspect_sqlite_database",{"path":str(db)},other=True).get("isError"))
        # Stable database without WAL is supported. Unsafe siblings are not silently omitted.
        clean = self.scope / "clean.db"
        with sqlite3.connect(clean) as db2:
            db2.execute("create table t(id integer)")
        db2.close()
        self.assertFalse(self.call("rea__inspect_sqlite_database",{"path":str(clean)}).get("isError",False))
        link = self.scope / "clean.db-wal"
        link.symlink_to(wal)
        self.assertTrue(self.call("rea__inspect_sqlite_database",{"path":str(clean)}).get("isError"))
        link.unlink()
        os.link(wal,link)
        self.assertTrue(self.call("rea__inspect_sqlite_database",{"path":str(clean)}).get("isError"))
        self.assertEqual((digest(db),digest(wal)),before)

    def test_port_map_and_isolation(self):
        repo = self.scope / "project"
        repo.mkdir()
        source = repo / "main.py"
        source.write_text("def add(x, y):\n    return x + y\n")
        (self.outside/"secret.py").write_text("def outsider(): return 7\n")
        (repo/"secret.py").symlink_to(self.outside/"secret.py")
        original = digest(source)
        for path in (str(repo),"project","/workspace/project"):
            result = self.call("rust-anything__map",{"repo":path})
            self.assertFalse(result.get("isError",False), result)
            self.assertEqual([row["unit"] for row in result["structuredContent"]["not_ported"]], ["main.py"])
        result = self.call("rust-anything__analyze",{"root":str(repo)})
        self.assertFalse(result.get("isError",False), result)
        self.assertEqual(result["structuredContent"]["summary"]["source_files"],1)
        for args in ({"repo":str(self.outside)},{"repo":"../outside"},
                     {"repo":str(repo),"crates":[str(self.outside)]}):
            self.assertTrue(self.call("rust-anything__map",args).get("isError"),args)
        self.assertTrue(self.call("rust-anything__map",{"repo":str(repo)},other=True).get("isError"))
        self.assertEqual(digest(source),original)
        self.assertEqual(sorted(p.name for p in repo.iterdir()),["main.py","secret.py"])

if __name__ == "__main__":
    unittest.main(verbosity=2)
