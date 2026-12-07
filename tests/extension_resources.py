#!/usr/bin/env python3
"""Matched v1.2.0 baseline / candidate resource tripwire, not locked M8 benchmark."""
import hashlib,json,os,statistics,sys,time
from pathlib import Path
import product_features as pf

baseline,candidate=map(Path,sys.argv[1:])
assert hashlib.sha256(baseline.read_bytes()).hexdigest()=="3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3"
cpu=min(os.sched_getaffinity(0))
os.sched_setaffinity(0,{cpu})
def sample(binary):
    pf.BIN=binary
    f=pf.ProductFeatures()
    f.setUp()
    try:
        (f.workspace/"sample.txt").write_text("q"*4096)
        start=time.perf_counter_ns()
        p=f.start()
        startup=(time.perf_counter_ns()-start)/1e6
        session=f.connect()
        def memory():
            data=(Path("/proc")/str(p.pid)/"smaps_rollup").read_text()
            return {k:int(next(x.split()[1] for x in data.splitlines() if x.startswith(k+":"))) for k in ("Rss","Pss")}
        def ticks():
            line=(Path("/proc")/str(p.pid)/"stat").read_text().rsplit(")",1)[1].split()
            return int(line[11])+int(line[12])
        idle=memory()
        before=ticks()
        time.sleep(.2)
        idle_ticks=ticks()-before
        lat=[]
        for i in range(70):
            s=time.perf_counter_ns()
            r=f.call("read_file",{"path":"sample.txt"},session)
            elapsed=(time.perf_counter_ns()-s)/1e6
            assert r["content"][0]["text"]=="q"*4096
            if i>=10:lat.append(elapsed)
        return {"startup_ms":startup,"idle":idle,"active":memory(),"idle_cpu_ticks_200ms":idle_ticks,
                "p50_ms":statistics.median(lat),"p95_ms":sorted(lat)[56]}
    finally:f.doCleanups()
rows=[]
for i in range(10):
    order=["baseline","candidate"] if i%2==0 else ["candidate","baseline"]
    paths={"baseline":baseline,"candidate":candidate}
    rows.append({k:sample(paths[k]) for k in order})
def summary(name):
    return {k:statistics.median([r[name][k] for r in rows]) for k in ("startup_ms","p50_ms","p95_ms","idle_cpu_ticks_200ms")} | {phase:{k:statistics.median([r[name][phase][k] for r in rows]) for k in ("Rss","Pss")} for phase in ("idle","active")}
a,b=summary("baseline"),summary("candidate")
data={"cpu":cpu,"pairs":10,"baseline_sha256":hashlib.sha256(baseline.read_bytes()).hexdigest(),"candidate_sha256":hashlib.sha256(candidate.read_bytes()).hexdigest(),"baseline":a,"candidate":b,"raw":rows}
print(json.dumps(data,indent=2))
assert max(b["idle"]["Rss"],b["active"]["Rss"])<25*1024, "RSS soft tripwire exceeded"
