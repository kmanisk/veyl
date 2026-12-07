# Core reliability candidate — 2026-12-06

## Scope and result
Isolated Linux candidate exported from main 486120cf271ba93c236950b3cb720adad54243d7. No registered worktree added. Windows work deferred. No production install, service restart, commit, push, version bump, dependency change or new grant.

Artifact: ../veyl-core-reliability-01
SHA-256: 645d5ad0219fe33f0b8e314dba29585354abe6a881accd85f3d5b0e04a556329

## Diagnosis and changes
- Audit 51186/51187 confirms run_command intent and same-second failure, but lacks underlying cause. Original payload not retained. Reproduced equivalent failure on installed 1.1.0 with isolated OAuth/native YOLO and 4 KiB inline script. Legacy 1024-byte per-argument limit rejected script before job allocation. Candidate permits 16 KiB per argument, 32 KiB aggregate native argv; Standard remains 1 KiB/8 KiB. Native launch wire bound 256 KiB, Standard retains 64 KiB. NUL and argument count checks retained.
- Structured job errors carry category, stage, request_id, known job_id, execution_state, sanitized OS error/detail and recovery hint. Prevalidation failure is not_started_by_this_attempt; unknown outcomes are not asserted to be safe to replay. Successful start echoes request_id. Audit publication failure withholds output and preserves recovery IDs when known.
- job_status accepts exactly one job_id or request_id. Owner-bound signed receipt lookup, duplicate detection, same-request fingerprint replay and conflict rejection. Lookup absent is not proof of nonexecution; guarantees limited to retained receipts (bounded history), not indefinite exactly-once.
- skills_list: configured catalog scope/counts; list_skills: workspace search locations/status/counts. Live configured catalog ~/.local/state/veyl/skills is empty, distinct from ~/.agents/skills. No implicit home import or policy change.
- goal_update clears completed/removed prior active task when omitted; explicit invalid selection still rejected.
- Existing opt-in OAuth diagnostic tracing returns x-veyl-request-id on traced responses, process-local correlation, bounded cap. Does not prove client receipt or cover every transport/connector failure.
- Live connector internal errors on goal_get not reproduced; 20 repeated isolated authenticated goal reads passed. Do not assert common root cause or full end-to-end correlation.

## Verification
- Build and Clippy release all targets -D warnings passed: BridgeDev job 9c17393951554d33.
- Baseline expected failure: Veyl 1cf74d6634c1b98171936b332e647d1c.
- Focused candidate tests: 89f93f42d7f7f9a5c756e3be3d440903, 3 core + 1 goal test. Lost response after real fixture effect, lookup, replay exactly once in retained history, foreign owner denial, conflict, oversized rejection/no secret disclosure, skill diagnostics, goal completion.
- Rust 57 library + 143 binary = 200 pass, 0 fail/ignore: bf2bbafd8f9da67cbf1c06f44999610b.
- Integration 05599d1670e990603299fe3ae5273046: 6 dynamic jobs, 10 durable goals, 2 product, 4 OAuth discovery, 2 diagnostics backpressure pass; 2 hook-only skipped. With 3 additional core tests = 27 distinct Python tests passed. Goal completion counted only once.
- Earlier failed fixture/build attempts retained: d07f25fe98eb4d4b syntax fixed; d6cf788fc711421d restricted service workspace; 19aa8ab5c91bc7108e98b1cb5015f55a long UNIX socket path; 54fa1c13493472474e2d4b999c343d5e disconnected before admission (corrected test waits for effect); a623525cda21cf827a43935972e8ce26 missing monitor alias (corrected private alias).
- Cargo manifest/lock identical to main. Locked V7 and gate fixture SHA pins verified unchanged, not a fresh locked suite pass.
- Production SHA e1a75bb648ab50fd94182ec5b25f4a919442fc767f3bb883806e3ed8b785ba91, active PID 1054, NRestarts=0. Main's existing PLATFORMS.md change preserved. Exactly two registered worktrees.

## Remaining gates
Independent review, full locked/hook acceptance and exact operator approval before promotion. Investigate actual connector-side failures using bounded diagnostics; no claim that upstream generic error is resolved. Windows on hold. Keep production untouched until promotion gate is satisfied.

## BridgeDev-only final qualification (2026-12-06)

The operator requested BridgeDev-only testing, no further AGY/Codex delegation.
All tests in this follow-up ran through BridgeDev, as the ordinary fixture UID
1000. Candidate release and hook artifacts remained byte-identical throughout.
No source changes after the implementation checkpoint, except documentation.

- Baseline 4 KiB script rejection reproduced again on installed 1.1.0 using an
  isolated OAuth fixture, host controller job `486eb23f-13af-4289-bb50-edc810336df2`.
- Focused candidate 3 reliability cases and 1 goal completion case pass
  (`d238a602-5be4-488e-ad6c-8960b5dca9a1`).
- Release Rust 200/200 (`66198141-edfa-4837-aa31-55d748e07f08`), hooks Rust
  200/200 (`48e09660-2bc7-41fb-a271-8a3efc1c4d31`), zero failed or ignored.
  Guarded hooks release Clippy all targets -D warnings and hook build pass;
  transient job `1c880025fdf24d86` later failed two durable state-directory
  tests in its restricted environment; ordinary-host rerun passed unchanged.
- Hook executable `../veyl-core-reliability-hooks-01`, SHA-256
  `66828458a9214da2fe1b1c5d32f571fe8c14c8f45e0f22c97f08ebe46beadc72`.
- Frozen V7 8/8 (`567ce059-47f8-48bb-9220-fe1a88284013`), receipt
  `../bridgedev-v7-02/report.json`, no skips. M8 current replacement suites
  29/29 (`c3864be3-d957-459e-9dbb-1285204c6f75`), receipt
  `../bridgedev-m8-01/report.json`, no skips. All 15 M8 pins validated;
  registered tests and Step1 helper checked before/after. Two V7 pins and
  28 legacy + 10 Step1 pins verified; historical retired three-mode suites
  not executed again. 12 registry/binary-binding controls pass.
- Affected repo Python: 29 distinct earlier cases rerun including both
  formerly deferred hooks (job `0068197f-2218-4524-9c9e-bc085f5f33b3` and
  focused job above; release suite skips precisely the two hooks then
  explicit hook invocations pass). Added 5 permission-mode, 3 OAuth job,
  1 unified OAuth native mode, and 35 global authorization/crash cases.
  Total 73 distinct repo Python cases, no outstanding skips in this scope.
  OAuth jobs and unified OAuth `415f6431-7962-49ff-bdd2-0cd27bbae9ab`;
  global authorization `bfe168b6-4ec8-47bd-8840-b505cb3c0da2`.
- Diagnostic backpressure served 60/192 requests in both control and
  saturated-trace runs (remaining requests accepted as bounded 429); p95
  7.05/6.70 ms, trace RSS +604 KiB, 268 diagnostic drops; fixture sample,
  not a formal benchmark. No failure to continue serving requests.
- Preserved failure receipts: V7 `a629e253510647d4` refused noncanonical
  path after 12 passing controls; `996e0096db704805` failed workspace open
  in transient sandbox for both historical and current binaries; reran
  unchanged through ordinary host controller. OAuth job first run
  `7c68c5f4-cf32-43a5-95f3-3534ab7959d1` passed 5 permission tests then
  failed to find expected sibling `veyl` alias. Added private alias bound
  to same release ELF; corrected invocation passed. No assertions relaxed.
- Cargo manifest and lock unchanged; all evidence under candidate artifact
  directory and BridgeDev controller logs. Release SHA remains
  `645d5ad0219fe33f0b8e314dba29585354abe6a881accd85f3d5b0e04a556329`.
  Production 1.1.0 unchanged (SHA e1a75bb648ab50fd94182ec5b25f4a919442fc767f3bb883806e3ed8b785ba91,
  PID 1054, zero restarts at verification). Canonical main retains prior
  PLATFORMS.md edit. Windows development deferred; Nano11 observed inactive
  during final check, no VM or GPU changes performed in this qualification.

Verdict: BridgeDev PASS for the tested candidate and current locked scope.
No external AGY certification claimed. Original intermittent ChatGPT-side
internal error remains unconfirmed; opt-in correlation assists diagnosis,
not guaranteed transport delivery. Privileged native sudo lifecycle tests
not repeated in this round; unprivileged native-sudo-path long-script
regression passed. Exact operator approval for production promotion still
required by AGENTS.md. No install, restart, push, publication or version bump.

## Local deployment — 2026-12-06

Owner explicitly approved local installation only of SHA-256
`645d5ad0219fe33f0b8e314dba29585354abe6a881accd85f3d5b0e04a556329`.
Version remains 1.1.0; no commit, push, tag, publication or version change.

BridgeDev controller job `e9c01daa-46f6-4055-9460-4fcea038f6ef` installed exact
release in ~/.local/bin/veyl, ~/.cargo/bin/veyl and /usr/local/libexec/veyl-host-approval;
connector/monitor symlink aliases preserved. Previous exact ELF
e1a75bb648ab50fd94182ec5b25f4a919442fc767f3bb883806e3ed8b785ba91 and private
policy/OAuth/goals snapshots retained under
~/.local/share/veyl-development/artifacts/core-reliability-20261206/local-rollback/.
All 146 pre-update job leases idle. One historical uncertain receipt
c8559ac2c518780ea473dd93f5bd39b9 had no matching live process; not replayed or
cleared. Only Veyl restarted, PID 1054 -> 47419, UID 1000, NoNewPrivileges=1.
Policy, goal store (before this follow-up checkpoint), service unit and native-sudo
drop-in hashes unchanged. Public OAuth metadata 200, anonymous MCP 401.

BridgeDev live authenticated local MCP job `8a5a98a8-76a5-41b6-ba4b-349e4329de95`:
126 tools discovered by existing static client; 4137-byte script succeeded
(job 060da8ac6a758cc8484f67628d97ab1f), request lookup and reconnection,
same-job replay, changed-payload denial, cross-client denial and oversized
argument rejection before admission all verified. Audit valid: 53097 records,
5 segments at that check. Existing OAuth registration/status preserved (2
registrations, 1 connected); actual remote ChatGPT authenticated delivery not
retested through BridgeDev. No real privileged command executed during this
deployment check. Original intermittent connector failure remains unconfirmed.
The current-policy BridgeDev qualification is in BRIDGEDEV_QUALIFICATION.json;
historical retired mode suite and independent signed review are not claimed.

Exact accepted source synchronized locally to canonical main working tree without
changing Git HEAD or index; previous PLATFORMS.md edit preserved. Windows
worktree and GPU/VM state untouched. No new service or dependency.

## Request and response correlation

The deployed release returned a process-local request ID only after its OAuth
handler built a response. The fixture reproduced the missing response-body and
socket-close evidence on SHA-256
`645d5ad0219fe33f0b8e314dba29585354abe6a881accd85f3d5b0e04a556329`.
Production audit 51186 and 51187 record a failed `run_command` after successful
OAuth admission, without a job-start receipt. The original argument bytes and
edge response outcome are unavailable. Independently reproducing the legacy
argument limit or a controlled socket failure does not identify the source of
the reported intermittent ChatGPT internal error.

With `VEYL_OAUTH_HTTP_TRACE=1`, the new trace allocates one process-local ID per
sampled public HTTP/1 socket. Those sockets serve one request each. The same ID
appears at accept, admission, route handling, MCP parsing, response construction,
Hyper body handoff and connection teardown. It is returned in
`X-Veyl-Request-Id` when the application constructs an HTTP response, including
the outer deadline response. Pre-handler failures carry the ID in local trace
records. Where available, the MCP call sequence joins the trace to the private
activity view. A complete Hyper close reports the gateway's connection outcome.
Confirmation from the remote client is required to establish delivery beyond
the gateway.

The opt-in trace covers the first 128 accepted public connections per listener
startup and uses the existing nonblocking 64-record diagnostics queue. The local
dashboard reports dropped records. The trace contains fixed labels, generated
IDs, status codes and timing. Request strings, paths, command payloads,
credentials, client request IDs and session IDs stay out of the trace. HTTP
admission, timeouts, sandboxing and audit requirements retain their existing
behavior.

A disposable authenticated OAuth fixture reset the TCP connection while a
real command was running. Lookup by the original request ID found the signed
receipt after a fresh MCP initialize, and identical replay returned that job
with exactly one file effect. The prior client-isolation and changed-payload
denial assertions also passed. Receipts are retained for a bounded period.
When lookup finds no retained receipt, inspect effects before retrying.

### Installed connector and formal review

On the installed 1.1.0, ChatGPT returned native YOLO job
`8dadb163c80166f838459f00d4df954a` with exit 0 and stdout
`veyl-core-correlation-dec06`. Identical replay returned the same job and
`idempotent_replay: true`. Receipt lookup by job ID and four concurrent
`goal_get` calls passed through the same app. The tool catalog exposed to
this connection still requires `job_id` on `job_status`. Lookup by request ID
was verified over authenticated MCP in the disposable fixture. Catalog refresh
can expose it without replacing the OAuth registration.

BridgeDev verified the production ELF hashes independently in controller job
`df66be16-8253-4400-89fd-d1296bc9c069`. Its candidate job
`25c7726e-a1e1-4597-b175-04655422f539` independently passed four transport and
core recovery cases with the release hash checked before and after execution.
BridgeDev job `06361f69-679c-4197-abd4-32cd387dc4ee` repeated the final transport
regression, including a stalled authenticated body. It observed correlated
HTTP 400 from the body timer. An isolated run also observed HTTP 408 from
the enclosing deadline. Both timers are five seconds and retain their
existing response semantics.

Goal `276160a0d1e793095ba693280e33eb52` requires a signed review of its exact
clean Git workspace by a distinct, enabled Standard reviewer with explicit
review authority. Its workspace is `/home/onyx/Projects`, which is not a Git
root, and both configured static principals are YOLO. The BridgeDev test receipt
is evidence for qualification. The goal remains blocked under its existing
formal review contract.

### Exact candidate and deployment

Release SHA-256 `5fa1e9d49cf2445d3ca6aaf12739c31cbab40e129ba733254848428ade90abe2`, version 1.1.0, source based on
`486120cf271ba93c236950b3cb720adad54243d7`. The isolated bundle and evidence
are in `/home/onyx/.local/share/veyl-development/candidates/core-transport.RwXPgT9i`. The installed binary remains
`645d5ad0219fe33f0b8e314dba29585354abe6a881accd85f3d5b0e04a556329`.
The disposable updater passed active-job refusal, overridden-unit refusal,
managed startup and automatic rollback. The live `native-sudo.conf` drop-in
means the standard updater refuses this production unit. Use the established
operator-approved manual transaction for that unit with exact hash checks,
quiescence, private rollback and post-start readiness verification.
The running service was active and enabled with PID 47419 and zero restarts.
All 147 job leases were idle. Historical receipt
`c8559ac2c518780ea473dd93f5bd39b9` remains uncertain and has no live lease.
It was preserved. The ledger verified at 53,365 records over five segments.

### Bounded overhead

Both exact executables served 60 of 192 requests with the trace disabled
and with a saturated stderr sink in the existing backpressure workload.
The other requests received HTTP 429 within the existing 60-request,
10-second admission budget. The candidate's p95 was 9.92 ms with tracing
disabled and 8.24 ms with the blocked sink. The stalled trace added
828 KiB RSS in that run and reported 644 dropped records. The installed
comparison was 8.49 and 8.13 ms, +812 KiB RSS and 268 drops.

In the small alternating run using private copies of both ELFs, tracing
disabled, the candidate used 13,640–13,716 KiB RSS and 11,543–11,611 KiB PSS.
The installed baseline used 12,932–13,104 KiB RSS and 10,828–11,007 KiB PSS.
Candidate p95 was 0.48–0.56 ms versus 0.45–0.54 ms in the baseline.
Neither binary started a diagnostic writer with tracing disabled.
These short localhost workload samples are not formal performance equivalence.

### Qualification results

- Both guarded release builds passed. SHA-256 for the test-hooks executable is
  `29a242e7f0ab6a55f7c0ef2283fb77559f4f76548c1e7089b2c8e2cc2b0489fe`.
  It is a verification artifact. The update bundle contains the hook-free ELF.
- Guarded Rust tests passed 222/222 on each build, including 200 unit and
  22 integration tests per build, with zero failures or skips.
  Release and hooks Clippy passed for all targets with `-D warnings`.
- Locked V7 passed 8/8 and M8 passed 29/29, without skips. The V7 adapter
  rechecked both frozen inputs and the old and new executable hashes.
  The M8 adapter verified all 15 pins and rechecked the selected immutable
  fixtures and hooks hash after execution. BridgeDev independently reran
  V7 in job `1ff2b511-d45b-48bc-a1a1-9fa69a0b7bc3`.
- The affected Python suites passed 87 cases and six binary-binding controls.
  This includes 35 hooked authorization cases, 24 of which inject crashes at
  persisted authorization boundaries. The release-mode fixture skips were
  resolved using the pinned 0.6.1-beta migration executable. The dedicated
  lifecycle suite passed concurrent successful replies, a header timeout,
  an authenticated body timeout, redaction and interrupted-task recovery.
- The disposable systemd updater passed active-job refusal, unrelated drop-in
  refusal, upgrade and automatic rollback. Its previous binary was the exact
  currently installed 1.1.0. Audit and configuration continuity passed.
- Early verification logs retain fixture invocation failures from missing
  executable/monitor bindings and hook-required cases run against the release.
  Correctly bound reruns passed without altering the locked assertions. The
  new timeout fixture retained both observed outcomes of the existing timers
  and checks the exact HTTP body and trace stage for each.

Reproduce the missing correlation independently from the candidate source on the
previous ELF with `python3 -B tests/oauth_transport_lifecycle.py /home/onyx/.local/bin/veyl`
while the verified baseline is installed. The original reproduction receipt is
`evidence/installed-red.log`. Run the same suite against the successor with
`python3 -B tests/oauth_transport_lifecycle.py ../update-bundle/veyl`.
`evidence/transport-both-timers.log`, `evidence/locked-v7/report.json`,
`evidence/locked-m8/report.json`, `evidence/updater.log` and
`evidence/LIVE_AND_BRIDGEDEV.json` provide the exact evidence.



## Transport reliability — locally deployed (2026-12-06)

Owner approved exact qualified 1.1.0 release SHA-256: 5fa1e9d49cf2445d3ca6aaf12739c31cbab40e129ba733254848428ade90abe2.
BridgeDev deployment 036f939e-6040-4d50-9dfc-964760edd900 checked the exact bundle,
433 source-file checksums, old binaries, update and exclusive policy/OAuth
admission locks, 147 idle job leases and terminal/uncertain receipts.
The old uncertain receipt has no matching live processes; preserved.
Private rollback: /home/onyx/.local/share/veyl-development/candidates/core-transport.RwXPgT9i/local-rollback.
Old ELF 645d5ad0219fe33f0b8e314dba29585354abe6a881accd85f3d5b0e04a556329.
All three installed binaries updated, aliases preserved, service PID 47419 ->
101066; UID 1000, NoNewPrivileges=1; unit, native-sudo drop-in, permissions
and pre-checkpoint goal storage unchanged. Public OAuth metadata 200 and
anonymous MCP 401. Live BridgeDev 9703cbfb-47e9-4904-975e-7ca1b2946e67
verified 126 local authenticated tools, 4133-byte native script job
be58877584e4088960bbd81e9b4bd618 exit 0, request-ID lookup/reconnect,
same-job replay, conflict and cross-owner denial, oversized input denied
before admission. Audit valid (53505 records, 5 segments at post-install
check). Existing two OAuth registrations and one connected preserved.
Trace configuration unchanged (opt-in); actual remote authenticated delivery
on this new ELF not retested. Historical intermittent failure unattributed.
Initial combined transaction was rejected by the tool before execution;
verified unchanged production, then separated installation and authenticated
test. No source changes to sealed candidate; exact src/tests synchronized
to canonical main, prior platform edit preserved. No commit, version bump,
push, publication or Windows changes. Goal revision 9 remains blocked
by its formal review contract and unresolved historical error; the deployment
blocker is removed. No reviewer/mode/workspace changes.

## OAuth-owned signed review follow-up

On the deployed `5fa1e9d4…` release, ChatGPT executed a 4 KiB native YOLO
command over the existing OAuth connection. Job
`41557d3b19a92719aa2de0555dddbada` exited 0. Two concurrent same-key replays
returned that job with `idempotent_replay: true`. The original intermittent
connector failure did not recur. Production tracing was disabled. The
candidate's disposable OAuth transport test covered TCP reset after job
admission, fresh MCP initialization, receipt recovery, exact replay and one
file effect. The ChatGPT tool catalog still required `job_id` on
`job_status`. The gateway supports lookup by retained `request_id`.
After receipt expiry, lookup reports an unknown execution outcome.

### Signed review and scoped enrollment

The installed release prepared a same-root review for an OAuth-owned goal
then returned `Review admission denied or stale` to its authenticated Standard
reviewer. The launch path looked for the owner in the static client table.
The successor checks the original active OAuth family against the durable
registry, policy and workspace binding. Preparation, dispatch/replay and
acceptance fail closed on revocation, expiry or a changed binding.
A shared OAuth admission lock fences review publication and dispatch.

The operator can select a canonical clean Git root within the existing
workspace using `goal review prepare --review-root PATH`. The root must
match the separate reviewer's configured root. The review key binds the
root, reviewer credential, commit/tree, expected stdout and goal revision.
The existing durable goal encoding stays compatible with the previous
binary. Its reader verified a completed successor proof in the isolated
fixture. Review dispatch still uses a read-only Standard snapshot with the
existing signed receipt, isolation, output and resource checks.

`veyl goal review grant REVIEWER ROOT TOKEN_SHA256 EXPIRES_AT --confirm-review`
is a local audited policy edit. It creates a distinct `veyl-review-`
principal with a maximum 24-hour lifetime and only `review_run`,
`job_status`, `job_logs` and `job_wait`. Existing clients remain in their
configured modes. Targeted and global YOLO selection preserve the
dedicated review credential's Standard scope. The operator can disable the
reviewer after accepting its proof. Keep the raw bearer under independent
custody. Native YOLO retains its established host-user authority.

The `veyl-review-artifact-v1` profile hashes the tracked `./veyl` file in the
Standard review snapshot. It is available only through an operator-prepared
review plan. An isolated BridgeDev run enrolled a reviewer, checked the exact
release ELF, produced and accepted a signed receipt, and verified that the
old ELF could still read the completed goal. A production review should use
a dedicated clean Git snapshot of this artifact within the owning workspace.
The canonical Veyl working tree contains existing edits.

### Evidence and rollout gates

The isolated release remains 1.1.0 with SHA-256
`de5c98213d933973cd5dc77f562b0806b201e1757e7e2fce62c6e6a78aaccd85`. Candidate, logs and rollback
preflight are in `/home/onyx/.local/share/veyl-development/candidates/core-review.LILK2Ayd`. Release and hooks
Clippy passed with warnings denied. Locked V7 passed 8/8. The isolated
standard updater passed install, active-job and unit-override denial, and
automatic rollback. BridgeDev jobs
`a36ac236-db60-4a02-a8e4-1baad71d01f9` and
`2e29f2a8-6447-4d1d-9781-1efbf35595f3` independently verified recovery
and OAuth-owned review, including a signed hash check of the exact ELF.
Local adversarial cases verified refresh, concurrent replay, stale revisions,
changed reviewer root and credential, and revoked owner admission.
The release tests were stopped by the 15 GiB guarded-Cargo storage threshold.
The owner approved relocation of the retired-development archive to a
private directory on the existing NTFS build volume. The original path
resolves to the verified archive. Btrfs headroom rose from 14.26 to
15.52 GiB and guarded qualification resumed. See
`evidence/archive-relocation.json` for the path, hash and access control check.
The resumed guarded Rust suites passed 222/222 each on release and hooks,
with zero failures or skips. Locked M8 passed 29/29 with all input pins
verified. The hooked ELF SHA-256 is
`82b023acbabdf12b04a6057f49c4c69eb73efe5f47087357460246f8d0347dab`.
The associated Python matrix passed 97 cases plus six binding controls.
SIGKILL after signed proof publication left its receipt pinned. Restart
retained the completed proof and reconciled the pin without re-execution.
BridgeDev independently replayed locked V7 (job
`0536a2e9-6f6a-49c5-a380-2bc9431ec911`). Early fixture and storage
failures are retained. The release pass uses the same exact ELF.
Exact deployment and temporary production reviewer enrollment require
operator authorization.

Production remains on the previously approved 1.1.0 SHA-256
`5fa1e9d49cf2445d3ca6aaf12739c31cbab40e129ba733254848428ade90abe2` historically, then `de5c98213d933973cd5dc77f562b0806b201e1757e7e2fce62c6e6a78aaccd85` (`PID 134093`), and was updated below under explicit operator approval to `eff18f120dc392ef374ba5c7b5ec63b0fea7fdc59db01ca448e54575b81fdbde`.

### Namespace-restricted review qualification, deployment & goal completion (2026-12-06)

- Candidate `core-review-namespace.z80RrRdw` fixes `veyl-review-artifact-v1` dispatch under restricted user namespaces (`1000 1000 1`, read-only `/usr` showing overflow UID `65534`) via `review_executable_binding` (`dev`/`ino`/`mode`/`size`/`mtime`/`ctime` digest) while denying replacement executables before job launch.
- Exact release ELF `eff18f120dc392ef374ba5c7b5ec63b0fea7fdc59db01ca448e54575b81fdbde` and hooks ELF `9cc98c65dbd9473afe3075317ce81138fb2598968028839ff203923c58740819`: Clippy (`-D warnings`, release & hooks), guarded Rust suites (`222/222` release + `222/222` hooks = `444` passes, `0` failed, `0` ignored), locked V7 (`8/8`), locked M8 (`29/29`, 15 pins verified), `oauth_goal_review.py` (`5/5` on hooks including `test_publication_crash_recovers_signed_proof` + `4/4` with `VEYL_REVIEW_NAMESPACE=1` on release), and disposable updater verification passed.
- Operator approved transactional upgrade and goal review enrollment. `local_transaction.py --apply` replaced `~/.local/bin/veyl`, `~/.cargo/bin/veyl`, aliases, and `/usr/local/libexec/veyl-host-approval`, retaining `de5c9821...` rollback under `~/.local/share/veyl-development/candidates/core-review-namespace.z80RrRdw/local-rollback` and `/usr/local/libexec/.veyl-host-approval.rollback-de5c9821...`, and preserving `native-sudo.conf`, `clients.json`, OAuth registrations, `148` idle leases (including historical uncertain `c8559ac2...`), and BridgeDev.
- Completed persistent goal `276160a0d1e793095ba693280e33eb52` at revision `19` (`state: completed`) using clean Git review root `/home/onyx/Projects/veyl-core-review-eff18f120dc3` (commit `6d861241ab64e9f382cadee853f0853772815c52`) and temporary Standard reviewer `veyl-review-core-eff18f120dc3` (proof job `ae4e8334e3a8f42a4836cda84a6731b2`, receipt SHA-256 `dc308f05d3a439a7f830b436c66b11e69cf043ebd3f5aad89a78f2ea061ac712`), disabling the reviewer afterward and verifying `401`.
- Verified live production MCP (`MainPID=166822`), harmless native sudo (`sudo -n /usr/bin/id -u` -> `"0"`), `request_id` recovery/replay/conflict denial, foreign goal isolation, public `https://veyl.tail646579.ts.net` OAuth metadata (`200`/`401`), BridgeDev (`MainPID=1018`), and audit ledger (`VERIFY_RESULT=VALID`). Remote external ChatGPT UI execution on `eff18f12...` and historical unattributed connector internal error remain unexecuted/unconfirmed.




## 1.2.0 — Linux core reliability release

The release is a version-only rebuild of the qualified core-review namespace
candidate. All 326 previously verified source/test files matched before the
version bump; only Veyl's package version and its lockfile package entry
changed. No dependency changes. The predecessor passed 222 release and 222
hook Rust tests, locked V7 8/8 and M8 29/29, scoped signed-review and rollback
qualification. Actual remote ChatGPT authentication, a 4 KiB native command,
request lookup and idempotent replay were verified on that deployed predecessor.

The 1.2.0 ELF SHA-256 is `3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3`.
Fresh release build and warning-denied Clippy passed. Nine focused Python
checks passed (native long command, disconnect recovery, expired receipts,
skill scope, OAuth-owned review, nested-root revocation, independent artifact
review, replaced executable denial, HTTP transport correlation).
Locked V7 passed 8/8 on the exact 1.2.0 ELF; 17 V7/M8 input pins were unchanged.
The Linux x86_64 release archive contains the verified executable and its
SHA256SUMS; archive SHA-256:
`555f6d8bfdae41c90978373ec18191d9fd0b7109dfcec58bb77d3e1456a8d4c6`.
Full predecessor Rust/hook/M8 qualification was not repeated for the
version-only rebuild. Historical intermittent remote connector failure remains
unattributed. No Windows preview functionality is part of this release.
This GitHub-only release does not install a new production binary or change
existing permissions. Local rollback and complete development evidence retained.

## Local 1.2.0 deployment (2026-12-07)

Operator requested local installation of published release 1.2.0 following
independent live regression report. BridgeDev controller transaction
3cd82cc2-bb9d-434b-a7a4-b65e9ff4bb07 passed. Exact published ELF SHA-256:
3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3.
Prior eff18f12... 1.1.0 binaries and private state snapshots preserved at
~/.local/share/veyl-development/artifacts/release-1.2.0/local-rollback/.
All 152 pre-update leases idle; two historical uncertain receipts retained
with no matching live processes. Update/policy/active OAuth admission locks
held during replacement. All three executable copies updated atomically
per file; previous files available for automatic readiness rollback.
Only Veyl restarted, PID 1031 -> 6771, UID 1000, NoNewPrivileges=1.
Client policy, service unit, native-sudo override and pre-checkpoint goal
store hashes unchanged. Public OAuth metadata HTTP 200, anonymous MCP 401,
audit valid. Existing OAuth client used actual ChatGPT connection to recover
completed reliability goal (revision 19), execute an 8 KiB read-only script
reporting veyl 1.2.0 (job d3eba3c552b0872ead1a36a7d652e402, exit 0, 184 ms),
look up by request ID, replay same job, and reject conflicting payload
with structured INVALID_ARGUMENT. No new credentials, permissions or
network changes. Independent user's report observes empty operator skill
catalog, missing agent-context veyl alias and historical intermittent
connector error remains unattributed. No implicit skill import or alias
change authorized; use agent-context with repository path. No further
publication, source implementation changes, or Windows modifications.

## Local discovery and recovery follow-up (2026-12-07)

The independent live report observed empty operator skill discovery and an
unregistered project alias. These were local configuration gaps, not a new
gateway implementation defect.

- Registered the veyl project in the canonical chezmoi template
  dot_local/share/agent/projects.json.tmpl and deployed the exact rendered
  target ~/.local/share/agent/projects.json. Existing registry entries
  preserved; agent-context veyl resolves ~/Projects/veyl from the home
  directory. Registered agent-check veyl runs git diff --check and
  python3 -B tests/guarded_cargo.py check --release --all-targets.
  Alias change Veyl job ccdb9b09ac2339d801295014586a4a06; independent
  verification dff8f90f-bd56-4922-84e8-c2668de88ded.
- Imported all 13 current chezmoi-managed SKILL.md manifests through the
  existing audited operator CLI, plus one installed-skill-collections
  reference index for seven additional home skill directories. Nine
  manifests byte-identical to source; four require bounded single-line
  metadata adaptation (Bluetooth, Global Speed, non-Steam games and REA),
  with their Markdown bodies preserved. Original sources unchanged.
  No auxiliary executable, recursive third-party import, or new skill/tool
  grant. Existing native YOLO may read the enabled operator catalog;
  Standard retains explicit grants. The catalog is a reviewed snapshot,
  not an automatic mirror; linked references remain in the original
  directories. Import manifests, source and imported hashes and index are
  under ~/.local/share/veyl-development/artifacts/local-discovery-20261207/.
  Catalog CLI verified 14/14 reads, all enabled/valid. Actual ChatGPT
  skills_list returned 14 entries with zero invalid/disabled; skills_read
  verified Rust engineering, documentation style and reference index.
  Project list_skills remains workspace-scoped by design.
  Import job 7b390908-9577-4fc3-bfed-0c2e820e1dab; independent grant/revoke
  regression and all-content validation dff8f90f-bd56-4922-84e8-c2668de88ded.
- The newly registered validation exposed missing post-boot NTFS target
  bind and missing local Cargo registry cache. The storage guard refused
  the invalid mount (75) and offline check refused missing adler2 (101).
  Restored only the existing documented bind after checking UUID
  26D298A8D2987DAD, NTFS3, filesystem root and exclusive build lock.
  Re-fetched existing locked Linux target dependencies (14 MiB archives,
  84 MiB unpacked), Cargo.toml and Cargo.lock byte-identical before/after.
  No dependency change, package installation, new service, boot mount or
  guard relaxation. Guarded agent-check veyl then passed both checks
  (BridgeDev durable job d91ddbbb5fe8424f, exit 0). On-demand mount restore
  after reboot and locked fetch after intentional cache removal remain
  deliberate preflight operations, not persistent background work.
- Exact installed 1.2.0 ELF 3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3
  passed 4 core reliability, 1 transport lifecycle and 2 diagnostic
  backpressure tests (including actual interrupted OAuth reply, expired
  request receipt, bounded stalled-body handling, concurrent discovery
  and blocked/failing trace writer). Separate skill grant/revoke test
  passed: eight fresh Python cases total, no skips or failures.
  BridgeDev test job 956c640d-7ce4-48ae-805b-d4b49cb51432.
- Both historical uncertain receipts record cancel_requested, no exit
  result, empty stdout/stderr and uncertain job_start/job_cancel audit
  outcomes. Their prior-boot process identities cannot refer to any live
  process now; both leases idle. Receipt hashes retained in
  uncertain-receipts.json. No replay, deletion, cancellation or forced
  terminal-state rewrite: loss of the original outcome cannot be repaired
  retrospectively. If a current request loses its response, query the
  retained owner-scoped request_id before considering identical replay.
  A missing/expired receipt is not proof of nonexecution; inspect effects
  first. For a future reproducible transport failure, preserve the audit
  sequence and exact client error and use existing bounded, redacted
  opt-in lifecycle diagnostics. A historical cloud connector failure
  remains unattributed; a successful regression is not proof of permanent
  absence. No new trace configuration or service restart needed.

No Veyl implementation, dependency, policy, credentials, service
configuration, Windows worktree or published release changed. Local 1.2.0
remains active PID 6771, zero unexpected restarts; audit validated.
