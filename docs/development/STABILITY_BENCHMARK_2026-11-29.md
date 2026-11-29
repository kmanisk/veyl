# Veyl stability candidate benchmarks

The November 29 BridgeDev benchmark remains the production reference.
These tests used the prior boot-readiness ELF, the final stability ELF
and the existing BridgeDev 2.0.0 checkout in disposable loopback fixtures.
Each runtime had a separate transient user cgroup.

The file and Git runs alternate the gateways after five warm-ups and use
300 successful calls per operation. Veyl uses scoped Standard reads. The
execution run compares locally approved native Veyl with portable BridgeDev
on the same fixture. It uses 100 /usr/bin/pwd runs and 300 polls of an owned
/usr/bin/sleep process per gateway. The disposable BridgeDev rate limit
was set to 120 commands per minute. Veyl uses a signed durable runner while
BridgeDev's diagnostic uses a direct child. Timing includes MCP transport
and audit handling.

## Latency

All timings are milliseconds. Each cell gives median / p95.

| Workload | Veyl before | Veyl candidate | BridgeDev matched to candidate |
| --- | ---: | ---: | ---: |
| Read file | 0.521 / 0.932 | 0.514 / 0.887 | 1.696 / 2.569 |
| List directory | 0.404 / 0.691 | 0.520 / 0.851 | 1.380 / 2.544 |
| Git status | 5.944 / 12.295 | 5.553 / 6.613 | 3.703 / 4.655 |
| Native command | 194.270 / 203.631 | 197.345 / 205.284 | 10.508 / 14.233 |
| Poll running process | 5.318 / 7.974 | 5.641 / 10.259 | 2.121 / 6.059 |

Git waits for its subprocess via a Linux pidfd when available. It retains
the existing scope, path, timeout, cleanup and output checks. BridgeDev Git
status remains faster. Veyl native commands include a deliberate 150 ms
process group cleanup grace on ordinary leader exit. Polling reads durable
state. Short command and polling timings varied between trials. Directory
list latency increased slightly in the final sample. The patch changes
neither filesystem traversal nor the durable runner grace.

## Resource measurements

RSS and PSS are in KiB. Cgroup memory is in MiB. CPU is cgroup CPU
milliseconds for the sample window, including children. Idle samples
follow five seconds of inactivity. PSS varies with concurrent mappings.
The cgroup measures charged pages, and its memory can be lower than RSS.
Cgroup CPU and peak memory include short-lived subprocesses.

| Runtime | Idle RSS / PSS | Idle cgroup memory / CPU | Post-read/Git cgroup memory / peak / workload CPU |
| --- | ---: | ---: | ---: |
| Veyl before | 10464 / 8363 | 1.01 / 0.12 | 5.01 / 6.81 / 1719.5 |
| Veyl candidate | 10540 / 2087 | 0.70 / 0.10 | 4.30 / 6.68 / 1656.3 |
| BridgeDev | 105588 / 58599 | 56.11 / 1.26 | 79.70 / 81.19 / 2181.9 |

| Runtime | Child RSS / PSS during active process | Command/poll workload cgroup memory peak / CPU |
| --- | ---: | ---: |
| Veyl before | exe 9448 / 3958, sleep 2036 / 120 | 5.92 / 3188.5 |
| Veyl candidate | exe 9068 / 1966, sleep 2036 / 120 | 6.33 / 3701.2 |
| BridgeDev | sleep 2432 / 134 | 66.22 / 1728.7 |

The original benchmark reported about 9 MiB idle Veyl RSS and 112 MiB
BridgeDev RSS. These probes show the same broad memory advantage. The real
browser dashboard halved Overview status requests and reduced Activity
requests from 10 to 4 against the saved 0.9.0-beta executable. Production
tailnet latency, sustained load and privileged host control were outside
this benchmark. Raw samples and scripts are in the candidate's sibling
`stability-bench` directory.
