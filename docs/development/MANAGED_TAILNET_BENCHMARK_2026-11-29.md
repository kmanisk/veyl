# Managed Tailnet performance checkpoint

The matched loopback run used 300 successful calls per tool and gateway
with Standard grants, alternating Veyl and BridgeDev in disposable user
scopes. The Veyl baseline is the installed build staged in
`rollback-current`. Startup values come from one pair of launches and
include fixture polling resolution. Gateway-only latency and startup
exclude Tailscale. Production load and WAN latency vary independently.

| Measurement | Prior Veyl | Candidate gateway | BridgeDev in the candidate's run |
| --- | ---: | ---: | ---: |
| Gateway readiness | 86.9 ms | 87.1 ms | 352.2 ms |
| File read p50 / p95 | 0.71 / 2.05 ms | 0.70 / 1.76 ms | 2.39 / 5.71 ms |
| Directory list p50 / p95 | 0.75 / 1.76 ms | 0.79 / 1.91 ms | 2.14 / 5.15 ms |
| Git status p50 / p95 | 7.12 / 9.92 ms | 6.78 / 10.53 ms | 4.66 / 8.27 ms |
| Idle RSS / PSS | 9,264 / 7,151 KiB | 10,208 / 1,836 KiB | 105,000 / 68,209 KiB |

PSS varies with concurrent mappings. The actual distribution tailscaled
pre-authentication start and cleanup test took under one second.
It exercised a fresh disposable unauthenticated profile and closed before
publishing ingress. Authenticated cold-start timing remains a physical
reboot and operator acceptance measurement.

Read-only live sampling over five seconds found the following costs.
The sum estimates the cost of two independently observed real processes.
It measures neither a new deployment nor managed service cgroup memory.

| Running process | RSS | PSS | CPU ticks over 5 s |
| --- | ---: | ---: | ---: |
| Current Veyl service | 9,172 KiB | 7,040 KiB | 2 |
| Independent preview tailscaled | 29,772 KiB | 20,463 KiB | 0 |
| Veyl plus userspace node estimate | 38,944 KiB | 27,503 KiB | 2 |
| BridgeDev main process | 173,192 KiB | 157,929 KiB | 0 |

The system tailscaled process already serves BridgeDev and other host
connections. Its shared cost was excluded from the per-deployment
estimate. Raw resource samples, per-call timings, cgroup CPU and
resident-memory snapshots are retained under
`../managed-evidence/final/bench/` and
`../managed-evidence/live-process-sample.json`.
