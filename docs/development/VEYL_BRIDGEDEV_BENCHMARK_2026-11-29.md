# Veyl 0.9.1-beta vs BridgeDev 2.0.0 — verification and performance milestone

Date: 2026-11-29 (Asia/Kolkata; measurements 2026-11-28 23:38–23:47 UTC).
Status: **Functional and performance milestone reached; live deployment certification PARTIAL.** Do not retire BridgeDev yet.

## Identity and scope

| Item | Veyl | BridgeDev |
|---|---|---|
| Version | 0.9.1-beta | 2.0.0 |
| Source commit | c1565b4815abca15009a709391e6288a743399de | 91ae5d18e641930b767e292fbc86032e0d4e2951 |
| Runtime | Native Rust single executable | Node.js/TypeScript, Node v26.13.1 |
| Live service | veyl.service, PID 611302, active | bridge-dev.service, PID 288570, active |
| Restarts at sample | 0 | 0 |
| Working trees before report | Clean main | Clean |
| Binary/entrypoint SHA-256 | d803266de9158960f82dd56afbd338ccf782039a8cddc08f02f11ff75b909d24 | e887f6b2615a5beb764c5f94fcf3dc1c5bed1ded802e8abc69a6f569867a181c |

Installed Veyl executable hash was read from /proc/611302/exe and matched the documented final release candidate. BridgeDev's deployed dist/index.js and checkout dist/index.js have identical entrypoint hashes; deployed release directory resolves to the commit above. The benchmark uses checkout dist and its installed dependencies, not a byte-for-byte verified full deployed module tree. This is not a fresh independent AGY review. Host: CachyOS, Intel i5-13450HX (16 logical CPUs), approximately 15.22 GiB usable RAM.

## 1. Live observational resource sample

Both production gateways were running normally. BridgeDev hosted the unprivileged sampler; Veyl had been running about 15 min and BridgeDev about 10.1 h. Process memory/CPU is from /proc; service memory/tasks from systemd, measured shortly afterward. These are snapshots, not an equal-workload or lifetime memory comparison.

| Metric | Veyl | BridgeDev | Interpretation |
|---|---:|---:|---|
| Main RSS | 9.38 MiB (9600 KiB) | 287.62 MiB (294520 KiB) | 96.7% lower Veyl |
| Main PSS | 7.41 MiB (7585 KiB) | 274.92 MiB (281516 KiB) | Proportional shared memory |
| Main private clean+dirty | 7.35 MiB | 263.41 MiB | Private memory |
| Main CPU ticks over 5 s | 0 | 4 | 100 ticks/s; 0 vs ~0.8% of one core |
| Main threads | 1 | 11 | Process snapshot |
| Service memory | 14.43 MiB (15126528 bytes) | 728.96 MiB (764370944 bytes) | ~98.0% lower Veyl at this instant |
| Service tasks | 2 | 28 | All tasks in service cgroup |
| Lifetime cumulative service CPU | 12.449 s | 3873.701 s | Different lifetimes; not a speed ratio |

Earlier Veyl active-call service memory was ~80–88 MiB; the lower later sample is not a guaranteed upper bound. Service memory includes cgroup-accounted descendants/cache and can exclude external job scopes, shared tunnel processes and independently running upstreams. Zero sampled ticks does not prove zero CPU use over longer periods.

## 2. Screenshot observation (unmatched)

Visible successful completed calls only, excluding initialization, running rows and Veyl failures. Veyl samples in ms: 24,7,5,5,13,13,6,7,37,5,3,5,23,15. BridgeDev: 51,25,24,24,27,32.

| Statistic | Veyl | BridgeDev |
|---|---:|---:|
| n | 14 | 6 |
| Mean ms | 12.00 | 30.50 |
| Median ms | 7.00 | 26.00 |
| Min / max ms | 3 / 37 | 24 / 51 |

Observed mean latency is 60.7% lower, but these operations and logging boundaries differ. BridgeDev samples mostly process_output. This is not a controlled speedup claim.

## 3. Matched local HTTP benchmark

Two separate disposable, authenticated loopback gateways; same fixture directory, same Node fetch client, alternating call order, 5 warm-ups per operation/gateway, then 30 and 300 calls per operation/gateway in two fresh trials. Three operations: read the same small canary file, list its directory, and Git status of its repository. Each call checked for successful response and expected canary. Veyl Standard explicit read grants vs BridgeDev portable policy; their enforcement and response shapes differ intentionally. Both are loopback-only (no production endpoints or credentials). No build, install, mode change or production restart. The BridgeDev existing isolated-tests runner provides synthetic HOME/policy, mocked sudo/Tailscale/systemctl, private state, and cleanup. First two fixture setup attempts exited 2 because the Veyl job-profile count was invalid; corrected to a single unused /usr/bin/true profile before collecting any samples. No failed calls were included in successful runs.

### Trial A (180 successful measured requests)

| Operation | Veyl mean ms | BridgeDev mean ms | Veyl median ms | BridgeDev median ms | Veyl p95 ms | BridgeDev p95 ms |
|---|---:|---:|---:|---:|---:|---:|
| File read | 0.670 | 2.023 | 0.653 | 1.856 | 0.946 | 3.043 |
| Directory list | 0.700 | 1.959 | 0.644 | 1.849 | 1.022 | 3.245 |
| Git status | 6.883 | 4.072 | 5.869 | 3.867 | 11.959 | 5.289 |
| Equal-weight mean | 2.751 | 2.685 | — | — | — | — |

### Trial B (1,800 successful measured requests; primary comparison)

| Operation | Veyl mean ms | BridgeDev mean ms | Veyl median ms | BridgeDev median ms | Veyl p95 ms | BridgeDev p95 ms |
|---|---:|---:|---:|---:|---:|---:|
| File read | 0.565 | 1.823 | 0.539 | 1.700 | 0.914 | 2.979 |
| Directory list | 0.575 | 1.574 | 0.512 | 1.364 | 1.072 | 2.822 |
| Git status | 7.645 | 3.706 | 5.882 | 3.538 | 15.641 | 5.221 |
| Equal-weight mixed workload | 2.929 | 2.368 | 0.649 | 1.967 | 10.845 | 4.294 |

The larger run confirms Veyl's native filesystem latency advantage (3.22x file read, 2.74x directory list), but BridgeDev Git status is 2.06x faster. Mixed-workload Veyl mean is 23.7% higher; median is ~3.03x lower. The mix gives Git equal weight, not actual user traffic proportions. No global throughput or shell-command speedup claim. Git subprocess, policy/sandbox and response construction costs need profiling before attribution; security checks must not be weakened.

### Matched fixture resource footprint (Trial B)

| Metric | Veyl | BridgeDev |
|---|---:|---:|
| Idle RSS (end of 5.006 s window) | 8.97 MiB | 111.54 MiB |
| Idle PSS | 4.58 MiB | 74.77 MiB |
| Idle CPU ticks | 0 | 0 |
| Active RSS (end of 4.788 s interleaved window) | 9.02 MiB | 138.92 MiB |
| Active PSS | 4.62 MiB | 101.71 MiB |
| Active main CPU ticks | 32 | 181 |
| Active main CPU time | 320 ms | 1810 ms |
| Active main CPU % (one core = 100%, common window) | 6.68% | 37.80% |
| Threads | 2 | 11 |

Veyl consumed 82.3% less main-process CPU time and 93.5% less post-workload RSS. Spawned subprocess CPU is not included in main-process ticks (especially relevant to Git); the active window interleaves both gateways. These are not cgroup totals, a sustained load test, or a Tailscale/network benchmark. The first small trial also showed 3 vs 21 CPU ticks, with ~0.495 s active sample (too short for a robust CPU-rate estimate).

## 4. Fresh exact-installed-ELF feature regression

All tests used /home/onyx/.local/bin/veyl, same verified ELF SHA-256 as production. Tests used disposable fixtures, unprivileged execution and local simulated services. No rebuild or independent locked suite modification.

| Suite | Pass | Skip | Coverage |
|---|---:|---:|---|
| durable_goals | 3 | 0 | Revision CAS, ownership, completion evidence, handoff, restart |
| timeshift | 9 | 0 | Checkpoints, restore, tampering, stale digest, retention, isolation |
| context_and_system | 3 | 0 | Structured telemetry, chezmoi, project rules, skills, memory |
| git_tools | 3 | 0 | Structured operations, hook safety, loopback remote, grants |
| process_sessions | 10 | 0 | Pipe, kernel PTY, resize, input, reset, sequence, ownership |
| job_streams | 1 | 0 | Independent log offsets |
| extended_jobs | 3 | 0 | 24h budget, resource limits, recovery and cancellation |
| permission_modes | 3 | 2 | Explicit grants, Standard/YOLO, no broadening |
| extensions_and_proposals | 3 | 0 | Marketplace, validation, inert proposals, fingerprint binding |
| product_features | 9 | 0 | Admin pairing, trace, skills, jobs, upstream isolation, TLS |
| goal_runner | 5 | 0 | Deterministic adapter, retry, budget, cancellation, recovery |
| activity_features | 3 | 0 | Concurrent calls, redaction, disconnect and timeout cleanup |
| parity_batch_edit | 1 | 0 | OAuth atomic edit/dry-run/checksum/denial |
| oauth_scoped_parity | 1 | 0 | Scoped providers and TimeShift |
| oauth_scope_reauthorize | 1 | 0 | Discovery, narrowing, cross-client isolation |
| oauth_native | 17 | 0 | Pairing, refresh, revoke, fail-closed, real browser consent |
| oauth_interactive | 4 | 0 | OAuth pipe/PTY, resource ceilings, revocation, restart |
| tui_operator | 1 | 0 | Real tmux PTY, resizing and operator actions |
| **Total** | **80** | **2** | **0 failures among executed cases** |

BridgeDev process receipts (exit 0): mx11zde0-l55l3e (32/32, 23.887s), mx120sh6-t5dggs (23 pass, 2 skipped, 28.253s), mx126lln-2r2vxm (25/25 across six invocations). Skips require published 0.6.1-beta migration executable, not supplied. Separate historical evidence in STATUS.md for the identical ELF: 153/153 Rust tests, 46/46 focused release regressions, Clippy -D warnings, real embedded dashboard browser regression and adaptive-polling benchmark. Those are prior recorded results, not fresh reruns here.

## 5. Live native capability and BridgeDev comparison

BridgeDev reference support from docs/PARITY.md, existing local architecture and prior parity report; this is not a new full test of every BridgeDev feature.

| Capability | BridgeDev | Veyl 0.9.1-beta evidence |
|---|---|---|
| Native system JSON | Supported | All ten sections live: resources, CPU thermal, GPU, storage, network, processes, audio, Bluetooth, desktop/Sway, services |
| Context and chezmoi | Supported | Live canonical docs and managed-target source; scoped rule/skills fixtures pass |
| File tools / batch edits | Supported | Live read/list/create/metadata/search; exact ELF atomic dry-run and hash-guard suite pass |
| Git | Supported | Live status/history/branch; local fixture operations pass; Git latency slower in matched benchmark |
| Supervised execution | Supported | Live run_command, exec_command, task_run exit 0; isolated budget/timeout/cancellation tests pass |
| Persistent pipe/PTy | Supported | Exact ELF local and OAuth interactive suites pass |
| Durable jobs | Supported | Live recovered receipts/logs; signed ownership, recovery, cancellation and stream tests pass |
| Rewind | Supported | Live history/preview; exact ELF restore, tampering and retention pass; native UTF-8 only |
| Goals and Nightshift | Nightshift/checkpoints | Existing live goal recovered revision 4 across chat sessions; durable goal and deterministic runner tests pass; real Codex/AGY model-adapter acceptance pending |
| External MCP | Supported | node-utils, REA, Rust Anything live health and real JSON/hash/Python-bytecode/port-analysis calls; scoped projection, reauthorization tests pass |
| Skills/marketplace | Supported | Live empty skills validation; fixture actual import/grant/revoke and inert proposals pass; 116 catalog entries are metadata not installed integrations |
| Client permissions | Policy Gateway/managed approval | Explicit Standard/YOLO, OAuth isolation and reauthorization suite pass; no root controller parity |
| OAuth/remote ingress | Different authentication model | Live OAuth initially succeeded; refresh/revoke and restart in fixture pass; current ChatGPT connector failure unresolved |
| TUI/admin dashboard | Activity monitor and local admin | Live TUI screenshot; fresh TUI resize/action and real browser consent pass; previous exact-ELF dashboard polling/DOM tests documented |
| Service/tunnel status | Supported | Live service_status active, enabled; BridgeDev independently confirms actual service PID and no restarts |
| Native update/rollback | Different release model | Historical exact-ELF deployment and transactional updater evidence; no new production upgrade/rollback performed in this task |
| Root/host controller | Supported with operator approval | Not equivalent; native YOLO remains ordinary UID |
| Windows/Android gateway | Platform-specific scope | Linux runtime accepted here; cross-platform gateway ports not certified |

Live example: system_inspect resources.thermal reported x86_pkg_temp 67000 millicelsius; GPU NVIDIA 55.78 C, 7.61 W, 0% utilization, 607/8151 MiB VRAM; Sway eDP-1 1920x1200 at 165.004 Hz. Structured fields from one native call, not agent-generated per-sensor commands.

## 6. Remaining blockers and decisions

- ChatGPT Veyl connector became unavailable mid-live acceptance, returning "The tool failed internally" even for system_info/service_status; last check still failed. BridgeDev can reach host and verified Veyl service active PID 611302, zero restarts, matching hash. Gateway crash is not established. Investigate transport/auth/session and server activity using read-only diagnostics first; do not re-pair, restart or broaden grants automatically.
- Earlier supervised agent-context system requests returned "Job not found", both with and without request IDs, while short printf calls succeeded. Root cause and deduplication defect are not established. Isolated recovery/dedup-related tests pass; investigate live command admission/runner path. Oversized read_file failures were correct 65536-byte boundary rejections.
- Existing live goal 0d86c5ceefb05f3acc8042fcc557c2cb remains incomplete. Do not fabricate goal evidence or mark complete via a different identity. A detached fixture job was admitted (4fc4f6cd63b96cdb98d50ac1a9a4be29); its final live receipt was not recovered before connector failure.
- Full historical independent locked matrix, old-version migrations (2 skips), privileged controller parity, real model-provider autonomous acceptance, live public reconnect and full provider pipeline not certified. No destructive production Git, mode, service or system changes performed.
- Benchmark limited to three read-only operations. A matched native command/process benchmark, full child-process/cgroup CPU attribution, longer idle/active measurement and Git profiling remain worthwhile. BridgeDev remains installed and operational.
- This report is a verified functional and resource milestone, not blanket deployment or stable-release acceptance. No commits, pushes, publication, permission modifications or service restarts.

## 7. Reproduction and evidence

Fixture artifacts retained under /home/onyx/veyl-test/acceptance-091-0d86c5ce/resume-check/:

| Artifact | SHA-256 |
|---|---|
| compare-loopback.mjs (final 300-call variant) | a0d147035728144b3522b11f4feac4e53e406d96d15673dec224354cbfe0b72b |
| comparison-results.json (30-call trial raw samples) | 2eb92f7204a55f1061682750799c9b0a1bb66053f2a245db9969c70119cf9ada |
| comparison-results-300.json (300-call trial raw samples) | 9cf8ff318c68cd53acd87bdf7aa7523c2486f8951cac28c8d72fd8e28878ca57 |

Final benchmark script refuses non-isolated runner environments, uses synthetic auth, and writes result with exclusive-create semantics (will not overwrite existing evidence). To rerun, copy the script to a fresh fixture directory; then invoke:

```sh
cd ~/Projects/bridge-dev
node scripts/isolated-tests.mjs /absolute/fresh-fixture/compare-loopback.mjs
```

For trial A set the inner repeat to 30 and a distinct output filename; never overwrite existing evidence. For tests from ~/Projects/veyl:

```sh
export MCP_GATEWAY_BIN="$HOME/.local/bin/veyl"
export PYTHONPATH="$PWD/tests"
python3 -B -m unittest -v durable_goals timeshift context_and_system git_tools process_sessions job_streams extended_jobs
python3 -B -m unittest -v permission_modes extensions_and_proposals product_features goal_runner activity_features
python3 -B tests/parity_batch_edit.py "$MCP_GATEWAY_BIN"
python3 -B tests/oauth_scoped_parity.py "$MCP_GATEWAY_BIN"
python3 -B tests/oauth_scope_reauthorize.py "$MCP_GATEWAY_BIN"
python3 -B tests/oauth_native.py "$MCP_GATEWAY_BIN" -v
python3 -B tests/oauth_interactive.py "$MCP_GATEWAY_BIN"
python3 -B tests/tui_operator.py
```

No independent acceptance files were changed. Sampler/process references: mx11wgdl-klepzk (live /proc), mx11xipb-cj5h0b (cgroups), mx124bws-o4kk14 (trial A), mx125jdp-cbg5ym (trial B), mx1287l6-94aql2 (hashes), mx128gq9-r31r51 (BridgeDev deployed identity). Preserve the historical comparison in Notion; this is the newer dated checkpoint.
