#!/usr/bin/env python3
"""Measure two exact binaries serially with equivalent disposable MCP fixtures."""
import json, os, pathlib, shutil, subprocess, sys, time
import product_features as pf

def measure(binary, kind):
    pf.BIN = pathlib.Path(binary).resolve()
    f = pf.ProductFeatures()
    f.setUp()
    try:
        (f.workspace / "sample.txt").write_text("veyl benchmark fixture")
        proc = f.start()
        session = f.connect()
        for _ in range(32):
            result = f.call("read_file", {"path":"sample.txt"}, session)
            assert not result.get("isError"), result
        token = f.cli("dashboard","pair").strip().removeprefix("PAIRING_TOKEN=")
        assert len(token)==48
        url = f"http://127.0.0.1:{f.admin}/dashboard/login#pair={token}"
        browser = os.environ.get("VEYL_TEST_BROWSER") or shutil.which("brave") or shutil.which("chromium")
        assert browser
        def sample():
            path = pathlib.Path("/proc") / str(proc.pid)
            ticks = (path / "stat").read_text().rsplit(")",1)[1].split()
            memory = dict((k,v.strip()) for k,v in (line.split(":",1) for line in (path/"smaps_rollup").read_text().splitlines() if ":" in line))
            return {"cpu_ticks":int(ticks[11])+int(ticks[12]),"rss_kib":int(memory["Rss"].split()[0]),"pss_kib":int(memory["Pss"].split()[0]),"time":time.monotonic()}
        before=sample()
        result=subprocess.run(["node",str(pathlib.Path(__file__).with_name("performance_monitor.mjs")),browser,kind],input=url,text=True,capture_output=True,timeout=45)
        assert result.returncode==0, result.stderr[-2000:]
        after=sample()
        report=json.loads(result.stdout)
        report["gateway"]={"before":before,"after":after,
            "cpu_ms":(after["cpu_ticks"]-before["cpu_ticks"])*1000/os.sysconf("SC_CLK_TCK")}
        return report
    finally:
        f.doCleanups()

if __name__=="__main__":
    baseline=measure(sys.argv[1],"baseline")
    print("BASELINE",json.dumps(baseline),flush=True)
    candidate=measure(sys.argv[2],"candidate")
    print("CANDIDATE",json.dumps(candidate),flush=True)
    assert candidate["overview"]["requests"].get("/dashboard/api/status",0) < baseline["overview"]["requests"].get("/dashboard/api/status",0)
    assert candidate["activity"]["requests"].get("/dashboard/api/activity",0) < baseline["activity"]["requests"].get("/dashboard/api/activity",0)
    assert candidate["activity"]["mutations"]["activity"] < baseline["activity"]["mutations"]["activity"]
    print("PERFORMANCE_MONITOR_COMPARISON_PASS")
