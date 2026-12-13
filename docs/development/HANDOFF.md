## 2026-12-13 Veyl 1.5.1 goal retention

Use `veyl goal cleanup` without creating a tracking goal. See docs/GOALS.md
for archive layout and rollback. Keep the whole private goals directory with
its matching job state. Reproduce the focused tests with MCP_GATEWAY_BIN set
to the absolute test-hooks binary and VEYL_GOAL_CRASH_TEST=1 when running
`python3 -B tests/goal_retention.py`. The first review reproduced three issues.
The corrected path reconciles published receipt pins, keeps prior revisions
across interrupted archival and rejects full admission before publication intent.
Pause and cancellation also survive an unrelated conflicting archive. The
ordinary job eviction fixture separates jobs by creation second to avoid
random ID tie breaks. Its original eviction assertion is unchanged.
Keep independent release evidence and production receipts outside the repository.

## 2026-12-13 Veyl 1.5.0 qualification

The operator approved the exact 1.5.0 binary and companion after qualification.
AGY independently accepted functional and crash coverage subject to operator
approval and performance gates. Both benchmark protocols and allocator gates passed.
RC1's linked-review timeout remains unexplained after 160 successful independent
replays on 1.5.0. Keep the original failure evidence. Use the ZIP instructions in
browser-extension/README.md for manual setup.

## CoS 2.1.59 Pass 3 candidate (2026-12-13)

The paired dashboard serves chronological JSON pages at
`GET /api/dashboard/goal-session/events?goal_id=<id>`. Set
`Accept: text/event-stream` or use the `/events/stream` suffix for SSE.
The paired session and its CSRF header are required. The owner-only Standard
OAuth route is `GET /api/oauth/goals/<id>/events` with the access bearer.
The prior `GET /mcp` goal-state SSE keeps its goal-revision cursor and payload.

The event cursor is a goal-local decimal sequence. Optional `after`,
`limit` and comma-separated `kinds` filter replay. SSE accepts
`Last-Event-ID` over the query cursor. The journal retains 64 recent rows
per goal and marks a gap after retention. It records creation, checkpoints,
explicit visible-turn captures and granted, signed MCP calls with outcome
status and a call sequence. Tool arguments and outputs stay outside the
journal. Visible text is redacted on projection and is read from the retained
transcript so clearing or expiring a capture removes its text from replay.
Existing retained creation and checkpoint metadata seed an older goal's
first event page. Earlier captured text remains in the transcript endpoint.

For generated `save_image`, attach the bundled native host and companion
to the same enrolled ChatGPT conversation. The signing bridge supplies
the SHA-256 of the provider conversation UUID in the existing conversation
claim. The owner and workspace must match the enrollment and current policy.
The visible tab resolves `nth` in chat order and locally fetches PNG, JPEG
or WebP bytes from the original image source. The bridge accepts up to 8 MiB
per original and 4 megapixels per decoded image. Missing extensions infer
`.png`, `.jpg` or `.webp`. Supplied extensions must match. The audited,
checkpointed file publication uses no-replace for originals. The legacy
`data` and `source_path` contracts retain the 512 KiB static PNG limit
and explicit overwrite semantics.

The unified OAuth issuer requires `oauth.workspace_edit` and an explicit
enabled Standard provider client whose ID matches `oauth.local_client` and
whose root matches the OAuth workspace. The client must have trusted provider
keys, automatic project checkpoints, and ReadFile, WriteFile, CosUsage,
ProjectCheckpoint and CosSaveImage grants. The exact configured image grant
participates in the durable issuer binding. The granted OAuth family gets
`save_image` with its own signed transport and goal ownership checks. The
checkpoint and usage permissions serve internal capture and accounting.

## Isolated CoS 2.1.59 development checkpoint (2026-12-10)

See [exact checkpoint and limitations](../../AUTONOMY_CODEX_CHECKPOINT.md).
The signed-in isolated Brave profile verified three visible model choices
and the native paused GPT-6.2 / high pin. OAuth worker admission and local
pre-dispatch cancellation passed isolated MCP and dashboard checks. The
capability matrix and independent release gates remain open.

---

# Veyl 1.4.4 — production activation, 2026-12-09

Release: https://github.com/kmanisk/veyl/releases/tag/v1.4.4
Commit: 8d1f137d65d7e04967e325cadfe348cc74bfaaed
Release Binary SHA-256: 7656b38ca0b52d6cd6dcc546843b56ba63023a74e17335bb5349ff776c09167e
Hooks Binary SHA-256: ce61db8c14d1a076a4b08c0e60f85c3f439651a8bd3d277ce7074ea754bc6d71
Tarball `veyl-1.4.4-linux-x86_64.tar.gz` SHA-256: eaa32c3a40272cc561e6dc26282114e2427c5d63640a62e96b7ef6a09acde974
GitHub publication: 2026-12-09T08:51:06Z. All four release assets verified.

Production (`veyl.service`, PID `370689`, `NRestarts=0`) runs exact `1.4.4` (`7656b38ca...`)
with session capacity `4096`, single earliest-deadline expiry timer, 1s worker queue
timeout (`64` workers), post-wait session ownership/liveness checks, and fixed-label
`MCP_UNAVAILABLE reason=...` diagnostics. All prior `1.4.3` grants (`2` OAuth families,
`3` registrations, `191` idle job leases, `audit_retain_history=false`) and audit chain
(`sequence 100288`, `35,690,078` bytes) were preserved. Live `256`-session concurrent MCP
and public managed Funnel (`https://veyl.tail646579.ts.net`) checks passed.

Remaining limitations: external ChatGPT end-to-end tool execution after upgrade awaits
next inbound connector traffic; sustained production observation, physical suspend/resume,
external IPv6, and `crates.io` publication remain open/deferred.
Rollback: `~/.local/share/veyl-development/candidates/session-capacity-20261209/evidence/v1.4.4-final/local-rollback`.

---

# Veyl 1.4.3 — production activation, 2026-12-09

Release: https://github.com/kmanisk/veyl/releases/tag/v1.4.3
Commit: 40e5486ffe911cf069c4584c1447e97a3ffdb8b3
Binary SHA-256: 09d9ee333293628f131239baf573bc3f6f90d78febb891e7e810b5e87cd8e5e0
GitHub publication: 2026-12-09T06:57:37Z. All four asset digests/sizes verified.
User authorized exact candidate promotion conditional on independent checks.

AGY reported 242 Rust tests, Clippy, and targeted integration regressions PASS.
BridgeDev independently verified the clean 480-file source seal, three artifact
hashes, archive binary, absence of test hooks from release, all 38 locked pins,
and 9/9 selected connectivity regressions (7 hooks, 2 release).
Historical locked matrix remains 18/34 green; the same 16 suites fail as
1.4.2, no newly failing suites. No independent full build or full matrix rerun.
Simulated >4.2h soak passed; not a real multi-hour wall-clock production soak.
Physical sleep and external IPv6 remain unverified. Dedicated tmpfs Funnel
fixture was skipped; historical failure baselines remain documented.

BridgeDev Node.js runtime recovered from the libsimdjson ABI mismatch by
AGY's prior replacement with extra/nodejs 26.14.0-2, linked to libsimdjson.so.39.
BridgeDev root command path independently verified; no further host package
changes or BridgeDev policy changes made during deployment.

Activation receipt controller job aefd0c92-62dc-457a-b19f-8c4810c1bb2d:
189 idle job leases; PID 221321 -> 285939; NRestarts=0. All four installed
and running executable hashes match. Two OAuth families and three registrations
preserved. audit_retain_history=false and existing unit/aliases preserved.
Old audit prefix verified at sequence 100284, 35688780 bytes, 9 segments.
Authenticated ChatGPT system_info YOLO persistent PASS; native command canary
4dec48389c53bb2a99a89f1efe365c54 exit 0. Audit sequence and bytes unchanged
by ordinary canary. Actual public Funnel trusted-origin preflight 204,
untrusted-origin preflight 403. Local and GitHub deployment verified.

AGY independent post-deployment verification PASS: confirmed all four local/running
binaries (`09d9ee33...`, PID 285939, `NRestarts=0`), `main`/`origin/main`/`v1.4.3`
at `40e5486`, all four downloaded GitHub v1.4.3 assets, live Funnel endpoints
(`200`/`204`/`401`/`403`), concurrent Veyl MCP (`system_info`, `exec_command`,
`node-utils__sha256_text`), 3-agent concurrent BridgeDev execution, post-deploy
`oauth_production_failures_repro.py` (`6/6`) + `oauth_connectivity_recovery.py`
(`1/1`) against `/home/onyx/.local/bin/veyl`, and verified audit chain (`100284`).

Remaining limitation: individual ChatGPT sessions/refresh behavior and
long-term live connectivity cannot yet be declared permanently fixed.
No guarantees of external platform uptime or replay bypass. Crates.io deferred.
Rollback: candidate evidence/local-rollback and activation-before.anchor.
Evidence: ~/.local/share/veyl-development/candidates/mcp-connectivity-recovery-v2-20261209/evidence/

---

# Veyl 1.4.2 — activated and published, 2026-12-09

Result: PASS for local deployment, live verification, and GitHub release. Exact
release commit `43b48404cc008b6ac5463af57808c32d51431f8b` (`tag v1.4.2`).
Release https://github.com/kmanisk/veyl/releases/tag/v1.4.2, published
2026-12-09T05:35:15Z. All four uploaded asset digests/sizes checked; `v1.4.2`
tag and `main` branch pushed to GitHub.
Binary SHA-256 `31db7d852d15551f1f5a0f1d9550ec98989976a97efae0122ab3bc264bb372fc`
(`18,330,224` bytes); tarball `veyl-1.4.2-linux-x86_64.tar.gz` SHA-256
`255b46694ce2aa4167f584fd3a3c8c071c45317da5cb557aa1edaa93e5105442`
(`6,757,621` bytes); `SHA256SUMS` SHA-256
`aa4af7665fcb32438bf3a701bc0c8939df13d23e095f32a4d2fff75dc466a52c`; 479-file
source manifest (`evidence/SOURCE_SHA256SUMS`) SHA-256
`39c2a07fbeb8c0f2dc417c92a924cbfba365dfb446b49f2a8055980528ae6483`.
Full evidence `/home/onyx/.local/share/veyl-development/candidates/mcp-connectivity-recovery-20261209/evidence`.
Crates.io publication remains deferred per operator instruction.

Root fixes deployed in `1.4.2`: unredeemed OAuth refresh idempotency (15s
bounded cache cleared on redemption, rotation, revocation, or mode switch),
worker-dispatch grant-family liveness/expiry re-validation across concurrent
refreshes, `CLOCK_BOOTTIME` suspend-interval reconciliation in durable OAuth
clock checks (keeping unbacked wall jumps/rollbacks fail-closed), `DELETE /mcp`
(`204`), expired/same-owner `Mcp-Session-Id` replacement on `POST /mcp`
`initialize` (`403` retained for foreign owners), `application/json; charset=utf-8`
tolerance, multi-hop IPv4/IPv6 Funnel `X-Forwarded-For` validation (host lacks
IPv6; Funnel traffic routes over IPv4 relays cleanly), bounded `250ms` policy
lock retry, and `64` worker/connection concurrency limits. Existing OAuth grants
(`2` active ChatGPT YOLO families, `3` registry entries), permissions,
`clients.json` (`audit_retain_history=false`), systemd units, and aliases
preserved untouched.

Qualification: warning-denied Clippy (`0` warnings, default + `test-hooks`),
`242/242` Rust unit/integration tests, locked two-mode V7 replay (`8/8`),
`oauth_connectivity_recovery.py` (`3/3` hooks, `1/1` release), 39 Python,
systemd, and `1.4.1 -> 1.4.2` updater suites (`0` failures), independent
security review with Medium + Low fix re-verified, and continuous `1,823.75s`
(30.4 min) wall-clock multi-agent soak (`4,089` MCP calls, `6` refreshes with
concurrent races, live 15m access expiry, live 30m idle session expiry +
stale-sid reconnect, CLI contention, `0` errors).

Local activation receipt: old PID `66518` -> `221321`, `NRestarts=0`, `188`
idle job leases verified before swap, `veyl 1.4.2`, installed ELF hashes match
`31db7d85...` (`~/.local/bin/veyl`, `~/.cargo/bin/veyl`,
`/usr/local/libexec/veyl-host-approval`, `/proc/221321/exe`). Audit verified
against pre-activation anchor at sequence `100280`, `35,687,482` bytes, `9`
segments, hash `5d398324e5c688e6e2faa378e5f8936baf04103f3360994e08a03600bcd03bd7`.
Live checks passed: IPv4 Funnel metadata (`/.well-known/oauth-authorization-server`,
`/.well-known/oauth-protected-resource`, `/.well-known/oauth-protected-resource/mcp`)
HTTP `200`, anonymous & static-token Funnel `/mcp` `401`, authenticated localhost
YOLO stale-session `initialize` (`200`), `system_info` (`200`), native supervised
job `75089f7fa1a71caa701526ed0629f971` (`completed`, exit `0`), `DELETE /mcp`
(`204`), post-delete `404`, re-`initialize` (`200`), and post-deploy
`oauth_connectivity_recovery.py` OAuth refresh recovery check (`1/1` against
`/home/onyx/.local/bin/veyl`). Rollback backups of `1.4.1` and `clients.json`
are retained in `/home/onyx/.local/share/veyl-development/candidates/mcp-connectivity-recovery-20261209/evidence/local-rollback`.
Limitations: host has no external IPv6 route; live production ChatGPT refresh
with its held refresh token and real physical S3 sleep cycles remain subject
to normal usage observation; long-lived MCP client processes initialized
against `1.4.1` require session re-initialization after gateway restart.

---

# Veyl 1.4.1 — activated and published, 2026-12-09

Result: PASS for local deployment and GitHub release. Exact commit e4cde01d66a7fca4bcbe0ba5319db3d43d61c1f7.
Release https://github.com/kmanisk/veyl/releases/tag/v1.4.1, published
2026-12-09T03:27:25Z. All four uploaded asset digests/sizes checked;
remote main and v1.4.1 tag equal the commit.
Binary SHA-256 f152a9e365f3d8fb51c29e686ebfb80e97fb07dd6a89e5344c560b9f38bae29b.
478-file source manifest SHA-256 34cee4b46546f0aebd1db6dd3287cd7575c015ebc31796a456900ba3e381536e.
Full evidence /home/onyx/.local/share/veyl-development/candidates/session-audit-default-20261209/evidence/v141.

Session-only ordinary MCP activity is now default and explicitly selected in
local clients.json (audit_retain_history=false). Existing grants, service
unit, aliases and historical audit records preserved. Security/admin
transitions, signed job receipts/output, TimeShift and diagnostic logs
remain durable; unresolved staged files keep bounded recovery proofs only.
Protocol idle timeout 30 minutes; no DELETE support change. No historical
record deletion requested/performed. Crates.io deferred as previously
requested. Version chosen as next patch release; added recovery retirement
for absent exact stages before promotion.

Qualification: final exact-source Rust 239/239, warning-denied Clippy
PASS. Versioned release suite 69/69 across 17 targeted suites (initial
dynamic_jobs 5/6 because monitor path used wrong argv0; rerun 6/6 using
alias, process mxfk8qyr-p8om3x). Includes 11/11 pinned historical chain
compatibility cases under opt-in, not unmodified 13/13 default-mode pass.
Hooks: global authorization 35/35, stage recovery 3/3, historical mutation
8/8. Unchanged V7 locked permission suite 8/8 (corrected initial fixture
path typo), no skips. AGY static review PASS and incremental review PASS,
not independent execution. Previous 327-case entire matrix not rerun;
targeted qualification scope disclosed. No new dependencies or services.

Local activation receipt: BridgeDev job 9c9f9a05-af83-468c-b98d-a2b322f0acd9,
exit 0, 188 idle job leases, old PID 1060 -> 66518, NRestarts=0.
Installed binaries and running executable match release 4/4. Two prior OAuth
families preserved at stopped transaction, all three public relay metadata
HTTP 200, local listeners 7331/7332. Actual authenticated system_info:
YOLO persistent connection; native job 9bf51e6b09891b8f053c6579c628fdc5
exit 0. Audit verified before and after authenticated canary at identical
sequence 100276, bytes 35686184, 9 segments, chain hash
7c221834ef832abfca0b8a9f11e5f0c48af37c44979c5a7c47aa719f7eac0784.
Original chain anchor preserved. Rollback binary/config backups remain in
/home/onyx/.local/share/veyl-development/candidates/session-audit-default-20261209/evidence/v141/local-rollback; never restore stale OAuth state or truncate audit.
Do not downgrade with unresolved v3 recovery proofs. Existing unrelated
local documentation modifications preserved.

---

# Gateway Milestone 1 — Working Handoff

## Veyl 1.4.0 — retained audit history deployed (2026-12-08)

Release commit `5ee23e5d21c76d9987ff16f971437eb100f0c701`, GitHub
stable v1.4.0 published with four verified asset digests. Local binary
transaction and separate stopped retention opt-in succeeded; all four
installed/running executable hashes match
`9cc3dbe787cfa5abea61f954aca85a9b259c479b6b604d02520e447c43955ebf`.
Only audit_retain_history=true added to policy; previous 256 MiB
setting retained, two OAuth families and registry preserved, 188
job leases idle before activation. Original audit anchor and pre-upgrade
anchor verified. PID 56496 active, NRestarts=0; public metadata 200
and anonymous MCP 401; all three public IPv4 relays returned 200.
Transient post-restart connector errors recovered without further
service changes. Authenticated YOLO and supervised execution job
`19caa1c59d0104906d6af4651f23835c` passed, audit sequence 97224 verified.
Four protected v1.3.4 rollback binaries and old policy retained.
Exact 1.4.0 qualification: 474 Rust, 327 integration (69 suites),
13 locked audit tests, both Clippy profiles, 15 pins, representative
896291-record 270 MiB chain, migration, low-space denial and packaged
retention tests passed. AGY static review, not separate full test replay.
No new dependency scan or forced power loss. Retained-history mode removes
the fixed lifetime byte quota, but requires real free disk/inodes and
retains a 4096-segment ceiling. No deletion, off-disk archival or watcher.
Crates.io explicitly deferred; matching crate retained. Linux maintenance.
Artifacts and receipts: `~/.local/share/veyl-development/artifacts/5ee23e5d21c76d9987ff16f971437eb100f0c701/`.
Full evidence and protected rollback: `~/.local/share/veyl-development/candidates/audit-retained-history-20261208/evidence/v140/`.
Operator requested normal poweroff after successful checks.

## Veyl MCP audit capacity incident — resolved (2026-12-08)

On 2026-12-08, authenticated MCP failed with the service and Funnel
still listening. All three public IPv4 relays returned OAuth metadata 200
and anonymous MCP 401. Audit sequence 94222 occupied 33,554,128 of
33,554,432 bytes (304 free); its final admission intent could not be
completed. Veyl correctly failed closed. Host IPv6 connectivity also
failed independently, but was not the established MCP outage cause.

An initial capacity-only config edit followed by restart exposed a second
defect: storage settings participate in the durable OAuth policy binding.
Startup rejected that changed binding. Restored the original policy
byte-for-byte. Built an isolated, one-shot stopped-state recovery utility
that verifies the exact old policy digest and uses the existing audited
OAuth policy-rebind transaction while preserving grant families.
The disposable fixture exhausted a 32 KiB ledger, rejected live edits,
wrong digest and non-increasing capacity, grew the ledger, and restarted
the original released binary; both access and refresh paths and the
prior audit anchor passed (BridgeDev process mxet8kcu-ipoeay, exit 0).
Initial fixture failure was a missing optional key in its assertion,
not a runtime failure; corrected fixture passed.

Production capacity increased to the supported finite 256 MiB maximum
through the audited transaction; only max_audit_dir_bytes changed.
Both OAuth registrations/families, access/refresh hashes, scopes and
modes matched before restarting. Original audit anchor 94222 and new
records through 94277 verified; 188 prior job leases checked idle,
both historical uncertain receipts retained. PID reuse from an older
boot was verified as an unrelated kernel worker and left untouched.
The original v1.3.4 release remains installed (all four hashes match
daccd1d06c804a33f807dfe678f3c78aee2fbcfdf7d1bab5399159566408b1a2);
PID 35498 active, NRestarts=0. Actual ChatGPT system_info and supervised
exec job f49ea8f30b7c36edee0a124a74230720 succeeded, public metadata 200
and anonymous MCP 401. No credentials or audit history reset, no
permission grants changed, no production binary replacement or release.

Recovery evidence and private pre-change backups:
`~/.local/share/veyl-development/candidates/audit-capacity-recovery-20261208.tzuhafge/`.
Utility digest f7cfb17e2de42518b2b9aad773c45147c1b6c917dcdc7e1a710d0f1216790f33;
guarded build mxet4m5u-hvmyd3 exit 0. Utility source remains isolated;
not a fully qualified production release. Temporary existing build cache
bind restored; no permanent service added. Audit capacity remains finite:
monitor audit status against the configured limit, plan an explicitly
reviewed anchored archival/continuation design before reaching 75%
(192 MiB), and never truncate or delete the live ledger to clear the cap.
No new independent AGY review or full release qualification claimed.

## Veyl 1.3.4 — Linux maintenance release (2026-12-08)

Qualified release source/tag: `6c969fb86ca40e21d90cd1dd2640c126e5592dff`.
Version-only increment after accepted maintenance commit `bcc3cd6`; no
Rust implementation or dependency changes. Both guarded release builds,
235 + 235 Rust tests, both warning-denied Clippy profiles, and 327
integration cases across 69 suites passed with zero skips; all 15 locked
M8 pins and 475 source-file hashes verified. Fresh maintenance regression
50/50 and packaged activity 4/4 passed. Previous AGY review covered the
maintenance changes; no new independent AGY execution or dependency scan.

Transactionally installed v1.3.4 to both user binaries and the root
helper. Active PID 41374, NRestarts=0 after the intentional upgrade
restart; all four executable hashes match
`daccd1d06c804a33f807dfe678f3c78aee2fbcfdf7d1bab5399159566408b1a2`.
Existing unit, aliases, policy, jobs and OAuth preserved; 188 job leases
checked idle, public OAuth metadata HTTP 200 and anonymous MCP HTTP 401,
live authenticated MCP and audit sequence 88173 verified. BridgeDev
verified all four v1.3.3 rollback copies (protected directory retained).

GitHub release v1.3.4 and crates.io veyl 1.3.4 published and verified by
fresh byte-identical downloads. Crate SHA-256
`80e91413f09b3149d1117dd9f08306122a52d597c5a48b32c868c1907f56fee7`.
Evidence: `~/.local/share/veyl-development/artifacts/6c969fb86ca40e21d90cd1dd2640c126e5592dff/`;
full logs and root-protected rollback at
`~/.local/share/veyl-development/candidates/linux-maintenance-release-1.3.4/evidence/`.
BridgeDev deployment transaction e5b5012b-f880-4d4b-90b1-7fda949e01ed.
The documented temporary NTFS target bind was restored, not made
persistent. Linux remains in maintenance; Windows and Termux unchanged.

## Linux maintenance closure (2026-12-08)

Operator requested a stricter Linux hardening gate before maintenance mode.
Base main `c8849ba4a0334e93827d279cf71cdd235136a182`, exact deployed
v1.3.3 executable SHA-256
`8d8e5455ca552270da5ae9ec0d5375326744166ea10d1a51046f7a6bab69fbef`.
Physical reboot at 12:18:58 IST, automatic service startup 12:19:05,
PID 1103 with zero restarts; authenticated MCP job
`633fab9d4b0ef47a0c637f7120c42f5e` completed. No reauthorization.

Corrected only local, non-locked test fixtures. Activity test now asserts
disconnect cancellation, a successful nine-second wait and a matching
running durable receipt; separate real audit contention verifies an
ordinary tracked HTTP 408, activity cleanup and preservation of the job.
Build guard tests add missing/wrong bind, wrong UUID/root, mismatched
directory identity and runtime mount-identity change negative controls.
No product Rust code or Cargo changes; no rebuild needed. Fresh
BridgeDev results: activity 4/4 and request deadline 6/6
(`mxed44l9-hc9e90`); managed skills 4/4, remote dashboard 1/1,
TUI 1/1, exact release Tailnet 3/3 and hooks crash/migration 2/2
(`mxed88rj-pbjhl3`); guard 8/8 (`mxeda0jm-u5zzwz`), 29 cases
total, all 15 M8 pins intact. The first managed-skill invocation
`mxed7fq5-i1lkc0` used -v as the binary argument; corrected invocation
passed. No production test processes were killed or restarted.

Live MCP validates all 14 catalog skills and reads the original
`~/.agents/skills/rust-engineering/references/domain-routing.md` and
`~/.agents/skills/rewrite-rs-skills/skills/workflow/rust-testing/SKILL.md`
via existing native YOLO file access. Nested collections intentionally
are not auto-enrolled; review and digest-pin managed resources when
operator enrollment is desired. No new skills/grants activated.
Temporary NTFS build-cache bind remains intentionally absent after boot;
production does not depend on it. Restore on demand using
SYSTEM-REPRODUCIBILITY.md before building; no new boot dependency.

Follow-up hardening review: isolated each of the eight physical/logical
mount metadata predicates from directory identity; added a valid synthetic
admission control (mocked supervisor, no actual Cargo or mount operation).
The real mismatched-directory and simulated runtime identity controls remain.
Veyl native unprivileged jobs repeated activity 4/4
(`f911b7f3e9e7df020745e94e08c651a6`) and strengthened guard 8/8
(`4c4d50ca69ed3f80326a786637a4820b`). All ten single-predicate deletions
in disposable copies of the guard produced assertion failures
(`249cfc9365706023ee4c12488fb80cc8`); the original guard was unchanged.
Trusted M8 verifier returned 15/15 (`99e05a6139af4c4191c02765cd8eb126`).
No full release requalification or actual mount mutation performed.
Two corrected invocation errors (activity positional argument and M8
integer return value) are retained in job receipts
`0c6a2c628ee0a4317cac358879079764` and
`18d1c7ed1d84c970ffa2fe85489a2bbd`.
Live service remains PID 1103, zero restarts, exact release digest.
Final qualification (2026-12-08): AGY supplied-code review PASS and
follow-up PASS; its version-type finding was reproduced and corrected in
the development-only guard. Veyl and BridgeDev separately passed the
final activity (4/4), guard (9/9), guard mutations (11/11), locked V7
(8/8) and M8 (29/29), with zero skips and 15 intact M8 pins. BridgeDev
verified all four protected rollback binary copies, the original
475-file release seal, installed/running executable identity and live
audit chain through sequence 85641. BridgeDev execution receipts:
activity mxeeww0j-8tzqig, locked mxeexru8-wgjfgu, guard
6cbc5d46-13fe-44c3-92fa-9847bb09860b, mutations
96a07b08-fc58-40c9-b734-5c6645f37a1b.
Evidence: `../evidence/bridgedev-locked-Ge2QQzn3/` and
`../evidence/final-maintenance-locked-review/`. The prior full
exact-release qualification (470 Rust cases, 327 integration cases
across 69 suites and both Clippy profiles) is retained, not rerun.
AGY reviewed supplied code, not fresh independent executions; real
mount changes, forced power loss and a new dependency scan were not
performed. No runtime source/dependency changes or version bump.

Operator conditionally authorized final closure and deployment after
passing checks. Linux maintenance phase approved on this verified
v1.3.3 baseline; subsequent changes require normal isolated regression
and operator acceptance. No new binary installation or restart needed:
published executable already active. Windows development remains separate.


## Veyl v1.3.3 managed Tailnet boot recovery (2026-12-08)

The regression uses a Tailscale-format profile registry and exercises
gateway and daemon termination, a stale socket, delayed LocalAPI
readiness, retained OAuth access and refresh replay rejection. It also
checks foreign routes, malformed or ambiguous profiles, the managed
identity lease and systemd error priority. See [Tailscale recovery](../TAILSCALE.md#recovery-after-an-unclean-shutdown-of-a-managed-node).

Preserve the private incident backup and historical v1.3.2 rollback
copies. A local rollback uses the retained executable copies for the
user, Cargo and privileged helper paths and leaves the policy and managed
identity in place. A rollback to v1.3.2 also restores its unclean-shutdown
limitation. Avoid rebooting just to verify the release. Use the disposable
recovery matrix and read the deployed service journal.

Veyl v1.3.3 is deployed and published from
`7f52d31853897c8384cc361e480f3065b2e6ea77`. The running and installed
executable SHA-256 is
`8d8e5455ca552270da5ae9ec0d5375326744166ea10d1a51046f7a6bab69fbef`.
The crate SHA-256 is
`9c0e17e1b59f063125f5ffeaa5c56c720296cd1ccc98f4cb19168de2c92dd046`.
The 475-entry source manifest SHA-256 is
`7124ea0c59f241e225dabeff13cd6bdcc84260a571da93f7365d450d0e9f7273`.
AGY accepted the exact release. See [status and qualification counts](STATUS.md#veyl-v133-managed-tailnet-boot-recovery-2026-12-08).

The existing ChatGPT connection needed no repair or tool refresh. It
refreshed its token and returned the terminal receipt for job
`0863bf59dd64e3e49496316fd7da2d3a`. The separate host Funnel and
BridgeDev retained their runtime identity and configuration.

The transaction, verified artifact downloads, audit, rollback hashes
and `ROLLBACK.md` are under
`~/.local/share/veyl-development/artifacts/7f52d31853897c8384cc361e480f3065b2e6ea77/`.
For a supervised rollback with quiescent jobs, run the retained
`local_transaction.py --restore` with local root authorization and
verify service readiness, the audit chain and existing authenticated MCP
access. The previous v1.3.2 copies are in that directory's
`local-rollback/`.

## Historical v1.3.2 release verification (2026-12-08)

At this checkpoint, production ran v1.3.2
from release commit `01b090e9284388e493db59b7e21fd3825f5d3797` and the
published tag `v1.3.2`. The running process, both user executables and root
approval helper match release SHA-256
`9440de89d77f7742f235da81686885b187cd18c96881957d6c2db7ecfe8e547c`.
At final independent verification PID 439199 was active, NRestarts=0;
authenticated MCP and upstream calls, audit verification, public OAuth
metadata HTTP 200 and anonymous MCP HTTP 401 passed. GitHub release and
crates.io index verified. No plugin refresh required.

Final AGY acceptance: 466 Rust tests plus 286 Python/locked cases (752/752),
both warning-denied Clippy profiles, 15 M8 pins, and four updater rehearsal
controls. BridgeDev independently repeated 17/17 final-artifact cases
(deadline, recovery, adversarial recovery, locked V7); rollback copies
verified against the previous v1.3.1 release hash. Release goal
`aace04a4b14cbec965098f53f7877fab` locally verified completed at revision 6.
A different OAuth authorization family cannot directly read it by design.
Normal refresh/restart preserves same-family goals; use reviewed local
`veyl goal handoff recover` when new-family context recovery is necessary.
Do not migrate ownership or replay jobs merely to recover historical context.

Post-release test/documentation maintenance: updated
`tests/persistent_mode_switch.py` to assert the exact mode-dependent command
schemas while preserving full catalog checks, and
`tests/extension_compatibility.py` / `tests/native_downgrade.py` to use the
retained, hash-pinned v1.2.0 executable rather than the live installed
binary. Override path with `VEYL_V120_BASELINE_BIN`; original SHA-256
`3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3`
remains mandatory. All 13 corrected cases passed against exact v1.3.2;
these are post-release regression results, not changes to historical
acceptance counts or locked harnesses. No Rust, dependency, release tag,
published binary or production service changes.

Evidence: `~/.local/share/veyl-development/artifacts/release-1.3.2/`
(AGY_FINAL_RELEASE_QUALIFICATION.json, DEPLOYED.json and
BRIDGEDEV_MAINTENANCE_VERIFICATION.json). Rollback remains in
`local-rollback/` with the separately retained root helper backup.
External client reauthorization triggers and network failures remain
unattributed; the bounded local command deadline fix does not guarantee
all remote requests will succeed. Keep BridgeDev available as a fallback
pending independently verified full parity. Windows development is a
separate milestone/worktree.

The sections below are historical checkpoints, not current production state.

## Historical: Veyl v1.3.2 — final qualification & release preparation

Canonical `~/Projects/veyl` `main` reconciled through `ccb4059` (Extension Manager
+ SSRF + bounded deadline diagnostics `v1.3.1`), `8f6f6f6` (`veyl goal handoff recover`),
and `a87a7ca` (OAuth dispatch deadline `oauth-deadline-20261208`). Version bumped
to `1.3.2` in `Cargo.toml`/`Cargo.lock`, hardened `Tool::RunCommand` short arm
to require valid `profile` or `argv` without `command`, and updated `docs/GOALS.md`.
Production remains `v1.3.1` (`2afbd3ea...`, PID `310222`) until final `v1.3.2`
build requalification, upgrade rehearsal, and transactional deployment succeed.

## OAuth dispatch deadline — exact release focused PASS

BridgeDev tested release SHA256
e72b7c084477eeed25de83e9fb0028ca608dfa4eaf472f91adf542d74e4054e8
against the 373-entry seal. Release Rust 233/233, warning-denied Clippy
passed. Seven real contention/control tests passed (mxdms91b-p4qo56,
exit 0): native run_command 200/6.537s, exec_command 200/6.549s,
task_run 200/6.553s, job_wait 200/7.355s, Standard named run_command
200/5.540s. Original five-second noncommand timeout preserved; ten-second
native response cap enforced before 10.35s lock release; receipt recovery
and single execution verified; OAuth wait cap unchanged. Separate
BridgeDev repeat (mxdmxnnk-jegkir, exit 0) passed nine integration cases:
goal recovery, AGY adversarial recovery, OAuth jobs, OAuth commands, and
diagnostic backpressure. Hooks Clippy passed; final hooks matrix and
34-suite BridgeDev qualification process mxdmwf8r-2q3qvz still pending.
Evidence: ../evidence/BRIDGEDEV_FOCUSED_PASS.json.
No claim of overall production readiness until remaining tests and
independent review of changed artifacts are complete. Production remains
v1.3.1 PID 310222, unchanged. No version bump, restart or Git/publishing.


## OAuth dispatch response deadline — isolated candidate

Baseline is the accepted 372-entry OAuth goal recovery candidate (AGY and
BridgeDev PASS), copied without modifying its source or artifacts. BridgeDev
process mxdmmg35-op9kjn reproduced native run_command HTTP 408 under a real
5.35s fixture audit-lock contention window, after authenticated admission and
before worker dispatch. The original command completed once with its durable
receipt; no replay. Non-command five-second deadline and two-second OAuth
wait limits passed.

Combined candidate changes only src/http/mod.rs, src/jobs/mod.rs,
src/jobs/api.rs and new tests/oauth_dispatch_deadline.py. After successful
admission and session binding, the existing granted command response budget
is extended by three seconds of dispatch slack plus its existing bounded
synchronous wait. Native exec/run and task wait=2: ten seconds total;
named run_command: twelve seconds (existing short-response wait=4);
job_start: eight seconds; explicit job_wait=0..2: eight to ten seconds.
These are added caps for the affected legacy command route, not changes to
existing upstream/CoS response policies, command runtime, credential
lifetime, permissions, worker capacity, or audit requirements. Unauthenticated,
unbound, incomplete-body and ordinary request deadlines remain unchanged.
The worker re-admits and rechecks grants. Timeout does not prove nonexecution.

Source seal: 373 entries, SHA256
859a6b2b341dd20b7db5dc19932e85d2735ffc2031cdcb7444c7ce2c0c3ac0fc.
Compile check and release Clippy passed. Serial guarded release/hooks build
job f934e40b759903a61bfa088efe9c01ed; BridgeDev focused process
mxdms91b-p4qo56 waits for exact sealed release and runs contention controls.
Baseline evidence ../evidence/BASELINE_REPRODUCTION.json. Qualification
remains pending until positive, bounded/negative and locked regressions pass.
Original historical tool-schema mismatch is preexisting; legacy 0.8.1
fixture dependency remains unresolved. Original external reauthorization
trigger is not established. Production v1.3.1 unchanged; no version bump,
permissions change, restart, Git or publishing.


## OAuth continuity — exact v1.3.1 verification

Sanitized durable OAuth receipts show successful refresh at 22:50:37,
22:50:40 and 22:50:42 IST on December 7, 2026, followed by authorize
22:55:49, approve 22:55:57 and exchange 22:56:02 (all 200, same registered
client), before the v1.3.1 restart. A new authorization, not a failed
refresh or state loss on restart, explains the different family owner.
Why the client initiated a new authorization remains unknown.

The exact deployed release passed a disposable end-to-end regression:
same-family refresh and restart retain the original goal, checkpoint and
job receipt; fresh authorization under the same registered client cannot
read another family's goal or job, even with the same workspace; original
family retains access; local operator CLI recovery works; command executed
exactly once. Two initial fixture errors corrected (unsupported argument
and explicit native confirmation in the isolated fixture). No production
source or permissions changed. Preserve grant-family isolation. Do not
refresh/reconnect/reapprove a healthy connector unnecessarily. If a goal
or job becomes unavailable, check local operator state before retrying
any command. Use audited local goal get/update/checkpoint/complete for
bookkeeping; transferring context to a new OAuth family requires explicit
review and must not transfer grants, job control or review proof.
Evidence: ../evidence/oauth-continuity/QUALIFICATION.json and
continuity-probe-final.log. Original intermittent external OAuth 408
remains unattributed; no matching deadline entries in the sampled
post-deployment journal. Do not claim it is eliminated.


## v1.3.1 post-deployment goal bookkeeping recovered

Original HTTP 408 goal 5daff7cfb86d8074881eb57fd898fe1a remained intact at
revision 12 but was inaccessible through the new OAuth authorization family.
Documented family namespace separation, not missing data or a deployment failure.
Exact cause of the new authorization family issuance not established. Audited
local operator CLI update/checkpoint/complete verified revision 15 completed;
owner, workspace, jobs and previous checkpoints preserved. No permission or
source changes, restart or owner migration. See ../evidence/v1.3.1/GOAL_RECOVERY.json.


## HTTP 408 — v1.3.1 deployed and verified (Linux)

AGY b3 PASS, BridgeDev independent repeat 18/18. Version-only rebuild
(Cargo.toml/Cargo.lock), 371 source entries, manifest SHA256
c604075414d0f1925a0f3a84378db30d268b84b39d08694f284d8dbcccf07c86.
Both Clippy, Rust 233+233, integrations 76+95 (637 total, no skips/failures),
locked V7/M8 and 15 pins, isolated updater four controls passed. Final
artifact SHA256 2afbd3ea4e354b2d2988eccbe3f941059dae5106e56eab77f19bb8aa2abca9ed.
Operator conditionally approved local deployment. BridgeDev controller
7e3d0c06-32fc-45fa-99e3-fbc5636f6670 exited 0; 155 idle leases verified,
all three binaries replaced, existing configuration, aliases, native-sudo
override and both historical uncertain receipts preserved. PID 310222
active; zero automatic restarts. Exact running hash, audit, authenticated
MCP, 17 extension inventory entries, live SHA256 upstream call and public
401 verified. Rollback copies and root helper backup match v1.3.0.
Original intermittent external OAuth 408 remains unattributed; warning
diagnostics now deployed. No Git/publish or unrelated change.
Receipt: ../evidence/v1.3.1/DEPLOYED.json.


## HTTP 408 — AGY independent b3 requalification: PASS (awaiting operator v1.3.1 approval)

AGY independently requalified `b3` (`../evidence/http408-fix-b3/release/veyl`
`4314d5e7d0a5808bff8fee247032c2dfb52da29fc5403346abc4c8f403678c69`,
`../evidence/http408-fix-b3/hooks/veyl`
`a65e78f9399e6cfbbbaa45616c1e912f48a5428fe4929fa878b1cac2f8d0117b`, `371/371`
source entries `80edfd24d57656ccb3268d901898bcd4a6fbde2d31222b9c68c80a64418ad9da`).
Production `v1.3.0` (`6ddc0b10...`, PID `156750`), canonical repo, and locked
harnesses remain untouched. Full receipt in `../evidence/agy-acceptance/http408-b3/AGY_B3_QUALIFICATION.json` and `OWNER_HANDOFF.md`.

Summary:
- **Reproduced & verified resolved:** Full `4096B` stderr pipe deadlock (`6efa038f` froze in `anon_pipe_write.cold` vs `b3` `do_epoll_wait`, `96/96` clean queue saturation `503 Audit unavailable` within `0.002-1.018s` and recovery to `200`), mid-flight `EPIPE` (`6efa038f` panicked vs `b3` clean `HTTP 408` in `5.003s` then fail-closed `503`/`401`), and `Tool::JobWait` (`8s`/`10s`/`-5` fallback/`120->60s` clamp `60.002s`/concurrent cancel `1.179s`/session+client isolation/`35`-worker saturation/`60/60` stress).
- **OAuth & journald:** `OAUTH_WAIT_MAX=2` and OAuth `0..=2s` caps unchanged; `systemd-run --user` retained `<4>MCP_HTTP_DEADLINE` under host `MaxLevelStore=notice` (`canary_absent=true`). Original intermittent OAuth HTTP 408 remains unattributed.
- **Matrix & benchmark:** Both Clippy (`-D warnings`), Rust `233+233=466/466`, V7 `8/8`, M8 `29/29` (`15` pins before/after), Python `30/30` suites (`171/171` cases, `0` skips); isolated CPU 6 30-pair AB/BA benchmark (`-11,720` B, active RSS `13,290` vs `13,600` KiB, idle ticks `0.0`, throughput `3,398.0` vs `3,213.3` rps).

Ready for explicit operator promotion approval to `v1.3.1` (plugin refresh not required now).

## HTTP 408 — AGY blocker repair b3, local PASS

Independent BridgeDev negative controls reproduced the previous patch's full
stderr pipe hang, EPIPE dropped response, and JobWait(8) HTTP 408 at 5.002s.
Replaced HTTP/OAuth synchronous stderr paths with one bounded 64-record writer,
fallible writes and required actual delivery acknowledgement bounded to one
second. Unavailable required admission sink fails closed promptly (503), not
an event-loop hang. Optional diagnostics drop on backpressure. Static JobWait
shares the existing 10s default/60s clamp with its response budget; OAuth
two-second policy unchanged. Real 61s request returned running receipt after
60.012s. Host SyslogLevel=6, SyslogLevelPrefix=yes, MaxLevelStore=notice:
controlled info filtered, warning prefix retained. Deadline event now warning
priority with fixed route classification; original intermittent external OAuth
408 still unattributed. No host configuration change.

Final source 371 entries SHA256
80edfd24d57656ccb3268d901898bcd4a6fbde2d31222b9c68c80a64418ad9da.
Release 4314d5e7d0a5808bff8fee247032c2dfb52da29fc5403346abc4c8f403678c69;
hooks a65e78f9399e6cfbbbaa45616c1e912f48a5428fe4929fa878b1cac2f8d0117b.
Both Clippy, 233+233 Rust, 71 release +95 hooks integrations, one 60s
clamp =633 final test executions; no failures/skips. V7 8/M8 29 included,
15 harness pins. Evidence-only runner incorrectly assigned helper checksum
to reviewer script; authoritative pin reverified and last two tests passed.
Intermediate build superseded; no original artifacts/locked tests modified.
AGY original 3x20 stress replay adapted only client timeout 8s->15s to allow
10s job wait: zero HTTP408/socket timeout, post-burst initialize 200 before
draining stderr; separate genuine timeout full-pipe/EPIPE controls pass.
30 matched pairs active RSS 12.98 MiB, zero sampled idle ticks, mean latency
difference inconclusive (hooks tests concurrent). Final receipt
../evidence/http408-fix-b3/QUALIFICATION.json.
Await independent AGY review of these exact artifacts and operator approval
for v1.3.1. Production PID 156750, unchanged. No version bump or deployment.


## HTTP 408 deadline bugfix — AGY independent audit: HOLD / DO NOT DEPLOY AS v1.3.1

AGY independent audit completed on `../evidence/http408-fix/release/veyl`
(`6efa038f72be41799b0faa20bcd81591e24aa9cfa2e3e0a848b0590292647e86`) and
`../evidence/http408-fix/hooks/veyl`
(`5084ee7f7a8aa04fa78b62474606c40ab28423c90fc88cdfffa13f5a9d82ea64`) against all
369 entries in `../evidence/http408-fix/SOURCE_SHA256SUMS.final`
(`335d29d3b95abe08ec7979c0b6998a7b1891fcc692cd0eb354564d5e45be847a`). Production
`v1.3.0` (`6ddc0b10...`, PID `156750`) and canonical repo remain unchanged. Full
receipt in `../evidence/agy-acceptance/http408-audit/AGY_HTTP408_QUALIFICATION.json`.

Verdict: **HOLD at BridgeDev gate** — do not bump version or deploy as `v1.3.1` until fixed, rebuilt, and requalified:
1. **Blocker (`src/http/mod.rs:1342`)**: Direct `eprintln!("MCP_HTTP_DEADLINE ...")` on `tokio::runtime::Builder::new_current_thread()` freezes the entire gateway (`wchan=anon_pipe_write.cold`, `initialize` `TimeoutError`) once `stderr` fills a `4096`-byte pipe (`32` timeout lines / `5,037` B) and panics on `EPIPE` (`RemoteDisconnected` instead of `HTTP 408`). Under identical controls, `v1.3.0` stayed responsive (`200` in `0.001s` and clean `HTTP 408` under `EPIPE`). Fix by routing deadline diagnostics through a non-blocking bounded channel + background writer (like `src/http_common/oauth_http/diagnostics.rs`) or non-blocking/error-tolerant write off `current_thread`.
2. **Remaining 408 gap (`src/jobs/api.rs:470-478` vs `src/http/mod.rs:2050-2056`)**: `Tool::JobWait` (default `10s`, max `60s`) lacks HTTP deadline extension and still returns `HTTP 408 Request timed out` at `5.002s` on active jobs (`>5s`), while keeping its `spawn_blocking` `tool_workers` permit occupied until completion.
3. **Intermittent ChatGPT OAuth 408**: Investigated live `veyl.service` (`0` restarts, empty Dec 07 journal), `2,682` audit records since `20:00` IST (`1,235` matched OAuth admissions), `33/33` completed jobs since `19:00` IST, and `veyl.tail646579.ts.net` (`0.0226s` `401`); root cause remains unattributed and outside the `oauth_identity.is_none()` static-command patch.
4. **Verified passing**: `tests/request_deadline.py` (`3/5` fail on `v1.3.0` -> `5/5` pass on `6efa038f`), deadline/session/grant/idempotency/redaction bounds, both Clippy profiles (`-D warnings`), Rust `233+233` (`0` ignored), Locked V7 `8/8`, Locked M8 `29/29` (`15` pins before/after), `27/28` Python security/OAuth/auth/crash suites (`163/163`, `0` skips; extra `permission_modes.py` `3/5` + `2` legacy baseline skips), and CPU 6 30-pair AB/BA benchmark (idle RSS `13,214` vs `13,486` KiB, active RSS `13,648` vs `13,734` KiB, `0.0` idle ticks, `read_file` throughput `3,222.3` vs `3,177.4` rps).

## HTTP 408 deadline bugfix — final local verification

BridgeDev independently reproduced both static task/exec HTTP 408 failures on
sealed production v1.3.0. Exact patched release passes all five deadline
controls. Both Rust matrices 233/233, both Clippy, 51 focused release
integration cases, global authorization 35/35, locked M8 29/29 with 15 pins
before/after; final jobs exited 0. Release SHA256 6efa038f72be41799b0faa20bcd81591e24aa9cfa2e3e0a848b0590292647e86; hooks
5084ee7f7a8aa04fa78b62474606c40ab28423c90fc88cdfffa13f5a9d82ea64.
369-entry final source manifest verified. Live public endpoint returned
expected 401 in 153 ms; original intermittent OAuth 408 cause remains
unproven. No version bump, deployment, production restart or publication.
Independent AGY review and explicit patch release approval remain pending.
See ../evidence/http408-fix/FINAL_BUGFIX_QUALIFICATION.json and BRIDGEDEV_DIFFERENTIAL.json.


## HTTP 408 deadline bugfix — isolated qualification

Investigated intermittent ChatGPT HTTP 408 after v1.3.0 deployment. No
production restart or matching timed-out tracked tool activity was observed;
OAuth admissions succeeded around the incident. Exact external timeout origin
remains unproven. Reproduced a separate gateway defect on the sealed installed
release: static task_run returned HTTP 408 at 5.002s while its six-second
command completed exactly once and retained a successful durable receipt.

Shared static command wait cap (20s) between jobs API and HTTP response
budget, applied after authenticated session binding and tool grant check.
Ordinary five-second deadline and OAuth command wait policy unchanged.
Fixed metadata-only stderr diagnostic identifies actual handler deadline.
Incomplete-body and busy-policy-lock negative controls retain rejection
and bounded response; busy-lock recovery tested. No credentials or payloads
in diagnostic. No dependency changes or production restart.

Release candidate evidence/http408-fix/release/veyl, SHA256
6efa038f72be41799b0faa20bcd81591e24aa9cfa2e3e0a848b0590292647e86.
369-entry final source manifest verified. Rust 233/233, Clippy, new deadline
5/5 and focused integration 51/51 (locked V7 8 included). Test fixture
corrections and preliminary failing runs retained in evidence. Hooks and
independent review not run for this fix. Local PASS for reproduced defect;
not a claim that external ChatGPT/OAuth timeouts are eliminated. No version
bump, deployment, commit, push or publication. See
../evidence/http408-fix/BUGFIX_QUALIFICATION.json.


## Universal Extension Manager — v1.3.0 deployed and verified (Linux)

Operator explicitly approved local deployment only, including two user ELFs,
root-owned host approval helper, both historical inactive uncertain receipts
and existing native-sudo override. BridgeDev controller job
49058afb-4d07-4967-b4a1-dbeecb554d50 exited 0; verified 152 idle leases.
Production PID 156750, active, zero automatic restarts. All installed ELFs
and running executable match sealed v1.3.0 SHA256
6ddc0b1085273c81685990d861c1336584795ae9ce1ec7f9e5cec28da2250abe.
Audit valid, authenticated MCP calls, unified inventory (14 skills, three
providers), and live upstream SHA256 call passed. Both historical receipts
preserved byte-for-byte. Three rollback binaries and separate root helper
backup verified against exact v1.2.0 hash. No rollback required. No live
extension grants or installations changed. Canonical Git tree untouched;
no commit, push or publishing. All 368 source hashes remain verified.
Existing strict broad-state socket/certificate layout rejection remains;
no privilege or policy weakening. Windows/Android deferred.
See ../evidence/v1.3.0/DEPLOYED.json for complete receipt.


## Universal Extension Manager — v1.3.0 Linux deployment approval gate

AGY PASS on repaired v1.2.0 candidate, independently repeated 23 cases by
BridgeDev. Operator-requested minor bump changes only the package version
in Cargo.toml and Cargo.lock. New sealed source 368 entries:
3d11dacef119449c4269884ab0dd2c1916b84081aec2441e2f69d12f8a12829c.
Release 6ddc0b1085273c81685990d861c1336584795ae9ce1ec7f9e5cec28da2250abe;
hooks 948c7a9360d9fba6fdfbe95b1aecc74c6b1e86caab15f57d1f9e6e751f5067bdb9.
Both Clippy, 233+233 Rust, 150+95 integration, no skips/failures,
BridgeDev exact v1.3.0 repeat 21/21. Private systemd updater verified
active-job refusal, override refusal, live upgrade and failed-start rollback.
Active RSS 14206 KiB (<25 MiB); idle ticks zero. AGY's original independent
result applies to its original hashes, not the version-only rebuilt hashes.

Production remains v1.2.0, PID 6771, three installed ELFs unchanged.
Read-only host-specific transaction preflight PASS: 153 idle job leases,
valid audit, two prior-boot uncertain receipts retained unchanged. Standard
updater deliberately refuses native-sudo.conf; strict broad-state inventory
rejects the pre-existing live socket/public certificate layout on both
versions. Do not remove the override or weaken broad-state protections.
Explicit operator approval required for the three-binary manual transaction
(including root-owned helper), preserving both inactive uncertain receipts,
and restarting Veyl only. No live change yet. Windows/Android deferred.
See ../evidence/v1.3.0/{OWNER_HANDOFF.md,DEPLOYMENT_QUALIFICATION.json}.


## Universal Extension Manager — AGY independent Linux requalification: PASS (awaiting operator approval gate)

AGY independent requalification PASSED for Linux (`../veyl-ssrf-fixed-release`
SHA256 `1ae5f11a9a1bb59b1e5f15a9ba29a587078a6ee91aa0f725b907c014ee170557`,
`../veyl-ssrf-fixed-hooks` SHA256
`46aafe0e34a6d4d405aac4573ec8746d7464ac2531afe68bd33009cbf02adc72`, `368/368`
source entries in `../evidence/ssrf-fix/SOURCE_SHA256SUMS` verified). Windows and
Android remain deferred. Full receipt in
`../evidence/agy-acceptance/ssrf-requalification/AGY_REQUALIFICATION.json`.

Summary of independent verification:
1. SSRF/redirect challenge: reproduced original loopback TLS hit on old `veyl-final-release` (`e8854535...`); confirmed `0` socket hits on `veyl-ssrf-fixed-release` across `36` forbidden hosts/alternate IPs/parser cases, `5` mirror cross-port/redirect escapes, proxy env bypasses, `marketplace_download_boundary` (3/3), and live `localtest.me` DNS-to-loopback resolution.
2. Full Linux matrix: both Clippy pass; Rust `233` release + `233` hooks pass (`0` failures/ignored); Locked V7 `8/8` and M8 `29/29` (`15` pins before/after) pass; `48` Python suites / `229` cases (`0` skips/failures) pass including fresh `rea`, `rust-anything`, `sequential-thinking` installs & tool calls, Brave browser suites, `runtime_bundles`, and crash recovery.
3. Benchmark & budget explanation (`agy-resource-benchmark-30pairs.json`, `rss-startup-rootcause.json`): unquantized pipe startup `1.568` ms median vs `1.593` ms baseline (`-0.05` ms mean; prior `+3.8` ms mean came from `15` ms polling in `product_features.py`). Active RSS `13,704` KiB (`13.38 MiB < 25 MiB`), with `+804 KiB` purely in file-backed ELF mappings (`+495,848`-byte binary delta) and heap/stack flat (`+4.8 KiB`).

Next step: ChatGPT final independent BridgeDev verification and explicit operator promotion approval before any transactional deployment, Git promotion, or release publish. Production PID `6771` (`3d3470af...`) untouched.

## Universal Extension Manager — downloader security repair (local qualification)

AGY and BridgeDev independently reproduced the previous legacy marketplace
SSRF blocker against the sealed preview-14 release. Fixed in
`src/upstream/installer/download.rs` with the shared public IPv4 classifier
from `remote_policy.rs`; installer call sites bind any explicitly selected
loopback HTTP mirror to its exact port. Untrusted metadata cannot introduce a
new loopback origin. Every HTTPS hop parses an unambiguous authority, rejects
nonpublic IPv4 and unsafe/alternate literal forms, resolves bounded IPv4 DNS
answers, rejects a mixed public/nonpublic answer set, and pins the approved
addresses through curl --resolve. No automatic curl redirects, proxy, curl
user config or glob expansion. Explicit bounded HTTPS redirect validation
preserves GitHub release asset downloads. No IPv6-only download support;
explicit local HTTP mirror access remains a local operator decision. TLS
certificate verification remains enabled. Curl must support JSON write-out
(tested 8.23.0). No dependency or service changes.

New release `../veyl-ssrf-fixed-release` SHA256
`1ae5f11a9a1bb59b1e5f15a9ba29a587078a6ee91aa0f725b907c014ee170557`;
hooks `../veyl-ssrf-fixed-hooks` SHA256
`46aafe0e34a6d4d405aac4573ec8746d7464ac2531afe68bd33009cbf02adc72`.
Source seal `../evidence/ssrf-fix/SOURCE_SHA256SUMS` (368 entries,
SHA256 `17627272a5e0767dbb27b6ea6714e06363c0196561eb7ac3e6b34e9b8e2a6d02`).

New socket-level test `tests/marketplace_download_boundary.py` failed six
forbidden-host controls on the old release; fixed release passes all three
test methods (six host variants, cross-port metadata refusal and redirect
refusal). Browser fixture checks actual native inventory (99 tools on this
candidate), excludes the six sensitive tools by exact name, awaits CDP promise
results and reaps the disposable browser. Alias fixture uses fresh disposable
sessions and ready controls between symlink and hardlink denials. REA and
Rust Anything real install polling budget increased to 150 seconds, matching
bounded downloader and staging rather than masking a failed operation.

Both warning-denied Clippy and Rust release/hooks 233/233 pass. Release
regression 37 suites / 150 cases, zero skips, including locked V7 8/8,
real REA/Rust Anything/Sequential Thinking and Brave browser. Hooks regression 13 suites / 95 cases, zero skips, locked M8 29/29 and
15 pins verified. BridgeDev repeat 9/9. Balanced 30-pair unshared benchmark:
active RSS 13.46 MiB (<25 MiB), idle ticks zero, median startup nearly
unchanged, mean startup +3.8 ms, RSS roughly +1 MiB. Full receipts in
`../evidence/ssrf-fix/SSRF_FIX_QUALIFICATION.json` and `OWNER_HANDOFF.md`.
Goal revision 30, blocked only at new independent acceptance/operator approval. AGY must independently
accept the **new** exact binaries; old acceptance does not transfer.
No production upgrade, commit, push, version bump or restart.

## Universal Extension Manager — AGY independent acceptance audit: FAIL (deployment blocked)

AGY independent audit completed on `../veyl-final-release`
(`e8854535207624fe34e553bd9812eba2dd5bd6610ad6db710239f0302966e6c0`) and
`../veyl-final-hooks`
(`4c389fe1a2e609ededa68c320f7bb8a7a2cb7f7176bda9f2406ee0d9a73cd5b8`) against all
366 entries in `../evidence/final/SOURCE_SHA256SUMS.preflight`. Production
(`3d3470af...`, PID 6771) and canonical repo (`dcde32c2...`) untouched. Full
evidence in `../evidence/agy-acceptance/AGY_QUALIFICATION.json`.

Summary verdict: **FAIL / DO NOT DEPLOY** until legacy downloader SSRF is fixed, rebuilt, and requalified.
1. Product defect (`src/upstream/installer.rs:677-830`): `validate_download_url` allows literal private/loopback/link-local/metadata HTTPS IPs (`127.0.0.1`, `[::1]`, `169.254.169.254`, etc.) plus `https://localhost:<port>/...` port-suffix bypass, and `fetch_bytes` runs `curl --location --max-redirs 5` without `--noproxy *`, public-IP DNS check, or `--resolve` pinning. Verified via local TCP listener capture (`adversarial_audit_probe.py`). Remediation: reuse canonical public-IP validation, `--noproxy *`, `--max-redirs 0`, and `--resolve` pinning as in `remote_policy.rs` / `repository.rs` (keeping intentional explicit test/loopback overrides strictly bounded if still needed by offline HTTP tests).
2. Verified clean: Clippy (release+hooks), Rust tests (231+231=462/462), V7 (8/8), M8 (29/29, 15 pins verified before/after), 38 extension/security/crash/OAuth/plugin/platform suites (187/187 cases), non-Linux fail-closed gates, and balanced 30-pair AB/BA unshared resource benchmark on CPU 6 (+378.1 KiB mean idle RSS, 0 idle CPU ticks, no startup/latency regression).
3. Cleared non-defects: fresh REA timeout (passed in 10.04s / combined E2E 16.567s; earlier 90s hit transient CDN speed), legacy marketplace browser `84/78` assertion (stale vs actual `99/93` in both `v1.2.0` and candidate), `extension_operator_browser` passes 4/4 in 6.437s under Brave (Helium 158 reload quirk), and `runtime_bundles.py:91` reflects immediate `backoff.rs` cooldown after intentional failed probes.

## Universal Extension Manager — final local qualification / owner handoff

Final release `../veyl-final-release` SHA256
`e8854535207624fe34e553bd9812eba2dd5bd6610ad6db710239f0302966e6c0`
(byte-identical to preview-14); hooks `../veyl-final-hooks` SHA256
`4c389fe1a2e609ededa68c320f7bb8a7a2cb7f7176bda9f2406ee0d9a73cd5b8`.
Exact source manifest `../evidence/final/SOURCE_SHA256SUMS.preflight`, 366
entries verified. Receipt and raw logs in `../evidence/final/`.

Local scoped PASS: 231 release + 231 hooks Rust tests, both Clippy
warning-denied and release builds, 106 selected release cases, 49 selected
hooks cases (includes repeated package cases), locked V7 8/8, M8 reviewer
29/29 (15 pins verified before/after). BridgeDev unprivileged process
repeated 12 cases and measured 10 matched resource pairs: median active
RSS 13.25 MiB (25 MiB soft tripwire), sampled idle CPU ticks zero.
Reviewed package lock lifecycle, six package kill boundaries, OAuth
publication crash/recovery, real installed REA/Rust Anything, extension
browser and fresh Sequential Thinking passed. No production mutation.

**PARTIAL / independent review candidate, not approved for deployment.**
Fresh marketplace REA install timed out at 90 seconds; root cause not
established. Legacy marketplace browser fixed-count assertion fails on
both published baseline and final candidate after correcting cleanup
in an evidence-only fixture copy; extension browser passed retry.
Original alias test fails on baseline/candidate due immediate cooldown;
separate copied fixture with fresh sessions passes distinct symlink and
hardlink denials and recovery. Original tests and locked pins unchanged.
New package admission uses offline reviewed archives, not general registry
resolver execution; remote approval uses pinned address/trust and one
OAuth authority. Legacy downloader redirect/address policy still merits
independent audit. Non-Linux execution remains unsupported/unaccepted.
No full historical M8 performance suite or independent owner/AGY pass.
Production PID 6771, published hash unchanged; canonical main untouched.

Next: owner independently tests exact release/hooks; investigate fresh REA
installation timeout and legacy browser assertion before promotion.
See `../evidence/final/FINAL_QUALIFICATION.json`.

## Universal Extension Manager — A4 unified CLI/dashboard scoped PASS

Same isolated candidate. Preview-11 release
63252f200fa512f957ad2246174bde2ac43e53b9fc041cd7ee7a08ae054015ef,
test-hooks a93cd3ed13ea31c502915956c407d140b5dd44228f5796b399a397aa7c30ecec.
Shared local operator dispatcher under extensions list/skill/native/config/provider.
Existing transaction owners retained, no new installer or daemon. New dashboard
console offers inventory, exact previews, selective config import, reviewed
native tool approval, updates/rollback/removal/purge and grants. Paired local
session, exact origin/CSRF/confirmation, strict bounded JSON, forwarded
requests rejected. Browser uses immutable review results and clears review
on field/session changes, no new polling. Actual isolated headless Helium
browser and MCP calls passed; 54 selected tests PASS, no skips (including
8 process-death cases, 8 locked V7). Both release/hooks builds and
warning-denied Clippy PASS. Evidence A4_QUALIFICATION.json and
A4_SOURCE_SHA256SUMS. Production unchanged. Next: milestone A exact
qualification, including previous REA failure, full Rust/M8 and resource
measurements, downgrade and independent owner acceptance; milestone B
npm/PyPI and remote OAuth remain subsequent work.

## Universal Extension Manager — A3 configuration import scoped PASS

Same candidate, preview-10 release f741e142afe755596ee533e3dd40a3db10d668bea1d4ea7d09450ea18aeebd98,
test-hooks a88fe3c211100895f448d12ec46a60edbcc4e866722e2154495b5bd9326258f8.
Bounded inert JSON configuration inspection, canonical per-entry approval SHA256,
selective atomic batch import, disabled/ungranted registration, descriptor-pinned
native executable staging, credential-free explicit loopback HTTP. Native
argv supports no arguments or one literal stdio selector. Exact command recovery
works after source config and source executables are removed. 5 import E2E,
2 import SIGKILL, 4 native E2E, 2 native SIGKILL, 21 legacy/core, locked V7 8
= 42 selected PASS, no skips. Both builds and all-target warning-denied Clippy
PASS. No new dependencies, production changes or publication.
Evidence A3_QUALIFICATION.json and A3_SOURCE_SHA256SUMS.
Next A4 common dashboard/CLI. Remote HTTP/OAuth, package runners, arbitrary argv,
TOML/YAML, previous REA installed-bundle failure, full native-state downgrade,
full Rust/M8 and independent owner acceptance remain outside this scoped pass.

## Universal Extension Manager — A2 native providers scoped PASS

Same candidate, preview-09 release e082626aecbd452978e9dfe43ef397e38034f7dab9ee3bd054d78d70cae8e0da,
test-hooks a1671c025424b23fb2642c3853a9928933cf087d3833e48bdebf8ba5cc35e003.
Native ELF x86-64 managed versions, disabled registration, explicit sandboxed probe and
exact inventory approval, fresh grants on version change, update/rollback/remove,
inactive purge and orphan-stage cleanup. SHA-256 checked on the descriptor used for
the read-only sandbox bind. 4 native integration, 2 actual SIGKILL recovery,
21 legacy/core, 8 locked V7 = 35 selected passes, no skips. Both release and
test-hooks build and all-target warning-denied Clippy pass.
Additional installed-bundle test fails REA discovery identically on preview-07
control and preview-09; rust-anything probe ready; full installed-bundle calls
not reached. Published 1.2.0 rejects native config and accepts after native
entry removal (CLI reader only; retained-store migration not qualified).
Evidence A2_QUALIFICATION.json and A2_SOURCE_SHA256SUMS.
No new runtime dependencies, production change or publication. Next A3 safe
config import; native downgrade migration, actual bundled-provider acceptance,
full Rust/M8 and independent owner qualification remain release gates.

## Universal Extension Manager — Phase 1 / A1.4 verified

Same isolated candidate source. Resource-index diff local/retained/GitHub/Git,
explicit reversible skill policy migration. Published 1.2.0 disposable
gateway accepted downgrade and denied detached skill; restore required
fresh grants. Preview-07 release bc16a6da..., hooks c5b5364b...,
34 selected PASS, release Clippy PASS. Veyl build
ba51e2a734c4d29816c2b20fa844f4f0. Evidence A1_4_QUALIFICATION.json,
candidate UNIVERSAL_EXTENSION_MANAGER.md. Next A2 pinned native provider
descriptor-bound launch, approved probe and lifecycle. Final full regression
and owner qualification pending. Production unchanged. Goal
316c15190f9710dd59df2aea0c1e66df.

## Universal Extension Manager — A1.3 repository/cleanup verified

Isolated candidate ~/.local/share/veyl-development/candidates/extension-manager-A-20261207/source.
Pinned GitHub and sandboxed local Git ZIP acquisition, format-2 provenance,
selective import/update, verified inactive purge, explicit abandoned-stage
and quarantine cleanup. Real public repo 15 skills, selected skill
installed/read over isolated MCP/removed/purged. 518 automated cases
passed (229 release +229 hooks Rust, 23 Python, V7 8, M8 reviewer 29),
Clippy both pass; actual mounted cleanup refusal verified. Exact
preview-06 release e1b4bd45..., hooks 2981dd8d..., Veyl build
4b238d3bb522c59856d84dbde6342e48. See candidate design and
evidence/A1_3_QUALIFICATION.json. Phase1 explicit diff/downgrade test
remain before native/config/UI and final independent owner qualification.
Production 1.2.0 unchanged; no publication. Goal
316c15190f9710dd59df2aea0c1e66df.

## Universal Extension Manager — A1.2 local lifecycle verified

Isolated source remains ~/.local/share/veyl-development/candidates/extension-manager-A-20261207/source.
Managed local skills: exact plan digest, bounded inert resources, install,
update, rollback, remove/retain; new version disabled and prior static
grants revoked. Exact pending command recovery from staged bytes passed
SIGKILL before/after publication. Release preview-05 dcec3c37...,
hooks f3091e7a..., 27 selected cases and release Clippy PASS.
Veyl build job 1b417eab9d86d535a49b70ec8fb40030; BridgeDev tests.
See candidate docs/development/UNIVERSAL_EXTENSION_MANAGER.md and
evidence/A1_2_QUALIFICATION.json. Next pinned Git acquisition and
verified purge/orphan recovery; native/config/UI and full qualification
open. No production deployment or publication. Persistent goal
316c15190f9710dd59df2aea0c1e66df; owner independently tests at end.

## Universal Extension Manager — A1.1 verified preview

Owner approved the phased plan. Isolated source snapshot:
~/.local/share/veyl-development/candidates/extension-manager-A-20261207/source.
Read its docs/development/UNIVERSAL_EXTENSION_MANAGER.md before resuming.
The inert local skill inspection CLI is implemented and tested (4 Rust,
8 new Python, 5 existing Python, V7 8/8). Exact preview-02 ELF SHA
9a491bf9d0bfeec5227a1a2c312c85ddbd157974ec008b17bc25a6b0c789703e.
Milestone A remains open; next selective import/resources/provenance
and pinned Git acquisition, then native providers, config import and UI.
Production 1.2.0 unchanged. No deployment or publication approved.
Persistent goal 316c15190f9710dd59df2aea0c1e66df.

## Local discovery and validation — PASS (2026-12-07)

Veyl 1.2.0 unchanged. Registered managed project alias, imported 13
managed skills plus installed-reference index (14 valid catalog entries),
live discovery/read PASS, existing policy unchanged. Restored documented
NTFS build-cache bind and existing locked Cargo dependencies; agent-check
veyl PASS. Eight fresh reliability/transport/skill isolation tests passed.
Two prior-boot uncertain receipts retained without replay; original remote
connector failure remains unattributed. See CORE_RELIABILITY_20261206.md.

## 1.2.0 — deployed locally (2026-12-07)

Production now runs the published 1.2.0 ELF 3d3470af..., not the previous 1.1.0. BridgeDev transaction and live ChatGPT tests passed. See CORE_RELIABILITY_20261206.md. Separate empty skill catalog and project alias observations remain; no code or policy change required for deployment.

## 1.2.0 — qualified Linux release

Version-only rebuild of the accepted Linux core reliability milestone. See [core reliability release evidence](CORE_RELIABILITY_20261206.md#120--linux-core-reliability-release). Production remains on the approved 1.1.0 ELF; no local upgrade or Windows promotion included. Earlier pending approval entries are historical.

## OAuth-owned signed review — deployed and goal completed (v1.1.0)

Qualified release SHA-256 `eff18f120dc392ef374ba5c7b5ec63b0fea7fdc59db01ca448e54575b81fdbde` (`veyl-hooks` `9cc98c65dbd9473afe3075317ce81138fb2598968028839ff203923c58740819`) passed Rust `222/222` release + `222/222` hooks, Clippy (`-D warnings`), locked V7 (`8/8`), locked M8 (`29/29`), `oauth_goal_review.py` (`5/5` hooks crash/revocation/binding + `4/4` restricted-namespace release), and disposable updater verification. Transactionally installed to `~/.local/bin/veyl`, `~/.cargo/bin/veyl`, aliases, and `/usr/local/libexec/veyl-host-approval` (rollback `de5c9821...` retained under `candidates/core-review-namespace.z80RrRdw/local-rollback` and `/usr/local/libexec/.veyl-host-approval.rollback-de5c9821...`). Goal `276160a0d1e793095ba693280e33eb52` completed at revision `19` (`state: completed`, signed proof `ae4e8334e3a8f42a4836cda84a6731b2`, receipt SHA-256 `dc308f05d3a439a7f830b436c66b11e69cf043ebd3f5aad89a78f2ea061ac712`) via temporary Standard reviewer `veyl-review-core-eff18f120dc3` (subsequently disabled) on `/home/onyx/Projects/veyl-core-review-eff18f120dc3`. BridgeDev active (`MainPID=1018`); live MCP sudo UID `0`, `request_id` recovery, idempotent replay, public OAuth discovery (`https://veyl.tail646579.ts.net`), and `VERIFY_RESULT=VALID` verified. Remote ChatGPT UI replay on `eff18f12...` and historical connector error attribution remain open; source synced locally without version bump or GitHub publication. See [core reliability](CORE_RELIABILITY_20261206.md#oauth-owned-signed-review-follow-up).

## Transport reliability — installed; BridgeDev live PASS

Exact owner-approved SHA 5fa1e9d4..., installed 1.1.0, PID 101066. Public OAuth and live native task/recovery passed, rollback retained; see CORE_RELIABILITY_20261206.md. Goal revision 9 remains blocked by formal review and historical unattributed error. No publication/version bump; Windows deferred.

## Core reliability request tracing — isolated 1.1.0 candidate

The existing ChatGPT OAuth connection ran a native YOLO task and replayed its
original receipt. The follow-up traces public HTTP/1 from TCP admission through
the response and socket close. See [the reliability receipt](CORE_RELIABILITY_20261206.md#request-and-response-correlation).
The historical intermittent connector error remains unattributed. Isolated
qualification passed 222 Rust tests per profile, warning-denied Clippy,
37 locked cases, 87 affected Python cases and a disposable upgrade and
rollback. The hook-free bundle is `/home/onyx/.local/share/veyl-development/candidates/core-transport.RwXPgT9i/update-bundle`.
Production promotion requires exact owner approval. Goal
`276160a0d1e793095ba693280e33eb52` still requires a formal signed review.

## Core reliability — locally installed; BridgeDev live verification PASS

Owner approved exact SHA 645d5ad0..., installed 1.1.0, PID 47419. Live 4137-byte command, request recovery/replay, owner isolation, structured limit rejection and audit verified. See CORE_RELIABILITY_20261206.md. Original intermittent connector issue unresolved; no publication/version bump. Windows deferred.

## Core reliability — BridgeDev qualification PASS; operator approval pending

Exact candidate 645d5ad0...: release/hooks Rust 200/200 each, current V7 8/8 and M8 29/29, 73 distinct repo Python and 12 adapter controls. No code changes during final verification. See CORE_RELIABILITY_20261206.md and ../BRIDGEDEV_QUALIFICATION.json. Original connector failure not reproduced. Windows deferred. Production untouched; exact candidate approval required.

## Linux boot clock readiness — locally deployed

The Linux service now waits for an enabled or active systemd-timesyncd provider before public OAuth initialization. The existing two-second clock-discontinuity and persistent rollback checks remain unchanged. No new dependencies or permanent monitoring. Guarded release Clippy, 221 Rust tests (five new clock tests), three OAuth/permission regressions, and the optimized build passed. The exact binary was deployed locally; existing authorization and native sudo were verified after restart. SHA-256: `e1a75bb648ab50fd94182ec5b25f4a919442fc767f3bb883806e3ed8b785ba91`. Physical dual-boot acceptance and formal performance equivalence remain outstanding. See [CLOCK_STARTUP.md](CLOCK_STARTUP.md). The package version remains 1.1.0; the separate GitHub publication tag is `v1.1.0-clockfix.1`, not an automatic stable-version update.

## Unified YOLO native sudo — verified and deployed (v1.1.0)

The operator requested native sudo without per-job Veyl approval when explicitly enabled with `VEYL_YOLO_NATIVE_SUDO=1`. See [candidate contract](UNIFIED_YOLO_NATIVE_SUDO.md). Released ELF SHA-256 `3e6b16c265c04cf9ee911668802363eee4064c11d7b5e80adcf6fe9874928a0c` and hooks ELF `fcca0d97ed4755b71eda42feeb4b7cd4e7486ba23ce8693ccdf589508c88db4c` passed Clippy (`-D warnings`), guarded Rust tests (`216/216` release, `216/216` hooks), locked V7 (`8/8`) and M8 (`29/29`), 18 functional/regression suites (`110` cases), balanced CPU-6 AB/BA performance parity vs prior `v1.1.0` (`8229ca21...`), and live MCP sudo UID `0` verification (`VERIFY_RESULT=VALID`) after local transactional deployment with `VEYL_YOLO_NATIVE_SUDO=1` enabled via `veyl.service.d/native-sudo.conf`. Retain BridgeDev and retained `8229ca21...`/`bd4a6b95...` rollback bundles.

## Veyl 1.1.0 — release qualification

Guarded release build and warning-denied Clippy passed. Six exact-binary OAuth, native execution, D-Bus, scoped isolation and persistent mode tests passed. The approved local gateway and root helper match; the installed 1.0.0 binary remains unchanged. Formal performance parity for the exact D-Bus successor remains unqualified. zsh was unavailable for the shell probe.

## YOLO host jobs

See [YOLO host authority](YOLO_HOST_AUTHORITY.md) for the corrected exact
binary, live integration evidence and rollback. The operator approved
both local updates. The gateway transaction and locally authenticated
helper synchronization finished. The existing ChatGPT OAuth connection
returned UID 0 with a verified signed receipt. Fresh-chat catalog discovery
has yet to be checked in the ChatGPT account. Retain BridgeDev for recovery.

## Veyl 1.0.0 — accepted release

Linux x86-64, December 4, 2026. The qualified hook-free executable
SHA-256 is `ee685e275a6bb305be7312debd9b96ffb90df2774197d62f2b03aad5d86f4556`.
416 Rust test executions, 97 integration suites (593 passes, 10 expected
skips), 37 locked V7/M8 cases, Clippy, allocator ceilings, workspace
transactions, update/rollback and direct ChatGPT OAuth acceptance passed.
All six pooled latency confidence bounds passed. Independent repeatability
controls and the new post-idle p95 bound remain inconclusive; the operator
accepted this exact artifact for local deployment and subsequently public
release. The earlier incomplete OAuth exchange could not be attributed to
a proven server defect. Reconnection and refresh passed on the same binary.
Historical checkpoints below describe their own earlier candidates.
Private evidence and rollback archives are retained outside this repository.


## Default workspace / TimeShift successor

See [WORKSPACE_TIMESHIFT_1.0.0.md](WORKSPACE_TIMESHIFT_1.0.0.md) for the staged local-only workspace transaction, default inventory, explicit reapproval and grant-family retention limitation. Verify final local receipt and independent AGY acceptance before promotion; do not switch the existing production workspace during tests.

## Veyl 1.0.0 live MCP corrective candidate

Use the isolated [live MCP closure record](LIVE_1.0.0_CLOSURE.md) to verify
the source and update bundle. The M8 post-idle latency bound remains open.
Review it before approving any installation. After approval of the exact update, use the
transactional updater and verify the original OAuth connection and its
refreshed catalog before the separate public-release decision. Preserve
the installed service, existing client grants, TimeShift history and
BridgeDev during candidate review.

## Preceding Linux release-review checkpoint

**Phase 5 COMPLETE — LOCKED (2026-12-03; owner accepted).**
**Veyl 1.0.0 Linux release review — native integration PASS (2026-12-04).**
Production 0.9.6 remains unchanged. AGY independently qualified the 407-file
source seal, release/hooks Rust (208/208 each), Clippy, V7 (8/8), M8 (29/29),
allocator ceilings and 30-pair performance workloads. The exact audited
release and hooks ELFs are 13f9c44dc7f378be08d570f5a7ba2bd675884879e9d5f96dc30ea8044647184f
and 2d1e2d7c2bbd95a8ad57e493aca4383e704495cd981ed10c590c20c0fb483ad2.
Four integration fixtures were corrected to distinguish release-version
downgrade refusal from persistent-state reader refusal. Runtime source and
dependency manifests are unchanged. ChatGPT replayed all seven affected
suite runs against 1.0.0 and all seven against historical 0.9.6 controls:
14/14 suites, 44 passing executions, 8 intentional hook-only skips.
Native complete matrix replay passed 97/97 suites (593 passes, 10 intentional skips, zero failures). No deployment or publication; exact release build reconciliation and operator approval remain separate gates.
See the release-review candidate receipt for exact evidence and environment
limitations. Browser automation and Wayland portal/desktop control are
deliberately deferred. Existing optional local observation remains.
Remote MCP access to approved host-resident projects is not an external-host
SSH project backend. Full BridgeDev retirement is a separate acceptance gate.

## Historical checkpoint records (superseded)

Published and running 0.9.6 (`debc3e397c2e73bc9f26cbf6dcaa22951e686a1d`).
The refreshed original ChatGPT connector exposes the JSON read format and
both edit forms. Independent live replay verified exact 29-byte UTF-8
JSON, guarded single and ordered batch edits, existing OAuth, service
identity, audit integrity, and zero unexpected restarts. The prior sealed
qualification evidence remains intact. The new closure receipt is sealed
separately. See [0.9.6 qualification](RELEASE_0.9.6_QUALIFICATION.md).
Phase 5 closure applies to the accepted Linux x86-64 contract; no claim of
full BridgeDev or CoS parity. Historical startup timeout and soft older-
baseline RSS target remain documented limitations.

**Phase 6 OPEN — 6C.1 targeted PASS (2026-12-03).**
Candidate: `~/.local/share/veyl-development/candidates/phase6c1-opaque-restore/`.
6B.3 qualified recovery candidate preserved. Owner accepted +2,378 KiB
paired RSS and deferred optimization; see COS_RSS_BUDGET.md. 6C.1 fixes
unsafe absence inference under previously opaque subtrees. All 35 targeted
release cases, Clippy and matched read equivalence pass. Receipt SHA-256
`ba969bfb27a43b7dfd5ef7f50c1c45753d56f07a83078c22f11c229a1437b8a9`.
Next: 6C.2 individually ignored paths and bounded absence evidence; full
new hooks/allocator qualification and real-provider acceptance remain open.
Production and the Phase 5 lock are unchanged.

The exact 0.9.6 release is published and deployed. The refreshed original
connector passed exact JSON UTF-8 reads and guarded single/batch edits.
The prior qualification and separate closure seals are retained. The
historical startup timeout and soft RSS target remain documented limitations.

**Phase 6 OPEN — 6D.3b integrated targeted PASS.** The integrated undo fence passed 61 release and 13 hook-mode cases; the original AGY seal remains retained. Expanded strict PNG export passed 27/27. Bounded due dispatch and schedule-reader compatibility passed 30 executed cases (11 hook-only skips). See [review](PHASE6C3E_INDEPENDENT_REVIEW.md), [PNG](PHASE6D1B_PNG_FORMATS.md) and [schedule](PHASE6E2_SCHEDULE_DISPATCH.md). Native window observation and explicitly confirmed local screenshot capture passed on a real private Sway session; 24/24 targeted cases after browser-fixture cleanup correction, with an additional real-browser stability replay. See [window/capture](PHASE6D3B_WINDOW_CAPTURE.md). Remote grants, browser actions, recurring schedules, exact combined full qualification and authenticated real-provider acceptance remain open. No promotion.

**Historical AGY 6C.3e qualification (2026-12-04).**
Checkpoints 6C.3c (signed reconstruction plan), 6C.3d (atomic descriptor-relative
subtree reconstruction via NOREPLACE), and 6C.3e (guarded undo, explicit recovery,
clear finalization, SIGKILL crash recovery, and `timeshift.rs` `"reconstructions"`
exemption) are verified on release `d8077af2675625402b25a4f997ea8f79fc3f4cbbfa94f952d08cdee324e8c26f`
and hooks `1b8f2bde0a2743771923e97a520cab865f72b066a4e6aa88d4b22948140e1a00`.
Release/dev/hooks Clippy (`-D warnings`), Rust tests (`204/204` release and hooks),
38 locked + 15 M8 + 2 V7 pins, V7 (`8/8`), M8 (`29/29`), release matrix (`46/46`,
`225` passed, `5` intentional skips), hooks matrix (`34/34`, `296` passed, `0` skips),
supplemental matrix (`6/6`, `33` passed, `4` intentional skips), allocator ceilings
(`2112/5675/10815/3308` B), and 30-pair CPU6 footprint + TOST (`[0.90, 1.10]`
vs published `0.9.6` and `6B.3`) all PASS (`rss_diff +1238 KiB` vs `0.9.6`,
within the approved Phase 6 ~2-3 MiB budget). Because Codex CLI hit its OpenAI
usage limit during 6C.3d/6C.3e, AGY authored 6C.3d/6C.3e directly; independent
BridgeDev / post-reset Codex acceptance and live provider verification remain
mandatory before promotion. See [candidate record](PHASE6_ORCHESTRATION.md).
Next: Phase 6D (Image I/O scope review, Browser B1-B3, Desktop D1-D2). Production unchanged.

**Historical Phase 5 connector follow-up (2026-12-03).** The exact
staged 0.9.5 follow-up passed guarded build, runtime and rollback
qualification. Physical reboot, automatic production startup and
persistent OAuth continuity are verified on the published 0.9.5.
The owner selected the original production connector for
post-upgrade JSON read acceptance. Release 0.9.6 qualification and
Phase 5 lock remain open. See [connector follow-up](CONNECTOR_FOLLOWUP.md).

**0.9.5 authenticated host upgrade PASS — 2026-12-03.** Exact staged
ELF installed transactionally; managed Tailscale and existing authenticated
MCP connection working. Policy unchanged, audit verified, zero unexpected
restarts. Previous intermittent 0.9.4 timeout not reproduced; root cause
unconfirmed. No readiness or security guard changes. See
[release checkpoint](RELEASE_0.9.5_STAGING.md) for evidence and remaining
package/publication/reconciliation gates. **Subsequent closure:** 0.9.5
published to GitHub and crates.io; exact release commit
`782a3c2e95cb991cc1145e2229941cf791e10812`. Downloaded release ELF and
registry crate verified, rendered README checked, canonical main synchronized
with original local changes preserved. `veyl update --check` matches 0.9.5.
Recovery and evidence retained under the release artifact directory.

**Phase 5D operational requalification PASS — 2026-12-03.** The private
Linux x86-64 bundle is ready for owner testing and approval. All seven
deployment gates passed under the accepted current browser contract.
Verified fresh archive installation and systemd crash restart, graceful
shutdown, upgrades, migration, rollback and forward recovery. Browser OAuth,
TUI, jobs, goals, real process sessions and live provider teardown passed.
The hard read-equivalence and allocation gates passed. Idle RSS remains
above the soft relative target in the final run. Read
[PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md) for measured limits,
artifact identities, receipts and preserved test failures. Production
promotion requires explicit owner approval.

**Historical: Phase 5C local targeted PASS; proceed to 5D final requalification.**
See [PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md). Exact artifact
`../phase5-optimization/provider-5c/veyl`
(b6af766aa2d5d044f57b467be1655cf64f537f635ee100352a61978db5b07717).
Ownership-only gzip change, 39.95MiB paired active peak RSS reduction,
gzip negative controls and marketplace regressions pass, installer Rust4,
normal/release Clippy pass, both exact real provider cases pass on 5C.
Idle direct matched RSS meets soft target in latest run, clean-page
variability and provider install delays unresolved; no timeout relaxation.
VMs off, logs/overlays under /mnt/Games/VirtualMachines/veyl-phase4/.
Full Rust/allocator/hooks/locked/crash/deployment requalification pending;
no promotion or commit.

**Historical: Phase 5B local PASS; Phase 5 remains open.**
Continue [PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md), artifact
`../phase5-optimization/schema-5b/veyl` (f663c4267f5a9f8777227806c597ef912eb10b4e2e14ce0c3a01303bb42ac844).
Exact 99-schema catalog; 37% lower construction time and 345KiB smaller
ELF vs 5A; HTTP and idle RSS/startup not materially improved, read TOST PASS.
202 Rust, 84 integration, dev/release Clippy, real browser PASS; negative
reload and first unit-test RED preserved, correction only cfg(test).
Next 5C provider-install stage delays and reproducible footprint costs,
then final allocator/hooks/locked/crash/deployment verification. Phase4
lock and 5A retained, no production promotion.

**Historical: Phase 5A local PASS; Phase 5 remains open.** Continue
[PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md). Restored verified NTFS
cache; owned response-envelope change only, exact release at
`../phase5-optimization/protocol-release/veyl` (f61cc7f1e132d613d95e2421ec218aa63ee8dd71813612005b82575160bf470a).
12% lower discovery latency and 8% lower 64KiB read latency, read TOST PASS;
RSS +916 KiB paired, binary +20KiB; not a memory optimization. Rust201,
integration39, normal/release Clippy PASS. Next measured schema/code-size
and provider-stage attribution, then final allocator/hooks/locked/crash
and deployment verification. No production promotion.

**Historical: Phase 4 CLOSED; Phase 5 baseline complete, build blocked.**
Continue in [PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md).
Codex acceptance evidence independently checked (50 hashes, three clean
overlays, retained case exits; not a second live VM replay). Exact locked
release preserved. Two fresh 30-pair profiles, both read TOST PASS; current
RSS lower than historical comparisons, attribution to clean executable-page
residency rather than a new code optimization. Restore only the authorized
temporary NTFS cache bind per migration record before guarded builds.
No production promotion or code changes.

**Phase 4 final acceptance PASS — 2026-12-03.** Codex owns and completed
acceptance on the exact locked release. Fresh execution passed six of six
frozen guest gates and the corrected current browser contract, with zero
skips. The frozen browser remains RED. Codex formally superseded its 84/78
counts with the exact 99/93 contract. Supplemental live provider uninstall
passed 2/2 and Phase 3 integration/recovery regressions passed 16/16.
See [PHASE4_DEPLOYMENT.md](PHASE4_DEPLOYMENT.md) and the receipt
`../phase4-deployment/codex-final.JyNydfnr/final-acceptance.json`.
Phase 5 optimization remains separate. Production promotion requires owner
approval.

Resume from [PHASE3_MILESTONES.md](PHASE3_MILESTONES.md), the consolidated
checkpoint record. Historical sections below remain evidence, not the current
Phase 3 completion verdict.

**Historical local checkpoint (2026-12-03): Phase 3 OWNER CLOSED; Phase 4 functional checks 7/7 PASS, historical frozen browser RED retained (literal frozen 6/7).** Use [PHASE4_DEPLOYMENT.md](PHASE4_DEPLOYMENT.md), exact locked artifact ../phase3-accepted-lock/release/veyl and receipts ../phase4-deployment/. Six exact real KVM guest gates PASS, zero skips; first RED preserved, Node24/private umask/Arch-path genuine vendor Tailscale fixture adjustments documented. Three fresh direct real-browser tests PASS on owner request; original browser remains RED at line49; current 99/93 matches full inventory, original marketplace assertions, six exclusions, primary YOLO and secondary Standard, cancellation and reload verified. No source/frozen test edits or AGY invocation. Both guest disks checked clean, guests off; preserve backing chain. Historical assertion disposition remains, no automatic promotion.

**Latest (2026-12-03): PASS — Ready for Phase 4.** AGY completed independent post-Phase-3 verification on BridgeDev build `mx6ghm83-35bbwn` (`../phase3h-final/release/veyl` `25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c`, `../phase3h-final/hooks/veyl` `f192b525da60bfa89f20d5d68ebb15328c012cf2052b29600b80d32d2784b52e`, allocator probe `1fcb0fb127ec60e1efb8ac37dc9d481c5a8c94fe7fe196a5b08d1b2b02b10b4d`) with zero new AGY Rust edits: `transaction.rs` crash/audit/missing-backup/concurrency recovery (`committed_audit_boundary.py` `6/6`, `verify_marketplace_extra.py` `10/10`), all four `POST_PHASE3_BUGFIX_TODO.md` integration repairs (`reviewed_provider_paths.py` `2/2`, `upstream_activity.py` `4/4`, `activity_features.py` `3/3`), Clippy (`dev`/`test-hooks`/`release`), `200/200` Cargo tests, release matrix `35/35` (`195` pass / `1` intentional skip), hooks matrix `29/29` (`273/273`), supplemental `6/6` (`33` pass / `4` intentional skips), V7 (`8/8`), M8 (`29/29`), REA hardening/ELF deps, allocation ceilings (`2112/5675/10815/3308` B), and read TOST (`0.9758`, CI90 `[0.9246, 1.0299]`) all pass. RSS optimization (`10438 -> 12704 KiB`, `rss_nonincrease_established: false`) is deferred to Phase 5 per owner decision in `COS_RSS_BUDGET.md`. No commits, pushes, deploys, or production changes; BridgeDev may recheck the docs-only final provenance snapshot and proceed into Phase 4 deployment verification.

**Prior (2026-12-02): PARTIAL / REVIEW HOLD.** BridgeDev independently reproduced all four AGY fix regressions (103/103 targeted, 29/29 M8). A separate missing-backup recovery RED proves destructive rollback on the exact AGY candidate; repair with checked, idempotent, phase/identity-aware recovery and real interruption tests. Matched-cache RSS paired +2454 KiB crosses the +1536 KiB owner-review tripwire. Preserve all evidence and obtain explicit disposition before milestone continuation. Four integration issues remain queued in ../POST_PHASE3_BUGFIX_TODO.md; Phase 4 not authorized by these results.

## AGY independent Phase 3 acceptance & remediation — 2026-12-02

Overall Phase 3 independent audit verdict: PARTIAL pending independent BridgeDev verification of AGY fixes (`src/upstream/{mod.rs,admin.rs,installer.rs,http.rs}` and added tests in `tests/{product_features.py,plugin_marketplace_identity.py}`). Corrected candidate ELFs (`../phase3e-agy-audit/release/veyl` SHA-256 `0b51bd3dcf7bffe662705204bc1f18f911ea7acb34c7e856e0497608f65d7916`, `../phase3e-agy-audit/hooks/veyl` SHA-256 `6a12683c2497222d5e92cb06de340c7e5f0d25daf33912e2b12c0f51243acc84`) pass Clippy (`dev`/`test-hooks`/`release`), release Rust (`199/199`), release matrix (`32/32`, `186` passed / `1` intentional skip), twice-run crash hooks (`26/26`, `257/257`), supplemental matrix (`6/6`, `33` passed / `4` intentional skips), V7 (`8/8`), M8 clean replay (`29/29`, after 1 preserved intermittent `test_04_detached_pause_retry_and_cancel` uncertainty in `closure-m8-run1-intermittent-fail`), REA hardening/ELF deps, unchanged allocation ceilings (`2112/5675/10815/3308` B), and read-latency TOST (`1.0177`, CI90 `[0.9809, 1.0559]`; `rss_nonincrease_established: false` vs cold-cached `3D` preserved with `smaps` verification). Evidence root: `../phase3e-agy-audit/`. Prior BridgeDev snapshot `../phase3d-desktop/` left untouched. No commits, pushes, or production changes.

## 3A-3 registration-bound outbound OAuth — 2026-12-02

PARTIAL checkpoint on d710e4e07739f1829420e1af0759c4245af293bc; Phase 2 owner closure and 3A-1/2 local results unchanged. New CLI registrations persist a validated 128-bit random lowercase hexadecimal registration_id; exact interrupted registration retry preserves a published ID. Include identity in provider fingerprint, OAuth credential binding and per-principal credential sidecar lookup. Legacy definitions without the field retain their prior format/credential behavior; no automatic migration or deletion. Existing static bearer/private CA sidecars and installer/manual registration paths are not yet generation-fenced; do not claim general credential lifecycle completion. No new dependencies, services, or privilege changes.

RED exact retained 3A-2 release db4867a3d46895d448dd00f40ac97b34a2c7757d21ca95cd7ba0ce5bc44b85ef: mx68j9l2-hsmf0m exit1, three failures (old access token dispatched, old refresh succeeded, old sidecar overwritten). Initial red mx68b7l9-sene6d had an assertion-shape KeyError on the successful response; corrected negative assertion explicitly handles absent optional isError. GREEN guarded debug test-hooks build mx68g1ft-43ekfk exit0; exact retained ELF ../phase3a3-registration/hooks/veyl SHA256 9f167f870288b1025da5ed7a3bc0f7774cd681dd946f6945a7f053cf215bc31e verified copy mx68jo5j-cvo0ov. mx68h76n-whliva exit0: OAuth1/1, policy crash11/11 (six real SIGKILL boundaries). Expanded final mx68iebh-gdju1h exit0: OAuth1/1 with old sidecar unchanged, fresh sign-in, restart and second remove/re-add, isolation17/17, product9/9, guarded all-target test-hooks Clippy -D warnings. git diff --check passed. Tests expanded after debug build; production Rust unchanged since build. No new release ELF or performance result, no locked independent acceptance run. System/project bootstrap and Rust engineering routing read; rust-skills pinned 0e94a9e517cb2539bfd30694f5d785f610c27374. Existing local-only guarded_cargo.py edit preserved. Verified shared NTFS bind still mounted (mx68831u-qyecg8); no mount change, fstab change or production service change. Candidate remains uncommitted.

Next: finish 3A-3 (legacy and static bearer lifecycle, route/trust and reflected-secret negatives, OAuth credential-publication crash/rotation and active removal/cancellation checks), then guarded release and milestone footprint gates before advancing 3B. 3B–3D and full matrix remain pending; independent acceptance deferred to final completed scope.

## 3A-2 isolation and limits — 2026-12-02

Local targeted PASS, not independent Phase 3 acceptance. Phase 2 owner closure fb9d665 remains controlling. Six intended red cases on exact prior NTFS release 2b51944012c89232297f139b8ff1ea2c8070bca9517cc101601fe2015e98e840: ambiguous underscore delimiter, deep schema, external schema reference, duplicate hidden declaration, oversized aggregate catalog, repeated crash launch. Existing namespace and policy gates retained; server IDs ending in underscore now fail closed (legacy ambiguous IDs require operator rename). Retain 4096-byte individual schema bound, 32-level schema traversal, local fragment references only, reject duplicate declarations before filtering, 48 valid tools and 64KiB projected catalog, reviewed REA-only discovery exception. No broader wire or output allowance. Lazy in-memory bounded provider-generation cooldown, 1/2/4/8/16/30 seconds, no pool/timer/replay, reset on success or atomic policy replacement. First version incorrectly throttled normal timeouts and descriptor-scoped worker denials; raw failures retained and corrected. Scope deliberately limited to unscoped stdio transport/startup failures; ordinary timeout/cancellation and scoped admission failures must not poison provider health. Generation here is policy-file identity, not durable registration nonce; durable registration identity and HTTP credentials remain 3A-3. No added dependencies/persistence/unsafe or sandbox relaxation.

Exact guarded release mx67lwz6-zq81ow exit0, SHA256 db4867a3d46895d448dd00f40ac97b34a2c7757d21ca95cd7ba0ce5bc44b85ef. Debug backoff unit2/2 and all-target Clippy -D warnings mx67jycy-kh40ak exit0. Final mx67qzpr-ulgheb exit0: isolation17/17, product9/9, upstream workspace4/4, workspace jobs3/3, outbound OAuth1/1, active removal1/1 (35 total). Exact REA PIE/NX/full RELRO/stack protector present, no RPATH/RUNPATH; FORTIFY unknown, CET disabled. Thirty randomized paired idle/read trials vs exact 3A-1 retained release: RSS median12448/10936 KiB (paired delta CI95 [-1618,-1412]), PSS10352.5/8842.5, Private_Clean9874/8352, startup .9198915/.9701205 ms. No review tripwire crossed; no generalized improvement claim. Read equivalence ratio .9815901 CI90 [.9246963,1.0419845], PASS under [.9,1.1]. Evidence ../phase3a2-isolation/{red.log,red-extra.log,first-results.json,*first.log,final-release.cargo.jsonl,targeted-receipt.json,*.final.log,hardening.json,footprint.jsonl,release/veyl}. Previous NTFS migration check independently from this checkpoint: corrected release 193/193, Clippy and runtime/plugin lifecycle PASS; original temporary bind restored after reboot; no fstab edit. Local-only guard change remains uncommitted, excluded from milestone commit. Final matrix must include all new tests, full release and twice hooks plus remaining prescribed checks; no independent review until completed scope. No production service changes. Next 3A-3.

## 3A-1 complete (local verification) — 2026-12-02

Phase 2 is COMPLETE by owner decision fb9d665; no further Phase 2 gate. 3A-1 lifecycle checkpoint e96820b now has real policy transaction interruption and active-removal evidence. Added test-hooks-only pauses in existing PolicyFile::commit_edit, restricted to upstream markers at before_publish, after_publish and after_audit (before marker removal). No new production persistence behavior, authority, dependency, process pool or release flag changes. tests/plugin_policy_crash.py exercised all six real SIGKILL cases (register/remove x3) in two rounds of 11/11 cases, zero skips, correct pending marker gating of startup/status/wrong command, exact retry, valid chain, no plugin launch while denied, no stale grants after re-add. Debug hook guarded build mx60aaxi-z4wm1w exit0, 1m14s, SHA-256 81a3964c0882b034b8e41d470786fc1a4ca63a235d5f8976936c445de3c12614. Round runs and feature-enabled all-target Clippy -D warnings mx60ccq0-60h4ve exit0. Red test against uninstrumented 3A-1 release correctly failed missing crash boundary. Existing uninstrumented 3A-1 ELF b3cb0262947986cf5414d62c8733d8c6b99eecdf7048c5f02ade919ed9ae5243 unchanged; no forced rebuild solely for test-only edits. New tests/plugin_active_removal.py explicit ActiveRemoval.test_remove_waits_for_admitted_worker_and_drops_grants passed on both release and dev hook mx60g5cy-vvd3rv exit0. Real admitted worker observed before operator removal, removal blocks on shared policy lease until worker ends, after commit zero matching children, same-session removed call JSON-RPC unknown-tool denial, re-register + enable without grant yields Upstream tool not granted; no new child, verified audit. Initial fixture incorrectly expected a tool result when removed and later expected an RPC error for re-registered ungranted server; both raw failures retained, corrected assertions test distinct exact protocol denials. Existing bounded admitted call may complete prior to policy commit; not a claim of immediate interruption at request time. No auto replay, stale grant or survivor observed. 56 external pins verified, manifests unchanged. Evidence ../phase3a1-policy-crash/{red.log,build.jsonl,receipt.json,crash-1.log,crash-2.log,active-removal-*.log}. Feature-only hook adds no shipped code; previous 30-pair footprint and read equivalence remain applicable to unchanged exact ELF. Final matrix must explicitly include plugin_lifecycle.py, plugin_policy_crash.py on release hooks twice, and active-removal on both profiles. Local 3A-1 complete; independent Phase3 acceptance deferred to final completed-scope review. Advance 3A-2 isolation and limits; Phase4 mandatory deployment boundary unchanged.

## Owner closure of Phase 2 — 2026-12-02

**Phase 2 COMPLETE (owner accepted). Phase 3 candidate development authorized.** The owner explicitly closes Phase 2 and directs continuation without another review or benchmark. Independent functional/security verification at 0d2b62f8df4efb476267605333c5f4dc998f609a is accepted; the sole outstanding strict paired allocation comparison is superseded by the owner-approved bounded allocation criterion in COS_PHASE3_DESIGN.md. All candidate samples satisfy unchanged ceilings 2112/5675/10815/3308 B and medians <= same-trial reference maxima. Recomputed independent 42/18/18 raw trials without rerunning; restore positive pairs +9 and +384 B and both binaries' variability remain recorded; cause not established. The original paired failure remains historical evidence, not rewritten as a pass. This is owner closure based on independent evidence, not a newly issued independent reviewer certificate. No remaining Phase 2 development blocker. All seven accepted Phase 4 deployment deferrals remain mandatory before promotion. Phase 3A-1 checkpoint e96820b verified locally (5 lifecycle and 16 existing regressions, Clippy and footprint); actual policy crash hooks and in-flight revoke/re-add coverage remain open within Phase 3, not Phase 2. No production change. Earlier pending-gate statements below are historical and superseded by this decision.

## Phase 3A-1 registration and lazy stdio checkpoint — 2026-12-02

Candidate-only continuation authorized by owner; independent Phase 2 acceptance still PARTIAL (paired allocation disposition pending despite amended arithmetic). Preserve prior independent review below verbatim. No independent Phase 3 acceptance or production promotion.

Added local operator mcp-servers register-stdio (explicit enabled:false, no grants or execution) and status ID (metadata only); reuse existing PolicyFile audited commit, catalog, stdio one-shot Bubblewrap worker and grants. Legacy add-stdio semantics retained for compatibility, explicitly a CoS deviation. Existing remove clears grants, re-register does not inherit them; tested new calls after disable/remove, not claimed in-flight generation/cancellation coverage. No new persistence format, background pool, daemon, dependency, build flags or permission expansion.

Release build mx5zpm7r-jtukmk exit 0, 3m49s, exact copied release ../phase3a1-lifecycle/release/veyl SHA-256 b3cb0262947986cf5414d62c8733d8c6b99eecdf7048c5f02ade919ed9ae5243. Initial three red tests on Phase 2 retained red.log. Initial release lifecycle had 2 pass/1 fixture error: successful upstream responses may omit optional isError; corrected test handles optional false, no production change. mx5zy76z-7gs6os exit 0: lifecycle 3/3, product_features 9/9, upstream_workspace 4/4, upstream_workspace_jobs 3/3, normal Clippy --all-targets -D warnings exit0. New expanded lifecycle mx603uf0-2z6uky exit 0: 5/5, zero skips, covers disabled registration/probe/status without launches, explicit enable/grant, cross-client denial, actual child observation and fresh instance, zero resident worker after demand, disable/remove/re-add stale grant denial, unknown/duplicate/corrupt config denial, audit unavailable no edit, exact local_operator intent/success for lifecycle and no argument/token leakage. Existing durable interrupted policy states simulated before/after publish, wrong command/read/admission denied and exact command recovers. This is deterministic state-injection, not actual SIGKILL; real policy transaction crash-hook coverage remains pending. Current source/test fingerprint 17aae0afcf4cc599f3ea4e4b6b66ef7f45dc6ba0921f70b4c85ac986c0a56235; tests extended after release build, production Rust unchanged since that build, not claiming fresh build from final test-input fingerprint. No unnecessary rebuild requested. 56 external pins checked; manifests unchanged. Logs under ../phase3a1-lifecycle/.

Footprint mx601nbp-e1c7d6 exit0: two 30-pair balanced AB/BA CPU6 runs, read-only disabled feature fixture, 500ms idle, same-snapshot smaps_rollup, prior Phase2 exact SEC-04 and v0.9.3 matched reference. Phase2/candidate medians RSS10036/10074 KiB (paired +44 CI95 [10,64]), PSS7946/7974, Private_Clean7464/7496, startup1.103758/1.012211 ms; v0.9.3/candidate RSS9068/10248 (paired +1186 [1114,1300]), PSS6968/8152, Private_Clean6492/7672, startup1.009032/1.057792ms. Maximum candidate RSS10508 KiB; no absolute25MiB or per-milestone1536KiB tripwire. Fresh vs v0.9.3 relative RSS exceeds +3% soft target, no improvement claim. Baseline startup outliers (Phase2 max70.043731ms, v0.9.3 max22.328489ms); retain scheduler/raw events, no exclusions, no causal inference. Read TOST 210 groups/8400 reads per binary/run: Phase2 ratio .994969 CI90 [.952423,1.039416], v0.9.3 ratio1.035587 CI90 [.991354,1.081793], both inside [.9,1.1]. Raw logs and full distributions phase2-footprint.jsonl, v093-footprint.jsonl, *-summary.json; script milestone-footprint.py derived from previous same-snapshot method, original unchanged. Reporting only; not final full Phase3 matrix.

Next: real crash-hook coverage for reused policy transaction and active revoke/re-add fencing before declaring complete 3A-1; 3A-2 inventory confirms existing 48 tool/65536 frame/4096 schema bounds, offline stdio worker, cancellation, per-client qualified names and duplicate checks. Add targeted negative controls for collision, invalid/oversize discovery and response, stale authorization, timeout teardown and bounded failure backoff before changing code; no rewrite. Final matrix once after last completed milestone, independently reproduce before promotion. Phase2 allocator disposition pending; Phase3 local lifecycle functional results green, independent acceptance pending. No production service changes.

## Independent SEC-04 delta review — 2026-12-02

**SEC-04 PASS; Phase 2 independent acceptance PARTIAL, Phase 3A blocked by strict allocator paired assertion.** Exact reviewed commit 0d2b62f8df4efb476267605333c5f4dc998f609a descends from 5e98963; source manifest and fingerprint ca34ee7ff116f2552cc1f0e653fa02be6920fe69ccc73582318f80e03d45e4ba verified. Release SHA-256 9a5d7eeec6b1c744d247766787211a591ed19d0fc42c5f8180f14ce5acc96fda, hooks dc80255e2e3184ca7c8a730697360450f4c1605da0e8521093b1d66354c8a384. Guarded build returned matching cached artifact (fresh=true, not forced clean rebuild). Changes limited to three Rust audit/mutation files, test and six docs, no dependency/admission changes. Independent UID1000 evidence ~/.local/share/veyl-development/candidates/phase2-audit-independent-uku0cs0l/. mx5ygvly-lct071 exit 0: old ELF two intended RED, corrected release 4/4, hooks 8/8 (including four actual SIGKILL cases), frozen V7 8/8, 56 pins verified before/after. mx5yhotu-6vdope exit 0: guarded release build, full Rust release 193/193 zero ignored, normal/release Clippy -D warnings, REA inspections. mx5yhxlw-u7x0s6 initially failed one TimeShift inventory assertion because reviewer stripped XDG_RUNTIME_DIR, disabling Scopes::detect; retained failed log. Restored only actual local runtime prerequisite; mx5yk9hg-n1uw4s exit 0, combined affected release 65/65 and hook 78/78 with initial green checkpoint suites. mx5ymhig-vr68rm exit 0: actual old-ELF ledger then new-ELF append preserves exact prior bytes and valid chain; Standard write/patch stage intent/success both standard/false, native write/patch all four runtime/staging records native_yolo/true. Standard historically has two records rather than four; no extra runtime pair required by SEC-04. Audit-unavailable denial and crash recovery passed. Probe source inventory differs only in the expected four instrumentation files.

Allocator raw review mx5yib7a-2jk7yc exit 0 independently recomputed first +26 B restore regression, revised +9 B capture observation, and disclosed fixed diagnostic replay with zero positive deltas. Accept diagnostic as retained evidence, not erasure of earlier red. One independently planned full replay mx5yl2jm-4vtzbx exit 1: all four absolute ceilings met exactly (2112/5675/10815/3308 B), 42 text pairs and 18 each batch/auto, no omissions, capture/batch/auto max paired delta 0. Restore baseline 40x5675, 1x5666, 1x5291; candidate 41x5675, 1x5291; two positive pairs 16384 B pair 2 BA +9 B, 65536 B pair 7 AB +384 B (raw observations mx5ylvmh-8b2sbm). Absolute candidate maxima unchanged and reference variation observed on both binaries; no demonstrated increased ceiling. Strict zero-positive-pair gate nevertheless fails, preserve raw allocator-independent-result.json and logs. No repeat to seek green; resolve measurement contract explicitly (owner-approved bounded ceiling/variation disposition or deterministic measurement design), not infer a production defect from a lower reference. Existing performance decisions apply to earlier exact ELF; no new loaded/read TOST or mutation latency gate required by this narrow review because audit additions are confined to mutation metadata, no added ledger transaction/fsync or changed admission. Not a claim of remeasured latency. Seven accepted Phase 4 deployment deferrals remain mandatory. Phase3A stays blocked under current strict criterion; no source change, promotion or commit by reviewer.

## SEC-04 audit attribution correction — 2026-12-02

Preserved independent final verdict as docs-only e1c81d4de708d96b51417b7caf07d4583b0fcc82: loaded-worker performance and seven Phase 4 deployment deferrals accepted; all historical red assertions retained; concrete remaining SEC-04 all-records audit mode invariant. No Phase3A, no production promotion. Original old ELF remains immutable, SHA 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91.

Narrow correction: MutationJournal carries admitted ExecutionMode rather than legacy bool; audit sink derives canonical mode using existing audit_mode mapping (Standard standard/false; native Yolo native_yolo/true; legacy persistent legacy_scoped_yolo/true; Broad broad_yolo/true). Disabled/requested are rejected. All live mutation intent/outcome records, including durable stage records and Standard-only project checkpoint/CoS patch/image journals, receive explicit fields before sealing. No permission/admission changes, StageProof/schema/version changes or old ledger rewriting. Separate stage_cleanup recovery event remains based on original verified proof, not inferred mode after revocation; legacy record APIs unchanged. No new dependencies or unsafe. Files: src/tools/mutation.rs, src/security/audit.rs, src/security/audit/ledger.rs and tests/mutation_audit_modes.py only, plus docs.

RED: two new direct native/Standard write/patch attribution cases failed on exact old release (mx5km3uo-ms1yw9 exit 1, red.log), missing yolo field on verified stage. First corrected candidate 7ae5585815e858bf87064ed41a3c18e7ead0bc3e43061601a4b4420bde92effd and hook 1864c6bc2bf90aef3b3ef5da7db012a4db9c5aa9988e382ba514a4b9e18a17ac passed affected matrix mx5koh6t-h47oao exit 0 and legacy/V7 tests, but first matched allocator gate mx5kxts0-lwum1a exit 1: capture 2112, restore 5701 (+26), batch10815, auto3308. Preserve entire first run at ../phase2-audit-attribution-first/ (artifact paths relocated from original directory; first probe a5351850e5fc8ce1c25783d14b087986a0c316f504d6a7454a953e59295ca0b4 remains separate). No threshold change. Repaired directly attributable allocation increase by borrowing mode metadata until verified ledger snapshot acquired, then materializing both fields before existing hash seal/append; no change to canonical persisted encoding or fsync/recovery. Revised exact instrumented probe 9be6c5ac5aac1a92acbc77d0cf125a3baea3c2e4a76a86d10fedab04d4c60665 at ../allocator-phase2-audyy-preview/veyl, matched length and same old 2A probe, exact four-file instrumentation diff. Revised 42 paired capture/restore +18 each batch/auto, mx5l37nl-jcsdec exit 1 solely because one old baseline capture sample measured 2103 while candidate 2112; all candidate captures 2112, all revised restores 5675, batch10815, auto3308; restore/batch/auto zero positive paired delta, all four maxima equal ceilings. Original 42-pair retained baseline values all2112. One fixed 42-pair diagnostic replay with unchanged script and binaries, no exclusions/threshold change, preserves prior reference observation: capture all2112 both, restore max5675 both (candidate min5291), zero positive per-pair regression; diagnostic strict pass. Full raw second report remains red under pairwise comparison, not erased; no demonstrated new capture-code regression (capture code unchanged), reviewer must dispose baseline variation. No repeat of accepted loaded-worker/read-only benchmark; older accepted results refer to prior exact ELF, no claim remeasured on new one.

Rebuilt final correction release 9a5d7eeec6b1c744d247766787211a591ed19d0fc42c5f8180f14ce5acc96fda at ../phase2-audit-attribution/release/veyl (unmodified guarded release profile, no test-hooks or allocator instrumentation); hook ELF dc80255e2e3184ca7c8a730697360450f4c1605da0e8521093b1d66354c8a384 at ../phase2-audit-attribution/hooks/veyl. Guarded build fingerprint ca34ee7ff116f2552cc1f0e653fa02be6920fe69ccc73582318f80e03d45e4ba. Fresh verification mx5l88sc-oi7ekl: new release 4/4 (native/Standard write and patch, read runtime tags, audit-unavailable denial unchanged target/ledger, no stages); hook build 8/8 incl actual SIGKILL before rename in four native/Standard write/patch combinations, exact pending intent mode, restart cleanup after native revoke, unchanged original target/ledger prefix and verified chain; Rust release 23 focused cases (5 journal, 13 mutation/operator, 3 ledger/chain, 2 legacy stage recovery) all zero ignored; affected release 65/65 (checkpoint26, TimeShift9, CoS patch10, provider8, CodeMode6, image6); affected hook 78/78 (39/11/9/9/10); normal/release warning-denied Clippy exit0, unchanged frozen V7 8/8 bound to new ELF; fresh REA PIE/NX/full RELRO/stack-protector/no RPATH/RUNPATH, FORTIFY unknown/CET disabled. Existing frozen identities 56/56. New unit test checks old ledger prefix, exact mapping of all four modes, deny disabled/requested without append. Evidence ../phase2-audit-attribution/{stages.json,extra-stages.json,mode-release.log,mode-hooks.log,allocator-summary.json,allocator-text-diagnostic-summary.json,allocator-text-diagnostic-plan.json,allocator-text-diagnostic.log,build-fingerprint.txt,release.cargo.jsonl,hooks.cargo.jsonl,current-mode-v7/report.json,rea-*.log}. All targeted commands in retained run.py/extra-run.py. Not a fresh entire Phase2 matrix; reviewer requested affected-invariant delta. Do not mark original frozen legacy selector-based assertions as passed. Independent reviewer to reproduce new SEC-04 controls, check exact new source/ELF and ledger compatibility, accept diagnostic allocation evidence, then record final independent verdict. Accepted loaded performance and seven deployment deferrals remain recorded; Phase3A blocked pending independent PASS, no production changes.

## Independent Phase 2 final disposition review — 2026-12-02

**PARTIAL — performance accepted, deployment cut line accepted, audit invariant still open.** Reviewed clean 5e98963cb8ee0550502cf2a36aba917e87d1efd2, exact unchanged f368889 release SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91. UID1000 preflight mx5k43hg-08y4l0 exit 0, no production Rust/assets/manifests/build inputs changed since f368889 (test adapters and docs only). Independent process mx5k57oa-t6vaji exit 0: all 66 disposition rows match original failure identity/type; independently recalculated both raw runs (30 + 120 pairs, balanced seeded AB/BA, 100 positive finite samples per binary per pair, original input hashes, exact median/p95 order statistics and 10,000 paired bootstrap resamples). Original INCONCLUSIVE remains historical; fixed 120-pair confirmation accepted: p50 ratio 1.01160204 CI95 [.97350611,1.04787285], p95 1.01606143 CI95 [.96558937,1.06785038]. Both upper bounds <1.10; raw SHA-256 ef251ad8ed2ed6c71d776f1140a6f9c88ed1cce501687db12290f426a5f1a34e. No additional benchmark repetition justified on this unchanged ELF. Previous independent strict read-only TOST, allocator, Rust/integration/crash, Clippy and hardening results stand.

Accept the seven explicit Phase 4 environment-dependent deferrals in COS_PHASE2_FINAL_DISPOSITION.md as a development-only cut line, not passes or waivers. All remain mandatory on the promotion candidate in genuinely isolated authorized deployment fixtures; browser failures at different readiness stages remain unresolved, not evidence of a regression or success. Historical 66 failures retain their original results; accept retirement of obsolete selectors and the documented successor coverage, not blanket waiver of surviving invariants. Remaining exact historical coverage limitations remain visible.

Concrete unresolved invariant: frozen locked_yolo_service.test_06_yolo_audit_logging (SEC-04) requires explicit mode marking on every relevant write/read audit record. Independent fresh layer replay mx5k91q7-5w4zyu exit 0 verifies all 56 pins and both exact ELF hashes before/after, then reproduces on both v0.9.3 and Phase2: write runtime intent/success yolo=true/effective_mode=native_yolo; both staging intent/success lack both fields; read runtime tags correct; audit-unavailable mutation denied, bytes preserved, chain verified. Layer diagnostic success is not all-records success. Source root cause: src/tools/mutation.rs call_inner lines 355–360 computes journal yolo using PersistentYolo | BroadYolo, omitting active ExecutionMode::Yolo (src/core/capability.rs audit_mode maps it to native_yolo); MutationJournal::record lines 639–655 therefore uses record_stage; src/security/audit.rs record_stage sets yolo=false, and recent() reads effective_mode directly. This is an inherited audit attribution defect, not demonstrated privilege escalation, audit bypass or new Phase2 regression. It is not an environment-dependent deployment test and cannot be silently waived. Preserve frozen suite, history and old ledger bytes. Narrow next checkpoint: correct mode propagation from admitted execution mode into native mutation staging records, add focused Standard/native write/patch positive and fail-closed negative controls with exact current effective mode, verify audit/recovery compatibility and affected regressions on rebuilt candidate. Do not restore obsolete permission modes, alter admission, or change unrelated source/dependencies. Independent Phase2 PASS remains withheld until this surviving invariant is resolved or the owner explicitly approves a revised contract through independent review. Phase3A remains gated; no promotion. Reviewer made documentation-only updates to HANDOFF.md and STATUS.md; no commit or production change.

## Final narrow Phase 2 scope checkpoint — 2026-12-02

See [COS_PHASE2_FINAL_DISPOSITION.md](COS_PHASE2_FINAL_DISPOSITION.md): all 66 historical raw failures individually matched to prior dispositions/current coverage, all 15 M8 registry roles, seven explicit proposed Phase 4 deployment deferrals. Previous predefined 120-pair loaded benchmark frozen PASS (p50 upper 1.04787285, p95 upper 1.06785038); original inconclusive retained, no further replay. Fresh read-only browser package mount corrected missing executable but candidate and baseline remain red at DIFFERENT readiness stages (dashboard visibility/page discovery). Private daemon preflight confirms UID65534 root mapping and no real manager/cgroup. Real deployment tests deferred, not passed. Current unified_yolo 8/8; supplemental strict native audit all-record tagging assertion fails identically on both exact releases (staging metadata lacks mode). Separate runtime mode tags, chain verify and audit-unavailable mutation denial controls succeeded on both. Initial missing-overwrite probe failure retained. No production source/test/pin change. Independent certification PARTIAL pending reviewer acceptance of historical/surviving-invariant dispositions, fixed 120-pair confirmation and deployment scope. No Phase3A implementation or promotion.

## Phase 2 follow-up: independent reconciliation and bounded loaded-worker confirmation — 2026-12-02

Independent reviewer report (owner supplied) on clean 1d6883ddc3a87ff179e62804b28e42bd71447d73 / unchanged f368889 release SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91: accepts historical FULL and sandboxed Broad selector retirement with immutable V7 successor 8/8 and adapter controls 12/12. Prior independent 192 Rust, 120 integration, 210 crash, 2 scoped, 6 dashboard, both Clippy, source and hardening confirmed. Historical 330 cases 264 pass/66 red/0 skips, zero new failure identities, 56/56 input identities. Reported additional pending M8: Shared OAuth 16/16, diagnostics backpressure 2/2, updater compatibility 4/5 (14 journal fault boundaries passed), TimeShift 8/9 and upstream workspace jobs 1/3 due inherited diagnostic/inventory mismatches against v0.9.3; current TimeShift 9/9 and upstream 3/3 independently green. These are reviewer receipts, not new same-agent executions. Actual shared/diagnostic/timeShift/upstream results and helper provenance read from ../../phase2-reconciliation-review-kGEIPD6V; updater result is reported in supplied independent report (not independently reread here). Old runner superseded by hash-bound adapter. No production source repair inferred from these historical failures.

The separate pinned loaded-worker benchmark uses published v0.9.2-beta ELF 69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd, not Phase2's matched v0.9.3 base. Original 30 pairs at CPU6, 96 goals, three concurrently running real Standard workers; p50 ratio .97936323 CI95 [.90407302,1.05872024]; p95 ratio 1.00276701 CI95 [.90368920,1.10878058], verdict INCONCLUSIVE, exit 1. Independently examined all raw pairs, p95 log-ratio SD .2909322. No demonstrated regression; selected one new fixed 120-pair confirmation based on estimated 95% half-width .0521 vs .104 at n=30. Predeclared plan persisted before running, no optional stopping, no exclusions, same unmodified pinned benchmark and original product_features helper, both exact hashes checked before/after, same CPU6/seed271828, same goals/worker count and strictly <1.10 upper 95% bound for p50/p95. Process mx5htjhz-0mvtl0 exit 0. New p50 ratio 1.01160204 CI95 [.97350611,1.04787285], p95 ratio 1.01606143 CI95 [.96558937,1.06785038], PASS under frozen non-regression rule. 120 fresh pairs, 12,000 measured reads per binary; original 30-pair inconclusive evidence retained, not overwritten or pooled. Independent recalculation mx5i3mlh-mnk6hi exit 0: all 150 paired raw rows, 100 finite positive samples per process, exact medians/p95 order statistic, balanced seed and bootstrap intervals, both original and confirmatory verdicts reproduced. Evidence ../phase2-loaded-confirmatory-120/{plan.json,raw.jsonl,result.json,receipt.json,recalculation.json,stderr.log}; raw SHA-256 ef251ad8ed2ed6c71d776f1140a6f9c88ed1cce501687db12290f426a5f1a34e; original raw SHA 8d2a416c713cc5ece46d1871801fe61fd3923f5e613e177c4af408cfb73e8e07. Loaded idle RSS median 10072/13008 KiB, PSS 7988/10926 KiB; active RSS 10404/13288 KiB, PSS 4766.5/6009.5 KiB (older v0.9.2 vs candidate). Distinct loaded/history workload and older baseline, not matched disabled-feature milestone RSS; no improvement claim or silent RSS waiver. Prior read-only strict TOST and allocation results unchanged. Independent reviewer must accept the confirmatory result; do not repeatedly rerun to seek green.

Additional pending suites exercised in disposable unprivileged bwrap mount/user/PID/network/IPC/UTS namespaces with only read-only /usr, selected runtime identity/config files and exact fixture inputs; private /tmp, /run, HOME and loopback, no host home or user-manager socket. Actual preflight verified UID1000, distinct net namespace, no real manager, loopback bind; no sandbox relaxation, provider downloads or production modifications. Marketplace mx5hzedh-5zzf2i aggregate exit 1: 2/3 attempted frozen cases pass (auth/CSRF/confirm/URL negatives; malicious archives, integrity, local npm/PyPI dependency closure, rollback, cancel, skill and recovery), zero skips. Browser case timed out waiting DevToolsActivePort before UI assertions; unchanged v0.9.3 baseline failed identically in same isolated namespace. This is an unresolved browser-environment blocker, not evidence of valid UI behavior. Real REA/rust-anything and sequential-thinking download/install cases (2) not attempted. Evidence ../phase2-marketplace-isolated/{preflight.log,results.json,*case logs}. Browser sandbox remained enabled.

Managed tailnet mx5i1ce0-0cabz8 aggregate exit 1: eight named frozen synthetic cases, 7 pass/1 red/0 skip, on exact Phase2 hook ELF 1d262ee9965fb7109e5fbf12e7845bdea3a69b7a929abdb8ccf55eb6bc535a75, original pinned old v0.9.2. Independently pinned managed_tailnet and shared_oauth fixtures plus helpers extracted from independently recorded 39d83cffccdb025ecca5d0fcc99ccb8a919a2571; extra dedicated_issuer_migration helper digest recorded, no frozen file edits. Seven green cases include stopped identity adoption, persisted/foreign route refusal, foreground login/child safety, SIGKILL recovery, released OAuth/goal/job receipt preservation through real update, and owned-daemon migration/recovery/safe return using fake LocalAPI. Only failure test_managed_policy_blocks_updater_downgrade expects format-check text, but version guard correctly refuses the old 0.9.2 binary first. Fresh exact v0.9.3 comparison reproduces identical frozen failure; separate supplemental negative controls on uninstrumented release and v0.9.3 verify exit 2, expected refusal, installed binary/policy/compatibility aliases byte-for-byte preserved. mx5i2erz-2xas2k exit 0, original frozen assertion remains red. Evidence ../phase2-managed-isolated/{plan.json,results.json,preflight.log,raw logs}, ../phase2-managed-downgrade-review/{baseline-frozen.log,supplemental.py,results.json}. Two real cases not executed (unauthenticated distribution tailscaled and real systemd preflight); cannot claim entire managed suite passed.

Remaining: the two frozen nested-systemd upgrade/recovery programs contain actual systemctl --user stop mcp-gateway.service in finally. Never run them against the real user manager. Existing service/BridgeDev cgroup and real /run/user/1000 manager must not be repurposed; use an explicitly authorized, genuinely isolated disposable guest/manager with no host bus, state, sockets or forwarded credentials, and verify exact old/new bundle identities. Marketplace browser needs a compatible isolated browser environment without disabling its sandbox; real provider downloads must be separately authorized and confined. Real tailscaled/systemd cases need corresponding isolated prerequisites. These tests remain unexecuted/unresolved, not waived. Independent reviewer must dispose of their applicability and remaining historical diagnostics, and accept the fixed 120-pair loaded confirmation before explicit Phase2 PASS. Phase3A remains gated. No source/dependency/profile changes or new builds required for docs-only receipt update. Production PID188671 and its tailscaled PID188674 still present after all test processes completed; no candidate processes remained in inspection mx5i2w0i-h8q37m. No production service stop/restart, package install, provider downloads, push or promotion.

## Phase 2 corrected acceptance replay — 2026-12-02

Current policy contract reconciliation, not independent certification. Recovered separate review process mx5fr1po-r08izz exit 0: 38-suite matrix (120 release, 210 hooks, 2 scoped, 6 dashboard), 192 Rust zero ignored, both Clippy profiles exit 0, source manifest verified before/after. The original f368889 implementation and review worktree remain unchanged. Candidate-side adapter fix c5847e89150bcc531774467de3c1862b04ef1b02 and current-mode replay c813f59918c219d3eac09db6c0f1a50525b55441. Fresh guarded release from c813f59 (fresh=false) reproduced original exact SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91; clean source manifest 62edfb671b9c1f8fac7ed0a3184be0222e92b38dd3d259c8c57f0a5705dd388b, fingerprint 603028153e46069bc3ca7c8e0183d286c542f3fee306e788969cc178b9e84521. Fresh prepared locked Rust and hook artifacts succeeded. Corrected full locked runner mx5gqxeu-9wmrx1 exit 1 (release rebuild and preparation exit 0, actual suite aggregate exit 1). Exact report ../phase2-repair-verification/locked-receipts/report.json, source identity/receipts and logs in same evidence root. All 34 suite exit/count/skip records match historical M8 exact-locked report; case-by-case comparison mx5gzyo2-yhq45w exit 0, locked-case-comparison.json: 293 legacy 228 passed/65 failed, 37 Step 1 36 passed/1 failed, total 330 cases/264 passed/66 failed/0 skipped, all 66 (suite, failure type, test name) identities unchanged, zero new failing cases. This is not a pass and not a proof that every current invariant is covered. Three-mode before/after digest in actual report matches the intended ELF. Prior wrong-binary invocation is corrected, not concealed.

Disposition evidence: TWO_MODE_ACCEPTANCE.md, LEGACY_FAILURES.md and M8_HISTORICAL_CASES.md already explain the 65 historical cases under published two-mode contract e09ea9e. V7 is the independently authored immutable successor, 8/8 twice and current permission-mode regression 5/5. Mapping for frozen three-mode: test_01 scoped migration -> V7 test_02 real schema migration/no silent native grant, permission_modes migration; test_02 mode selection/FULL confirmation -> V7 test_03 native confirmation/refusal of separate FULL plus independently reproduced gate3_operator CLI assertions; test_03 disabled client -> V7 test_03/test_04 disabled migration/re-enable Standard and revocation; test_04 containment -> V7 test_01/test_03 actual offline sandbox/failure and explicit ordinary-UID native access plus unchanged secondary client; test_05 persistence -> V7 test_03 actual restart and live downgrade; test_06 legacy enable refusal -> preserved historical test failure on wording and additional current exact-ELF negative controls on schema 1 and 4, exit 2 with policy and audit bytes unchanged (mx5gw2pu-synm9g exit 0, legacy-enable-negative-controls.jsonl). The older separate FULL/sandboxed Broad selector and re-enable-preserves-native assumptions are superseded, not restored. Other 59 historical cases retain their prior individual disposition and evidence; current V7 checks core consent/isolation, Standard fail-closed, replay, audit anchors, runner teardown and recovery, and full independent Rust matrix includes 9 operator tests. No automatic waiver for an assertion whose underlying security invariant is still applicable.

Old Step 1 durable-goals failure test_independent_review_requires_signed_check_and_operator exactly reproduced; the old generic job grant is insufficient by design for scoped Standard review. Existing M8 independently registered replacement test and fixture identities replayed unchanged against exact Phase 2 hook SHA-256 1d262ee9965fb7109e5fbf12e7845bdea3a69b7a929abdb8ccf55eb6bc535a75. mx5gz1mb-ngjlcn exit 0: durable_goals 11/11, goal_runner 13/13, scoped_orchestration 3/3, independent_scoped_probe 2/2, total 29, zero skips. Original 15 M8 pins verified before/after, copied exact four registered files and Step1-pinned product_features helper. Evidence ../phase2-repair-verification/m8-replacement-replay/results.json and raw logs. Current replacement reviewer requires scoped review_run, exact read-only snapshot and signed proof; race/claim fencing exercised. These are replayed independent-authored fixtures, not a new independent reviewer verdict.

Measurement replay mx5gnw5k-itqx0x exit 0: exact retained instrumented 2A/candidate probes matched source/4 expected changes and equal path lengths, 42 paired text samples and 18 each batch/auto: 2112/5675/10815/3308 B, 0 B positive regression. No probe in uninstrumented release. Exact v0.9.3 SHA b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5 and exact Phase2 release, matched historical guarded build settings rechecked, CPU6, 30 randomized AB/BA pairs in each run, 210 groups x40 reads per binary, original pinned read-equivalence ratio 1.0246206 CI90 [0.9973063,1.0526831], supplemental smaps_rollup ratio .9890707 CI90 [.9503469,1.0293723], both inside [.9,1.1]. New supplemental runner preserves original benchmark assertions, adds same-snapshot rollup RSS/PSS/Private_Clean; SHA in supplement-sha256.txt, original pin unchanged. Rollup medians baseline/candidate RSS 11130/11040 KiB, PSS 9054/8965 KiB, Private_Clean 8560/8468 KiB; paired median RSS -38 KiB CI95 [-124,54], no improvement claim. Old higher RSS observation remains historical, no tripwire crossed in new measurement. Startup original min/median/p95/max baseline .773137/.865347/.99039145/1.068676 ms candidate .845633/.924348/1.0819475/1.668427; supplemental baseline .767641/.8674515/1.0065721/1.01732 candidate .859332/.920062/1.09118825/1.816213. No multi-ms spikes, no excluded samples; paired median startup delta +.057516 ms and +.0373965 ms respectively. Raw complete distributions/events in footprint*.log and summaries. REA exact ELF confirmed required PIE/NX/full RELRO/stack protector/no RPATH/RUNPATH, FORTIFY unknown and CET disabled. No flag/profile/dependency changes, no active services modified.

Remaining scope decision: all 66 historical failures and their successor coverage are now reproducible and explicitly recorded. Preserve original independent pins/results; independent reviewer must decide applicability and certify current-policy successor and surviving invariants for exact f368889 ELF, not declare historical runner green. M8 pending registry has 15 identities; four specific reviewer/goal/scoped suites were executed here, other entries remain pending disposition. Historical runner and alternate benchmark are distinct contracts. Real systemd service update/recovery tests that can stop mcp-gateway.service are not authorized on the active host; real marketplace install/browser/managed tailnet fixtures require separate safe scope review. Other unexecuted pending M8 tests are not counted as passes. No independent acceptance or Phase3 implementation claim. Phase3 design remains ready, start only after separate reviewer records explicit PASS for exact subject in HANDOFF.md. No production change, root controller, version bump or promotion.

## Current two-mode acceptance reconciliation — 2026-12-02

The live TWO_MODE_ACCEPTANCE.md and M8_HISTORICAL_CASES.md already identify the frozen three-mode gate as historical under the published two-mode contract e09ea9e88001ee487f3611ae5cfa29f1055d0fb4. The 65 historical red cases still require explicit independent disposition, not deletion or relabeling as passing. No production permission change. Located original independent AGY V7 test and gate_fixture.py under ../../unified-yolo.oBzNBOeR/agy-two-mode.BkjEbfWl, registered in that candidate's agy-audit-logs/AGY_TWO_MODE_SHA256SUMS. Actual SHA-256 pins ca825c312844f8fdce5c3f72f93de91131571d1e5f3b515d48ef385f6153274e and 96f78d08c24fc120f7cbda22ceecd10fcb2757acc64114671a739806e1a4587c, respectively. Migration baseline sibling single-binary.WbADoDZC/release-0.6.1-beta/veyl SHA-256 b534c40338a9a52e2d9e7805ee551051bbb88ce0655cbffdc23d37b9ffea9a39; new exact f368889 release 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91.

V7 unchanged 8/8 and current tests/permission_modes.py 5/5, zero skips, mx5gharc-0b61d0 exit 0; ../phase2-current-mode-replay/{v7.log,permission-modes.log,receipt.json}. Covers Standard confinement/offline and genuine bwrap failure, real legacy scoped/FULL migration, disable/re-enable to Standard, confirmed native execution, live downgrade, stale authorization replay, audit anchors/tampering, local jobs/PTY/process-tree teardown and durable goals, interrupted policy recovery. New candidate-side replay_two_mode_v7.py validates original registry/test/fixture and both ELF hashes before/after, stages copies, passes both exact binaries explicitly, reports eight required cases and preserves historical locked result separately. No external pins or fixture edits. Five new adapter integrity tests and six existing binding controls passed; real V7 adapter rerun 8/8 mx5gki2s-j1wm59 exit 0, ../phase2-v7-adapter-replay/{report.json,suites.jsonl,locked_two_mode_v7.log}. This is a same-agent replay of independent-authored inputs, not a new independent certification. Independent process mx5fr1po-r08izz recovered exit 0: complete 38-suite matrix, 192 Rust zero ignored, both Clippy profiles, source manifests intact. Prior review worktree untouched.

Acceptance package now includes executable-bound V7 replay. Historical three-mode 0/6 on both v0.9.3 and Phase 2 remains recorded; V7 is replacement evidence for applicable current invariants, not permission to silently waive the entire historical suite. Independent reviewer must record scope/disposition, remaining locked results and performance gates before Phase 3 code. RSS remains reporting-only with owner tripwire. No production changes.

## Phase 2 acceptance adapter correction — 2026-12-02

Status: PARTIAL; Phase 3 implementation remains gated. Independent review process mx5fr1po-r08izz in ../phase2-independent-x8ofyu32 reported MATRIX_PASS 38 suites and exit 0 for its matrix (120 release, 210 hook, 2 scoped, 6 dashboard by its reviewed inventory), source checks before/after succeeded; Rust release verification still running at inspection. Reviewer reported earlier root read-only discovery incident and transient system-job fixture initialization failures; this correction uses UID-1000 guarded BridgeDev ordinary process route only, no privilege changes. Original review worktree and evidence untouched.

Corrected candidate-side tests/run_locked_acceptance.py: frozen locked_three_modes.py reads VEYL_BIN with historical installed fallback, which previously could test the installed v0.9.3 instead of the selected candidate. The runner now explicitly binds the staged veyl path with selected release SHA-256 (or prepared debug receipt hash when no release selected), checks absolute regular non-symlink executable identity by digest before invocation, rejects conflicting environment override, records before/after digest and rejects changed subject. New tests/test_locked_acceptance_binding.py 6/6, including actual subprocess env/receipt checks, tamper and override negative controls, and mocked main routing for both release/debug. Job mx5g3hzi-i3jkod exit 0; no locked test/harness/pin changed. New adapter SHA-256 b3886787cc81f368be67d0946018e9e66dc41b20a05eaf1e067f888e1f100ca6; regression test SHA-256 363cf7a26fe90b49ea98daf06359923d88912428d4f14c399d0d07ff87e12301. Candidate-side test input changes alter the guarded fingerprint; original build-time source manifest and historical adapter pin remain immutable. Any fresh prepared artifact must use the corrected checkout and new receipt, not reuse an old source-identity receipt. Rebuild/reverify under guarded Cargo before accepting that checkout; do not contend with the independent review's active build. Production Rust, assets, manifests and original f368889 ELF unchanged.

Actual locked three-mode comparison with corrected binding: exact Phase 2 SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91, suite exit 1, 6 failures/0 skips (mx5g174y-z0ctnz exit 1). Matched v0.9.3 SHA-256 b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5, suite exit 1, 6 failures/0 skips (comparison driver mx5g24yy-y34d2k exit 0, not suite success). Before/after hashes identical for both; frozen pins rechecked. Job mx5g2n24-xxp0d4 exit 0 confirms same six assertion names and messages. Raw logs and JSONL receipts ../phase2-binding-correction/{receipts,baseline-receipts}/locked_three_modes.log and suites.jsonl. Inherited contract mismatch: test_01 expects legacy yolo enable success; current CLI refuses. test_02/test_03/test_05 expect mode set on older policy without migration; current CLI requires migration. test_04 ignores failed mode-setting return code and attempts outside-workspace read under Standard; denied, as expected for actual unchanged policy. test_06 expects old refusal wording. No successful locked acceptance; do not classify identical baseline failure as a pass, weaken security, or silently drop the frozen suite.

Required next: independent reviewer/locked-contract owner resolve historical three-mode contract against current accepted policy, preserve old test/hash/failure evidence and explicitly authorize any separately pinned successor or scope decision; do not edit locked assertions. Complete independent Rust/Clippy, locked applicable suite execution, M8 review contracts, allocator/hardening/read equivalence and RSS reporting. No Phase 3 code until independent PASS for exact subject in HANDOFF.md. Owner RSS waiver remains unchanged. No production change, privileged command, version bump or promotion.

## Phase 3 design-only checkpoint — 2026-12-02

[COS_PHASE3_DESIGN.md](COS_PHASE3_DESIGN.md) records the owner-prioritized 3A upstream/plugin lifecycle and contracts, 3B Linux native boundary (Windows/Termux deferred), 3C optional provider adapter with Rust fake only (real browser deferred; no approval automation), 3D Sway-first minimal required local operator workflow (desktop control deferred), and Goals/Jobs scheduling mapping without a daemon. Includes goals/non-goals, security/footprint, tests, exit criteria, cut lines and final matrix. New feature implementation is NOT started. The only remaining Phase 2 implementation blocker is independent locked acceptance, not the owner-waived RSS optimization target. No independent PASS has been recorded in HANDOFF.md. Stop at the implementation gate; first future action is separate Phase 2 acceptance for f368889 and exact ELF. First 3A checkpoint must report matched RSS/PSS/Private_Clean and review tripwire before proceeding.

## Phase 2 independent acceptance handoff — 2026-12-02

[Acceptance package](COS_PHASE2_ACCEPTANCE_PACKAGE.md) identifies the unchanged f368889 implementation and exact release/hook ELFs, manifests, 39 legacy/Step 1/three-mode and 15 separate pending M8 pin hashes, replay inputs/commands, strict gate results and remaining reviewer work. Pin integrity checked only; independent execution not performed. All independent items unverified. The RSS waiver applies to feature work only; strict file-read equivalence, allocator/security/test gates remain. Do not begin Phase 3 implementation until a separate ChatGPT reviewer records Phase 2 PASS in HANDOFF.md for this subject.

## Owner decision — 2026-12-02

[RSS budget](COS_RSS_BUDGET.md): disabled-feature idle-RSS nonincrease gate **waived by owner for feature work**, not erased or reported as a success. 12,170 KiB vs 11,150 KiB (+9.15% difference of medians), below 25 MiB but above +3% optimization target. Review hold if disabled-feature median exceeds 25 MiB or one matched milestone adds >1.5 MiB; all milestones report RSS/PSS/Private_Clean, startup and read latency. Security, allocator ceilings, read equivalence, crash recovery, tests, Clippy and hardening remain strict. Phase 2 functional candidate is unchanged. Sole remaining Phase 2 implementation gate: independent locked acceptance by ChatGPT; prior same-agent reproduction is not that acceptance. Phase 3 design may proceed, implementation remains forbidden until independent acceptance explicitly recorded in HANDOFF.md. Order 3A upstream/plugins, 3B Linux platform, 3C optional browser contract, 3D required Wayland. Phase 4 consolidated independent audit/promotion checklist; Phase 5 optimization only on owner request. No production promotion. Prior 2026-12-01 report retained as historical evidence.

## Phase 2 clean-HEAD reproduction and footprint gate — BLOCKED (2026-12-01)

Verified implementation HEAD f368889d4e0a27cbd77b2ad7f404c610ea42d38c (tree d8a30ddaf316696a1c3507925b697dfd8a057aab), base v0.9.3 9c1c030b03c917e8d2bdf0373dfbf479ef793cc7. UID 1000 exclusively via BridgeDev. Clean preflight mx4s0er1-6lxqqi exit 0. Recovered guarded Rust/Clippy job mx4r80sa-am2w4v exit 0: release 192/192 (53 library, 117 gateway, 3 parity/NightShift, 9 operator, 6 onboarding, 4 mutation; 0 ignored), normal and release --all-targets -- -D warnings both exit 0. Full clean-build reproduction mx4s2cmo-qxe8vb exit 0. The benchmark process exit is NOT the performance acceptance result.

Artifact provenance: ../phase2d-clean/veyl SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91 (same as original ../phase2d-strict/veyl); guarded release invocation cache-validated artifact fresh=true, after release test compilation on committed source. Recompiled hook ../phase2d-clean-hooks/veyl SHA-256 1d262ee9965fb7109e5fbf12e7845bdea3a69b7a929abdb8ccf55eb6bc535a75 (same original, fresh=false). Clean before/after, identical guarded source fingerprint df9f860f642eda664d7e4128f0ce8ed41b521e35840f931a0cb6cf1ae2431c99, complete tracked-file manifest ../phase2-clean-verification/SOURCE_SHA256SUMS SHA-256 b7ca75254ed73ff89ac61a2048e5c366e61063f50604fc776c1cbf03cbcbe432. Subsequent documentation-only commit does not alter guarded compilation inputs; separate final documentation manifest recorded. No probe instrumentation in the committed source or release/hook ELF.

Fresh 38-suite integration matrix ../phase2-clean-matrix/results.json exits 0, exact per-suite match to reviewed original (mx4sb2w5-yk93wc exit 0). 120 release cases passed (one command crash-only case explicitly excluded and run both hook rounds), 105/105 twice crash recovery, 2/2 scoped receipts, 6/6 dashboard. Direct milestone counts: 2A read/find 9, patch 10, command 10, session 5 = 34 release, 29 hooks per round; 2B Code Mode 2 Rust/6 release/9 hooks per round; 2C human requests 2 Rust/5 release/9 hooks per round; 2D image export 3 Rust/6 release/10 hooks per round. Shared foundation checkpoint 26 release/39 hooks each, provider-turn 8 release/9 hooks each. Other shared/legacy release suites: TimeShift 9, product features 9, standalone image 4, OAuth image 2, workspace dashboard 2, OAuth reauthorize 1, OAuth upstreams 3, OAuth scopes 1 plus prior OAuth fixture replay 1, legacy workspace jobs 3. All hook suites zero skipped. Original Node reporter count parser failure remains in earlier raw receipts, corrected invocation and new whole matrix succeeded. No assertions weakened.

Fresh REA exact release PIE/NX/full RELRO/stack-protector evidence, no RPATH/RUNPATH, FORTIFY unknown, CET disabled. Both Cargo manifests byte-identical to v0.9.3, both production crate roots forbid unsafe code, no new unsafe allowances, no dependency/version changes. Build and REA receipts in ../phase2-clean-verification/; earlier independent locked acceptance not replaced by these same-agent local reproductions.

Allocator PASS: freshly built development-only ../allocator-phase2-imgxx-preview/veyl SHA-256 ba43e5a7ea414a189dcb46c04bb708346d09f8ba80008cf71d64f179f8cc79ba; reference ../allocator-phase2-sessx-preview/veyl SHA-256 7ad9db1e135091da0e99cbd005332ca2cc9e7e61ca6956b640f2efafe5fbcd4c. Same executable path lengths; candidate source copy differs by exactly four expected instrumentation files. 42 paired manual trials capture 2112/2112 B, restore 5675/5675 B; 18 samples each per binary batch restore 10815/10815 B, automatic capture 3308/3308 B. Zero byte maximum regression for each operation and within all ceilings. Auto fixed four-path inventory 256 KiB/4 MiB/64 MiB content size. Call-region allocations only, not full process or kernel. Five raw allocator logs and allocator-summary.json retained in ../phase2-clean-verification/.

Footprint: freshly compiled exact baseline archive (312 Git blob identities verified mx4s2sta-x9ea3h exit 0), ../phase2-matched-baseline/veyl SHA-256 b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5. Baseline and candidate uninstrumented, same Rust/Cargo 1.100.1 and guarded release flags, Cargo config SHA-256 2331387b98cea4e6b84551d8f0ce7402e913d24fefbe1bd40b57f505d94d65e2, no flag environment overrides. Source-specific build fingerprint differs intentionally. CPU 6, 30 randomized AB/BA process pairs, only read_file granted, 500ms post-handshake idle, pipe readiness events, 210 groups per binary x40 reads each, paired log-ratio TOST at alpha .05 using 30 process pairs (not pseudoreplicated 8400 independent samples).

- Idle RSS FAIL: baseline min/median/p95/max 10880/11150/11302.2/11356 KiB; candidate 11776/12170/12507.4/12628 KiB. Paired median +1058 KiB, 95% bootstrap interval [+918,+1188]. Every candidate observation exceeds maximum baseline. Do not claim improvement or no regression.
- Startup measured, not equivalence-certified: min/p25/median/p75/p95/max baseline 0.855366/0.91349425/0.992435/1.1717985/1.88674515/4.082848 ms; candidate 0.867426/0.990913/1.114318/1.26911675/2.31444195/3.004851 ms. Paired median difference +0.0612355 ms, 95% CI [-0.025334,+0.2472265]. Largest baseline spike pair 5 4.082848 ms (0.74295 scheduler wait, 1.128107 main runtime); largest candidate pair 16 3.004851 ms (0.471024 scheduler wait, 2.020339 main runtime); pair 26 2.9391 ms (2.430676 spawn, 1.444958 scheduler wait). Variability consistent with observed spawn/scheduling delays, no unique causal proof, no exclusions. No old 15–16 ms polling cluster. All 60 raw startup observations, event timings, context switches and load averages retained.
- Read latency equivalence PASS for this fixture: 210 sample medians per binary, baseline min/median/p95/max 0.242261/0.26353425/0.301097625/1.7133955 ms; candidate 0.2435555/0.26674225/0.29272245/0.315315 ms. 8400 individual measured reads per binary. Paired geometric ratio 0.9691004345, 90% CI [0.9010992919,1.0422332595], inside predefined [0.90,1.10]; lower bound close to threshold. No improvement claim. Raw footprint.log and footprint-summary.json retained; summary extraction mx4sgtek-emf5sd exit 0.

Targeted RSS attribution: 12 additional AB/BA pairs CPU 6, same ELFs, before and after handshake, /proc/pid/smaps groups, job mx4shwsy-y0uevk exit 0 and summary mx4sis8q-7k0gja exit 0. Post-handshake paired median r-xp ELF RSS delta +932 KiB (baseline/candidate medians 7664/8486), r--p ELF +150 KiB (1106/1248), heap 100/100 KiB, anonymous mapping 68/68 KiB, other file 2144/2144 KiB. Pre-handshake executable delta +1176 KiB and read-only ELF +214 KiB. ELF .text section +792464 bytes, .rodata +35920 bytes, .data.rel.ro +11480 bytes. Dominant measured cause resident file-backed code/data, not heap or idle worker allocation; exact per-function/link layout attribution and solution not established. Raw rss-attribution.jsonl, rss-attribution-summary.json and readelf sections retained. No source changes, flags tuning, cache-dropping, or threshold relaxation attempted.

Step D BLOCKED: disabled-feature idle RSS is a real regression and remains unfixed. Startup improvement/equivalence not established (measurement and spike investigation complete). PNG-only export compatibility and pinned image crate iCCP strict validation coupling still require separate review/acceptance; independent locked reproduction remains outstanding. Do not start Phase 3 design or implementation. Next: bounded code-size/resident-page attribution across milestones, isolate unnecessary cold feature code in hot startup/dispatch layout, measure exact same-profile candidate, preserve security assertions and rerun failed gate then full matrix after any fix. No production promotion, root controller, restart, service installation, push/merge/publish, or version bump.

## Phase 2D — bounded local PNG export (2026-12-01)

Implemented for a deliberately narrow, fail-closed format subset; final combined matrix and independent reproduction outstanding. Step A preflight mx4q8hbq-ektwtw exit 0 UID 1000, HEAD 2d582048c95803dd81d6af07e6d4f60d47958bc8, clean tree and v0.9.3 manifests. 2B bc9f229758d4c17a3fc1abf9dc52dd25f84c7e0e: 2 Rust, 6 release, 9 hooks, 3 legacy; Clippy zero (mx4mexs5-qzt354 Clippy succeeded before fixture failure; mx4mj1ll-n2qgmj corrected integration/hook run exit 0). 2C 2d582048c95803dd81d6af07e6d4f60d47958bc8: 2 Rust, 5 release, 9 hooks, 3 legacy, Clippy zero (mx4ms5gr-3rgrsq and strengthened restart fixture mx4ndri6-bz504i exit 0). Existing tests explicitly deny self-resolution, reject corrupt authenticated records without overwriting them, reject duplicate/out-of-order/conflicting transitions, isolate foreign clients/sessions, and preserve terminal immutability. Corruption fixture restores its preserved valid copy, not automatic repair. No cleanup changes required.

save_image: explicit opt-in, authenticated provider turn, existing read/write/checkpoint/usage grants, Linux managed Standard, descriptor-contained inline base64 or existing local file, 512 KiB compressed cap, matching .png, explicit overwrite false by default, existing parent only. Static non-interlaced 8-bit RGB/RGBA PNG, <=4096 per axis, <=4 Mi pixels, <=32 MiB decoded, limited metadata. Original validated bytes unchanged. No browser/network, provenance assertion, other image formats, animation, parent creation, OAuth widening, or per-session exclusive ownership of shared workspace files. Counters account compact JSON bytes, not image file I/O bytes. Decoder worker isolated offline, 128 MiB address space, 2s CPU, 4s capture deadline. Full framing CRC, complete zlib/Adler validation and exact raw row size via pinned image crate PNG iCCP API on synthetic private validation envelope, then bounded pixel decode. This unusual dependency API coupling and narrow compatibility subset require independent review. Existing view_image unchanged. Durable provider pre-turn checkpoint, audit stage identity, anonymous staging fsync, link/parent sync, atomic rename and directory fsync; recovery cleans staged names and signed restore prunes newly published files.

First permissive ELF caa113309b7377ee3d12a1f715e729b77bfa88d3224d15a361bd279ed4e10c3c rejected despite passing targeted tests: malformed repaired JPEG, WebP and PNG acceptance reproduced (mx4qlsy4-n9lzzw, mx4qmftq-03qyty). Detailed deviation and strict format gate in COS_PHASE2_TOOL_AUDIT.md. Initial compile/Clippy issues corrected (mx4qfbag-tmixw8, mx4qfwp3-ibuvzk, mx4qshp4-rlavoa). Strict release ../phase2d-strict/veyl SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91, receipt ../phase2d-strict-cargo.jsonl, mx4qtu0z-bkzdyf exit 0: 3 Rust, 6 release, 3 exact legacy cases, normal warning-denied Clippy. Strict hook ../phase2d-hooks/veyl SHA-256 1d262ee9965fb7109e5fbf12e7845bdea3a69b7a929abdb8ccf55eb6bc535a75, receipt ../phase2d-hooks-cargo.jsonl. mx4r0nlw-9j7tt9 first hook run 8/10, two pre-publication fixture errors expected a state field for existing exact no-op restore response. Corrected fixture to assert empty preview changes and exact no-op response while retaining stage cleanup, absent target and unchanged Git assertions; failed cases 2/2 then 10/10 hooks mx4r4hqn-gty4nf exit 0, four actual SIGKILL boundaries. No production Rust changes after strict build. No existing test weakened.

Final combined matrix, matched-build footprint, allocator and REA pending; Phase 3 blocked until every required item verified. No production changes, version bump, push/merge/publication or independent acceptance.

## Phase 2C — inert human request/status workflow (2026-12-01)

Implemented, targeted tests pass. Explicit ask_user_to_run and user_request_status grants, managed Linux Standard, authenticated provider session, isolated client/session ownership, no OAuth or preset widening. Commands are inert text, never executed. CoS open/done/skipped replaced by pending/approved/denied/cancelled/timed_out; terminal immutable, timeout 1..86400 seconds (default 3600), expiry at startup and on subsequent registry operations, no timer daemon. Max 20 open/60 retained per session; capacity fails closed rather than evicting terminal records, additionally bounded by existing registry byte/session limits. Duplicate pending command/workdir returns original request. Relative contained workdir, 8192 command bytes, 300 purpose/constraint bytes, max 10 expected paths of 500 bytes. Metadata only via openat2 O_PATH and fstat, symlink/hardlink/special/protected targets unchecked, no content. Existing HMAC authenticated session registry with atomic fsync/rename/parent fsync, durable terminal state/operator UID. Local operator CLI human-requests list/resolve requires private config, non-root matching real/effective UID, exact client digest/session/request and --confirm; no remote decision endpoint. No dashboard UI yet, no browser or remote working folders, no CoS automatic eviction or exact error equivalence. Operator is trusted local UID; no resistance to arbitrary outside same-UID/FULL host compromise claimed. Polling does not authorize or execute anything.

Recovered prior UID-1000 job mx4ms5gr-3rgrsq exit 0: normal warning-denied Clippy, 2/2 Rust, 5/5 release and 3/3 exact legacy inventory, 9/9 hook tests including four actual SIGKILL boundaries on request creation and local decision before/after durable publication. Prior check mx4mpqbc-dj1rtx exit 0. Release ../phase2c-release/veyl SHA-256 492c5fe4e85f43df8e7a67e35433be4bf7918e31d6495cd237c8936dff3ae9e9, hook ../phase2c-hooks/veyl 02487eb2ff3f9b85c885d82f25d73af23eeaa5f79796162e38a992739ac6b649. Guarded receipts ../phase2c-{release,hooks}-cargo.jsonl. Recovered live branch and hashes via mx4ncfua-9nmq4j exit 0; strengthened restart expiry test to inspect durable state before any MCP recovery or operator poll, no Rust changes, fresh 5/5 and 9/9 mx4ndri6-bz504i exit 0. No existing assertion weakened. Remaining 2D and single final verification matrix, independent reproduction and operator acceptance outstanding. No production change.

## Phase 2B — native structured Code Mode (2026-12-01)

Implemented, targeted tests pass. Explicit exec opt-in; Linux managed Standard, verified provider evidence and independent read/write/rewind grants. Ordered read_file/write_file only, max 32 steps/16 write paths, literal relative paths, prior text references and equality conditions. 64,000-byte input and 40 KiB aggregate/serialized output, 20s maximum admission/operation deadline (also bounded by evidence expiry), 2s cumulative evaluator elapsed budget, individual evaluator RLIMIT_CPU 2s, RLIMIT_AS 32 MiB, no core. Existing offline Bubblewrap and descriptor-root broker, evaluator receives no workspace/credentials, does not execute user code or launch tools, and broker independently validates resolved arguments and live policy per step. No loops, shell/process, networking, dynamic code, JavaScript, nested exec, agents, session_finish or other tool invocation. Process/fork-bomb requests are rejected at grammar admission; no actual fork bomb executed. Signed read/batch sequence advances for exec-only clients. Per-program durable binary checkpoint plus pre-turn capture. Known failures/timeouts restore verified modified paths; unrelated earlier same-turn changes retained. Uncertain publication or revocation refuses unsafe restore; hard crashes require signed explicit checkpoint recovery. Already-started filesystem operations and rollback can exceed the cooperative deadline. No general JS parity or transactional guarantee for unrelated external writers.

Exact release ../phase2b-final/veyl SHA-256 6449b23e4c6e66c56b26490dcbfdae8ee995af0e49a4b43f7bc141e67d4378ba; guarded receipt ../phase2b-final-cargo.jsonl. Normal warning-denied Clippy and 2/2 Rust code-mode tests completed in mx4mexs5-qzt354 before its release fixture failure. Earlier 4/5 release run mx4m5a5a-ke5z5z failed on old authorization conversation after grant change; corrected fresh conversation, mx4m9xny-tbjj55 exit 0. Added signed-read regression and fixed missing existing rewind prerequisite in its fixture (no production permission change). mx4mj1ll-n2qgmj exit 0: targeted correction 1/1, full 6/6 Code Mode release, 3/3 exact legacy inventory, hook 9/9 including both actual SIGKILL boundaries and live evaluator timeout/PID identity teardown and rollback. Hook ELF ../phase2b-hooks/veyl SHA-256 b1fd85dae3b59bd8c4d9d44a77f299a73caf6ad9d1e5ea68694c974b5b24b260, receipt ../phase2b-hooks-cargo.jsonl. No existing assertion weakened. Remaining 2C, 2D and single final regression/allocator/hardening/footprint matrix; independent reproduction outstanding. No production promotion.

## Phase 2A — negative-control cleanup (2026-12-01)

Implemented, targeted tests pass (test-only cleanup). Reviewed e565f74..2b119300: exactly four documentation files (+13 each) and tests/upstream_workspace_jobs.py (+8/-2); no Rust, Cargo, locked-test or hash file changes. Removed lines were the regex-derived NATIVE inventory expression and tools=sorted(NATIVE), not assertions. The replacement still explicitly grants session controls in the legacy fixture but checks exact inventory plus each denied call. OAuth harness correction was invocation only. No locked external tests or pins changed by this work; their independent reproduction remains outstanding.

Strengthened tests/cos_sessions.py within the existing seven cases: correctly signed foreign-client recovery with the actual primary cursor is denied; foreign plan stays separate; session_finish checks all observed newly created descendant PID/start-time identities including zombies and two tagged children, not just argv; agents rejects spawn, message, finish and delegate. Existing invalid statuses, duplicate in_progress, terminal mutation denial and usage isolation assertions retained. Prior UID-1000 targeted job mx4lkyda-sf9n0g exited 0: 5/5 release and 7/7 hook (both SIGKILL publication boundaries). mx4ll7md-oswdy4 exited 0: 2/2 Rust and normal Clippy. Fresh normal and release warning-denied Clippy mx4ls7xh-7ds9oa exited 0. Preflight mx4lrwe6-8kd0sq exited 0 under UID 1000, exact 2A binary unchanged, Cargo manifests identical to v0.9.3. No production changes or independent certification.

## Phase 2A — final completed-scope verification (2026-12-01)

Implementation commit e565f74ffc66f3701bb6aa210e15e3e2ccc73615. Full Phase 2 remains PARTIAL: 2B Code Mode, 2C human request/status, and 2D generated-image export not implemented under the stop rule. Independent BridgeDev reproduction by the operator remains pending; no overall certification or production readiness claim.

- Exact release ../phase2a-session-preview/veyl SHA-256 4018251835c4002677a75740fb8d6285312c60ad5e3c70d2e2f479d523e0e815, guarded receipt ../phase2a-session-release-cargo.jsonl. Hook ELF ../phase2a-session-hooks/veyl db2e4a8c666fb097740898a8a307f56690c346a05014ba07298d594b6bf8489a. Full Rust release 185/185 (53 library,110 binary,3 parity,9 operator,6 onboarding,4 mutation; 0 ignored) and warning-denied normal/release Clippy mx4kwl0y-utpnk3 exit 0. No Rust input changes after that run.
- Initial integration matrix mx4kxebu-rcrgn0 exit 1: legacy catalog-derived fixture accidentally granted all newly added session tools and expected unconditional discovery; OAuth scripts were invoked without required positional ELF argument. Fixed fixture only (not production code): retain exact inventory assertion, explicitly grant the four new tools without automatic provider policy and additionally assert each remains hidden and denied. Targeted workspace jobs 3/3 and TimeShift 9/9 mx4kzgms-4t0sy9 exit 0; workspace dashboard 2/2, OAuth image 2/2, OAuth reauthorize 1/1, OAuth upstream 3/3 mx4l0yhf-t5y7ua exit 0. Corrected full release integration rerun mx4l1leg-6dipsn exit 0: 103/103 non-dashboard cases (includes old Phase 1 OAuth fixture replay), 6/6 dashboard (1 Python + 5 Node). Command crash-only case skipped on release, executed on hook ELF. Rust/clippy and REA results use unchanged Rust source; not rerun after the fixture-only correction.
- Hook matrix mx4l270i-42zozz: both rounds succeeded (39 checkpoint + 9 provider-turn + 11 patch + 11 command + 7 session cases each; 154 executed, no skips). Initial process exit 1 only because final scoped-receipt runner required VEYL_CONTINUATION_CRASH_TEST=1; corrected invocation mx4l4ywl-3mxi1c exit 0, both scoped receipt cases. Crash recovery includes actual SIGKILL before and after session plan publication. No assertions weakened.
- Fresh REA mx4kxmqq-ey2ceg exit 0: ../phase2a-session-hardening.json, ../phase2a-session-elf-dependencies.json, ../phase2a-session-rust-binary.json; exact hash, PIE/NX/full RELRO/stack protector enabled, RPATH/RUNPATH absent, FORTIFY unknown, CET disabled. 3 needed libraries and 166 imports, no dependency issues reported. Not a full exploitability audit.
- Matched-path allocator probe ../allocator-phase2-sessx-preview/veyl SHA-256 7ad9db1e135091da0e99cbd005332ca2cc9e7e61ca6956b640f2efafe5fbcd4c. Isolated source copy checked exactly four instrumentation source differences, 111-byte path length match, same Cargo manifests/build.rs and fixture correction, mx4kycp1-ukxx1i and mx4l1w7u-z04bzf exit 0. Baseline prior command allocator ELF 55bd14842f541a9f1e6a61afc3a1b09a35480bd7ffcd64f4f33bd0b170085495; manual capture 42 paired trials 2,112/2,112 B baseline/candidate, manual restore 5,675/5,675 B, batch 18 samples 10,815/10,815 B, auto capture 18 samples 3,308/3,308 B (256 KiB/4 MiB/64 MiB fixed four-file content). All samples meet unchanged ceilings, zero regression. O(1) for content size, not path count or whole process memory. Raw ../phase2a-session-{text,batch,auto}-allocator.jsonl; receipt ../phase2a-session-allocator-cargo.jsonl.
- Footprint paired benchmark mx4l60sq-aqh6q8 exit 0, script ../phase2a_session_footprint.py, raw ../phase2a-session-footprint.jsonl. Exact released baseline b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5; exact release candidate above. 30 balanced randomized AB/BA pairs CPU 6, 700ms post-handshake idle, 100 measured 4KiB reads after 10 warmups, only read_file granted; 10,000 bootstrap median resamples. Baseline/candidate medians (95% individual median CIs), paired median difference (95% CI): RSS KiB 11106 [10988,11148] / 9596 [9530,9656], -1484 [-1502,-1398]; startup ms 15.727 [1.010,16.161] / 16.242 [16.226,16.279], +0.339 [0.065,15.183]; per-trial read median ms 0.3941 [0.3198,0.4642] / 0.4123 [0.3062,0.4731], -0.0463 [-0.1169,0.0798]; read p95 ms 0.8183 [0.7409,1.1053] / 0.9105 [0.5651,1.1017], -0.0151 [-0.2633,0.1806]. Off-feature RSS criterion satisfied in this fixture. Startup polling granularity and very wide paired interval prevent a strong startup-equivalence claim; read latency intervals span zero, so no established improvement or regression. Not independent reproduction. Do not extrapolate to all workloads or provider token accounting.

All executions through BridgeDev UID 1000; no root controller, package/dependency changes, production changes, service restarts, delegation, push/merge/publish or version bump. Prior command artifacts preserved. Final source manifest ../PHASE2A_SESSION_SOURCE_SHA256SUMS generated from clean committed tree; verification receipts and benchmark scripts remain outside Git.

## Phase 2A — session controls (2026-12-01)

Implemented, targeted tests pass. Scope: update_plan, session_finish, usage and read-only agents complete the requested 2A bounded Linux contract; no claim of literal CoS runtime parity. Separate explicit grants only; managed Standard, automatic checkpoint policy, exact signed provider/transport identity, no OAuth/native preset widening. New durable fields share the existing HMAC registry and atomic fsync/rename/directory-fsync publication; older records without these fields still load. Plan validation uses strict status enum, one in-progress step, bounded UTF-8 bytes and rejects unknown fields. Finish quiesces owned ephemeral sessions before publishing terminal summary and denies further signed mutations/reopening; recovery/status remain available. Legacy durable jobs are outside this lifetime contract. Usage accounts admitted signed calls after opt-in, compact JSON argument and result bytes (not wire bytes/tokens), current client authorization binding, session/turn/request counts and local registry/plan/evidence limits. No inferred provider quota, telemetry, or historical/unsigned traffic; result counters can lag admission after interruption. Signed batch calls count once. Agents lists owned registry sessions and status only, never delegates/spawns/messages. No CoS finish hold, queued user messages, exact token metrics, worker family control or provider signer. Byte limits rather than Unicode character limits, synchronous durable registry admission may serialize requests with usage enabled.

References: CoS v2.1.57 7b1bfad; rust-skills 0e94a9e selected serde-default-compat, serde-deny-unknown-fields, type-enum-states, err-result-over-panic, own-borrow-over-clone, test-no-tautological. Agent/rewrite skill pins verified; reducing-entropy guidance consulted, specific rewrite rule not loaded. UID 1000 preflight and scope lock above. Existing command ELF preserved; no repeated prior command matrix before this change. Initial guarded check rejected duplicate --offline (wrapper owns offline/locked), then invalid nested module import; corrected and check --all-targets mx4khf44-pn77ss exit 0. Normal warning-denied Clippy mx4kk7iq-azpajf exit 0. Guarded targeted Rust 2/2 and Python release 5/5, mx4klew7-0lb1bz exit 0. Release ../phase2a-session-preview/veyl SHA-256 4018251835c4002677a75740fb8d6285312c60ad5e3c70d2e2f479d523e0e815; build receipt ../phase2a-session-release-cargo.jsonl. Hook ELF ../phase2a-session-hooks/veyl SHA-256 db2e4a8c666fb097740898a8a307f56690c346a05014ba07298d594b6bf8489a; mx4krpgb-davons exit 0, 7/7 including SIGKILL before publication and after durable publication. Positive recovery, exact old/new plan and request sequence, live child teardown, terminal mutation denial, cross-client accounting/registry isolation, no spawn, malformed plan and unsigned/forged proof denial. No production changes, root controller, dependencies, delegation, push, merge or publish. Accepted residual risks and Phase 3 deferrals in scope lock.

Stop rule: close 2A local milestone, run Step 5 on the completed scope. 2B full Code Mode (including confined orchestration and rollback), 2C operator-only request workflow, 2D generated image export remain incomplete and not implemented. Independent reproduction and promotion remain outstanding.

## Phase 2A — ephemeral CoS command execution (2026-12-01)

- Result: command implementation and release fixture gate PASS; full milestone 2A remains PARTIAL. Candidate branch `candidate/cos-project-checkpoints`, unchanged HEAD `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7`. UID-1000 preflight `mx4i2mj7-xasdhq` exit 0; exact prior `../phase2a-move-final/veyl` SHA-256 `af122eed4bb52d2baa2f303c5bda2edc8a61e89f10514525036208a37b6880ae` preserved. Old ELF rejects new explicit command grants (`mx4izfea-r4d5ie` exit 0). Pinned CoS 7b1bfad, Rust skills 0e94a9e, agent skills 1e0a8ef and rewrite-rs 3401e96 consulted; exact anti-panic-expected and anti-format-hot-path rule filenames absent. No dependencies or packages added.
- Separate opt-in `cos_exec_command` / `cos_write_stdin` grants, advertised as exec_command/write_stdin. Dual command schemas use oneOf; legacy command/argv/cwd/timeout_seconds, job_status and restart-surviving job receipts unchanged. Managed static Linux Standard, one approved workspace, independent read/write/action grants; no automatic YOLO/OAuth or upstream grant expansion. Strict cmd XOR cmds (1–20), workdir, tty, yield_time_ms, max_output_tokens, shell and login; int32 session_id and optional chars/poll budget. Bash/sh only, 64 KiB aggregate command, 4 KiB stdin frame, bounded per-stream capture (max 1 MiB total, tighter policy limit), explicit omission/truncation, chunk/session/exit/wall-time/output fields and typed errors. Output consumed once; no replay of completed or expired sessions.
- `src/jobs/cos_exec.rs` ephemeral owner registry (32 global, 4 per client, one overlapping live workspace; 30s idle TTL); `src/jobs/cos_worker.rs` isolated transient scope, private control socket, monotonic hard deadline, child/subreaper supervision and immediate kill/reap. Owner includes exact client, transport, policy and verified turn. Non-PTY stdin closed; PTY input forwarded through private control. Explicit cancellation, MCP cancellation notification registered before launch, idle/wall/lease expiry, new-turn replacement and shutdown stop the command. Gateway death closes control; private descriptor-validated 0600 `.cos-exec-live` policy sidecar flock guards restart admission before mutation recovery. No durable/resumable command state or new service. Existing legacy jobs are outside this new lifetime contract.
- `src/http/provider_turn.rs`, `src/tools/provider_sessions.rs` and `src/tools/mutation.rs`: verify exact Ed25519 admission; capture durable pre-turn checkpoint before spawn; clamp hard deadline to policy/remaining evidence validity; quiesce conflicting owned command before publishing a new verified turn or mutation, fail closed on uncertain teardown/foreign overlap. Authorized signed reads consume durable sequence for new command opt-ins and can advance the turn; ordinary unsigned reads retain earlier behavior. This does not create a production provider signer.
- Containment decision: reuse existing Standard Bubblewrap namespaces, no-new-privs and transient systemd user resource controls rather than weaken to userspace-only arbitrary same-UID execution. Descriptor-relative openat2 workdir validation; no parent/symlink/cross-mount traversal, protected workspace overlap or unsafe existing hardlink/special-file tree. Cleared environment (including Git override variables), sanitized HOME and shell. This is a stronger kernel sandbox boundary than requested cwd-only userspace fencing, not a new container runtime or proof against all same-UID native actors. No absolute hard-real-time kill/reap guarantee for kernel stalls. Git HEAD/index/packed-refs/active-ref bounded end-state fingerprint on normal teardown; structured changed/unavailable warning and uncertain integrity audit. Not all Git data or transient changes, ignored paths, unsupported nodes or arbitrary external effects are checkpointed/restorable; crash before monitor completion may leave only durable audit intent. Tracked workspace recovery is tested, not arbitrary-command transactional rollback.
- First-pass release `../phase2a-command-preview/veyl` SHA-256 `9e5ca536eebda2feedc20558a2f383a13fcb35fa9b6f8843bf6e8ca3fdb35d46` passed 183 Rust, 7 release command cases and two 8-case crash-enabled command runs; prior 88 Python and dashboard 6/6 (`mx4it6b2-uo74j6`, `mx4iz7cx-qxzlcs`, `mx4j2ude-yoe4hd` exit 0). Second pass strengthens restart barrier, in-flight cancellation and signed-read turn replacement; adds idle, descendant, notification, graceful shutdown and dual-schema fixtures.
- Fresh final release `../phase2a-command-final/veyl` SHA-256 `580dbbead2e022467eb8d7f6f03255fd7814b778f1f1ac13b112bf233357bd91`: `mx4jc1on-enh0zg` exit 0, 183/183 Rust (53 library,108 binary,3 parity,9 operator,6 onboarding,4 mutation), zero ignored, normal/release Clippy warning-denied. `mx4jfq7x-y7qpn8` exit 0: Python 98/98 (88 existing + 10 command), dashboard 6/6. Explicit crash-only test excluded from release count, enabled for hook matrix. Tests check real tagged process disappearance, delayed-write denial after lease expiry, signed read new-turn replacement, Git index warning, exact unchanged denied workspace/index/HEAD/job inventory, cross-client/session/unknown/consumed/idle handles, PTY continuation, bounded stdout/stderr, legacy dual-contract, and successful tracked restore. No universal CoS runtime differential certification.
- REA exact-release `../phase2a-command-hardening.json`, `../phase2a-command-elf-dependencies.json`, `../phase2a-command-rust-binary.json`: PIE/NX/full RELRO/stack protector present, no RPATH/RUNPATH; FORTIFY unknown, CET disabled, 3 needed libraries, 166 imports, zero reported dependency issues. No .dep-v0 or compiler commit recovered. Scoped worker symbol and source/manifests check `mx4jn9e2-qb1rty` exit 0. Build receipt `../phase2a-command-final-cargo.jsonl`.
- Fresh hook ELF `../phase2a-command-hooks/veyl` SHA-256 `528fa45fd41b6c604d73be388d3fd8821f8c84f238cde17885a69acad73bc521`, build receipt `../phase2a-command-hooks-cargo.jsonl`; `mx4jjoi9-cq11xw` exit 0: checkpoint 39/39 twice, provider 9/9 twice, patch 11/11 twice, command 11/11 twice including actual SIGKILL gateway restart and tracked restoration; scoped receipt 2/2. No ignored or skipped hook tests.
- Fresh matched-path allocator probe `../allocator-phase2-execx-preview/veyl` SHA-256 `55bd14842f541a9f1e6a61afc3a1b09a35480bd7ffcd64f4f33bd0b170085495`; preparation `mx4jf6r9-1rilq5` exit 0 (four instrumentation files only, 111-byte executable path length). Build and manual 42-pair benchmark completed in `mx4jk01m-tk12sh`, but obsolete batch_restore_benchmark.py expected two rather than three capture/preview/restore instrumentation lines and exited 1. Correct existing batch_prune_benchmark.py and auto_capture_allocator_benchmark.py on the same ELF, combined raw maxima gate `mx4jqw0p-cw3zb2` exit 0: 2,112 B capture, 5,675 B manual restore, 10,815 B batch (18), 3,308 B automatic (18; identical at all fixed-four-path sizes). Zero byte regression against all four ceilings. No threshold or probe code changes. Raw `../phase2a-command-text-allocator.jsonl`, `../phase2a-command-batch-allocator-corrected.jsonl`, `../phase2a-command-auto-allocator.jsonl`; build `../phase2a-command-allocator-cargo.jsonl`. Allocation delta in checkpoint call regions, not whole-process memory or command-output allocation certification.
- Result: implemented command subcheckpoint full requested fixture/build/hook/hardening/allocation matrix PASS; milestone 2A PARTIAL for remaining audited items and explicit parity limits.
- Remaining exact command differences: restricted Bash/sh and sanitized login, no full upstream shell-policy/PowerShell/remote variants, merged stdout/stderr is not chronological interleaving, output token budget accepted but byte-cap enforcement rather than token accounting, no CoS expected-exit heuristics, replay/completed-session-id/original-token-count or exhaustive text/error equivalence. Observed fixture teardown is not every possible race, crash or scheduler state. Remaining 2A inventory: update_plan, agents, session_finish, usage and applicable platform/browser/plugin contracts. Do not begin those or 2B–2D/Phase 3 in this command-only turn. Next: resolve remaining 2A contracts/bounds and independent runtime acceptance. No commits, pushes, deployments, production policy changes, new dependencies, root-controller calls or delegation.

## Phase 2A — move-only patch closure and command audit (2026-12-01)

- Result: move-only subcheckpoint PASS; Milestone 2A remains PARTIAL. Branch candidate/cos-project-checkpoints, unchanged HEAD 9c1c030b03c917e8d2bdf0373dfbf479ef793cc7; UID-1000 preflight mx4h4a7u-8ydfik exit 0. Baseline ../phase2a-patch-final/veyl SHA-256 eee8a0c49d854f8f4289cd0f74052f7cc69e78f107928435bb190a0ba289d11f preserved. Old-ELF controls mx4h6ab2-dvxbqu exit 0 reproduced move-only rejection, absent cmd schema and write_stdin, and cmd denial. CoS 7b1bfad, rust-skills 0e94a9e, agent-skills 1e0a8ef, rewrite-rs 3401e96 pins checked; ownership, borrowing, error, performance, test and port guidance consulted. Exact anti-panic-expected and anti-format-hot-path rule filenames absent; no new dependencies.
- Operator acceptance recorded in COS_PHASE2_TOOL_AUDIT.md: single managed Linux descriptor-contained workspace (no remote/multi-root/locale sorting), normalized standalone view_image retained with original-image read, bounded patch (512 KiB/16,384 lines/128 hunks/32 paths/64 KiB per file), existing parents and no existing add/move overwrite, per-file atomic publication plus turn-fenced recovery rather than global transaction, typed Rust diagnostics without exhaustive Zod equivalence. These specified differences are no longer blockers; no broader acceptance or production approval inferred.
- src/tools/cos_patch.rs and tests/cos_apply_patch.py: move-only extension preserves exact original bytes by transferring ownership; empty update and empty @@ still denied. Pinned CoS streaming parser rejects zero-chunk updates too. Context-only move that changes bytes requires edit grant; tests cover overwrite and edit-denial unchanged snapshots, exact bytes/mode and signed move-only batch restore. Existing containment, no-overwrite, checkpoint capture and publication retained.
- Fresh guarded build, warning-denied normal and release Clippy, release Rust 179/179 (53 library, 104 binary, 3 parity, 9 operator, 6 onboarding, 4 mutation, zero ignored), patch 10/10: mx4h9jib-2jwuol exit 0. Final release ../phase2a-move-final/veyl SHA-256 af122eed4bb52d2baa2f303c5bda2edc8a61e89f10514525036208a37b6880ae, receipt ../phase2a-move-final-cargo.jsonl. Fresh exact-ELF Python 88/88 (66 established, 9 read/find, 3 workspace/job, 10 patch), Dashboard 6/6, REA exact hash and hardening/dependencies: mx4hgq10-p5uifa exit 0. PIE/NX/full RELRO/stack protector present, RPATH/RUNPATH absent; FORTIFY unknown, CET disabled, 3 needed libraries, 166 imports, 0 reported dependency issues. Receipts ../phase2a-move-hardening.json, ../phase2a-move-rust-binary.json, ../phase2a-move-elf-dependencies.json. Source-level audit is not comprehensive REA security certification.
- Fresh hooks ../phase2a-move-hooks/veyl SHA-256 f7e1a4c4f27bf2f07224422b86ea5e105955ac60ee464d43805d88fa7ac810dc, build receipt ../phase2a-move-hooks-cargo.jsonl; mx4hgsn0-he1v5h exit 0: checkpoint 39/39 twice, provider 9/9 twice, patch 11/11 twice (10 release cases + crash hook), scoped receipt 2/2. No ignored Rust tests; hook-only Python case not counted as release test.
- Fresh allocator source copy mx4hhwz5-onvph1 exit 0: exactly four instrumentation files differ, executable path 111 bytes matched. Allocator mx4hljrl-uibxen exit 0; ../allocator-phase2-mover-preview/veyl SHA-256 b3b22b7e2c96f90b3e997f2775a7b683ab279035b909636b144648c656ffe896. Manual capture 42/42 exactly 2,112 B; manual restore 42/42 exactly 5,675 B; batch 18/18 exactly 10,815 B; auto capture 18/18 exactly 3,308 B at 256 KiB/4 MiB/64 MiB fixed-four-file content. All four ceilings unchanged, 0 B regression against ceiling; O(1) in file-content bytes, not path count or whole-process memory. Raw ../phase2a-move-text-allocator.jsonl, ../phase2a-move-batch-allocator.jsonl, ../phase2a-move-auto-allocator.jsonl, build ../phase2a-move-allocator-cargo.jsonl.
- Command audit only: legacy durable detached runner survives gateway restart, is not bound to owning MCP transport, and provider-turn fence currently admits only supported synchronous mutations. Arbitrary writable shell may outlive turn lease or modify ignored/.git paths outside checkpoint inventory. Need restorable mutation boundary and active-job/turn coordination, separate ephemeral custody/teardown, then exact exec_command/write_stdin schemas, output/ownership/timeouts and tests. Current fail-closed diagnostic mx4hng7x-ram7n3 exit 0: legacy command, cmd and write_stdin each denied with missing/forged/valid evidence (9/9), no canary, unchanged file snapshots, index/HEAD and job directory inventory. Valid command execution not implemented or certified; denial is not a positive compatibility test. No command code or grants changed.
- Resume at 2A exec_command/write_stdin; then remaining core update_plan, agents, session_finish, usage and applicable platform/plugin gaps. Do not advance to 2B until actual 2A verification. Turn-budget stop at green move-only increment; 2B–2D and Phase 3 untouched. No commits, pushes, production changes, delegation, dependency additions or root-controller use. Final post-edit verification required before reporting.

## Phase 2A — read/find residuals and CoS patch subcheckpoint (2026-12-01)

- Status: implemented and fixture-verified read/find improvements and bounded CoS patch contract; exact full 2A parity remains PARTIAL. Branch candidate/cos-project-checkpoints, unchanged HEAD 9c1c030b03c917e8d2bdf0373dfbf479ef793cc7. UID-1000 preflight mx4du5tq-t3eloj exit 0; prior ../phase2a-read-find-final/veyl SHA-256 a8893a6072c9ed514f5721565bb39d0ae8772be729e13535b8859854962ac3ba preserved. Old-ELF negative controls mx4dwp2o-qh8w6f and mx4ewpwt-5x8evh exit 0 reproduced nested glob, invalid empty-scope regex, integral JSON float, normalized image, missing metadata fields and absent patch-string interface. Pinned CoS and Rust/agent/rewrite references consulted, no runtime dependencies installed. Exact anti-panic-expected and anti-format-hot-path skill filenames absent; corresponding guidance consulted.
- Read/find now support depth-bounded nested globs and directory matches (requested extensions beyond pinned CoS), UTF-16 lexical glob order, integral JSON float values, birth time with ctime fallback, metadata-only binary/line fields, nearest-folder and typed path errors, original validated image bytes/MIME including animated GIF, sealed immutable <=2 MiB regex input and empty-scope pattern validation. Existing read_file/search_files and standalone normalized view_image retained. Explicit opt-in, single managed workspace and stronger containment remain.
- New src/tools/cos_patch.rs and cos_apply_patch grant: strict patch object, advertised apply_patch; legacy digest guard preserved, both grants oneOf. Add/update/delete/move, context and EOF, repeated hunks, BOM/mixed line endings, bounded preflight and per-action read/edit/write grants. Descriptor-relative publication with fsync and audit, all paths checked before first write; destination published before move source removal. Signed provider turn required before mutation when automatic checkpoints enabled; existing durable capture invoked once for entire patch and scope/ignored paths checked. Full restore and mid-patch interruption recovery tested. Existing project capture allocator unchanged. No mode or OAuth widening. Legacy workspace/job fixture excludes the new explicit grant to preserve its old inventory.
- Initial warning-denied Clippy mx4eixjq-zp9707 exit 101 (collapsible_if), corrected; preliminary mx4elncf-7hc1nw exit 0 with 9/9 read/find, 8/8 patch. Final fresh guarded build/Clippy/test mx4evhmn-nwkejh exit 0: 178/178 Rust (53 library, 103 binary, 3 parity, 9 operator, 6 onboarding, 4 mutation; zero ignored). Release ../phase2a-patch-final/veyl SHA-256 eee8a0c49d854f8f4289cd0f74052f7cc69e78f107928435bb190a0ba289d11f, receipt ../phase2a-patch-final-cargo.jsonl. Final exact ELF integration mx4f256l-ilz9f3 exit 0: 86/86 Python (66 established + 9 read/find + 3 workspace/job + 8 patch), Dashboard 6/6. REA same process verifies exact hash, PIE/NX/full RELRO/stack protector, no RPATH/RUNPATH; FORTIFY unknown, CET disabled, 3 needed libraries, 166 imports, zero dependency issues. Receipts ../phase2a-patch-hardening.json, ../phase2a-patch-rust-binary.json, ../phase2a-patch-elf-dependencies.json. Scoped source and symbol checks mx4f326l-njotzy and mx4f6qba-bh4488 exit 0; not comprehensive security certification.
- Fresh hook build and repeated crash matrix mx4f27k5-knubbh exit 0: ../phase2a-patch-hooks/veyl SHA-256 b04b95acfd05c8c547b7eb56c16fffe48b699724285a13b0cbc875ba73a291fc, receipt ../phase2a-patch-hooks-cargo.jsonl. Checkpoint 39/39 twice, provider 9/9 twice, patch 9/9 twice including actual first-publication crash and whole-project restore, scoped receipt 2/2. No hook-only case counted in release results.
- Allocator probe prepared mx4exk55-fdohpw exit 0; four instrumentation files only, matching 111-byte executable path length. Fresh matched-path allocator matrix mx4f5pit-53ci61 exit 0. Probe ../allocator-phase2-patch-preview/veyl SHA-256 25a02894d3f5a27b8b33f47af0e5cdb62a8897f986cabce3bff44c728c1b9550, build receipt ../phase2a-patch-allocator-cargo.jsonl. Manual 42/42 paired samples capture min/max 2,112 B, restore min 5,291 B/max 5,675 B; batch 18/18 exactly 10,815 B; automatic 18/18 exactly 3,308 B (256 KiB/4 MiB/64 MiB fixed-four-file total content). All four unchanged ceilings pass; O(1) in content bytes, not path count or whole-process memory. Raw ../phase2a-patch-text-allocator.jsonl, ../phase2a-patch-batch-allocator.jsonl, ../phase2a-patch-auto-allocator.jsonl. Full requested build/regression/hardening/performance matrix PASS for implemented fixture scope; exact Milestone 2A remains PARTIAL.
- Remaining differences: [COS_PHASE2_TOOL_AUDIT.md](COS_PHASE2_TOOL_AUDIT.md) records exact scope and next contract. Single-root/active-folder and remote/multi-root parity, all locale/encoding/image/validation/truncation corner cases and literal Zod diagnostics not exhaustively certified. Patch caps 512 KiB/16,384 lines/128 hunks/32 paths/64 KiB per file, existing parent dirs only, no add/move overwrite, read plus edit or write authority, incomplete grammar coverage (including move-only/no-content). No global multi-file atomicity, automatic rollback for non-fenced partial interruption, or conditional unlink against arbitrary concurrent same-UID native mutation; explicit fenced recovery verified only at tested crash point. Resolve residual differences or obtain explicit acceptance of stricter scope, then resume exec_command/write_stdin ownership and wire semantics. No 2B–2D/Phase 3, commits, pushes, production change, root-controller use, ownership weakening, new dependency or delegation. Stop under turn-budget guard.


## Phase 2A — read/find compatibility subcheckpoint (2026-12-01)

- Status: PARTIAL tool semantic parity; implemented and verified bounded Linux Standard read/find subset, not an exact full CoS contract. Scope only 2A. Branch `candidate/cos-project-checkpoints`, unchanged HEAD `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7`. Preflight `mx3v1epl-jln5cc` exit 0, UID 1000 and prior alias ELF `8dd4f931d76b7ea3a783b9b541ed7ef92a8abc77b14b20dba1fea33b864f907b` verified. CoS and Rust/agent/rewrite skill pins retained; no CoS runtime install or differential execution.
- Added explicit `read` and `find` opt-in catalog entries (88 native names), existing capability checks, live dispatch/audit, and `src/tools/cos_read.rs`. Existing grants and wire contracts retained, aliases not automatically granted in YOLO or OAuth. Single pinned Linux workspace, separate file/browse/metadata/image permissions; find additionally unavailable with command/job launch grants. Descriptor-based no-symlink/no-hardlink/no-cross-device reads, bounded text decoding/globs/search and typed errors; regex uses installed fixed `/usr/bin/rg` with pinned input and capped output, not a new crate or installed dependency.
- Old-binary missing aliases control and normal Clippy: `mx3vaeg8-mtb776` exit 0. New Rust parser and typed validation tests and six Python source-derived integration cases. Initial preview test run `mx3vbiop-khxehb` exit 1 (5/6, missing private job fixture configuration), fixture corrected and `mx3viq00-fdgpel` exit 0 (6/6). TimeShift inventory fixture dynamically included new aliases and expected find with command grants (`mx3vkaak-5v0zc0` exit 1); restored legacy fixture grant set without changing production policy. Additional workspace/job test exposed pre-existing YOLO expectation of checkpoint/image visibility (`mx3vm560-yufexd` and previous-ELF control `mx3vn562-3qm60h` exit 1). Corrected exact inventory for existing Standard-only policy and added exact denial assertions, verified 3/3 on both old/new ELF (`mx3vnlio-qq0oif` exit 0). No acceptance test weakening or mode widening.
- Fresh guarded build/Clippy/Rust tests `mx3viz3f-yeijy8` exit 0: 175/175 Rust (53 library, 100 binary, 3 parity, 9 operator, 6 onboarding, 4 mutation; no ignored); both normal/release warning-denied Clippy. Only Python fixture corrections occurred during this command; production Rust inputs did not change. Release `../phase2a-read-find-final/veyl` SHA-256 `a8893a6072c9ed514f5721565bb39d0ae8772be729e13535b8859854962ac3ba`, byte-identical to original preview, guarded build JSONL `../phase2a-read-find-final-cargo.jsonl`. Exact final ELF full release regression `mx3vv4zv-0pcqw1` exit 0: 75/75 Python (66 established incl original/expanded outbound OAuth fixtures, 6 read/find, 3 workspace/job), Dashboard 6/6. Fresh REA `../phase2a-read-find-hardening.json` and `../phase2a-read-find-rust-binary.json` matched ELF hash: PIE/NX/full RELRO/stack protector enabled, RPATH/RUNPATH absent; FORTIFY unknown, CET disabled. Scoped symbol inspection `mx3vt7gr-kek0wf` exit 0 confirmed compiled compatibility functions, not a full source security audit.
- Fresh hook-enabled build and crash/receipt matrix `mx3vuusl-b5lhqu` exit 0: hook ELF `../phase2a-read-find-hooks/veyl` SHA-256 `78d1dc07c6cc02cbc81dc4282324d5175962032925e3064cf7a77c2106075aa0`, guarded build JSONL `../phase2a-read-find-hooks-cargo.jsonl`. Checkpoint hooks 39/39 twice, provider hooks 9/9 twice, scoped receipt recovery 2/2. Fresh allocator probe source verified in `mx3vkn0x-zqb0yh` and `mx3vyd55-y8gqe3` (exit 0; exact four instrumented files, identical manifests and other source inputs, 111-byte matched executable paths).
- Fresh matched-path allocator matrix `mx3vz1n6-e3yags` exit 0; independent result summary `mx3w39o1-q9vxe0` exit 0. Probe `../allocator-phase2-readf-preview/veyl` SHA-256 `ee47fdf45bbda1a26a97ad5f804be6efb58b4ea046fdcb42614613dd41f67071`; guarded receipt `../phase2a-readf-allocator-cargo.jsonl`. Manual 42 pairs exactly 2,112 B capture / 5,675 B restore; batch 18/18 exactly 10,815 B; automatic 18/18 exactly 3,308 B at 256 KiB/4 MiB/64 MiB fixed-four-path total content. All four ceilings unchanged, no relaxed threshold/instrumentation. O(1) in content bytes, not arbitrary path count or process memory. Raw `../phase2a-readf-text-allocator.jsonl`, `../phase2a-readf-batch-allocator.jsonl`, `../phase2a-readf-auto-allocator.jsonl`. REA ELF dependency receipt `../phase2a-read-find-elf-dependencies.json`, corrected summary-envelope hash check `mx3w2xj7-7kfj2w` exit 0: 3 unchanged DT_NEEDED libraries, 166 imports, no reported issues. Full requested regression matrix passes for this limited subcheckpoint; exact 2A semantic parity remains PARTIAL. Stop under turn-budget guard.
- Remaining limitations and exact resume point: [COS_PHASE2_TOOL_AUDIT.md](COS_PHASE2_TOOL_AUDIT.md). Additional diagnostic `mx3vwgn6-p6epdo` exit 0 reproduced nested single-star glob returning no matches, invalid regex on empty directory returning no matches, and integer-valued JSON float rejected. These are open issues, not passing parity controls. Also address bounded regex snapshot, metadata birth time, image MIME/animation, glob depth/truncation/order, nearest-folder/virtual root and exact schema/error/output fidelity; intentional stronger containment and scoped grant differences must be explicit. Close read/find residual deltas before apply_patch, then exec_command/write_stdin and remaining 2A contracts. 2B–2D and Phase 3 untouched. No commit, push, deployment, production change, privilege escalation, root controller, ownership override, dependency additions or agent delegation.

## Phase 2A — legacy upstream OAuth error subcheckpoint (2026-12-01)

- Status: verified narrow subcheckpoint PASS; Milestone 2A and Phase 2 remain PARTIAL. Phase 1 certified candidate remains preserved. No work on Milestones 2B–2D or Phase 3.
- Branch `candidate/cos-project-checkpoints`, HEAD `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7`; UID-1000-only BridgeDev preflight `mx3uj4rw-pw138m` exited 0; original Phase 1 candidate `../phase1-reaudit-preview/veyl` SHA-256 `d2768f7189165d676e65e29693f12f72cc5667fa21927750f817fa9be0875831`.
- Reference pin verification `mx3ujj26-urnavk` exited 0: CoS `7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec`, rust-skills `0e94a9e517cb2539bfd30694f5d785f610c27374`, agent-skills `1e0a8ef0feaa3557fc76378cfe10eb03bcb14815`, rewrite-rs `3401e9684565e101c8da6c196f66c01160f77c9a`. Source-level inventory and outstanding contract differences: [COS_PHASE2_TOOL_AUDIT.md](COS_PHASE2_TOOL_AUDIT.md). No runtime CoS differential certification (checkout dependencies absent; no QuickJS executable found). Exact requested anti-panic-expected and anti-format-hot-path filenames absent in pinned Rust Skills; equivalent error/allocation guidance consulted.
- Changed `src/upstream/oauth.rs`, `src/upstream/mod.rs`, and `tests/upstream_oauth_scopes.py`: typed local reauthorization error preserves the existing exact structured SCOPE_REAUTHORIZATION_REQUIRED response for namespaced and legacy server-wide aliases. No string-based error classification, fallback to another upstream, or widened grants. Tests cover absent credentials, successful reauthorization, insufficient scopes after upgrade, restart, exact per-tool grant denial, and ambiguous/unavailable second upstream with no tool dispatch. Unit test rejects ordinary I/O errors and identical text as evidence of local typed OAuth admission failure.
- Old-binary negative control `mx3umbc5-lwtm7x` exited 1 at the new alias structured-error assertion, reproducing the legacy generic-response defect. Initial Clippy rejected test placement; corrected test module placement and reran all requested build/lint tests for this subcheckpoint.
- Fresh candidate `../phase2a-alias-preview/veyl`, SHA-256 `8dd4f931d76b7ea3a783b9b541ed7ef92a8abc77b14b20dba1fea33b864f907b`; build receipt `../phase2a-alias-cargo.jsonl`. Process `mx3uochh-2l2g9m` exited 0: guarded release build, 173 Rust tests passed (53 library, 98 binary, 3 parity, 9 operator, 6 onboarding, 4 mutation; no ignored tests), normal and release Clippy with warnings denied, expanded OAuth integration passed (1/1).
- Process `mx3uvu9f-dkfvch` exited 0: 65 established Python integration cases passed, including the original Phase 1 OAuth fixture replay against the new ELF; 1 Python Dashboard case and 5 Node Dashboard cases passed. Together with the expanded OAuth fixture, 66 non-Dashboard Python cases passed. Fresh REA hardening receipt `../phase2a-alias-hardening.json`: exact SHA-256 verified, PIE/NX/RELRO/stack protector enabled, no RPATH/RUNPATH. Cargo.toml/Cargo.lock unchanged from v0.9.3; diff check passed.
- Full Phase 2 hook/crash, scoped receipt and matched-path allocator matrix not run for this subcheckpoint. Prior Phase 1 allocator results remain historical evidence only, not new Phase 2 measurements. No full Phase 2 PASS or complete tool parity claim. No commits, pushes, deployments, production changes, new dependencies or delegation.
- Resume at 2A: read/find schema and semantic comparison, precise positive/negative runtime fixtures, then apply_patch and exec_command/write_stdin, then remaining core and applicable platform/plugin contracts. Do not advance to 2B until 2A is verified. Preserve existing wire contracts and authorization; unresolved CoS runtime dependencies, Code Mode interpreter and authenticated generated-image source are limitations to resolve explicitly, not reasons to bypass confinement.


## Phase 1 — integrated fresh fixture verification PASS (2026-12-01)

- Branch `candidate/cos-project-checkpoints`, base `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7`. Original integrated candidate hash `5594733bab9df5467b882aaed90d1b7c5102d13311cfaa6d87de1a20aad40a47` verified; existing uncommitted work preserved. Every host command used BridgeDev unprivileged process execution with an explicit UID 1000 guard; no root controller, ownership override, deployment, commit, push, delegation, persistent service or Phase 2 work.
- Reference audit: CoS `7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec`, rust-skills `0e94a9e517cb2539bfd30694f5d785f610c27374`, agent-skills `1e0a8ef0feaa3557fc76378cfe10eb03bcb14815`, rewrite-rs `3401e9684565e101c8da6c196f66c01160f77c9a`. Inspected actual continuation/resume and plugin OAuth sources; retained existing bounded borrowed/owned paths rather than speculative optimization. The pinned rust-skills checkout did not contain the exact requested anti-panic-expected rule filename.
- 1B: audited provider/client/policy/transport binding, durable signed registry, generation/turn/request fences, exclusive lease, atomic file and directory fsync. Expanded `tests/provider_turns.py` with aborted/stale cursor and pending-restart continuation, unchanged registry identity/bytes after denial, resumed provider affinity and checkpoint continuity, and corrupt registry preservation. Existing cross-provider, cross-client, replay and forged cursor controls retained. 8/8 release fixtures; 9/9 hook fixtures twice.
- 1C: fixed `src/upstream/oauth.rs` to reject a refresh token whose bytes differ from the validated token (previously a trailing newline was silently stripped). Expanded `tests/upstream_oauth_scopes.py` to assert old credential bytes, device/inode, owner/group, mode, size, mtime/ctime, and active-session continuity on rejection, plus actual inode/credential rotation and mode 0600 on success. Old ELF negative control reproduced malformed-refresh acceptance (`mx3txs51-jny26r`; OAuth assertion failed, outer command exit 0 because subsequent checks ran); new ELF passes. Required scopes checked before upstream network dispatch, exact scope response and issuer/state/PKCE/cancellation failure handling, private per-client sidecar and CAS preserved.
- Fresh guarded release build, 172/172 Rust tests (53 library, 97 binary, 3 parity, 9 gate operator, 6 onboarding, 4 mutation; none ignored), normal and release warning-denied Clippy and hook build: `mx3ty68f-t7uijk` exit 0. Release `../phase1-reaudit-preview/veyl` SHA-256 `d2768f7189165d676e65e29693f12f72cc5667fa21927750f817fa9be0875831`; hook `../phase1-reaudit-hooks/veyl` SHA-256 `8fb5eeedf9f007cd30d3a000b697a458f1ea6884ebf193763b97886c4b99ff8c`. Build JSONL: `../phase1-reaudit-release-cargo.jsonl`, `../phase1-reaudit-hooks-cargo.jsonl`.
- Fresh exact-release Python integration 65/65 (8 provider, 1 outbound OAuth, 26 checkpoint, 9 TimeShift, 9 product, 4 image, 2 OAuth image, 2 singleton header, 1 existing OAuth reauth, 3 OAuth upstream); dashboard 6/6 (5 rendering + 1 source preview): `mx3u484a-zt31ot` exit 0. Fresh checkpoint hooks 39/39 twice, provider hooks 9/9 twice (both automatic capture crash points), scoped receipt recovery 2/2: `mx3u8bn0-ged3uu` exit 0.
- Fresh REA exact-release inspection: PIE/NX/full RELRO/stack protector observed, RPATH/RUNPATH absent; FORTIFY unknown, CET disabled. ELF dependency inspection 3 needed libraries, 166 imports, no reported issues; Rust metadata has no .dep-v0/known compiler hash, no recovered functions. Scoped source inspection and symbol checks, not a comprehensive REA source audit. Receipts `../phase1-reaudit-hardening.json`, `../phase1-reaudit-rust-binary.json`, `../phase1-reaudit-elf-dependencies.json`; hash/property checks `mx3u509v-1wr56x` and `mx3u7bzp-ub8j7v` exit 0.
- Fresh allocation probe built from verified copy differing only in four instrumentation files; preparation `mx3tz8lr-oiokcc` exit 0. Instrumented ELF SHA-256 `d86a6d4f5e7d7b633f64be651c4fc8231ea73fd909f2ebe8a5fceb94be28cc5a`. Manual 42 paired samples max capture 2,112 B, restore 5,675 B; batch 18/18 exactly 10,815 B. Initial automatic 18/18 exactly 3,312 B exceeded 3,308 B (`mx3u86re-t14uje` exit 4); capture implementation unchanged, executable path was two bytes longer and Git worker path allocation is counted. Byte-identical new probe copied to `../allocator-phase1-audit-preview/veyl`, matching prior executable path length; fresh `mx3ueafq-tzmdpi` exit 0, automatic 18/18 exactly 3,308 B at 256 KiB/4 MiB/64 MiB fixed-four-file content. All ceilings pass on matched workload; no threshold relaxation or allocator instrumentation changes. O(1) in content bytes, not path count, arbitrary executable path length or whole-process memory. Both raw results retained: `../phase1-reaudit-text-allocator.jsonl`, `../phase1-reaudit-batch-allocator.jsonl`, `../phase1-reaudit-auto-allocator.jsonl`, `../phase1-audit-auto-allocator.jsonl`.
- Result: requested integrated fixture/build/performance/hardening matrix PASS, subject to final post-documentation verification. Cargo.toml and Cargo.lock unchanged from v0.9.3; production forbid-unsafe intact. This is not independent AGY or real-provider parity certification. No production signing adapter shipped; browser transcript reconstruction and automatic DCR/discovery are not implemented. Structured missing-scope errors apply to namespaced dispatch; legacy unqualified tool lookup remains fail-closed with a generic error. Pending and completed resume restart tests pass, but lost response after durable rebind before receipt of the replacement recovery cursor is not separately certified (old-generation recovery cursor is rejected). Prior local credential preservation applies before publication; provider-side token invalidation cannot be rolled back. OAuth state provides callback correlation, not OIDC nonce validation. Stop at Phase 1; no Phase 2 work.


## Milestone 1A — trusted admission and automatic capture: fixture gate PASS (2026-12-01)

- Branch `candidate/cos-project-checkpoints`, base `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7`. Requested pre-admission ELF `../phase1-index-preview/veyl` verified as `f850fb842223ada8e70ebafb56c996f8f5d3fbc58b4f120edc3d027a7b0bb0a5`. The live worktree already contained later 1B/1C changes and the integrated release; preserve them. No Rust implementation or later-milestone changes in this verification pass.
- Verified existing authenticated Ed25519 admission, per-provider trust keys, exact body/session/client/authorization binding, durable monotonic request/turn fence, capture before mutation, same-turn reuse, new-turn capture, scoped restore, and 4 MiB isolated Git index. Expanded `tests/provider_turns.py` with unchanged bytes/inode/mode/mtime/ctime checks after invalid evidence, cross-provider denial, capture-failure index/HEAD checks, and hardlinked/oversized private-index negative controls.
- Fresh UID 1000 process `mx3tmf83-p87l6a` exit 0: 1A release fixtures 5/5; automatic capture crash fixture 1/1 twice (two crash points per run, mid-capture and after durable capture/before mutation). Release regression `mx3tnfsb-betuff` exit 0: 52/52 (26 checkpoints, 9 TimeShift, 9 product, 4 image, 2 OAuth image, 2 HTTP header), dashboard 5/5, checkpoint hooks 39/39 twice, scoped receipt 2/2. Total fresh 1A and release Python cases 57/57. Existing exact integrated Rust release/normal+release warning-denied Clippy receipt `mx3rmyuk-jx3atl` exit 0: 172/172 Rust, no ignored tests; reused because production inputs unchanged. Not a fresh Cargo build or independent AGY acceptance.
- Release `../phase1-final-preview/veyl` SHA-256 `5594733bab9df5467b882aaed90d1b7c5102d13311cfaa6d87de1a20aad40a47`; hook ELF `../phase1-final-hooks/veyl` SHA-256 `6cdd51f4a989ca3e830a4ab6e44c4cdaab38f88a65731affc0071e1e5600c05f`. REA exact-release receipt `../phase1-final-hardening.json`: PIE/NX/full RELRO/stack protector observed, no RPATH/RUNPATH; FORTIFY unknown, CET disabled, not a source-level security certification.
- Final allocator receipt `mx3ry95r-3cb2c9` exit 0, instrumented ELF `4972c5f9752cf40b135950d63b676f7237ec7c98a37324dddce32c93417a5863`; raw JSONL independently summarized in `mx3titzy-mra1nt` exit 0: automatic 3,308 B (18/18), batch 10,815 B (18/18), each at 256 KiB/4 MiB/64 MiB fixed four-file content; manual 42 paired samples max 2,112 B capture / 5,675 B restore. All specified ceilings pass. O(1) measured in file-content bytes, not path count or whole-process memory. Raw `../phase1-final-auto-allocator.jsonl`, `../phase1-final-batch-allocator.jsonl`, `../phase1-final-text-allocator.jsonl`. Cargo manifest/lock unchanged from v0.9.3, production forbid-unsafe headers intact, diff check passes.
- 1A fixture-defined functional and performance gates PASS; ready for 1B from this gate, but no new 1B/1C/Phase 2 development or acceptance in this pass. Scope is synchronous Standard static-client workspace mutations; unsupported mutations remain fail-closed. No actual production provider signer shipped, no independent real-provider integration certification, no production deployment. One initial read-only BridgeDev preflight unexpectedly routed through host-root job `5c5b546a-eea5-4c0e-a610-161d7fd744b1`; execution-path constraint not strictly met for that probe. Subsequent candidate commands explicitly guarded UID 1000; native patch edits restricted to test/documentation. No privileged workspace edits, ownership overrides, dependency additions, commits, pushes, delegation, or persistent services.


## Phase 1 — live provider admission, continuation and outbound OAuth (2026-12-01)

- Result PARTIAL until integrated final gates complete; unchanged published parent `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7`, BridgeDev UID 1000 exclusively. No Phase 2 work, production deployment, commits, pushes, delegation or dependencies added.
- 1A: authenticated HTTP admission now verifies configured Ed25519 public keys, exact request digest, random transport binding, provider/conversation and contiguous durable sequence. Schema 4 opt-in `provider_turn_keys` maps 64 lowercase hex provider identifiers to pinned 64 lowercase hex public keys. `Veyl-Provider-Binding` is returned on initialization; `Veyl-Provider-Evidence` carries signed fixed-size claims. No production signing key or provider-specific evidence producer is shipped. Scope is synchronous Standard static-client workspace mutations and project checkpoint restoration; other mutating paths remain denied. Capture failure denies the operation; same-turn capture reused, active checkpoint protected from clear, new turn captured. Exact Git index and HEAD unchanged. Intermediate 4/4 live tests on `../phase1-live-preview/veyl` SHA-256 `58cc1c295251785b18ba44903495f73a5173dc6cc8b75e624271835cb2d9f840`; old candidate rejects new configuration.
- 1B: signed private durable session registry, exclusive lease through mutation, monotonic sequence, stable checkpoint owner, provider/client/policy affinity, bounded digest history, one-time compact/resume and recovery cursors. Compact brief is context, not authority; no reconstruction of provider-side conversation transcript. Resume requires fresh independently signed evidence and explicit new transport/turn. Exact tested ELF `../phase1-session-preview/veyl` SHA-256 `bba65965b231502c54b8b2f7e258b12bed4d0873cf1e595db750ec312d24f276`: provider/continuation 6/6 (`mx3r2zki-0e60mi`); Rust release 172/172, both warning-denied Clippy, provider hooks 7/7 twice (`mx3r3fjb-9nlskw`); checkpoint hooks 39/39 twice and scoped recovery 2/2 (`mx3r8ohb-t57wwi`). Hook ELF SHA-256 `ddc51bfbd18dc7b0e32926713816a69fd4df28f3069b6c7b5307ad0b86795c9f`. Existing Python 50/50 and dashboard 5/5 across `mx3r5tr1-qz8e3f` and corrected OAuth fixture positional argument rerun `mx3r6t2r-issmvx`.
- Allocator gate for 1A/1B passed (`mx3r8mrc-81e6g0`, isolated instrumented ELF `705f6d64518a82c0cc35e5a1e6e610bfd5aa64d5a4a551e57d711155bf509d62`). 42 paired manual samples exactly 2,112 B capture and 5,675 B restore; 18 batch samples exactly 10,815 B; 18 auto-capture samples exactly 3,312 B across 256 KiB/4 MiB/64 MiB total fixed-four-file workloads. Raw `../phase1-session-text-allocator.jsonl`, `../phase1-session-batch-allocator.jsonl`, `../phase1-auto-capture-allocator.jsonl`. Capture-region process-global Rust requested allocations only, excludes full HTTP path, Git child, and kernel memory.
- 1C: operator-pinned HTTPS issuer/authorization/token/resource, explicit preregistered public client and registered loopback callback, local authorization code with random state and S256 PKCE, required scopes checked before upstream connection, per-static-client private credential sidecars, strict exact scope response, atomic file and parent-directory fsync, policy/old-credential CAS. CLI `veyl mcp-servers oauth-signin ID CLIENT --config PATH` and `oauth-refresh ID CLIENT --config PATH`; no upstream OAuth use for inbound OAuth identities, no automatic DCR/discovery, no browser automation, no OIDC claims. Prior local credential unchanged on rejection/cancellation before publication; provider-side token invalidation cannot be rolled back. Local secrets are filesystem-private, not encrypted at rest. Fixture `tests/upstream_oauth_scopes.py` covers missing scope, successful initial and incremental sign-in, active session refresh, cross-client isolation, state/issuer/PKCE failure, cancellation, refresh failure, downgrade and byte-for-byte old credential preservation. Initial 1/1 fixture pass on `../phase1-oauth-preview/veyl` SHA-256 `9d485667363119eba4f31d8f124d0d702c57a125f71512c5bf34e55a82fd2f69` (`mx3rm3ol-8oj2ms`); prior 1A/1B ELF fails new config (`mx3rn652-5avw10`). Audit publication and final restart check added afterward; integrated final gates not yet recorded.
- Integrated candidate `../phase1-final-preview/veyl` SHA-256 `5594733bab9df5467b882aaed90d1b7c5102d13311cfaa6d87de1a20aad40a47`: `mx3rmyuk-jx3atl` exit 0 (172/172 Rust release, both Clippy profiles warning-denied, final outbound scope fixture 1/1 including restart and audited publication); `mx3rrgp5-glc65n` exit 0 (56 Python, dashboard 5/5), `mx3rstei-499mjy` HTTP singleton header 2/2, subsequent existing OAuth scope/upstream 4/4 `mx3rt63i-eqk6o7` exit 0 with positional binary argument (initial import invocation error corrected). Compact/resume negative control on intermediate ELF `mx3rr443-djhuhz` failed as expected. REA `mx3rs30v-sqlq6c` exit 0, PIE/NX/RELRO/stack protector enabled, RPATH/RUNPATH absent, fortify unknown and CET disabled; not full source security audit. Both production forbid-unsafe headers intact. Exact final probe copy differs only in four instrumentation files (`mx3ruayl-f72ut1` exit 0). Final hook and allocator reruns pending.
- Final hook ELF `../phase1-final-hooks/veyl` SHA-256 `6cdd51f4a989ca3e830a4ab6e44c4cdaab38f88a65731affc0071e1e5600c05f`: provider crash suite 7/7 twice (`mx3rtl8j-ggeibq`; invocation had incorrect checkpoint/scoped enable flags, which ran only the normal checkpoint subset and then refused scoped entry). Correct flags rerun `mx3ryhip-kvd5pg` exit 0: checkpoint crash suite 39/39 twice and scoped receipt 2/2. Final allocator remains pending (`mx3ry95r-3cb2c9`).
- Exact production ELF hash remains `b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5`; manifest dependency files unchanged and diff check passed (`mx3rolxi-3uu4if`). Do not promote or start Phase 2. Remaining: final integrated release/hooks/allocator/REA and independent real-provider acceptance, resolve scope and transcript limitations before parity claim.

## Phase 1 — storage preflight, provider verifier and private Git index (2026-12-01)

- Result PARTIAL; branch `candidate/cos-project-checkpoints`, unchanged published parent `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7`. BridgeDev UID 1000 only. Atomic replace 10/10, all 11 former ENOSPC-related failures resolved in current rerun, full preflight 167/167 (`mx3p5es9-n61751` exit 0). No privileged storage changes. References rechecked (`mx3p99wl-f1rcty`): CoS 7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec, rust-skills 0e94a9e517cb2539bfd30694f5d785f610c27374, agent-skills 1e0a8ef0feaa3557fc76378cfe10eb03bcb14815, rewrite-rs 3401e9684565e101c8da6c196f66c01160f77c9a.
- Added `src/core/provider_turn.rs`: fixed-size domain-separated Ed25519 claims with operator-pinned public key, exact request digest, server binding, provider/conversation affinity, 30-second validity, contiguous replay fence and distinct owner/turn digests. Existing rustls/ring; five deterministic tests pass (`mx3pfdhn-m4cho9` exit 0). Signing fixture only under tests. This module is not yet connected to live HTTP admission or an independent browser/native producer. It does not authorize any automatic capture or mutation. Existing `PROVIDER_TURN_UNVERIFIED` containment remains in effect for opt-in clients.
- Checkpoint-specific Git worker uses an isolated, read-only copy of the index through a bounded 4 MiB pinned descriptor and memfd. Reject hardlinks, symlinks, untrusted ownership/mode, changed identity and oversize input; missing index does not create a real index. Sandbox receives only the private copy as GIT_INDEX_FILE; generic Git commands unchanged. New negative control against published ELF rejects the prior behavior (`mx3plup9-jwp53t` exit 1: old binary accepts hardlinked index); candidate passes alias rejection and exact index/HEAD preservation.
- Exact candidate release `../phase1-index-preview/veyl` SHA-256 `f850fb842223ada8e70ebafb56c996f8f5d3fbc58b4f120edc3d027a7b0bb0a5`: `mx3pm5d5-2uz44m` exit 0, 172/172 Rust, 50/50 Python (26 checkpoint, 9 TimeShift, 9 product, 4 image, 2 OAuth), dashboard 5/5, normal/release Clippy warning-denied. Hook ELF `../phase1-index-hooks/veyl` SHA-256 `24c93c30d1ec1b27ce7f57c8a54123ae5c0542d8857ef7b758178a6c96a8d0f4`, `mx3pthvs-qhh9cb` exit 0: 39/39 twice, scoped receipt recovery 2/2. REA `mx3pv55f-bpfv67` exit 0; PIE/NX/RELRO/stack protector, no RPATH/RUNPATH; fortify unknown, CET disabled. ELF inspection only; no full static source audit claim.
- Manual-path allocator gate PASS: isolated instrumented ELF SHA-256 `703de932d7db3a2648296bbe395527b6392af44ab21994010753bc22ba8da617`; `mx3pwl44-304cjx` and `mx3pzbkh-02zc27` exit 0. All 18 batch samples exactly 10,815 B; 42 paired text samples max capture 2,112 B, restore 5,675 B. Raw `../phase1-index-batch-allocator.jsonl` and `../phase1-index-text-allocator.jsonl`. Probe preparation corrected for the removed auto-capture call site, only in the isolated copy. These counters do not certify the unfinished automatic admission/capture path. Final `mx3pymqd-jdmy2s` exit 0: diff check, manifest dependency files unchanged, both production forbid-unsafe headers, exact candidate/hook ELF hashes and running installed 0.9.3 ELF hash verified. No cargo/rustc processes remain.
- Next gate: actual independent provider evidence producer and transport admission, durable owner/turn capture lease and quota, pre-mutation serialization and restart/crash positive tests; no caller metadata fallback. Provider-bound compact/resume and OAuth scope reauthorization remain unfinished. Phases 2/3 not started. No new crates, production unsafe, production changes, commits, pushes or delegation authorized for this sprint.

## v0.9.3 — operator-authorized local update and GitHub release (2026-12-01)

- Released exact commit `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7` and ELF SHA-256 `b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5`. All 241 source hashes verified. After stale Cargo-cache cleanup, atomic-replace probe 5/5 and fresh guarded release tests 167/167 passed (mx3owaft-se3wnt exit 0); exact release ELF Python tests 48/48 and dashboard 5/5 (mx3oyvd1-bk9vv0 exit 0). Earlier warning-denied Clippy, crash-hook and allocator evidence remains recorded below.
- Native updater installed all six executable names, restarted only Veyl, and retained rollback bundle `~/.veyl-update-backups/93eeb824cc2efe0bb2596889e43dda04`. Installed paths and running ELF all match SHA-256; version 0.9.3, policy bytes unchanged, service active, zero restarts, 2 static clients and 1 connected OAuth client (mx3ozuhp-xewc5v exit 0). Follow-up local dashboard returned HTTP 303 and unauthenticated MCP returned 401; public tunnel reported active. Operator functional acceptance pending.
- GitHub main fast-forwarded and annotated tag v0.9.3 points to exact commit (mx3p12wk-oeskdt exit 0); [release](https://github.com/kmanisk/veyl/releases/tag/v0.9.3) published, remote ELF and SHA256SUMS downloaded and byte-compared (mx3p1jau-b927qc exit 0). Artifact bundle `~/.local/share/veyl-development/artifacts/9c1c030b03c917e8d2bdf0373dfbf479ef793cc7/`. No crates.io publication requested for this testing update.
- Canonical local main remains `14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb` because existing local STATUS/HANDOFF changes conflict with fast-forward; Git safely refused (mx3p2gr9-mtsc13). Do not reset, stash, or overwrite these changes without reconciliation.
- Keep automatic project-checkpoint opt-in disabled: legacy request-ID fence and fail-open capture are not trusted provider-turn fencing. Verified zero production opt-ins before upgrade. The partial containment work below remains uncommitted/unpublished. Stop here for operator testing before resuming CoS parity.

## Trusted provider-turn fencing — PARTIAL, fail-closed containment (2026-12-01)

- Published parent `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7` remains exact remote HEAD; uncommitted development only. Reproduced old untrusted request fence against exact 0.9.3 ELF: `mx3nz2l6-px4i8s` exit 1, forged provider/request headers accepted and workspace mutation succeeded.
- CoS reference `7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec`: `src/main/mcp/call-context.ts` joins request context with independently obtained browser/native session evidence; `src/main/checkpoints/index.ts` uses active turn, bounded capture and temporary Git index. CoS capture failure is fail-open; Veyl must be fail-closed per operator requirement. Existing Veyl MCP authentication does not prove a provider turn. No genuine provider evidence producer exists in the inspected admission path.
- Interim decision: remove the insecure request-ID hash and in-memory fail-open automatic fence. Automatic-checkpoint opt-in now denies all potentially mutating, unknown/upstream and checkpoint-scoped calls before dispatch using `PROVIDER_TURN_UNVERIFIED`; explicit read/inspection and job cancellation allowlist only. Preserve opt-in through named-client OAuth YOLO override. Manual non-opted-in clients retain their behavior. This is containment, NOT a functional trusted-turn implementation. Old fail-open expectation replaced; pre-rename crash fixture now explicitly uses manual tree capture, not a positive automatic-capture test.
- Release candidate `../turn-deny-preview/veyl` SHA-256 `89bf10229d85b0ad10fe547f61e4f09076065ae9ab4c6dc165f14e5a240148ce`. Normal/release warning-denied Clippy pass; 49 Python (25 checkpoint, 9 TimeShift, 9 product, 4 image, 2 OAuth), 5 dashboard pass. `mx3o17g0-14e7m4` exit 101: library tests 45/48; two OAuth durable tests Unavailable and audit legacy migration ENOSPC. Disk-backed private TMPDIR rerun `mx3o742e-997m25` same failures. Exact archived published source control `mx3o8jlf-h7erjw` exit 101 reproduces all three failures; no evidence of a newly introduced library regression. Filesystem has available capacity; underlying failure remains unresolved. No host limits changed. REA binary/hardening JSON receipts `../turn-deny-rust-binary.json` and `../turn-deny-hardening.json`, `mx3o4w74-xdj7k0` exit 0; not a complete static audit. Cargo.toml/lock unchanged; production forbid unsafe intact.
- Binary Rust suite `mx3o9bns-1jsrl6` exit 101: 89/97 passed, 8 failures. Exact archived published source control `mx3oaxkg-i3uect` exit 101 reproduced the same eight failures. Together both controls reproduce 11/11 failing tests. Unprivileged minimal Python write/fsync/atomic-replace probe `mx3ocds8-jlglo9` exit 0 reproduced ENOSPC on two subsequent replacements in the Btrfs development filesystem, while /tmp tmpfs replacements all succeeded. Guarded Cargo unconditionally sets TMPDIR to scratch beneath the shared target (tests/guarded_cargo.py:110-113), so the earlier TMPDIR override did not redirect Rust tests. Disk free approximately 32 GiB; underlying filesystem allocation/metadata reason not established. No privileged storage changes, no guard bypass. Crash-hook reruns, scoped receipt rerun and allocator gate were not reached because Rust failed. Do not claim a complete green matrix or fresh allocator measurements. No active builds remain.
- Next gate: implement an independently authenticated provider evidence adapter, scope durable checkpoint/undo/batch ownership to verified client/session/provider and turn, serialize capture before mutation and prohibit stale-turn replay/clear races. Add positive real-provider and negative mismatch tests, crash interrupted pre-turn capture, private index isolation and allocator gate. Do not treat containment or simulated proof as full parity; do not start later runtime milestones until the trusted-turn gate passes. No new crates, production changes, delegation or incomplete milestone push.

## Published v0.9.3 candidate baseline (2026-12-01)

- Published commit `9c1c030b03c917e8d2bdf0373dfbf479ef793cc7` on `origin/candidate/cos-project-checkpoints`; remote SHA independently read back. UID 1000 only; process `mx3nn80v-8e29tm` exit 0; 50 approved source/test/doc paths, no scratch artifacts, staged diff check PASS. One documentation whitespace defect fixed before commit.
- Release binary `../stable-0.9.3-preview/veyl` SHA-256 `b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5`. Versioned 241-input manifest `../STABLE_0.9.3_SOURCE_SHA256SUMS` SHA-256 `fa787d26c06fd4dcfeaca383fb9f3d7205a2434636d6447227566fbd18f835df`; preflight `mx3nmips-q9uc2s` exit 0. Earlier functional/allocator gates below remain applicable.
- Candidate-only publication, no production deployment, main promotion or new crates. Next gate: trusted provider-turn fencing; do not treat ordinary MCP request IDs as provider proof.

## Batch directory pruning — functional and allocator PASS, integrated (2026-11-30)

- Selected branch/base remain `candidate/cos-project-checkpoints` / `c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4`, locked release SHA-256 `1581f5cf769217152ad72bc71da815b5211aae8bb0c81856e96402a7e391895d`. The isolated `../batch-prune-source/` preserves the prior all-skipped receipt revision and implements bottom-up directory pruning with signed inventory/absence proofs, birth and parent identities, same-mount NOREPLACE quarantine, per-directory receipts, explicit top-down inode recovery before file undo, and restart-safe clear. Ignored subtrees are opaque; older records without inventory never authorize pruning. Bounds: 256 directory entries, 8,192 scanned entries, cooperative deadline. No recursive deletion, filesystem-wide atomicity, or hardware power-loss certification; same-UID external races can yield uncertain outcomes requiring recovery.
- Final release `../batch-prune-final-preview/veyl` SHA-256 `09cc647a60fda1ef8a7ed55700cf3638986a633419357ed6199c6e3f29923b40`; hooks `../batch-prune-final-hooks/veyl` SHA-256 `2bf06205fcf30b102f743d63f12bc097a6dfcde18962d9788ff7fdebb04d5392`. `../BATCH_PRUNE_SOURCE_SHA256SUMS` (241 inputs, SHA-256 `dbe035c201bd0f446df8c9d0fe15fbb3b0ccd56f41447864be5eab025d63ba36`) verified by `mx3mu0dj-8yapsy` exit 0. Cargo.toml/lock identical to locked baseline; production forbid unsafe retained. No dependencies added.
- Full functional process `mx3msk7d-ervmqf` exit 0: optimized Rust 167/167, Python 48/48 (24 checkpoint, 9 timeshift, 9 product, 4 image, 2 OAuth), checkpoint hooks 37/37 twice, scoped receipt recovery 2/2, dashboard 5/5, normal/release Clippy --all-targets -- -D warnings PASS. Negative control `mx3mj4lt-aebbpn` failed against prior ELF as expected (directory preview absent). Initial expanded fixture run failed because the expectation was changed during compilation; corrected immutable revision passed. Legacy signed-record and exact preview guard compatibility and ELF checks `mx3mwpet-g17iif` exit 0. REA ELF: PIE/NX/RELRO/stack protector observed, no RPATH/RUNPATH, fortify unknown, CET disabled; function analysis unavailable (provider_unavailable, `mx3mx68n-2w9vce` exit 1). Not a complete static audit.
- Single one-shot final allocator gate `mx3n1imt-9h05ie` exit 0: all 18 batch samples (four paths, 256 KiB/4 MiB/64 MiB total) exactly 10,815 B; 42 paired text samples maximum capture 2,112 B / restore 5,675 B. All locked ceilings pass. Instrumented ELF `12f3a9eb9b3fbfa6d5d3929eddede0dfcfcc79b4252b776561e49de3c00db8b3`; locked instrumented control `dc3b3063d500e87d93f30a6a2a1d1aef6a16154ea9be78b83ba0b98df789d26e`. Raw `../batch-prune-allocator.jsonl` and `../batch-prune-text-allocator.jsonl`. Only three manifest inputs modified in probe copy for instrumentation; remaining 238 match. Integrated 11 exact verified inputs under original branch/base; backup `../pre-batch-prune-integration/`, selected-worktree manifest PASS. Full selected-worktree regression process `mx3n4zpi-23bpoh` exit 0: 167/167 Rust release, normal/release Clippy warning-denied, 241-input manifest and git diff --check. Operator-authorized version-only bump to 0.9.3 (Cargo.toml, Cargo.lock, README.md), with offline locked metadata and unchanged parsed dependency graph; versioned verification `mx3nbdw1-q0wobz` exit 0: Rust 167/167, both warning-denied Clippy profiles, locked release build and exact `veyl 0.9.3` version check. Versioned ELF `../stable-0.9.3-preview/veyl`, SHA-256 `b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5`. Python checkpoint/TimeShift/product/image 46/46 (`mx3nh5g9-ij4pwf` exited 1 only on missing positional binary argument at OAuth fixture import); corrected invocation `mx3nhm1j-1gaq7y` exit 0: OAuth 2/2, dashboard 5/5, same ELF hash and diff check. All functional gates satisfied. No further optimization loops, production changes, or delegation. Candidate-only commit/push authorized.

## Batch restoration continuation — partial, isolated candidate (2026-11-30)

- Selected branch/base remain `candidate/cos-project-checkpoints` / `c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4`. Locked baseline remains `1581f5cf769217152ad72bc71da815b5211aae8bb0c81856e96402a7e391895d`; cold split rejected. Both source manifests verified by BridgeDev process `mx3lxz2c-e8jm1t` (exit 0).
- Prior isolated `../batch-retention-source` passed 167 Rust, 45 Python, 32 checkpoint crash-hook tests twice, two scoped receipt recovery tests, both Clippy profiles and legacy compatibility. Prior batch allocator delta 10,815 B at 256 KiB, 4 MiB and 64 MiB total content (four files, six runs per size); not a fresh allocator measurement for the revised candidate.
- Revised isolated `../batch-final-source`: all-skipped nonempty restores now publish durable signed skip receipts and an empty undo checkpoint; genuinely empty comparison remains a no-op. Added `test_batch_all_skipped_and_empty_comparison`, negative control `mx3lojzz-7z6bt0` exit 1 against old binary; revised `mx3lpxma-h9uyov` exit 0 (22 checkpoint tests, normal/release warning-denied Clippy, rustfmt).
- Revised release binary `../batch-final-preview/veyl` SHA-256 `50b6d2860fa8b8fbeb94e907abdf4350f412312bf8cd70eaf00abb2e6d3daf92`. `../BATCH_FINAL_SOURCE_SHA256SUMS` covers 240 inputs, manifest SHA-256 `c5be584c6c08cd75e027940008cc664a66bee864b675549c40cac006702b6d63`; only batch implementation and checkpoint tests differ from prior isolated candidate. Full release verification so far: 167 Rust, 46 Python, five dashboard tests passed. Process `mx3lurqw-4logv3` exited 0: revised crash-hook suite 33/33 twice and scoped receipt recovery 2/2 passed. Hook binary `../batch-final-hooks/veyl` SHA-256 `d48239ece0d2cff8988fa54920f364d0657245e72cd60b23d42c97cc4ff2bffe`.
- Remaining batch gate: automatic bottom-up directory pruning integrated with revision-bound absence proofs and recoverable undo. Existing standalone directory pruning is not whole-project batch pruning; naive removal would invalidate original parent identity in undo records. No filesystem-wide atomicity claim. Do not integrate incomplete candidate or start provider-turn milestone before this gate. Trusted provider evidence and fail-closed capture still required.
- No new dependencies or production unsafe in this increment. Existing locked baseline already differs from base Cargo.toml by the earlier image dependency; strict zero additions relative to base is not established. No commits, promotion, or persistent services. All implementation and verification through BridgeDev.

## Locked checkpoint/binary baseline — final layout decision

Retain `../binary-gated-preview/veyl` SHA-256 `1581f5cf769217152ad72bc71da815b5211aae8bb0c81856e96402a7e391895d`, hooks `52c5126038932e068ccd7364b078ec47c7084ee38477d6e9b7909c3d391708ff`, 239-input `../BINARY_GATED_SOURCE_SHA256SUMS`. Branch/base unchanged; verification mx3k0vvw-9u4mdm exit 0. One-shot cold split `../binary-cold-once-source/`, ELF `40bfb55dd611dc74be77b46a4030988f8d2610d1deb20e6f3ec95400d1d9574d`, process mx3jv6ht-evkwm6 exit 0: 30 CPU6 pairs against hardened d39caaa9d111cdf7c83b08f476c1a1da3a3df165e07d6742d0022f95b4e7839e. Capture -38.14%, restore -15.61%, RSS +12.75%, peak RSS +7.37%, PSS +16.15%, executable mappings 7150→9020 KiB (+25.70% paired ratio). Prior selected binary executable median 7556 KiB in a separate run; not a direct selected-vs-cold paired comparison. Raw `../binary-cold-once-benchmark.jsonl`. Reject cold variant, no allocator rerun or further optimization. Fresh selected worktree guarded normal/release Clippy --all-targets -- -D warnings and cargo test --release 167/167 PASS, process mx3k1eal-wn2vfj exit 0, manifest and diff check PASS. Prior Python 43/43, hooks 27/27 twice, receipt 2/2, dashboard 5/5, locked audit 13/13 remain applicable to exact selected source. Next milestone batch restoration; CoS implementation uses revision confirmation, one undo snapshot, independently guarded per-file atomic publications, and partial outcomes, not a global transaction. No production promotion.

## Selected checkpoint — Item 4 binary restoration integrated (2026-11-30)

Selected release `../binary-gated-preview/veyl` SHA-256 `1581f5cf769217152ad72bc71da815b5211aae8bb0c81856e96402a7e391895d`; hooks `../binary-gated-hooks/veyl` SHA-256 `52c5126038932e068ccd7364b078ec47c7084ee38477d6e9b7909c3d391708ff`. Nine verified inputs integrated at unchanged base `c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4`, job `mx3dcczm-h54r3q` exit 0. Backup `../pre-binary-gated-integration/`. All 239 inputs verified against `../BINARY_GATED_SOURCE_SHA256SUMS` (manifest SHA bc68202dca079bc70f40145f469e9f5b1bd991990f5896004ac804785633a087); reconnect verification `mx3demno-9i5s74` exit 0. Earlier pending-gate entries below are historical. No production promotion.

- Final instrumented gate, 42 CPU6 paired observations: capture maximum/median 97,526 vs 99,436 B, delta 2,112 vs 4,062 B; restore maximum 101,683 vs 101,785 B, median 101,540 vs 101,642 B, delta 5,675 vs 5,817 B. Each candidate delta within specified limits; all per-size peak maxima/medians and all 42 same-pre-call normalized comparisons pass. Three raw restore pairs higher due to larger pre-call baselines; not a claim of every individual raw peak improving. Exact logs `../binary-gated3-text-allocator.jsonl`, jobs `mx3cw1pb-rdo7w3`, `mx3d30jc-v8oth7` exit 0. Probe ELF candidate dc3b3063d500e87d93f30a6a2a1d1aef6a16154ea9be78b83ba0b98df789d26e, control 520391fdd0b45223a244c9c23b7dffb8123d1f21bebffca54718449acc3efb89.
- Bounded 4 KiB inline metadata with capped spill; drop authenticated metadata before audited publication; canonical audit digest streaming and exact-size encoding. Phase log `../binary-gated-restore-phases.log` locates peak at audit callback. Audit bytes unchanged. Tests include canonical hash/escaping equality and spill/limit.
- Release job `mx3d114f-9mctl9` exit 0: Rust 167/167, Python 43/43, checkpoint hooks 27/27 twice, receipt recovery 2/2, dashboard 5/5, normal/release Clippy -D warnings. Integrated checkpoint suites repeated 19/19, 27/27. Locked audit chain 13/13, no skips, pins verified. Text compatibility both directions and old tree read by new release pass; downgrade with new binary records denied. Full independent locked matrix not run. Mixed tree selective restore across restart preserves bytes, mode and nanosecond atime/mtime, Git index/HEAD unchanged; symlink/xattr/tamper/64 MiB limit and crash tests pass.
- At 64 KiB/1 MiB/64 MiB binary payload, exact constant call-local heap 1,672 B capture, 2,268 B preview, 5,957 B restore. Fixed 64-file tree at 1/16/64 KiB per file: constant 90,635 B additional heap, 185,665 B peak. O(1) in file content bytes, not path count. Uninstrumented binary medians capture 0.588/1.730/83.030 ms, restore 0.742/3.191/182.730 ms. Maximum VmHWM 10,384 KiB. Tree capture median 10.627/12.564/16.714 ms, max VmHWM 10,444 KiB. Logs `../binary-gated3-allocator.jsonl`, `../binary-gated3-tree-allocator.jsonl`, `../binary-gated-release-benchmark.jsonl`, `../binary-gated-tree-release-benchmark.jsonl`.
- 30 paired uninstrumented original text runs against hardened d39caaa9d111cdf7c83b08f476c1a1da3a3df165e07d6742d0022f95b4e7839e: capture -32.65%, restore -13.45%, RSS -0.56%, peak RSS -5.41%, PSS -0.72% (paired geometric ratios). Restore/RSS/PSS CI includes 1; executable median 7,556 vs 7,150 KiB. No claim of statistically established improvement in those metrics. Raw smaps and CIs `../binary-gated-text-regression.jsonl`, benchmark job `mx3dboo9-yvvzfy` exit 0. REA ELF hardening PIE/NX/RELRO/stack protector enabled; no RPATH/RUNPATH; fortify unknown, CET disabled; not a source static-analysis certification.
- Item 4 bounded selective binary restoration integrated; full tree transaction and trusted provider-turn fencing remain incomplete. Existing MCP session/request fences are not provider-turn identity. Next: characterize whole-tree restore against CoS source, preserve per-path authority and crash receipts before adding multi-file mutation; do not invent trusted provider evidence. No dependencies added relative to previous candidate, no production unsafe, commits or persistent processes.

## Historical binary integration gate — call-local instrumentation experiments

Operator specified capture <= 4,062 B and restore <= 7,235 B call-local delta, plus contemporaneous control peak without regression. Existing selected text-tree binary b2be12fc2c5a154513d4cbf6fc019646ab1b15c0c080b7b03710f9a621dab9c5 remains selected pending gate. Rechecked branch/base, 238 inputs and clean diff whitespace; BridgeDev only. Probe v2 records live_before, peak_live, live_after and explicit delta under mutex, rejects overlapping regions; development-only unsafe allocator wrapper never present in production. Same probe for accepted Item 1 control and candidate. 42 balanced pairs across 1/16/64 KiB per path, seed 21757 CPU6. Each candidate delta checked, peak medians/maxima checked per content size. Raw logs preserve every sample including noise; no cherry-picking or redefinition.

- `binary-gated-source/` initially introduced bounded 4 KiB stack metadata serialization with spill for large trees; byte/MAC format unchanged. Probe control SHA 520391fdd0b45223a244c9c23b7dffb8123d1f21bebffca54718449acc3efb89; first instrumented candidate 3bf2f6fc0f42add206df802aa8bca109984f88c133bd5a632844e6c8e0597b9b. `mx3byb2i-08jolu` exit 1 (gate, not compile): capture 97,526 B max/median, 2,112 B max delta; control 99,436/4,062 B. Restore median 101,810 vs control 101,642 B, max 102,337 vs 102,169 B, delta 5,945 vs 5,817 B. Failed paired-control restore.
- Then released authenticated selected metadata and loaded record before audited text publication; kept raw signed range verification and legacy content ownership. Instrumented revision `allocator-binary-gated2-preview/veyl` SHA 4ddb1ccabcb3b2f783f95c7a2dc247d105a952e70cd5b313d047a9bb5d4a1f00. `mx3ce705-eoivts` exit 1 (gate): capture unchanged at 97,526/2,112 B, no worse pairs; restore median 101,540 vs 101,642, max 102,067 vs 101,785, delta 5,675 vs 5,817 B. Seven raw restore pairs worse, all attributable to pre-call baseline variation (candidate delta <= control in those pairs). No integration yet. Raw `../binary-gated-text-allocator.jsonl` and `../binary-gated2-text-allocator.jsonl`.
- Expanded mixed text/binary tree test to verify both modified binary and deleted text restoration, mode, nanosecond timestamps, restart and unchanged Git index/HEAD. Full release/Clippy/compatibility on new revision outstanding. Phase attribution diagnostic separate.
- CoS caller source `mcp/call-context.ts` uses trusted page/request evidence joined to native request metadata and durable session identity, not model-provided ID. Veyl has authenticated MCP session and request fallback only; provider-turn parity requires trusted provider adapter. Do not substitute unverified JSON-RPC request IDs or caller strings for provider turn IDs. Future batch restore must keep source/undo records pinned, revalidate full preview revision and per-file guards, reconcile partial effects without replay, and recover quarantine using signed per-path proof.

## Binary checkpoint increment — isolated functional PASS, acceptance pending

The eight-input binary implementation is preserved in `../binary-checkpoint-source/`; release SHA-256 `cddd85f23c4fd4c7902bcd9ec2dd7e290ebb73ae3f03e987ab932a27606ac30b`, hooks `32d8652dfb69f8370c49059e401f57f03995fae5ffca56714ebf33634746c227`, manifest `../BINARY_CHECKPOINT_SOURCE_SHA256SUMS` (239 inputs). Signed raw-byte ranges, existing audited publication, preserved permission bits and nanosecond atime/mtime, fixed 64 KiB content scratch, 64 MiB total limit. Rust 165/165, Python 43/43, checkpoint hooks 27/27 twice, scoped receipt hooks 2/2, dashboard 5/5 and both warning-denied Clippy profiles pass. Legacy explicit text/tree reader compatibility passes; older readers reject binary schema (downgrade not supported). Binary allocator peak 96,991 B capture and 101,665 B restore across 64 KiB, 1 MiB and 64 MiB files; original text benchmark 30 paired runs improves capture -31.93%, restore -16.02%, peak RSS -11.00%, RSS -6.36%, PSS -8.05%. However original text capture peak 99,596 B exceeds 99,436 B ceiling by 160 B. First compact experiment reduced it to 99,516 B, still 80 B above ceiling (42 paired samples, `mx3bcet5-omioel`, exit 0). Second compact experiment boxes binary-only timestamps and present file metadata and uses a fixed explicit-path array. Its text capture median 99,428 B, maximum 99,571 B, maximum additional 4,014 B; contemporaneous accepted control median 99,436 B, maximum 99,579 B, additional 4,062 B. Restore maximum 102,593 B, additional 5,945 B. Although the candidate reduces both paired maximum and median, it exceeds the historical absolute capture ceiling by 135 B, and the unchanged control also exceeds that historical ceiling. Do not waive or redefine the gate. Second compact instrumented ELF `e6161830cfd9cde13297536eb757614a155313463115419262ba78beecb1029a`, job `mx3bhp5r-0dxev4` exit 0; raw `../binary-compact2-text-allocator.jsonl`, `../binary-compact2-allocator.jsonl`, `../binary-compact2-tree-allocator.jsonl`. All 18 binary samples at 64 KiB/1 MiB/64 MiB: capture peak 96,999 B, restore 101,809 B, additional 1,797/5,957 B; all 18 fixed-64-path tree samples peak 160,033 B, additional 65,003 B. Compact source `../binary-compact-source/` is not selected; full uninstrumented regression, Clippy, exact release physical comparison and compatibility for that revision remain outstanding. Selected source remains the verified Git-tree increment below. No production promotion.

## CoS project checkpoints — bounded Git-tree increment verified (selected candidate)

Integrated 12 exact verified inputs at unchanged base `c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4`. Selected release `b2be12fc2c5a154513d4cbf6fc019646ab1b15c0c080b7b03710f9a621dab9c5`; optimized hooks `e213beebc090aed2943b05369bb4af30aab242aba4e15f4edeaa7c449618a992`. Explicit `capture_tree` plus local policy-v4 opt-in `automatic_project_checkpoints` (managed static Standard, explicit file/checkpoint grants, no OAuth or additional roots), pre-publication audited write/edit/patch capture, authenticated MCP session/request-key fencing, confined read-only Git inventory, ignore rules, 256 paths / 16 MiB total / 64 KiB per text file, cooperative 10 s budget. Rust 165/165; Python 38/38; hook checkpoint 20/20 twice; scoped receipt 2/2; dashboard 5/5; normal/release warning-denied Clippy pass. Fixed release runner allowlist and added negative controls. Fixed 64 paths, 1/16/64 KiB per path: median capture 10.38/11.24/17.50 ms, logical peak heap exactly 157,985 B (62,955 B additional) at each size. Item 3 bounded native text increment PASS; full CoS provider-turn fencing, arbitrary tree restoration and broader scope remain incomplete. Binary experiment separate under `../binary-checkpoint-source/`. No production promotion. See [evidence and limitations](COS_PROJECT_CHECKPOINTS.md).

## CoS project checkpoints — final bounded storage PASS (selected candidate)

Item 1 integrated at unchanged base `c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4`; exact release `b313f4f4fe7e9925d69126e9e43ec54b0aabcc93a6fc57a2dd89d9700cb15ae0`. 30 CPU-6 paired runs: capture -35.32%, restore -26.42%, RSS -4.34%, peak RSS -9.16%, PSS -5.52%; all five confidence intervals favor candidate. Executable mappings 7,252 KiB vs Lean3 7,588 KiB; residual +58 KiB vs contemporaneous hardened median. Allocator max capture 99,436 B and restore 101,785 B, additional restore 5,817 B (42 samples). Rust 165/165; Python 34/34; checkpoint hooks 15/15 twice; scoped receipt 2/2; dashboard 5/5; normal/release Clippy -D warnings PASS. Exact hook ELF `b28946fb8aca4a4650fcaa39e3df4947ec06b9373bf6c65ac970b1ddef741d05`. Regression job `mx390vyf-9oo664` exit 0. All thresholds in the final requested gate pass. Adopted v3 signed ranges in this isolated candidate only; downgrade and independent full locked matrix remain uncertified. No production changes or delegation. Items 3–5 are now eligible for incremental implementation. See [full evidence](COS_PROJECT_CHECKPOINTS.md). Historical sections below are superseded.

## CoS project checkpoints — codegen reduction PASS; residency acceptance FAIL

BridgeDev-only follow-up at `c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4`. Five isolated lean revisions consolidate serialization, erase generic I/O and publication boundaries, split cold paths, and release unselected restore entries. Lean3 `.text` is 7,328 B below the retained hardened ELF; capture peak live heap 99,436 B, restore 103,852 B (792 B above the prior prototype's restore peak). Its 30-pair run improves all aggregate point estimates but executable mappings rise 422 KiB and RSS/PSS intervals include regression. Lean5 `.text` is 15,840 B below baseline, but the fresh 30-pair run regresses RSS +12.83%, peak RSS +6.92%, PSS +16.29%, executable mappings +1,784 KiB. Both focused release suites 10/10 and legacy reader/guard compatibility PASS; no full new release matrix or lean5 allocator result. No experimental format or source adopted. Hardened `d39caaa9d111cdf7c83b08f476c1a1da3a3df165e07d6742d0022f95b4e7839e` remains selected. Item 1 is not accepted; Items 3–5 blocked by explicit prerequisite. See [exact evidence](COS_PROJECT_CHECKPOINTS.md). Next: attribute resident executable pages to actual ELF ranges and hot symbols before further layout changes, rather than treating total `.text` as a residency proxy. No promotion or delegation.

## CoS project checkpoints — quarantine finalization PASS; strict memory gate FAIL

BridgeDev-only candidate `candidate/cos-project-checkpoints`: retain the fsync-before-backup-clear fix and three new quarantine cases. Exact release `d39caaa9d111cdf7c83b08f476c1a1da3a3df165e07d6742d0022f95b4e7839e`; hook ELF `4e7f1bc3eb8326c967346fbec013a1fbe95a718242f6403e59d0e4bcfcd81b69`. Optimized Rust 165/165, Python integration 33/33, dashboard 5/5, checkpoint hooks 14/14 twice, scoped receipt hooks 2/2, normal and release warning-denied Clippy PASS. A separate signed-range 64 KiB scratch prototype passes ten focused release cases and legacy-reader compatibility, but fails the strict paired memory gate: pooled 60 pairs show capture -40.34%, restore -14.25%, peak RSS -3.14%, PSS +3.57% (95% CI +0.87% to +6.37%). The first run regressed both memory metrics; the repeat improved both. Allocator instrumentation confirms bounded new-record heap growth, but physical PSS remains above baseline. Do not adopt its format or advance the roadmap. See [evidence and limitations](COS_PROJECT_CHECKPOINTS.md). Production unchanged.

## CoS project checkpoints — envelope optimization rejected; verified baseline retained

The streamed signed-envelope experiment passed Rust release 167/167, Python release 32/32, dashboard 5/5, hook checkpoint 11/11 twice, receipt hooks 2/2, bidirectional old-record compatibility and normal/release warning-denied Clippy. Both 30-pair runs improved capture but regressed RSS/PSS; the two experimental source edits were reverted, with source and binaries retained separately. All non-document inputs in the prior 306-file build manifest match; exact retained release `32d4b575...` passed a fresh 8/8 checkpoint smoke run. See [follow-up evidence](COS_PROJECT_CHECKPOINTS.md). No promotion or next roadmap work; allocation-rate measurement and full independent parity remain open.

## CoS project checkpoints — optimized regression PASS

Candidate `candidate/cos-project-checkpoints`: descriptor-pinned streaming verification, crash-safe quarantine, explicit signed empty-directory pruning. Exact release ELF `32d4b575205c290e4d3af0cc4febbf1bb9356986ad77aaa36b9065990021ab68`. Rust release 165/165, integration 32/32, dashboard 5/5, optimized checkpoint hooks 11/11 twice, receipt hooks 2/2; normal/release Clippy and 53 locked hashes pass. Preview improves, capture and peak RSS regress in paired benchmark. Full locked matrix and downgrade not certified; unresolved quarantine never age-deleted. [Evidence, limits and next gate](COS_PROJECT_CHECKPOINTS.md). Production unchanged.

## CoS incomplete capability closure — BridgeDev-only candidate

Candidate `candidate/cos-incomplete-parity`: one-shot offline Bubblewrap image decoder, streamed memfd input, explicit fresh unified Standard OAuth image scope. Optimized ELF `eba396bf12c8e9e4d6074171c6d79e4e5b4e6e691ce89eb58100b4116dc0dc64`; release image 4/4, OAuth 2/2, TimeShift 9/9, product 9/9, hook OAuth 2/2 and Clippy pass. Dedicated Tailscale daemon memory traced; no ingress change. [Evidence and remaining parity](COS_INCOMPLETE_PARITY.md). Production unchanged.

## CoS image I/O — BridgeDev-only candidate

Candidate `candidate/cos-image-io`: scoped native MCP `view_image` for managed static Standard clients, bounded first-frame PNG normalization in a resource-limited child. Exact optimized ELF `4f380051320d02fecfbfb30a83b4a86a0ef7ed0ed60bb5ebd4f2395583af2449`. Guarded Rust 165/165, release image 4/4, product 9/9, hook pin crash 2/2, JS 5/5, Rust Anything replay 5/5 and Clippy passed. See [implementation, evidence and exclusions](COS_IMAGE_IO.md). No production changes or delegation. Full locked matrix, worker kernel confinement, broader OAuth and remaining CoS parity not certified.

## BridgeDev-only follow-up — scoped pin recovery and operator visibility

Candidate `candidate/cos-operator-visibility`, based on `c1a082e`. Published scoped receipt pin recovery, idempotent retry, allocation reductions and local dashboard orchestration views implemented. Exact optimized ELF `2f4ec8457c228fc493567115ddb5584f161649a98d2762bc561bdd434ac74408`: 163 Rust tests, 36 applicable release integrations, 34 hook integrations, 5 JS checks, actual Brave and adversarial probes pass. 53 historical/supplemental pins intact. Fresh 60-pair benchmark p95 upper bound +17.85% is inconclusive against the 10% gate. Full locked matrix for this new ELF, privileged/external checks and remaining capability parity are not certified. Evidence in adjacent `FINAL_BRIDGEDEV_REPORT.md`; no production changes or agent delegation.

## M8 final remediation — local verification complete, promotion blocked

Exact build source `2a1372eae5694c2d7f75d0cdf7cb6a509477d5aa` on `candidate/cos-orchestration-m8-repair`. Optimized ELF `4d173806aa20dce7e4590a58bad326f4c3bd7a74d05dab73bc32299c249aefc0` and hook ELF `1790a15feba09af931435f4f0ad78edbca18af23c2978c862fea123381977191` are under `../remediation-evidence/exact/` relative to the source root. The version remains 0.9.2-beta, with persistent reader floor `veyl-linux-state-5`.

Guarded Rust 163/163 and warning-denied Clippy passed. Release integration has 260 passes and 13 explicit skips. Hook execution has 69 passes, including all 14 updater stop points and scoped snapshot crash and contention. Both provider workflows and the managed disposable restart passed. The strict independent wrapper exercised all original and supplemental inputs and remains red on 65 historical cases and one older reviewer contract. The 30-pair file-read gate is inconclusive because the p95 upper bound is +13.71%.

Review [exact verification and exclusions](M8_FINAL_VERIFICATION.md), the [65-case table](M8_HISTORICAL_CASES.md) and [analyzer disposition](M8_ANALYZER_DISPOSITION.md). ChatGPT's independent reproduction, AGY disposition and pin registration, the filesystem and authenticated external gates, and operator approval remain open. Production and both audited artifacts were preserved.

## CoS M8 audit repair — isolated candidate (PARTIAL)

Candidate `candidate/cos-orchestration-m8-repair`. State-5 reader floor prevents incompatible same-version replacement; scoped export runs in leased worker outside admission locks, with durable receipt before mkdir and cancellation recheck; opt-in diagnostics use bounded nonblocking enqueue. Exact optimized `../preview-final/veyl` SHA-256 `24f54dec27f5f99dfa02ca7aa6f18250e0f88da80a612e628052e91971cec906`. Original M8 downgrade negative control reproduced, repaired candidate passed. See [repair contract and evidence](COS_M8_REPAIR.md). Independent locked runtime, guardian outage protocol, historical wrapper repair, authenticated cold boot and fresh performance acceptance remain open. No production changes.

## CoS M8 development build — ready for independent audit (PARTIAL)

Candidate candidate/cos-orchestration-m8, based on independently accepted Step 1 e6452f8. Scoped remote admission for fixed Standard worker/reviewer profiles; bounded pinned Git exports, read-only reviewer snapshot, real concurrent isolated workers, receipt-gated ACK, signed stdout recovery. Exact optimized ../preview/veyl SHA256 1a68c77c47f447569c4035d28835f299ddaa9a2def239d0264576e9e0dc64933. BridgeDev 25/25 hook integration (including separate three-worker test), 15/15 applicable release integration, 163/163 Rust, guard 7/7, Clippy clean, original 28 + independent 10 supplemental pins verified. [Contract](COS_M8_DEVELOPMENT_CONTRACT.md), [handoff](COS_M8_BUILD_HANDOFF.md). Full locked runtime, active footprint, pinned M8 performance, scoped chaos/mutations and independent acceptance pending. No production changes.

## CoS combined M4–M7 increments (PARTIAL)

Candidate candidate/cos-orchestration-m4-m7. Retention pin + resource/native authority binding fix; opt-in independent review gate, durable bounded worker inbox, head/tail output, bounded static read batch. Exact optimized ../preview/veyl SHA256 4dd2351910c503e94e228b9918eed034583394cc7da79cc9088d45c82ecc28ba. BridgeDev 23/23 hook integration, 14/14 applicable release integration, 163/163 Rust, Clippy clean, 28/28 locked pins. [Receipt](COS_M4_M7_ACCEPTANCE.md), [contract](COS_M5_M7_CONTRACT.md). M3b remote job admission, actual M5 worker execution, immutable M4 check checkout, broader OAuth/Code Mode and final M8 remain open. No production changes.

## CoS M3a — local dispatch fence (PARTIAL)

Separate candidate/cos-orchestration-m3 preserves M2 audit target. Local dispatch admission and pause/cancel linearized with goal-store lock; operation generation/key/argv checked on attachment/result publication. Exact preview ../preview/veyl SHA256 cbd854ff96422b93d4f7475fed200d6f4f221af0a9dfd77071887fd71ee083a2. BridgeDev 18/18 hook integration, 11/11 release integration, 159/159 Rust, Clippy clean, 28/28 locked pins. [Design](COS_M3_LOCAL_FENCE.md), [receipt](COS_M3A_ACCEPTANCE.md). Remote scoped runner identity/admission (M3b), independent M2 acceptance and remaining security/performance gates pending. No production changes.

## CoS M2 — foreground continuation candidate (PARTIAL)

New isolated branch candidate/cos-orchestration-m2 based on 23b2b93d; uncommitted source retained for review. M1 expiry/blocker corrections, source-fingerprinted Cargo guard, persisted phases/key/operation generation, signed receipt reconciliation, explicit uncertain abandonment. Exact release ../preview/veyl ffa045e48e863e66b63710fed2e4d8d6b9a7762aa1c5fb6c1341222d22d2db17. BridgeDev 15/15 hook integration, 11/11 applicable release integration, 159/159 Rust, Clippy clean, 28/28 locked pins. Latency target not established; M3 HTTP epoch and M4 evidence gating remain unimplemented. [Receipt](COS_M2_ACCEPTANCE.md), [contract addendum](COS_M2_CONTRACT_ADDENDUM.md). No production changes.

## CoS orchestration M1b — linked import, crash-tested candidate

Local M1a checkpoint 23df9fc843616018819c627fa1677e1406efaa6e; M1b adds explicit same-owner linked import, strict unique JSON, atomic publication and non-inherited evidence/runner state. Exact optimized preview ../preview-m1b-strict/veyl, SHA-256 ee36efaac30f48787172c0dd5c5bc79464d70c363cc03b73d1061453603acbe9. BridgeDev 6/6 hook integration (two real crash positions), 5/5 release integration, 90/90 candidate hook unit, Clippy clean. Full exact-candidate normal Rust and locked matrix not yet verified; baseline namespace/cache limitations and benchmark in [acceptance receipt](COS_M1B_ACCEPTANCE.md). [M2–M8 contract](COS_CONTINUATION_CONTRACT.md), [broader Web control capability matrix](COS_CAPABILITY_MATRIX.md). No promotion or version change. Next M2 failure-injection tests and transactional state machine in a separate candidate.

## CoS orchestration M1a — provider-neutral context handoff

Pinned CoS v2.1.57 (7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec); [source mapping and staged Rust architecture](COS_PORT_PLAN.md). The isolated candidate adds a read-only `veyl goal handoff ID [--expect SHA256]` command using existing ownership checks and durable goal data. Optimized preview `../preview/veyl`, SHA-256 `09f92f319e26ce9f44f3bd979120fff44fc6ea5c2cc24ab28eb96b21848ed5f2`. Fresh integration 4/4 (snapshot, stale digest, foreign/unknown client, checkpoint persistence, isolated restart; existing goal and job controls), strict digest unit test 1/1, Clippy zero warnings, locked pins 28/28. Production 0.9.2-beta and BridgeDev untouched. Rust Anything report and bounded REA evidence under ../evidence. Native MCP analyzer rejected calls; CLI fallback succeeded. Full CoS runtime and behavioral parity not claimed. Next: durable session and transactional continuation, then worker broker. No version bump or promotion.

## 0.9.2-beta — repaired SIGKILL foreground recovery candidate ready for exact-SHA approval

Repaired candidate `../release-092-r2/veyl`, SHA-256 `69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd` (evidence in `../evidence-092-r2/ACCEPTANCE_REPORT_092_R2.md`, source manifest `../release-092-r2/SOURCE_SHA256SUMS`), resolves the stale foreground Serve route defect after abrupt `SIGKILL` (`src/tailnet/managed.rs`: strict shape/host-verified `recover_state` under exclusive directory lock in `Node::start(..., false)` while keeping `adopt_preview`, `tailnet login`, `child()`, and persistent/foreign routes fail-closed).

Physical reboot acceptance passed on live `0.9.2-beta` (`e03987cb... -> f82a2e9b...`, cold start `6.653s`, public relays `5.778s - 9.471s`, BridgeDev `PID 1020` unaffected). Production (`46516d02...`), `main`, GitHub, and crates.io are untouched pending operator/BridgeDev approval of the exact `69240a9e...` binary before deployment, canonical promotion, GitHub release, crates.io publication, and subsequent CoS source analysis.

Next-version (0.9.3) queued requirements (recorded only, not implemented in 0.9.2-beta): clearer persistent user-level YOLO authorization wording (file modification, command execution, security boundaries, zero root implication) and explicit initial onboarding choices for persistent YOLO and systemd startup.

## 0.9.2-beta — managed user-service namespace correction

Candidate `../release-092/veyl`, SHA-256 `46516d027b6f6e871c47a6ec428557faa2b108bac51fd4a065f6a20dc9883097`. Corrects the actual managed service startup failure (host root maps to overflow UID in the generated user-service sandbox). Fixed-path, invocation-bound executable attestation preserves ProtectSystem and NoNewPrivileges; the generated-unit upgrade preserves the exact old unit. Crash-recovery tests now wait for bounded kernel lease release and handle procfs exit races. Clippy, 155 Rust tests, 9 exact-ELF focused cases (including real systemd namespace with missing/stale negative controls), nested generated-unit migration/lifecycle, updater rollback, and 3 fresh test-hook crash/migration runs PASS. Prior 28 locked hashes intact; historical matrix limitations unchanged. No authenticated managed production/reboot acceptance yet. Existing fallback service and BridgeDev unchanged. See the [managed Tailnet report](MANAGED_TAILNET_2026-11-29.md).

## Managed independent Tailnet production checkpoint

The managed userspace node has an exclusive identity lease and a dedicated foreground Funnel route. The candidate can adopt a stopped preview identity in place, migrate the saved issuer and return to a system-node issuer with a fresh OAuth registry. The live preview identity and BridgeDev remain under their current owners.

Candidate `../release-managed/veyl`, SHA-256 `5ca278348730b291022b45fa924ac832adaa698310bdb66e6e622e522f2c9413`. See the [managed Tailnet report](MANAGED_TAILNET_2026-11-29.md) and release receipt. Production promotion requires exact approval, real ChatGPT acceptance on the managed service, and a physical reboot check.

## 2026-11-29 — ChatGPT discovery timeout root cause & independent port-443 readiness

Production `veyl.service` remains untouched on `0.9.1-beta` (`0dbc3b3f8e1aee680e1dca20a119ab1d4ccf1a4fb84bf83e70f3437532d42ec1`, PID `208391`, Funnel `:10000`). BridgeDev remains untouched on `:443` (`PID 974`, Tailscale root `/` handler plus 6 disabled legacy Veyl tombstones `/veyl/*`, `/veyl-oauth/*`).

Live probing across all three public Funnel IPv4 relays (`176.58.90.46`, `176.58.90.63`, `176.58.90.145`), TLS/ALPN (`h2` & `http/1.1`), HTTP/1.0..HTTP/2, and wire OAuth routes confirms Funnel `:10000` delivers requests to Veyl (`0 ms` handler latency), whereas ChatGPT's cloud `oauth_config` times out after `~30.45 s` on both `:8443` and `:10000` while succeeding on `:443` on the same hostname. Root cause points externally to ChatGPT's standard-port `443` requirement (with external `AAAA` IPv6 relays on `:10000` unprobed from this IPv4-only host).

Candidate `../release-chatgpt-443/veyl` (SHA-256 `bf71791abefdf8e0ce53522723db4391c5045eb402a3960ef7a7996941c55a1a`, `SOURCE_SHA256SUMS` recorded alongside) adds pre-handler `VEYL_OAUTH_TRANSPORT` diagnostics, non-443 Funnel compatibility advisories, and safe `veyl serve change-funnel-port --public-port 443 --yes` retired-tombstone cleanup (refusing fail-closed while BridgeDev `/` is present). Supported independent port-443 options once operator-authorized: (1) free `:443` from BridgeDev and switch Veyl Funnel to `https://example-tailnet.ts.net/mcp` via `--public-port 443`, or (2) configure Cloudflare Named Tunnel (`veyl up --cloudflare`). See `../ROOT_CAUSE_REPORT_2026-11-29.md`.

## 2026-11-29 — Automatic OAuth discovery checkpoint

Production Veyl is 0.9.1-beta on dedicated port 10000. BridgeDev is active on 443 with a separate bearer/secret-path transport. The candidate fixes metadata HEAD responses and OAuth UTF-8 media parameters and provides opt-in bounded request tracing. ChatGPT's cloud timeout remains unattributed. The required live pairing and authenticated invocation await operator-approved testing on the same issuer.

Candidate `../release-oauth-discovery/veyl`, SHA-256 `0dbc3b3f8e1aee680e1dca20a119ab1d4ccf1a4fb84bf83e70f3437532d42ec1`. See the [discovery report](OAUTH_DISCOVERY_2026-11-29.md) and the candidate receipt for exact verification. Keep production untouched until approval. Orchestration remains pending.

## 2026-11-29 — Independent selectable public port candidate

Supersedes the unaccepted shared Unix-socket experiment; no new proxy, privilege or service dependencies. Fresh independent setup auto-selects authorized free 443/8443/10000, or pins `--public-port PORT`. Offline `veyl serve change-funnel-port --public-port PORT --yes` uses a unique retained policy/issuer generation, revokes old tokens, retains jobs/goals/static grants, refuses conflicts, active jobs and direct runtime overrides; existing explicit legacy shared behavior retained only for backward compatibility. Exact release `../release-independent/veyl`, SHA-256 `c14f6275694eeb410e2dd3d3bdf6c25af77f33d004d8b2bf345744f8bfb91867`. Guarded release and 26/26 exact ELF focused tests PASS, process `mx1u3hpa-leze66` exit 0: independent 2/2 (repeated 8443↔10000 and exclusive 443↔10000, conflicts, stale token rejection, crash cleanup, override denial), legacy migration 2/2, shared 16/16, unified 6/6. Existing production PID 162281 on 8443; BridgeDev PID 974 on 443; port 10000 unoccupied in last LocalAPI snapshot. Intended new URL `https://example-tailnet.ts.net:10000/mcp`. Full locked suite, independent acceptance, live ChatGPT automatic discovery and actual reboot not verified. Await exact artifact approval for controlled local cutover; no production mutation. Prior 8443 ChatGPT discovery failure not proven to be port-specific.

## 2026-11-29 — Dedicated foreground ingress successor

Exact isolated 0.9.1-beta ELF `../release-final/veyl`, SHA-256 `2001fded9d0ab46e62984c8354169e2540c5aeef5c43cdb4c6f9c1562b214979`. 64/64 focused exact-ELF tests, including both issuer migration ports, complete advanced Funnel, simulated cold boot, existing locked two-mode; 153 Rust tests and Clippy PASS. Old live shared forwarding handlers quarantined on operator authorization, unrelated Tailscale config and BridgeDev PID unchanged. Production Veyl still stopped; new issuer not activated. See [dedicated ingress verification and limitations](DEDICATED_INGRESS_2026-11-29.md). Await exact artifact approval before controlled offline migration, install, start and fresh pairing. Preserve signed idle-job requirement and old records. Fresh independent acceptance and physical reboot pending.


## 2026-11-29 — Stability acceptance checkpoint

The isolated 0.9.1-beta stability candidate is in `../release-stability/veyl` relative to the source root. Its SHA-256 is `b73b81d9fdb3bdbafdbbd07a386954b4d84ddeeafcc172bf99f9b70ec0754de6`. See the [stability report](STABILITY_ACCEPTANCE_2026-11-29.md) for fixes and runtime evidence, the [benchmark](STABILITY_BENCHMARK_2026-11-29.md) for measurements and the candidate receipt for the test matrix.

Acceptance remains **PARTIAL**. The live Veyl unit has failed. The shared issuer can route to its fixed port before the user service runs on a cold boot. Keep BridgeDev available. Production ingress recovery, service restart and ChatGPT re-verification require separate operator approval. Keep CoS work pending until the stability gates pass.

## 2026-11-29 — Performance 0.9.1-beta candidate

Current production and public release: 0.9.0-beta, commit `71a4db3899f6430c0be911bf1bba6aa700d1adf8`. New candidate `../release-final/veyl` SHA-256 `d803266de9158960f82dd56afbd338ccf782039a8cddc08f02f11ff75b909d24`. See STATUS and `../VERIFICATION.json`. Await exact approval before native updater, live verification, canonical promotion and publication. Preserve BridgeDev, current permissions, and rollback. Further performance work must be measured and avoid security weakening or persistent monitoring.

## 2026-11-29 — Final 0.9 beta UI candidate

Visual direction accepted; removed Local gateway header subtitle. Guarded build and exact ELF focused acceptance passed. Candidate `../release-ui-approved/veyl` SHA-256 `0b3b21de8f00a4771b91c1bf5db5b04a33b19d3ff3a77fbe805400d2fb4c5a62`. See STATUS and `../VERIFICATION-ui-approved.json`. Await explicit exact-candidate approval, then perform release preflight, native update with rollback, live verification and authorized promotion/publication. Do not modify BridgeDev or broaden scopes.

## 2026-11-29 — Refined operator UI preview

Open http://localhost:7333/dashboard (read-only synthetic preview). The latest design is source-only; do not mistake the previous compiled binary for this revision. See STATUS. Original v1 files and manifest are retained at `../ui-v1-snapshot`. Next: operator visual feedback; once accepted, guarded release build, full embedded browser regression and new exact-candidate receipt before any installation. Preserve BridgeDev.

## 2026-11-29 — 0.9 dashboard/marketplace successor

Test the read-only source preview: `python3 -B tests/dashboard_preview.py --port 7333` and open http://localhost:7333/dashboard. Exact compiled candidate is `../release-marketplace-scoped/veyl` (SHA-256 `d4517e61db3e6959ee4e582c50cc455af9038800a3a5d650067ac6b8496c2008`). See STATUS and `../VERIFICATION.json` for tests, pending gates and source identity. New provider entries are not automatic grants or installed dependencies. The first new verified recipe is Sequential Thinking; remaining runtime reviews, especially Playwright/ast-grep, need dedicated isolation and integration checks. Keep BridgeDev and production unchanged until exact operator acceptance.

## 2026-11-29 — 0.9.0-beta ready for isolated operator evaluation

See STATUS for exact binary, passing tests, and unresolved root-controller/model-provider gates. Pending operator approval: install the final candidate using the native updater; verify live TUI/service, OAuth clients, existing grants, and optional metadata reauthorization. Publish only the exact approved version; reserve stable 0.9.0 for hands-on acceptance. BridgeDev must remain untouched.

## 2026-11-29 — parity-final installed locally

Exact ELF `a8d57a263e9cfa76e5c2531f8ffbf8fcd2c5207b59eba8d83bc85e187b760b3d` installed and live verified. Receipt `../PARITY_FINAL_DEPLOYMENT_RECEIPT.json`; see STATUS. Next: operator explicitly selects TimeShift retention and provider workspace, configures with `--reauthorize`, pairs fresh ChatGPT plugin, verifies real tool discovery and reversible edit/rewind. Keep current OAuth registration until new connection verified. Do not alter BridgeDev. Local-only approval; no public release or version change.

### Pre-install AGY candidate report

Exact verified candidate executable: `~/.local/share/veyl-development/candidates/parity-workflow/release-parity-final/veyl` (`veyl 0.8.1-beta`, SHA-256 `a8d57a263e9cfa76e5c2531f8ffbf8fcd2c5207b59eba8d83bc85e187b760b3d`; source manifest `../SOURCE_SHA256SUMS-parity-final`). See `STATUS.md` and `docs/PARITY.md` for verified checks, `tests/oauth_scope_reauthorize.py` results, and exact parity scope. Deployed production (`eba483d1...`, PID 518405), `~/.local/state/veyl`, and BridgeDev (`PID 288570`) remain untouched pending explicit operator approval to upgrade via the native updater and perform the guided OAuth scope reauthorization and plugin switchover.

## 2026-11-29 — scoped OAuth parity candidate deployed locally

Approved exact ELF `eba483d137f15ff9988aa73c9986c81fb72084442be07579b15c0599f3cb246b` installed and verified. See STATUS and `../LOCAL_DEPLOYMENT_RECEIPT.json`. Existing permissions preserved. Do not retire BridgeDev until remaining scope reauthorization, connector schema refresh and independent migration acceptance are complete. No publication or version bump.

### Pre-install checkpoint

Exact pending ELF `~/.local/share/veyl-development/candidates/parity-workflow/release-scoped/veyl` SHA-256 `eba483d137f15ff9988aa73c9986c81fb72084442be07579b15c0599f3cb246b`. Tests and limitations in STATUS and `../VERIFICATION.json`. Current installed updater-fix remains in production. No automatic new grants. After exact approval, use native absolute-bundle updater and repeat live OAuth/static/provider checks; do not retire BridgeDev until independent acceptance and existing-pair scope reauthorization workflow are verified.


## 2026-11-29 — locally deployed updater checkpoint

Exact updater-fix ELF `d147da3176d1bc8450eff2089c430280be32852daf511238ba89971dc33f6629` installed with native updater and live verified; see STATUS and `../LOCAL_DEPLOYMENT_RECEIPT.json`. User approved local installation only. No canonical main promotion, version change or publication. Remaining work: scoped OAuth upstream workspace grants and release synchronization when authorized.

### Pre-install verified updater checkpoint

Pending exact acceptance: `~/.local/share/veyl-development/candidates/updater-fix/release-verified/veyl` (SHA-256 `d147da3176d1bc8450eff2089c430280be32852daf511238ba89971dc33f6629`). Unified and legacy updater real isolated lifecycle, rollback, and focused authorization/client/monitor regressions green; see STATUS. Do not install earlier `release/veyl` (failed readiness test). Current production unchanged. Exact operator approval, release version decision and post-install OAuth/Tailscale verification remain required. Upstream workspace delegation remains a separate security-sensitive checkpoint.


## 2026-11-29 — client lifecycle checkpoint

Pending tested candidate: `~/.local/share/veyl-development/candidates/client-lifecycle/source`; release ELF at sibling `release/veyl`, SHA-256 `048e7427c57e32ff51a21a287c9683d941baa7948769a761f5770f36ec51b5f0`. Production still runs prior one-line mode build; disabled legacy static ChatGPT was removed separately using this candidate's checked local command, without touching OAuth or restarting. See STATUS for exact checks. Preview the candidate help or dashboard with `tests/dashboard_preview.py`; browser tests exercised real disposable backend. Await explicit exact-candidate acceptance before install, publication or version bump. Fix the unified-service updater lifecycle in a separate security-reviewed checkpoint.


## 2026-11-29 — one-line mode candidate

The verified published r8 is installed and active; the one-line output fix is staged separately under `~/.local/share/veyl-development/candidates/mode-one-line/release/veyl` (SHA-256 `3eae5c6ff51721c816abfcef4a26849e17fe3f6ecc73868fbb54ac6b32387b4e`). Running this exact candidate with `mode` against the current registry printed `Yolo`; `mode list` remains detailed. Guarded release build, registry (2), authorization (9) and onboarding (6) passed. Do not promote the new candidate until the operator approves it. Do not overwrite the immutable v0.8.1-beta GitHub artifact or bump version without explicit instruction. The native updater's legacy unit detection remains defective on an active unified service; see STATUS and the retained r8 installation receipt before any future upgrade.


## 2026-11-29 — connect-r8-authorization verified handoff (ready for BridgeDev independent verification)

Candidate source at `~/.local/share/veyl-development/candidates/connect-r8-authorization/source` (`0.8.1-beta`) is built, verified, and staged for ChatGPT/BridgeDev independent verification. Production (`0.8.1-beta` `connect-r3` in `veyl.service`), canonical `~/Projects/veyl`, `R7_BASELINE_SHA256SUMS`, original r7 evidence, external `bridge-*.py` harnesses, and locked lab pins are untouched.

- **Staged binary**: `../release-0.8.1-beta-connect-r8/veyl` (SHA-256 `d2419ee9af7450551b3ba118a8922a8ff03681025ce5b1e185a11c1e849eabf7`, manifest `../release-0.8.1-beta-connect-r8/SHA256SUMS`).
- **Source manifest**: `../SOURCE_SHA256SUMS-0.8.1-beta-connect-r8`.
- **Key fixes completed beyond Codex checkpoint**:
  1. Operator-approved removal of `START_FREE` (38 GiB minimum admission gate) in `tests/guarded_cargo.py`, `tests/test_guarded_cargo.py` (`6/6`), and `AGENTS.md` while keeping the 15 GiB emergency cutoff, lock, serial offline `--locked -j 1`, and 0.5 s monitoring.
  2. Live CLI `global_mode` control-socket precondition (`expected_generation` + `expected_policy_sha256` checked under exclusive policy lock unless recovering) so held/stale requests cannot overwrite newer committed global decisions (`HTTP 409`).
  3. Live quarantined OAuth recovery (`Server::apply_global_mode(..., recovering=true)` + `Durable::recover_global`): reloads verified on-disk `oauth-state.json` on live Standard recovery when `state.failed == true`, applies Standard atomically across registry and active grant families, clears quarantined deliveries/poison flag, and preserves fail-closed quarantine on any validation error.
  4. `veyl init` (`src/local_cli.rs`) emits `"default_mode": "standard"` consistently, and `src/mode_cli/transition.rs` fixes `AuditPhase` imports and post-parse `settings.audit_log` lookup for `last_interrupted_global_generation`.
  5. Note on multi-call test aliases: suites invoking `veyl-monitor` via `Path.resolve()` (`linux_features.py`, `dynamic_jobs.py`, `updater_lifecycle.sh`) require hardlinked/copied `veyl-monitor` aliases rather than symlinks so `argv[0]` preserves `"veyl-monitor"`.

## 2026-11-28 — connect-r8 AGY authorization repair handoff

All global mode decisions use an authoritative serialized transaction spanning static policy and durable OAuth. In addition:
- Stale-decision ordering on Unix control socket: live CLI global requests inspect and transmit both `expected_generation` and `expected_policy_sha256`. The daemon rejects stale or competing requests held on the socket with HTTP 409 Conflict (`"Stale global authorization decision; inspect current mode and retry"`), ensuring a delayed YOLO decision cannot overwrite a committed Standard decision.
- Marker consistency: pending transaction marker is normalized to constant `@global-authorization` (0600) to match BridgeDev's `bridge-durable-boundary.py` contract, while recovery parses the interrupted generation from the audit ledger intent record or existing marker format.
- Dashboard signature match: `snapshot.apply_global_mode` in `src/http/dashboard.rs` now properly accepts optional precondition, resolving Rust compilation failure.
- Guard preservation: restored `AGENTS.md`, `tests/guarded_cargo.py`, and `tests/test_guarded_cargo.py` to the strict 38 GiB admission limit matching baseline.

## 2026-11-28 — connect-r8 authorization handoff

All global decisions use the exclusive policy file lock. Live CLI sends one
owner-socket message before taking any write lock. The authenticated dashboard
calls the same gateway transaction directly. A stopped CLI takes the serve
lifetime lock before the policy lock and verifies the persisted OAuth binding
against the exact policy and workspace. Native writers take policy before OAuth
state or durable OAuth admission locks. The detached job runner already holds
a job-store lock at spawn, so it uses a nonblocking shared policy guard before
the durable grant guard. Existing process input uses the current policy digest
and its own shared grant guard.

The policy lock covers creation of `.clients.json.policy-pending` (0600),
publication of the OAuth snapshot and policy, publication of the owner-only
`.clients.json.policy-generation`, durable audit, and marker removal. Each store
uses staged writes, fsync, rename, and parent directory fsync. The generation
sidecar preserves the existing policy and OAuth snapshot formats. The marker
names the decision generation. Public OAuth work acquires shared
policy admission before locking OAuth state, including code delivery, exchange
and refresh. Existing MCP sessions re-admit each tool call. A signed OAuth job
receipt carries the policy path for the spawn guard. Existing receipts remain
readable, and work that reached process spawn follows the established supervision
and revocation rules. Global success in the ledger records that both stores and
static approval outcomes were durable. The marker governs when admission opens.

On restart, an outstanding global marker triggers a Standard reset before
listeners or issuer binding open. Recovery can read the old durable OAuth snapshot
when its inner interruption is specifically from a global operation. It never
replays elevation. Audit links the recovered generation and records the new
Standard decision. A normal restart with no marker preserves durable modes.
A failure that poisons live OAuth storage requires restart. Corrupt state, an
unrelated interrupted OAuth operation, binding mismatches, bad clock, and an
unavailable ledger can block recovery and leave admission closed. This checkpoint
does not infer or repair a split left by r7 without a marker. Existing r7 split
state requires a fresh operator Standard decision before relying on the policy.
Pending in-memory OAuth codes and deliveries expire across restart as before.
Legacy isolated OAuth profiles retain their separate operator entry points.
Use the same candidate binary for the gateway and operator commands when
verifying the transaction. An r7 writer can still publish static policy using
its old protocol while an r8 gateway is live.

After storage pressure subsides, run in this worktree under the unprivileged
BridgeDev environment with write access to the shared guard and loopback sockets.

```sh
python3 -B tests/guarded_cargo.py check --all-targets --features test-hooks
python3 -B tests/guarded_cargo.py test --features test-hooks -- --test-threads=1
python3 -B tests/guarded_cargo.py build --bin veyl --features test-hooks
python3 -B tests/global_authorization.py "$HOME/Projects/veyl/target/debug/veyl"
python3 -B tests/persistent_mode_switch.py "$HOME/Projects/veyl/target/debug/veyl"
python3 -B tests/registry_cli.py "$HOME/Projects/veyl/target/debug/veyl"
python3 -B tests/connection_code.py "$HOME/Projects/veyl/target/debug/veyl"
python3 -B tests/shared_oauth.py "$HOME/Projects/veyl/target/debug/veyl"
python3 -B tests/unified_lifecycle_e2e.py "$HOME/Projects/veyl/target/debug/veyl"
python3 -B tests/process_sessions.py "$HOME/Projects/veyl/target/debug/veyl"
python3 -B tests/guarded_cargo.py clippy --all-targets --features test-hooks -- -D warnings
python3 -B tests/guarded_cargo.py build --release --bin veyl
```

For an r7 negative control use the exact r7 ELF as the first argument to
`tests/global_authorization.py` and select
`test_stale_approval_issued_code_and_delivery`. The crash and concurrency
fixtures use r8 publication hooks and need no legacy split interleaving.
The independent `cross_store.py` is preserved byte-for-byte. Run the existing
locked acceptance harness separately with its pinned suites against the
unhooked candidate when available. A runnable r8 build, runtime evidence,
and exact operator acceptance remain pending.

## 2026-11-28 — Streamlined global permissions, CLI, TUI and goal verification (connect-r7; candidate only)

- Operator UX: `veyl yolo` / `veyl standard` are global short commands for existing enabled static and OAuth clients and future pairings. Explicit per-client overrides remain available and a later global selection resets them; disabled clients stay disabled. The local dashboard global selector and TUI Clients Y/S keys now apply globally; individual changes remain available via CLI/dashboard. Legacy commands remain supported behind `veyl help advanced`; no MCP capability removals. Unified mode-change output is a concise activation line, with warning only when legacy OAuth needs reauthorization. Short status retains JSON compatibility; native CLI consent for up, mode and connect accepts case-insensitive y/yes/yolo, rejects blank/no/other, and retains local TTY/explicit flag checks. Connect output reports approval without browser instructions.
- Health/Integrations are read-only scrollable TUI overviews: Enter/mouse detail actions, sort/filter hints, and selection markers removed. Real goals passed durable create/update/checkpoint/restart/pause/resume/complete/cancel and signed job linkage. Bounded runner fixture tested correction/retry/deadline/recovery/detached controls. Persistent OAuth goal and job ownership survives mode switches, refresh and restart. No claim that a ChatGPT model automatically continues a goal without client turns or configured adapter.
- Root causes found during verification: r6 short yolo alias was normalized into a static-only explicit-config command; r7 fixes it. A PTY pairing test hit real rate limits when rapidly pairing nine clients; isolated each answer in a fresh disposable gateway, without modifying limits. Rust onboarding assertions initially expected superseded help/output; updated candidate-owned presentation assertions and retained actual state readback and negative checks. No locked suite changed.
- Exact release: ../release-0.8.1-beta-connect-r7/veyl SHA-256 49ed0ab0480be56a74fd1b6b600d14d2868eec309230d79fe39c85ec8c45d9b6. Guarded Clippy and release build exit 0 (mx0om3as-rkgtt4); Rust 152/152 exit 0 (mx0oqw1t-7j2gad). Targeted black-box 43/43: persistent_mode_switch 10/10 (including all nine PTY confirmation outcomes, same credentials/session, goal completion and dashboard global changes); registry_cli 2/2, connection_code 3/3, shared_oauth 12/12, unified_lifecycle_e2e 6/6, chatgpt_oauth_locales 1/1 (mx0ooyhq-2xwbt6); durable_goals 3/3, goal_runner 5/5, tui_operator 1/1 (mx0oodb7-4ni9hv). Existing Python subprocess ResourceWarnings remain. 28 historical pins verified (mx0oprz1-6dtlqg). Static policy and OAuth changes use separate durable transactions, not a single atomic transaction; cross-store crash/concurrent pairing and independent security acceptance remain required. Full matrix, actual external model-driven goal adapter, and locked executable suites not rerun for r7.
- Production connect-r3 unchanged, veyl.service active PID 375990; canonical main clean/synced. No deployment, commit, push, publication, version bump, or live mode change. Codex requested to independently test combined r7 checkpoint before exact operator approval.

## 2026-11-28 — Persistent mode switching and native command compatibility (connect-r5; candidate only)

Live Veyl1 OAuth pairing succeeded; after user refresh the connected ChatGPT tool catalog exposed 126 tools. Direct Veyl1 exec_command /usr/bin/pwd completed in native YOLO (job d65afb9bf4ac8b429c6b73d68089931e, exit 0); run_command previously required a configured profile, and native absolute list_directory was rejected. Candidate retains already redeemed persistent OAuth token families and owner IDs across explicit local mode changes (live single/all and stopped), revokes legacy expiring grants and pending approvals on elevation, maintains Standard per-call permission checks, advertises stable core tool names/schemas, provides effective mode/workspace/authorized tools through system_info, and routes native run_command argv/command through the existing audited ExecCommand path only when both grants permit. Native absolute read-only inspection pins the selected directory or file parent and retains mandatory/optional protected-path filters. Direct upstream schemas remain grant-dependent; generic upstream tools remain available in core discovery. Dashboard text and CHATGPT.md updated. Existing live connect-r3 service and registration preserved.

Candidate ELF: ../release-0.8.1-beta-connect-r5/veyl, SHA-256 346e705e9c29d2bc08b88f4a56f0e2d35ceda986a0a5c8d02ccdd4f669921400. Guarded Clippy zero warnings and optimized build PASS (mx0o323n-rd4uyo); new persistent_mode_switch.py fails against connect-r3 and passes final r5, exercising same access token/session, refresh after stopped switch, stable core schema, two-client isolation, native command and absolute inspection, protected-path denial, downgrade, job ownership, bulk switching and revocation. Initial test used a protected fixture ancestor; corrected to an unrelated directory and normalized trailing slash without weakening protection. Final regression process mx0o62sd-p0881h exit 0: persistent_mode_switch 1/1, connection_code 3/3, shared_oauth 12/12, unified_lifecycle 6/6. Locales 1/1 and guarded Rust 152/152 PASS (mx0o6oml-2w506t); 28/28 historical pins verified. Existing Python suites emitted subprocess pipe ResourceWarnings. Full 54-script and locked acceptance reruns not executed on r5; independent security review and exact candidate approval required before production promotion. No changes to live routes, installed binaries, mode, or registration; no push or publication.

## 2026-11-28 — 0.8.1-beta single-code onboarding deployed locally (`connect-r3`, Git push & publish held)

`veyl 0.8.1-beta` (`../release-0.8.1-beta-connect-r3/veyl`, `12601232` bytes, SHA-256 `233e8c2996aeb7724becccb4f1e669c8dd1c02011ed1c8fd59f0ebc636ff0952`) is installed at `~/.local/bin/veyl` and `~/.cargo/bin/veyl`, running live in `veyl.service` (`MainPID 375990`, `--shared-route-guard` `PID 375995`, `ExecStopPost` intact):

- **Operator ChatGPT connection flow**: Add `https://example-tailnet.ts.net/veyl-oauth/mcp` as a custom MCP connection in ChatGPT; when Veyl shows the 5-minute code, run `veyl connect` in a local terminal and paste it (browser returns to ChatGPT automatically).
- **Clean state & preserved assets**: Obsolete zero-family test registration `18ad4ae021654f6ef65f81c116a2e5da77cd1e8a94b2462c990db4b4d0d987df` was revoked (`oauth_registrations: []`, nothing auto-approved); static clients (`chatgpt`, `codex`, `agy` in `yolo`), `29` jobs, `veyl audit verify` (`VALID`, `2964` records), `/veyl/`, and BridgeDev `:443 / -> 127.0.0.1:3000` (`AllowFunnel[443]=true`) are preserved.
- **Recovery artifacts**: Pre-upgrade snapshot under `~/.local/share/veyl-development/artifacts/pre-0.8.1-beta-connect-r3-backup/` and updater rollback bundle `/home/onyx/.veyl-update-backups/8939763cc8d1a10d26ef66f74fb7eed3` (`update_cli.rs` refuses incompatible downgrades onto `0.8.1-beta` without `--oauth-persistent-format` once a persistent connection exists).
- **Held remote actions**: Canonical `main` sync/push, GitHub release, and `crates.io` publication remain held until operator ChatGPT verification + MCP tool test succeeds.

## 2026-11-28 — One-code ChatGPT onboarding candidate

Continue from `shared-oauth.wNEgOTWH/source`, base commit
`a52f470ee1a0b6428198bbeeb5abdf2e883b44fd`. The operator flow is
`veyl up`, add the printed HTTPS MCP URL in ChatGPT, and paste the code
into `veyl connect` in a second terminal. See [ChatGPT](../CHATGPT.md) and
[Clients](../CLIENTS.md). Use `veyl up --open-ui` if the dashboard is wanted.

The terminal control socket uses the existing exact OAuth authorization
transaction. A browser digest polls for completion without making durable
audit writes. Pending codes and unredeemed OAuth codes expire. Once the
exchange succeeds the sealed registry stores rotating credentials by digest.
New persistent OAuth state requires a compatible executable for recovery.
Keep the original endpoint, policy, audit ledger and registry together.

The exact review bundle is `../release-0.8.1-beta-connect-r2`.
Its `veyl` SHA-256 is `dc2173bc6f3166ddc3a27de5fe31b85a613c78ccdee759f42d12c66013572b27`. Use the source manifest
`../SOURCE_SHA256SUMS-0.8.1-beta-connect` and
`../AGY_HANDOFF-0.8.1-beta-connect.md` for test and recovery instructions.
The production service is still on the earlier deployed executable.
Independent AGY verification and an operator-led ChatGPT connection remain
release gates.

## 2026-11-28 — real ChatGPT OAuth authorization compatibility (candidate only)

The real ChatGPT client completed discovery and DCR on shared HTTPS :443, but its authorize request returned HTTP 400 invalid_request. Operator supplied the nine query parameter names; the additional `ui_locales` field was absent from the eight-name authorization allowlist. Reproduced with `tests/chatgpt_oauth_locales.py` against deployed ELF f8ba13a8... (process mx0h0jmy-bf9g03, exit 1, exact 400). Added only `ui_locales` to the allowlist, intentionally ignoring its value, with all existing size/duplicate/unknown field, resource, redirect, scope, PKCE, and consent checks unchanged. New test exercises full shared OAuth round trip and duplicate/unknown negative controls. Original source file retained at ../pre-ui-locales/oauth_http.rs; original release ELF and manifest unchanged. Guarded Clippy passed. Guarded optimized build and regression process mx0h0xle-1ps4kw running at checkpoint; not yet accepted or installed. No version bump or publication. Production remains the previously deployed 0.8.1-beta; manual removal of the optional UI locale query parameter may permit the operator's existing login to proceed without weakening authentication.

## 2026-11-28 — 0.8.1-beta deployed live on shared HTTPS :443 (Git push & publish held)

`veyl 0.8.1-beta` (`../release-0.8.1-beta/veyl`, SHA-256 `f8ba13a8cecb9c414bc15a76a6cc2db8512ab910918de1c877f21bc14d9ed8de`) is installed at `~/.local/bin/veyl` and `~/.cargo/bin/veyl`, running `veyl.service` (`MainPID 292843`) on shared HTTPS `:443`:

- **Live MCP URL**: `https://example-tailnet.ts.net/veyl-oauth/mcp` (legacy `:10000` foreground lease retired; `/veyl/` remains disabled; BridgeDev `/ -> 127.0.0.1:3000` and `AllowFunnel[443]=true` preserved).
- **Local approval UI**: `http://127.0.0.1:7332/dashboard` (`oauth_registrations: []`, ready for the operator's fresh interactive ChatGPT login without any pre-approved OAuth client).
- **Verified**: live HTTPS PRM/AS discovery (`200`), unauthenticated `/veyl-oauth/mcp` (`401` + `www-authenticate`), live DCR + PKCE authorize consent prompt + immediate revocation cleanup, live `SIGKILL` recovery (`PID 292635` -> `292843`) with `--shared-route-guard` + `ExecStopPost`, `veyl audit verify` (`VALID`, `2948` records), `29` jobs, and `chatgpt`/`codex`/`agy` `yolo` static clients preserved (`pre-0.8.1-beta-backup` saved under `~/.local/share/veyl-development/artifacts/pre-0.8.1-beta-backup/`).
- **Pending operator authorization**: Git `main` sync/push, `v0.8.1-beta` tag/GitHub release, and `crates.io` publish (`0.8.0-beta` untouched).

## 2026-11-28 — shared HTTPS OAuth candidate verified (awaiting approval for cutover)

Verified shared HTTPS `:443` OAuth candidate (`../release-shared-oauth/veyl`, `0.8.0-beta`, `12527240` bytes, SHA-256 `c623a1dec2bf10c5f27e6794ab6a3c17043310a63edcf3e39818c84ce6dfc807`, `SHA256SUMS` present) in `/home/onyx/.local/share/veyl-development/candidates/shared-oauth.wNEgOTWH/source`:

- **Crash safety & recovery**: Shared `:443` refuses privileged/ephemeral loopback ports, supervises a `--shared-route-guard` socket-pinning child (`#![forbid(unsafe_code)]`) holding the bound `TcpListener` FD across crashes/`SIGKILL` until CAS Serve teardown disables `/veyl-oauth/`, PRM, and AS routes, runs `ExecStopPost` `veyl serve recover-shared-oauth` in `veyl.service`, recovers cleanly on startup failures, and hardens `--migrate-empty-oauth-issuer` with `.migration-pending` interrupted-migration rollback safety.
- **Checks passed on exact ELF `c623a1dec2bf10c5...`**: Clippy (`0` warnings), Rust tests (`151/151`), full `52/52` script matrix (`shared_oauth.py` `12/12`, `unified_lifecycle_e2e.py` `6/6`, `oauth_funnel.py` `4` pass/`1` skipped host-tmpfs, `single_updater` & `policy_recovery`, `systemd_lifecycle`, `unified_service`, `installed_upstreams`, `onboarding_browser`, `tui_operator`), isolated systemd `ExecStopPost` shared-OAuth `SIGKILL`/orphan test (`SYSTEMD_EXECSTOPPOST_SHARED_OAUTH_PASS`), and locked suite (`28/28` pins, `19/28` suites / `228/287` subcases per `LEGACY_FAILURES.md`).
- **Pending operator gate**: Do not overwrite `0.8.0-beta` on GitHub/`crates.io`. Awaiting explicit operator approval of this candidate and next release version (`0.8.1-beta` or `0.9.0-beta`) to perform the versioned build, production cutover (`veyl up --funnel-port 443 --migrate-empty-oauth-issuer --service --no-ui` after stopping/uninstalling the `0.8.0-beta` unit lacking `ExecStopPost`), live real-HTTPS `:443 /veyl-oauth/mcp` verification + test-client cleanup (leaving `oauth_registrations: []` for fresh user login), canonical `main` sync/tag/push, GitHub release, and `crates.io` publish.

## 2026-11-28 — 0.8.0-beta deployed live and published

Canonical release commit `d86e166760fcdb2b69114d6f852247a700768f7f` (`tag: v0.8.0-beta`), GitHub release `https://github.com/kmanisk/veyl/releases/tag/v0.8.0-beta`, and `crates.io` crate `veyl 0.8.0-beta` (`checksum: b82aebae4b3025623159246c05982dda2e4da3e4973ef7c1fefcb4933dfeb05f`) are live. Accepted release ELF (`../release-0.8.0-beta-verified/veyl`, `veyl 0.8.0-beta`, SHA-256 `4af1a48993666e1ee4bbdb6b1c20c3a6c0e1fc629be6285a03c60932e00843c4`, archived under `~/.local/share/veyl-development/artifacts/d86e166760fcdb2b69114d6f852247a700768f7f/`) is installed at `~/.local/bin/veyl` and `~/.cargo/bin/veyl`, with `veyl.service` running unified ingress (`https://example-tailnet.ts.net:10000/mcp` public OAuth + `127.0.0.1:7331` local MCP + `127.0.0.1:7332` dashboard).

- Rollback bundle from `0.7.0-beta` is retained in `~/.local/share/veyl-development/artifacts/pre-0.8.0-beta-backup/` (`clients.pre-unified.json` also retained at `0600` inside `~/.local/state/veyl/`).
- All 3 static clients (`chatgpt`, `codex`, `agy` in `yolo`), 29 job receipts (visible in both MCP `list_jobs` and `veyl monitor --view jobs --client chatgpt`), `.receipt-key`, and valid audit history are preserved cleanly.
- BridgeDev `:443 / -> 127.0.0.1:3000` (`AllowFunnel[443]`) remains active and unaffected; `:443 /veyl/` serves static `"Veyl public MCP disabled"` and legacy `:8443`/`:9443` listeners are removed.
- Operator follow-up notes: interactively connect external ChatGPT OAuth to `https://example-tailnet.ts.net:10000/mcp` and approve locally at `http://127.0.0.1:7332/dashboard`; if ChatGPT uses `upstream_workspace_roots` on `/home/onyx/Projects` (`dev=56` vs pre-cutover `dev=58`), refresh the root binding explicitly with `veyl mcp-servers workspace-folder`.

## 2026-11-28 — 0.8.0-beta version approved; exact release candidate staged

Operator approved the next release version `0.8.0-beta`. Versioned
`Cargo.toml`, `Cargo.lock` and current README headings only; all other
r8 source/test files matched the 235-entry reviewed manifest before
this documentation update. Guarded release build process
`mx03abvh-jig2ft` exited 0. Executable:
`../release-0.8.0-beta/veyl`, SHA-256
`e065521fb41562c80c4b17e326498ff3134e12aa9df4712b4efdce4e37f494f6`.

Exact versioned executable regression process `mx03cg12-km9xlm` exited 0:
lifecycle 5, TUI 1, workspace 4, product 9, goal runner 5, durable goals 3,
independent AGY-authored security cases 7 (34/34 total). Installed-provider
suite `mx03cjp8-pl3xwx` exited 0, including actual REA archive inspection,
Rust Anything and exact OAuth grants. Historical r8 full matrix and Rust
suite remain separate evidence, not a fresh full run on the versioned ELF.

Read-only preflight: canonical main clean at
`85f72fdd4505077f28e3f5e42772840674a9db3f`, remote main matches, no
v0.8.0-beta Git tag or GitHub release found; production still 0.7.0-beta,
audit valid (2830 records), 29 existing job receipts all terminal
(25 completed, 4 canceled), 3 enabled native YOLO clients unchanged.
Legacy user unit active, unified unit inactive. Static Tailscale port
8443 differs from the saved OAuth issuer port 10000; the unified runtime
explicitly refuses an active legacy unit, so an in-place updater restart
is not a safe cutover plan. No migration marker or pre-unified backup
present. Existing routes and state untouched.

The approved version is ready for exact-candidate review. Production
migration involves retiring the Veyl-owned legacy routes/unit, preserving
the unrelated root route, and adopting the saved issuer. This requires
explicit cutover approval and a fresh rollback/preflight check.
No commit, push, GitHub release, crates publication, local install or
route change has been performed in this checkpoint.

## 2026-11-28 — BridgeDev r8 takeover: local regression PASS; production approval HOLD

Staged isolated executable `../release-unified-final-r8/veyl`, version
`0.7.0-beta`, SHA-256
`5807d958fd291e7f25b8ea668c2218442a9e3c4e574b0e1ab9294bb8a456b1c6`.
AGY r5 artifact and locked lab preserved. No production state or release changes.

- Bounded REA cold-start budget (10s for explicit bundle inputs, separate
  bounded discovery); ordinary host-path and workspace limits preserved.
  REA tool-list frames may be 128 KiB, ordinary tool-call frames remain 64 KiB.
- REA keyed archives accept an explicit `bundle_path` under
  `/upstream/bundle` and relative archive `path`. Both
  `open_bundle_resources` and `inspect_keyed_archive` must be granted and
  discovered. The audited preliminary open and archive inspection share one
  ephemeral connection. No persistent provider process or cross-call state.
  The actual installed REA bundle was copied into disposable fixtures with
  artifact,session families enabled; production provider settings/grants unchanged.
- Compact TUI hints at narrow widths; operator probe failures report a bounded
  reason. Corrected lifecycle harness to use the binary resolved by oauth_http_preview
  rather than falling back to the shared debug executable after argv consumption.
- Exact r8 installed-provider test (BridgeDev process mx02z5ix-9bdqi7) exit 0:
  real REA archive graph and canary, traversal/missing-grant rejection,
  REA pyc/NuGet/ELF, Rust Anything analysis/profiling/cancellation, 14/14 diff,
  report and OAuth exact grants. Exact r8 lifecycle 5/5; focused regression
  mx030027-vuiu1r: TUI 1, workspace 4, product 9, goal runner 5, durable goals 3,
  all passing. Independent AGY-authored security suite repeated by BridgeDev
  against r5 and r8, 7/7 each; r8 mx030h0t-pqg1e1 also verified 28/28 locked pins.
  Full r8 matrix process mx03228v-4uffl2: initial 47/50 scripts passed;
  three environmental/harness failures (missing TUI capture directory, process
  creation EAGAIN under concurrency, browser condition timeout) resolved on
  serial rerun mx033yr6-96mw24, exit 0 with all five lifecycle tests, TUI and
  browser pairing/responsive controls/tab-keyboard checks passing. Installed
  providers passed separately, bringing 51 distinct scripts to passing runs
  (one host-tmpfs case skipped). Initial failure logs retained under
  final-evidence/r8. No claim of a clean initial concurrent matrix.
- Clippy all targets warning-denied passed. Transient systemd test job
  3a130072534c41c4 hit two Unsafe state directory errors; the same complete
  guarded Rust suite passed under the ordinary user process mx031l8s-1ya1om
  (150/150, exit 0). No security checks weakened. Historical r5 59 legacy
  failing locked subcases are not a new r8 acceptance run.
- AGY r5 real model-backed goal and 306-second restart-surviving job receipts
  remain valid r5 evidence; no new real-model spend was initiated. The runner
  adapter remains explicitly supplied by the operator. Arbitrary stateful
  multi-request upstream sessions remain outside this narrowly scoped fix.
- Production/version/publication gates remain: explicit exact-candidate and
  version approval, bounded host tmpfs test, live Cloudflare where configured,
  and live ChatGPT OAuth cutover. Do not overwrite published 0.7.0-beta.
  See existing migration runbook, subject to a fresh preflight.

## 2026-11-28 — AGY r5 acceptance PASS WITH LIMITATIONS; deployment procedure ready (HOLD)

AGY independently verified `../release-unified-final-r5/veyl` (`SHA-256`:
`b568b70c5e2a172459211eafa236cc07d48484b6687460c5019ce5b54e0f4f56`, `235/235`
pre-doc `SOURCE_SHA256SUMS-r5-bridge-review` files, `28/28` locked pins, Clippy 0
warnings, `150/150` Rust tests, `50/51` initial matrix + warm `installed_upstreams.py`
1/1 + `228/287` locked subcases, `7/7` independent security/negative controls,
`306.168s` detached native restart job completion, real `agy` model-backed `veyl goal run`,
dark/light 1280x900 & 390x844 screenshots, TUI PTY frames, and `10.09 MiB` / `4.48 MiB`
idle RSS). See latest `STATUS.md` entry for full logs, cold-start 4s REA caveat,
`inspect_keyed_archive` session limitation, and quota note on `codex exec`.

### Verified production preflight (read-only; live host untouched)
- Production audit ledger: `VERIFY_RESULT=VALID records=2830 segments=1 bytes=922087`; 31 job receipt dirs.
- Static clients (`~/.local/state/veyl/clients.json`): `chatgpt` (`yolo`, enabled, 68 tools, `allowed_servers: [node-utils, rea, rust-anything]`, `upstream_workspace_roots: /home/onyx/Projects`), `codex` (`yolo`, 14 tools), `agy` (`yolo`, 14 tools); `admin_listen: 127.0.0.1:7332`.
- Active unit: `mcp-gateway.service` (`~/.local/bin/mcp-gateway -> veyl`, `veyl 0.7.0-beta`).
- Live Tailscale Serve: `:443 / -> 127.0.0.1:3000` (non-Veyl, preserve) + `:443 /veyl/ -> 127.0.0.1:7331` (`AllowFunnel` true); `:8443 / -> 127.0.0.1:7331` & `:9443 / -> 127.0.0.1:7332` (`.clients.json.serve-receipt` `b4fe0e989f05f002b61648f611fcd636`). Stopped `~/.veyl-login/profile` holds OAuth issuer port `10000`.
- Publish readiness: `gh auth status` (`kmanisk`, valid scopes), `~/.cargo/credentials.toml` (`0600`). Do NOT overwrite existing `0.7.0-beta` release/crate; bump version only on explicit operator approval.

### Operator-approved deployment & migration runbook (execute only after explicit acceptance + version bump)
1. Approve exact version bump (e.g. `0.8.0-beta` or `0.7.1-beta`), rebuild with `guarded_cargo.py build --release --bin veyl`, verify final checksum/tests, and retain `~/.local/bin/veyl` backup (`0.7.0-beta`) outside `~/.local/bin` or via `veyl update`.
2. Verify current ledger cleanly: `veyl audit verify --config ~/.local/state/veyl/clients.json`.
3. Retire **only** Veyl-owned obsolete routes while keeping `:443 / -> 127.0.0.1:3000` intact:
   - `veyl serve funnel-rollback --config ~/.local/state/veyl/clients.json --confirm`
   - `veyl serve rollback --config ~/.local/state/veyl/clients.json --confirm`
   - Confirm `tailscale serve status --json` still retains `:443 / -> 127.0.0.1:3000` and cleared `:443 /veyl/`, `:8443`, `:9443`.
4. Stop and retire legacy unit cleanly:
   - `veyl service stop --config ~/.local/state/veyl/clients.json --confirm`
   - `veyl service disable --config ~/.local/state/veyl/clients.json --confirm`
   - `veyl service uninstall --config ~/.local/state/veyl/clients.json --confirm`
5. Install the approved versioned ELF to `~/.local/bin/veyl` (updating `mcp-gateway` / `veyl-monitor` / `veyl-connector` symlinks safely), preserving `~/.local/state/veyl/` and `~/.veyl-login/`.
6. Preview & commit split-port unified migration keeping port `10000` OAuth + local `127.0.0.1:7331` bearer compatibility (and saving `clients.pre-unified.json`):
   - `veyl up --adopt-oauth-issuer --no-ui` (or validate status first then install opt-in `veyl.service`: `veyl service install` -> `veyl service enable --now`, and optionally `loginctl enable-linger`).
7. Post-cutover checks: `veyl status --json`, `veyl audit verify`, `127.0.0.1:7331` Codex & AGY MCP calls, live HTTPS DCR + dashboard approval for ChatGPT at `https://example-tailnet.ts.net:10000/mcp`, and confirm `:443 / -> 127.0.0.1:3000` untouched.
8. Commit/tag canonical `~/Projects/veyl`, push to GitHub with single-ELF `veyl` + `SHA256SUMS` release assets, and run `cargo publish --locked`.

## 2026-11-28 — Final unified candidate handoff

The source worktree is detached on `85f72fdd4505077f28e3f5e42772840674a9db3f`.
Continue here and preserve the original unified-registry changes. Review
the goal execution contract in [GOALS.md](../GOALS.md), the console controls
in [DASHBOARD.md](../DASHBOARD.md), and scoped provider execution in
[UPSTREAM-MCP.md](../UPSTREAM-MCP.md).

Exact candidate verification uses the ELF, source manifest, checksums and
exit-code logs in the candidate parent. The release evidence is for the
isolated candidate and includes screens from the previously staged
issuer-cutover executable. AGY independently verifies the exact accepted
checksum. ChatGPT through BridgeDev owns subsequent live migration and
interoperability checks after explicit operator approval.

## 2026-11-28 — Issuer cutover candidate built and focused tests PASS

Operator approved reducing Cargo admission from 40 to 38 GiB; updated candidate AGENTS.md and tests/guarded_cargo.py. Emergency cutoff 15 GiB, shared lock, one Cargo job, offline/locked and debug/incremental restrictions unchanged. Guard tests 6/6. Guarded optimized build d1c5a8bc9ac3410b exited 0 (59.57 seconds), artifact ../release-issuer-cutover/veyl SHA-256 6cfb0d95b3437c8d453cb0572abf04cdcf6025890ead8872c95e3fe67b77c3fd. Process mwzyor3s-6fwvit exit 0: 5/5 unified lifecycle cases including explicit saved issuer adoption, byte-identical backup, static local read, public bearer denial, route preservation. Process mwzyowv0-vtc7bf exit 0: registry 2/2, YOLO 8/8 with 0.6.1-beta baseline, OAuth YOLO 1/1, nested systemd PASS. Total 16/16 focused Python cases plus nested systemd and guard 6/6. Full Rust/Clippy and real external client tests not rerun for this exact artifact; operator inspection/approval and owned route cutover remain required. No production deployment, version bump or remote changes. Prior build-blocked entry is superseded.

## 2026-11-28 — Explicit issuer cutover implementation / BUILD BLOCKED

Added opt-in `veyl up --adopt-oauth-issuer` in src/serve_cmd.rs and src/unified.rs for same-host split-port legacy migration. The normal conflict refusal remains. Explicit adoption selects the saved OAuth port (8443/10000), removes obsolete static public bearer settings, preserves the previous canonical policy as private clients.pre-unified.json without overwriting any backup, checks original policy bytes before committing, and does not change real Tailscale routes. The default local listener remains 127.0.0.1:7331 when static clients exist; the up URL preview uses the selected stored port. Hostname conflicts and explicit conflicting port/provider overrides remain refused. Added test_05_explicit_saved_issuer_cutover in tests/unified_lifecycle_e2e.py for refusal without consent, preserved source bytes, backup mode, new origin, static local authentication, public bearer rejection and unrelated route preservation. Updated docs/TAILSCALE.md.

NOT VERIFIED: guarded build job 6eac92e0c7cf4cf5 exited 75 before compilation: 39.54 GiB free, required 40 GiB; subsequent storage inspection showed 42410881024 bytes free (~39.50 GiB). No new binary; previous release-bridge-review/veyl and manifest remain historical evidence, not a match for the updated source. Do not bypass guard or delete unreviewed caches. Once safe space is available, build serially, verify artifact digest, run all five lifecycle cases plus registry, baseline YOLO, OAuth, nested systemd and guarded Rust/Clippy tests. Generate new source manifest only after verification. Live route retirement, external MCP and exact candidate approval remain outstanding. No production writes or route/service changes.

## 2026-11-28 — BridgeDev independent review / HOLD

Original AGY executable 5904ce369fe07bdb75de3ab06b2b2ae8ee22be56155cfb42e4f1dc94883d0e3d: 229/229 manifest files, 28/28 historical pins, and 15/15 focused cases (including all three formerly skipped legacy baseline tests) verified; nested systemd passed. AGY full Rust/integration counts were not independently rerun.

Independent negative control mwzxv7wf-72bb17 demonstrated that mode-0644 synthetic Cloudflare credentials were accepted and the tunnel child launched. Fixed src/cloudflare.rs to require mode 0600 for credential/config files; added a negative control to tests/unified_lifecycle_e2e.py. Original versions retained in ../bridge-review-original; original executable and manifest retained. Guarded release rebuild job a8ad63a8b13f49e0 exited 0; log ~/.local/state/chatgpt-local-coder/jobs/a8ad63a8b13f49e0.log. Corrected executable ../release-bridge-review/veyl SHA-256 0108813199120ef22454f8057d74c1c589ff1d008d007e353dca8f0d2e119198. Focused rerun mwzxz6ie-m5f1ao exited 0: 16/16 including independent port-conflict fixture ../bridge_production_shape.py, plus nested systemd PASS. Full Rust/Clippy/integration matrix on corrected binary not repeated.

Production preflight mwzxuww4-71mgya: native policy schema 4, three clients, static Funnel configured port 8443, saved OAuth issuer port 10000 on same hostname, zero legacy registered OAuth clients and grant families, 29 terminal job receipts. Independent synthetic fixture reproduced exact port-conflict refusal before either original policy or OAuth bytes were modified. Existing static public bearer routes will not authenticate via the unified OAuth-only public ingress; clients need an explicit cutover/reconnection plan. Do not stop current service or edit live policy to bypass this conflict. Recommend retaining the saved OAuth issuer on 10000 and explicitly retiring only the old Veyl route after operator approval and verified local client endpoint continuity. Real Cloudflare tunnel, external authenticated MCP and bounded host tmpfs positive remain unverified. No live state, grants, service, routes, installed binaries or repository remotes changed. Exact corrected candidate and route cutover approval required; no version bump or publication.

## Current development checkpoint: unified registry and lifecycle COMPLETE (HOLD / not deployed)

Candidate worktree `~/.local/share/veyl-development/candidates/unified-registry.WCXZ777P/source`
(base `85f72fd`); release single-ELF artifact `../release-unified-registry/veyl`
(`SHA256`: `5904ce369fe07bdb75de3ab06b2b2ae8ee22be56155cfb42e4f1dc94883d0e3d`,
verified via `../release-unified-registry/SHA256SUMS` and source manifest
`../SOURCE_SHA256SUMS-unified-registry`). Contract `../UNIFIED_REGISTRY_CONTRACT.md`
is implemented and verified without modifying version `0.7.0-beta`, canonical
`~/Projects/veyl`, `~/.local/bin`, live state, or systemd user units:

- Implemented unified `~/.local/state/veyl/` state root & transactional legacy
  reconciliation (`src/unified.rs`, `src/security/audit/ledger.rs`, `src/security/audit.rs`,
  `src/http_common/oauth_http/durable.rs`) preserving static credentials, disabled
  state, roots, verified audit segments/anchors, jobs, goals, and sealed OAuth state
  across migration, failing closed on `.migration-pending`, live legacy units/processes,
  symlinks, issuer mismatches, ID collisions, and dual static conflicts.
- Implemented persistent `default_mode` (`standard`/`yolo`), dashboard preselection
  for fresh DCR registrations (`src/http_common/{oauth.rs,oauth_http.rs}`,
  `src/http/{operator.rs,admission.rs,oauth.rs,dashboard.rs,dashboard/app.js}`),
  and unified single-process `veyl serve` dual ingress (`src/http/mod.rs`) serving
  loopback static bearers alongside public tunnel OAuth tokens with strict separation.
- Implemented unified lifecycle CLI & opt-in systemd (`src/serve_cmd.rs`, `src/cloudflare.rs`,
  `src/mode_cli.rs`, `src/mode_cli/transition.rs`, `src/service_cli.rs`, `src/local_cli.rs`,
  `src/platform/linux/cli.rs`, `src/gateway_main.rs`, `src/oauth_cli/managed.rs`):
  `veyl up`, `veyl down`, `veyl status`, `veyl mode`, `veyl clients`, `veyl service`,
  `veyl serve`, Tailscale Funnel lease ownership, and fail-closed explicit Cloudflare
  named-tunnel supervision (`cloudflared` never auto-installed; `.trycloudflare.com`
  rejected). Updated `README.md` and `docs/{CLIENTS,CHATGPT,LINUX,TAILSCALE}.md`.
- Verified via `tests/guarded_cargo.py`: `clippy --all-targets -- -D warnings` PASS,
  `build --release --bin veyl` PASS, Rust test suite `149/149` PASS (`0` failed),
  `node --check src/http/dashboard/app.js` PASS, `31` Python unittest integration
  suites (`146 passed, 6 skipped, 0 failed`), `onboarding_browser.py` PASS, nested
  systemd suites `systemd_lifecycle.sh` & `unified_service.sh` PASS, and `28/28`
  locked SHA-256 pins verified intact (`19/28` locked suites / `228/287` subcases
  passed; remaining `9` legacy-selector/`LEGACY_FAILURES.md` suites unchanged).
- Remaining operator gates before release/deployment: review `git diff` / checksums,
  perform any desired bounded host tmpfs `oauth_funnel.py` run or real Cloudflare/live
  ChatGPT client test, and explicitly authorize commit/tag/install/service restart.

## Current gate: 0.7.0-beta published / external interoperability pending

Accepted source `e09ea9e88001ee487f3611ae5cfa29f1055d0fb4`; single executable
SHA-256 `f5d216d92968edd6a8c7c21053dfd12590d2e09cff94ed0bbda7cf2043718552`.
AGY v7 and BridgeDev each passed 8/8 replacement cases. The exact historical
matrix remains 228/293; 28 pins intact. Production migrated to schema 4 with
preserved audit anchor, job receipts, roots and explicit tool grants.
GitHub Latest v0.7.0-beta and crates.io 0.7.0-beta verified. ChatGPT, Codex and
AGY are Standard. No automatic native consent. The live ChatGPT connector
returned SSE 404; diagnose external MCP routing/authentication without
altering existing grants or unrelated routes. Obtain explicit local native
confirmation before live native execution. Do not roll back to a schema-3
reader; retain the new bundle for forward recovery. See STATUS.md.

## Current gate: staged 0.7.0-beta recovery checkpoint

Use `../release-0.7.0-beta/veyl` and its SHA256SUMS, not the superseded
0.6.1-beta preview. Both migration defects from the BridgeDev review are
fixed and independently retested. 12 focused cases, nested systemd forward
recovery and three additional BridgeDev black-box scenarios passed. Codex
149 Rust tests and clean Clippy; current integration logs 162 pass/1 skip.
See STATUS.md and the release receipts. AGY replacement gate remains open
because generated drafts failed on interface assumptions, not confirmed
candidate defects. Historical 28 pins intact, 228/293 legacy cases pass.
Require exact candidate approval and independent gate closure before main
promotion, production migration or publication. Do not restore an old
executable against schema 4; use the verified new bundle for forward
recovery. Native ChatGPT YOLO requires separate audited local approval.

## Unified YOLO and durable goals candidate

Isolated implementation from `a807b61`. Production has 29 terminal jobs and
uses legacy sandboxed YOLO for its native ChatGPT grant. Production routing,
policy, service and installed executable remain in place. See
[TWO_MODE_ACCEPTANCE.md](TWO_MODE_ACCEPTANCE.md) for the replacement contract.

The candidate reads previous sandboxed YOLO as Standard and retains audited
FULL grants with their explicit tools. A local schema-4 migration and
`--confirm-native` distinguish new native grants from earlier approvals.
The managed OAuth fixture verified Standard, separate native consent and
downgrade. The native fixtures verified filesystem and loopback network
access, local Git status, pipe and PTY input, and restart persistence.

The Codex cleanup removed `bridge_dev_v2`, `veyl_broad_test` and
`veyl_test` from the app-owned configuration. A fresh Codex app-server
discovered production Veyl's 14 tools. The private backup is
`~/.codex/config.toml.before-veyl-mcp-cleanup-20261127T142719Z`.

Goal checkpoints, ownership, revision conflict, linked job logs and local
operator controls passed the regression fixtures, including browser
navigation and dashboard pause/resume. The replacement locked gate remains
an independent AGY handoff. Candidate and production may both report
0.6.1-beta, so use artifact digests to distinguish them.

Operator preview is `../candidate/veyl`. Use `../candidate/SHA256SUMS`
and `../candidate-receipt.json` to identify the exact executable and source.
See [STATUS.md](STATUS.md) for test, performance and deployment evidence.
Repeat the focused local preview from this worktree with synthetic fixtures:

```sh
export MCP_GATEWAY_BIN="$PWD/../candidate/veyl"
export VEYL_BASELINE_BIN="$HOME/.local/bin/veyl"
python3 -B tests/unified_yolo.py -v
python3 -B tests/durable_goals.py -v
python3 -B tests/unified_oauth_yolo.py "$MCP_GATEWAY_BIN"
```

AGY should review the exact artifact against
[TWO_MODE_ACCEPTANCE.md](TWO_MODE_ACCEPTANCE.md), own the replacement locked
gate, and preserve all old pins. Exact operator acceptance and the real
ChatGPT candidate round trip remain open. Protocol and recovery tests run
on disposable state with separate credentials. Plan the production
transition and rollback against the audited schema-4 migration. The
existing public ChatGPT client needs fresh local native authorization
during an accepted migration. The published version and production
routing stay in place until the operator approves promotion.

## Current gate: 0.6.1-beta single executable released and running

Production, GitHub Latest, and crates.io are all verified at 0.6.1-beta. Release tag `v0.6.1-beta` corresponds to `ac2c3f8cb9fdf21e1b2858fafeeecaf11c95e7db`. One ELF per installed bin directory, compatibility symlinks, unchanged service/configuration and grants, full audit chain preserved. GitHub release has exactly `veyl` and `SHA256SUMS` as uploaded assets. Both match the accepted bundle. See STATUS.md for evidence and rollback locations. Prior acceptance-pending sections are historical. Remaining work is real external client interoperability and practical BridgeDev parity; keep BridgeDev as fallback. One privileged Funnel test was skipped in this release's acceptance; Android not verified.

## Current gate: Independent AGY acceptance PASS for `0.6.1-beta` (`single-binary.WbADoDZC`); explicit operator acceptance required before release

- **Version**: `0.6.1-beta` (`Cargo.toml`, `Cargo.lock`, `README.md`; single compiled binary target `veyl`)
- **Base commit**: `46527bfd94974703a30237b2df71d2cdaec9d54e` (uncommitted `single-binary.WbADoDZC/source` working tree ready for commit on `main` upon approval)
- **Bundle**: `/home/onyx/.local/share/veyl-development/candidates/single-binary.WbADoDZC/release-0.6.1-beta/` (`veyl` `11462664` bytes, sha256 `b534c40338a9a52e2d9e7805ee551051bbb88ce0655cbffdc23d37b9ffea9a39`, and `SHA256SUMS` ONLY)
- **Manifest**: `/home/onyx/.local/share/veyl-development/candidates/single-binary.WbADoDZC/SOURCE_SHA256SUMS-0.6.1-beta`
- **Source archive**: `/home/onyx/.local/share/veyl-development/candidates/single-binary.WbADoDZC/veyl-0.6.1-beta-source.tar.gz`
- **Crate preflight**: `/home/onyx/Projects/veyl/target/package/veyl-0.6.1-beta.crate` (`cargo package --offline --locked --allow-dirty --no-verify`)
- **Independent AGY verification summary** (see `STATUS.md`):
  - Clippy clean (0 warnings), Rust suite **153/153 PASS**, Locked + three-modes **293/293 PASS** (`28/28` pins intact, including `--features test-hooks` `locked_audit_chain.py` **13/13** and `locked_three_modes.py` **6/6**).
  - Single-ELF migration `0.6.0-beta -> 0.6.1-beta` (`tests/durable_update_service.sh ... single-binary`) **PASS** (4/4 scenarios), `durable_update_rollback.py` **3/3**, `systemd_lifecycle.sh` **PASS**, `updater_lifecycle.sh` **PASS**, `gate3_runtime.py` **PASS**, `durable_identity.py` **3/3**, `durable_identity_loopback.py` **PASS**, `oauth_bounded_workspace.py` **1/1**, `oauth_funnel.py` **4 PASS, 1 skipped** (host tmpfs positive), all 33 remaining OAuth/connector/browser/gateway integration suites **PASS**.
- **Release gate (`AGENTS.md`)**: production `mcp-gateway` and canonical `~/Projects/veyl` remain unchanged until explicit operator acceptance is given to install `~/.local/bin/veyl` (with `mcp-gateway`, `veyl-monitor` compatibility symlinks), verify live production health/grants/audit, commit & push `main`, publish GitHub release `v0.6.1-beta` (assets `veyl` + `SHA256SUMS` only, marked Latest), and publish `veyl 0.6.1-beta` to `crates.io`.

## Historical gate: single-binary distribution candidate

`../single-elf-preview.x1SxkMfo/` contains a single optimized ELF and SHA256SUMS. Build, 44 focused cases, four isolated systemd upgrade/rollback checks, direct paired monitor, and locked pin checks passed. See STATUS.md for exact evidence. GitHub Latest corrected to published 0.6.0-beta. Current production and release tag unchanged. Full Rust/locked suites and new version authorization remain before next release. Preserve legacy release compatibility.

## Current gate: 0.6.0-beta released and running

Release tag `v0.6.0-beta` and published crate `veyl 0.6.0-beta` correspond to accepted code commit `f204dc257b1bdd8bde8c11811d84bf5b6e58a9cd`. The release assets and installed binaries match the approved bundle. The production service is active, all grants and audit history preserved, and the durable v2 checkpoint is verified against the pre-upgrade anchor. See STATUS.md for evidence. Earlier acceptance-pending sections below are historical. Next gate: real external-client interoperability, limited opt-in Veyl workflow trials, and measured BridgeDev parity. Preserve rollback and existing BridgeDev access.

## Current gate: Independent AGY acceptance PASS for 0.6.0-beta (`f204dc257b1bdd8bde8c11811d84bf5b6e58a9cd`); explicit operator acceptance required before release

Checkpoint: `fix/0.6.0-beta-durable-rollback` @ `f204dc257b1bdd8bde8c11811d84bf5b6e58a9cd` (plus final `STATUS.md` / `HANDOFF.md` evidence update)
Bundle: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/release-0.6.0-beta-final.KH9o63jx/`
(`SHA256SUMS`: `veyl`, `mcp-gateway`, `veyl-monitor`, `veyl-connector` verified)
Manifest: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/SOURCE_SHA256SUMS-0.6.0-beta-final.KH9o63jx` (215/215 PASS)
Tarball: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/veyl-0.6.0-beta-final.KH9o63jx-source.tar.gz`
Crate preflight: `/home/onyx/Projects/veyl/target/package/veyl-0.6.0-beta.crate` (189 files, `cargo package --offline --locked --no-verify` PASS)
Independent AGY verification summary (see `STATUS.md`):
- Clippy clean (0 warnings), Rust suite **228/228 PASS**, Locked + three-modes **293/293 PASS** (`28/28` pins, including `--features test-hooks` `locked_audit_chain.py` 13/13), bounded host `tmpfs` `oauth_funnel.py` **5/5 PASS** (0 skipped).
- Rollback & systemd upgrade (`../release-0.6.0-beta/` `v0.5.0-beta` -> `release-0.6.0-beta-final.KH9o63jx`): `durable_update_rollback.py` **3/3 PASS**, `durable_update_service.sh` **3/3 scenarios PASS** (legacy updater refused, post-migration failed startup restored `v0.5.0-beta` & `v1` head cleanly, successful upgrade), `durable_identity.py` **3/3 PASS**, `durable_identity_loopback.py` **PASS**, read-only prod `audit verify` (2,590 records) & `mode list` **PASS**, remaining 32 Python integration suites (**139/139** unittest cases) + `onboarding_browser.py` **PASS**.
Production PID `1012`, `~/.local/state/veyl`, `rollback-before-0.6.0-beta.Lf3fvq33`, and canonical `~/Projects/veyl` remain unchanged pending explicit operator acceptance under `AGENTS.md` to install locally via `release-0.6.0-beta-final.KH9o63jx/veyl update --from-dir ...`, verify production health & grants, fast-forward `main`, tag/publish `v0.6.0-beta`, and publish `veyl 0.6.0-beta` to `crates.io`.

## Historical gate: BridgeDev 0.6.0-beta durable identity + migration rollback checkpoint

Use `../release-0.6.0-beta-final.KH9o63jx/` (four optimized checksums in
`SHA256SUMS` and STATUS.md). Do not use the superseded earlier durable bundle
for installation. BridgeDev verified 33 focused cases, three isolated
systemd upgrade/rollback scenarios and all-target Clippy. The new updater's
journal preserves the current ledger tip and exact pre-update policy; an older
updater is refused before migration. Keep the new bundle for `update --recover`.
See STATUS.md for exact receipts, limitations and current release gate.

## Current gate: Veyl 0.6.0-beta durable-identity candidate (v0.6.0-beta) verified PASS; renewed operator release acceptance pending

Release candidate: `0.6.0-beta` (tag `v0.6.0-beta`, reboot-safe durable identity fix)
Original preserved bundle: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/release-0.6.0-beta/` (untouched)
Corrected staged binaries: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/release-0.6.0-beta-durable/`
(`SHA256SUMS` verified across `veyl`, `mcp-gateway`, `veyl-monitor`, `veyl-connector`)
Source manifest: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/SOURCE_SHA256SUMS-0.6.0-beta-durable`
Source tarball: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/veyl-0.6.0-beta-durable-source.tar.gz`
Crate preflight: `/home/onyx/Projects/veyl/target/package/veyl-0.6.0-beta.crate`
See `STATUS.md` for full verified results: Clippy clean, 228/228 Rust tests,
28/28 locked pins intact, 287/287 locked suite cases (`--features test-hooks`
`locked_audit_chain.py` 13/13 included) + 6/6 `locked_three_modes.py` (293/293),
`durable_identity.py` 3/3, `durable_identity_loopback.py` (Btrfs `st_dev`
renumbering + snapshot rejection, ext4 renumbering + FS substitution rejection,
volatile `tmpfs` strict `dev` check), read-only production `audit verify` (2,590
records) & `mode list` PASS, 5/5 bounded host-tmpfs `oauth_funnel.py` (0 skipped),
and 139 additional Python integration cases + `onboarding_browser.py`.
Production PID `1012`, `~/.local/state/veyl`, `rollback-before-0.6.0-beta.Lf3fvq33`,
and canonical `~/Projects/veyl` remain unchanged pending renewed explicit operator
acceptance before local upgrade (`veyl update`), `main` promotion, GitHub
`v0.6.0-beta` release, and `crates.io` publish.

## Historical gate: Veyl 0.6.0-beta pre-durable candidate; preserved in ../release-0.6.0-beta/

Original staged artifacts preserved at: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/release-0.6.0-beta/`

## Historical gate: direct OAuth onboarding v0.5.0-beta preview; superseded by 0.6.0-beta

## Historical gate: managed Standard lifecycle and native YOLO mask locally PASS

Latest evidence in STATUS.md. Use ../preview-managed-isolation.9MrrYGsG as
the staged candidate, not the earlier preview-managed-login binary.
38 integration cases passed, one advanced tmpfs case skipped; 28 pins
verified. New native broad mask has a genuine failing-old/passing-new
control. No remote OAuth YOLO or per-connection mode switching yet.
Next design/implement mode-bound grants and enforce native broad
protections without confusing them with bounded public Standard, plus
onboarding polish and actual client acceptance. Retain all existing artifacts
and preserve old connections. No AGY delegation by default, no production
promotion or GitHub main push from incomplete scope.

## Historical gate: managed login/logout draft; initial disk admission BLOCKED

See latest STATUS.md. New managed Standard CLI and logout recovery code
are uncompiled. Preserve preview-resource-final as the verified baseline.
Safely recover enough space for the 40 GiB guard, then guarded compile,
Clippy and ordinary-user tests/oauth_managed_login.py against the exact
new binaries. Verify control socket/lock ownership, interruption, duplicate
login, old-token denial, route cleanup and legacy transport regression.
Genuine broad OAuth YOLO and per-connection mode selection remain unfinished;
do not weaken existing scope and storage restrictions to implement them.
Routine verification through BridgeDev, no automatic AGY delegation.
Push only after successful testing and completion of the requested
workflow; production remains unchanged.

## Historical gate: simplified onboarding and OAuth mode lifecycle

Latest operator UX correction: implement `veyl login`, `veyl logout`,
Standard default and explicit local per-connection YOLO selection. See
DIRECT_REMOTE_PLAN.md for the new contract. Previous direct OAuth candidate
remains the verified baseline, not implementation of the new UX. Preserve
legacy CLI and accepted artifacts. Do not remove the native OAuth Standard
restriction or substitute a misleading YOLO label without a verified
security design. Keep all changes in the candidate; targeted independent
acceptance and real client testing before release.

## Current gate: direct OAuth MCP live acceptance (2026-11-27)

Latest operator direction supersedes earlier package-specific release gates:
direct custom MCP over HTTPS/OAuth only; hosted connector and standalone
plugin are deferred. Runtime remains the independently accepted
preview-resource-final candidate. Follow DIRECT_REMOTE_PLAN.md: actual
client consent, synthetic read, bounded writable profile write and command,
reconnect and revocation, then Android capability observation. No additional
full AGY matrix for documentation changes. Do not weaken the tmpfs or
trusted-executable restrictions. No version change, install, push, or public
release before exact candidate approval. Preserve existing production
connections and experimental package/connector artifacts.

## Current gate: all simulated acceptance PASS / live operator test pending

AGY full advanced host-tmpfs suite 5/5 and namespace launcher 1/1 PASS; BridgeDev verified raw log, unchanged audited artifacts, locked hashes and cleanup. See STATUS.md. No further full AGY matrix is needed on unchanged runtime. Next: explicitly authorized isolated read-only Funnel preview, verified external TLS/OAuth metadata, private ChatGPT Plugin Creator installation and operator OAuth consent/tool test. No production promotion until the operator accepts the exact release. Keep existing production grants and routes unchanged. Use fresh authorization profile after any recreated tmpfs; persistent quotas and cross-profile aggregate caps remain limitations.

## Current gate: independent local PASS / mounted advanced and live client HOLD

AGY's resource-hardening local/simulated PASS and clean 293-case log confirmed by BridgeDev (exact pre-edit tree and optimized hashes match). Only test launcher and documentation changed after that report; direct single-binary namespace invocation now passes. See STATUS.md. Keep optimized preview-resource-final unchanged. Do not rerun the full independent matrix just for the test launcher correction. Next independent acceptance is narrowly scoped to the full advanced positive test with a temporary operator-approved host tmpfs, preserving trusted root-owned executable checks. No privileged mount or live Funnel route without separate operator approval. Use new profile/authorization after any tmpfs recreation; immediate remount identity reuse is a known limitation pending explicit operator disposition. Real external HTTPS and private ChatGPT plugin acceptance still required before production promotion.

## Current AGY handoff — resource-hardening candidate (2026-11-26)

Supersedes the advanced candidate handoff below. Read the latest STATUS.md and DIRECT_REMOTE_PLAN.md. Inspect the exact dirty candidate, not canonical main. Restage via tests/prepare_locked_artifacts.py using the guarded shared build cache; independently verify 28 immutable pins, run every pinned suite (287 cases) and the six supplementary three-mode cases, resource cgroup checks, aggregate tmpfs capacity and inode exhaustion, full advanced bounded-workspace positive test, negative admission tests, updater lifecycle and OAuth regressions. Use the correct fixture umask 022. No host mount or privileged changes without operator authorization; report a blocked positive test rather than relaxing the gate. The file-only public simulated endpoint passed aggregate ENOSPC in a private mount namespace, but the full advanced case needs a dedicated bounded mount fixture. Review the final optimized artifacts and source-only test relocation after the previous pinned run. Report independent acceptance without changing implementation or locked tests. Real external HTTPS/ChatGPT acceptance and exact operator release approval remain outstanding. Do not deploy or publish.

## Current AGY handoff — advanced direct-remote candidate (2026-11-26)

Inspect the exact dirty candidate at `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/source`, not canonical main or an older checkpoint. Verify the candidate snapshot and optimized binaries in `../preview-advanced-release/` against SHA256SUMS before testing. Preserve implementation and independent acceptance ownership. Do not edit locked tests or candidate code; report defects with evidence. Run the complete locked acceptance matrix (28 pins), relevant adversarial OAuth lock/revocation, advanced opt-in, scope/family isolation, recovery, resource bounds, upstream and plugin packaging tests. Use the existing guarded build policy and ordinary-user isolated runtime for tests requiring namespaces. No live production routes, credentials, deployment or version changes. Report actual test counts and failures. The real HTTPS/Plugin Creator test requires an explicitly authorized isolated preview and a bounded writable workspace; no disk quota is currently enforced. See STATUS.md for evidence and remaining gates.

## Current gate: runner launch authorization hardening / local PASS / public HOLD

Candidate public-connector.b64EhS58/source; signed original launch revision/deadline, nonblocking native policy guard held through spawn, final durable family/deadline check. Guarded builds and normal-user runs: 215 Rust, 14 focused runtime, Clippy PASS, 28 pins intact. Exact preview ../preview-runner-launch with SHA256SUMS. Restricted system-job ENOSYS corrected by ordinary-user direct rerun, not by loosening host restrictions. Full locked and deterministic launch/revoke interleaving acceptance still outstanding. See STATUS.md. Production unchanged; AGY independently accepts.

## Current gate: takeover / guarded verification HOLD

ChatGPT implements directly in `public-connector.b64EhS58/source`; AGY owns independent acceptance. Existing debug binaries passed 14/14 targeted OAuth interactive, native sessions and dynamic-command integration cases; 28/28 pins intact. New candidate-only Cargo guard passed 6/6 tests and refused a live build below 40 GiB. See STATUS.md for receipts and the distinction between runner pre-spawn OAuth checks and native policy/expiry validation at the IPC boundary. Next: recover sufficient safe disk headroom, review and test the launch/revocation race, then guarded builds and full locked acceptance before any public capability expansion. No production changes or public activation.

## Current gate: OAuth interactive sessions PASS / public activation HOLD

Candidate `public-connector.b64EhS58/source` (dirty working tree preserved; no commit/push/deploy). Implements explicit `--workspace-interactive` (requires `--workspace-jobs`, refuses `--funnel` and non-interactive defaults) across `src/oauth_cli/onboarding.rs`, `src/http/{oauth,mod}.rs`, `src/http/dashboard/app.js`, `src/core/oauth.rs`, `src/core/oauth/persistence.rs`, `src/http_common/oauth_http{,/durable}.rs`, `src/platform/private_store.rs`, and `src/jobs/{mod,config,launch,runner,session,session/channel}.rs`. Reuses native pipe/PTY process-session infrastructure with OAuth family ownership, runner-side sealed `oauth-state.json` grant-family/expiry/revocation enforcement (`verify_active_family` + `Channel::step`), refresh/reconnect/restart recovery, operation sequencing/replay protection, metadata-only durable audit, offline workspace sandbox, and mandatory systemd ceilings (`300s`, `100%` CPU, `256 MiB`, `65536` bytes/stream, `4096`-byte input frames). Verified: `cargo clippy --all-targets -- -D warnings`, 213/213 Rust tests, 96/96 focused Python tests (including `tests/oauth_interactive.py` 2/2 and `tests/process_sessions.py` 10/10), both Chromium CDP browser probes, `node --check`, 28/28 locked hashes unchanged, and 13 applicable locked acceptance suites (`105/105`). See `STATUS.md`, `DIRECT_REMOTE_PLAN.md`, and `README.md`. Public Funnel activation and remaining full release/non-interactive locked suites remain out of scope pending operator review; ChatGPT resumes next milestone after review.

## Current gate: OAuth dynamic-command PASS / public activation HOLD

Candidate public-connector.b64EhS58/source. Prior upstream gate: 208 Rust + 74 focused integrations, browser probes, 28 pins PASS. Explicit local `--workspace-upstreams` with strict provider manifest; trusted providers may share state. New `--workspace-commands` extends explicit named jobs with root-only dynamic exec/task under bounded offline Standard sandbox. Final dynamic gate 208 Rust + 76 focused integration cases (including 2 dynamic OAuth cases), browser probes, Clippy/build, 28 pins PASS. Browser readiness race fixed without weakening fragment assertion. Interactive controls remain a separate runner-authentication gate. See STATUS.md and DIRECT_REMOTE_PLAN.md. No Codex, no production changes or public activation; AGY independent acceptance pending.

## Current gate: local OAuth named commands and jobs PASS / public activation HOLD

Same isolated candidate public-connector.b64EhS58/source; explicit named-profile jobs, family-scoped signed receipts, local dashboard recovery/cancel after revoke, offline workspace containment and mandatory resource ceilings. New `--workspace-jobs` and initial `--job-profiles ABSOLUTE_FILE` documented in README and DIRECT_REMOTE_PLAN.md. Public Funnel plus jobs refused; arbitrary command/interactive processes not yet granted. Final 208 Rust and 71 focused integrations, browser, build and 28 pins PASS. See latest STATUS.md for exact receipts and corrected non-job consent compatibility. Next implement explicit upstream capability group; then separately review dynamic commands, interactive sessions and public capability admission, actual HTTPS clients, independent AGY and release. No deployment or grant widening. ChatGPT implements directly, AGY independently verifies.

## Current gate: foreground Funnel provider / public activation HOLD

Candidate public-connector.b64EhS58/source now implements foreground-owned dedicated Funnel via LocalAPI, exact stored HTTPS issuer recovery, conditional updates, conflict checks, proxy admission and private local consent. 208 Rust + 59 focused integrations (including three full fake-LocalAPI/native-OAuth tunnel lifecycle tests), actual browser probe, Clippy/build and all 28 pin hashes passed. Read-only installed Tailscale 1.104.7 watch/ETag compatibility passed with unchanged Serve configuration. See STATUS.md and DIRECT_REMOTE_PLAN.md for receipts and limitations. Do not mistake disposable daemon cleanup for a live public route or external ChatGPT/Claude interoperability. Next separately scope commands/jobs and upstream grants; AGY independently accepts, actual external client acceptance and exact release approval required before production. No Codex, no routine confirmation pauses.

## Current gate: bounded workers and expanded scoped workspace tools / public activation HOLD

Candidate public-connector.b64EhS58/source. Directory safety and bounded OAuth blocking workers passed 208 Rust + 55 focused tests at that checkpoint. Expanded `--workspace-tools` now adds mkdir, list/tree/metadata/search to the existing four scoped file tools. Expanded build and 56 focused tests, browser probes and 28 locked pins PASS. Full Rust rerun on expanded source, full locked acceptance and public interoperability pending. See latest STATUS.md for receipts. Next dedicated fixed-origin tunnel provider and separately reviewed native capability groups; no production activation or policy widening. ChatGPT implements directly, AGY verifies independently; no routine confirmation pauses during development.

## Operator workflow correction (2026-11-26)

ChatGPT implements directly using BridgeDev; AGY independently verifies.
No further Codex tasks. The earlier directory-creation draft finished in
the isolated codex-next-u2xixsy6 clone before the correction. ChatGPT
reviewed its three code/test file changes, checked all 193 baseline entries,
and imported only those files into public-connector.b64EhS58/source.
Independent local verification is required before acceptance; the historical
draft is not authoritative. Production and locked suites remain untouched.

## Current gate: scoped OAuth workspace edit / public activation HOLD

Candidate public-connector.b64EhS58/source: explicit onboarded --workspace-edit profile, native read/write/patch/edit only, exact scope review/fingerprint and strict multiply-linked mutation denial. 203 Rust + 55 focused integrations PASS, 28 pins unchanged, browser/lint/build PASS. No changes to legacy grants, production or public routes. Source review flags create_directory path-based create_dir_all; next fix and independently test that boundary, then isolate blocking persistence and incrementally broaden capability groups. AGY full locked acceptance pending. See STATUS.md and DIRECT_REMOTE_PLAN.md.

## Current gate: automated local OAuth onboarding / public activation HOLD

Candidate public-connector.b64EhS58/source: `veyl oauth setup --root DIR --profile NEW_DIR --open-ui` provisions and launches isolated private state, and `veyl oauth run --profile DIR --open-ui` recovers it without manual JSON or bearer input. 203 Rust + 54 focused integrations and existing first-run browser probe PASS, 28 pins unchanged. Onboarded legacy bearer operator routes disabled. Synthetic origin and Standard read_file only; no real tunnel, official plugin, installed service or broader grants. Next extend native permission-preserving capabilities and isolate blocking persistence, then actual tunnel/provider and cloud-client acceptance. Production 0.5.0-beta remains untouched. See STATUS.md and DIRECT_REMOTE_PLAN.md.

## Current gate: local OAuth consent UI and CLI / public activation HOLD

Candidate public-connector.b64EhS58/source: paired local dashboard OAuth connections tab and `veyl oauth` CLI, exact binding confirmation, local Origin/session/CSRF checks and live policy/audit eligibility. 203 Rust + 52 focused integrations PASS (13 native OAuth including real Brave browser and CLI); 28 pins unchanged, Clippy and builds PASS. New interfaces remain read-only Standard preview; old bearer operator fixture API retained for compatibility, retire/consolidate before exposure. Next broaden native capabilities under existing policy, isolate blocking persistence, real web-client and tunnel acceptance. Preserve deployed 0.5.0-beta. See DIRECT_REMOTE_PLAN.md and STATUS.md.

## Current gate: durable native OAuth / public activation HOLD

Candidate public-connector.b64EhS58/source: optional private native OAuth family recovery and atomic lifecycle receipts. 203 Rust + 47 focused integration tests PASS, 28 locked pins unchanged, all-target Clippy/build PASS. Clean-commit restart/replay/revocation, expiry, policy/workspace binding and fail-closed dirty/corrupt state verified. Native MCP sessions and unfinished consent remain volatile, connector registration-only mode unchanged. Preview only, bounded 2048-receipt audit, synchronous disk commits; no full locked acceptance or real cloud-client interoperability. Next authenticated local dashboard/CLI consent and reviewed broader native grants. Preserve production 0.5.0-beta. See DIRECT_REMOTE_PLAN.md and STATUS.md.

## Current gate: native read-only OAuth integration / public activation HOLD

Candidate public-connector.b64EhS58/source: shared OAuth server and actual native Standard read_file execution behind explicit ephemeral loopback fixture. 200 Rust + 43 focused integrations PASS (4 new native OAuth cases); all-target Clippy and builds pass. Grant-family MCP session binding, live native policy/worker revalidation and durable native admission audit verified. Native OAuth state volatile; no public activation. Next durable hashed token state/expiry/replay recovery, durable OAuth lifecycle audit, authenticated dashboard/CLI consent, then wider capability and cloud-client acceptance. Preserve verified 0.5.0-beta production. See DIRECT_REMOTE_PLAN.md and STATUS.md.

## Current gate: direct remote OAuth HTTP preview / native admission HOLD

Candidate public-connector.b64EhS58/source has actual loopback OAuth HTTP flow and optional persistent registered-client state. Final 200 Rust + 39 focused integrations PASS, 28 locked pins unchanged. Reproduce with tests/oauth_http_preview.py and candidate ../target/debug/veyl-connector. Separate authenticated operator API is fixture-only, not a production dashboard; valid token deliberately returns 503 at /mcp. All token families currently lost on restart. Next share handlers with native HTTP adapter, wire live policy/session binding, local approval UI, durable hashed token state and audit; no public OAuth activation until full end-to-end acceptance. Details in DIRECT_REMOTE_PLAN.md and STATUS.md.

## Current gate: direct remote OAuth domain checkpoint / public activation HOLD

Latest operator direction supersedes hosted-first roadmap. Read DIRECT_REMOTE_PLAN.md. Candidate public-connector.b64EhS58/source contains real S256 grant lifecycle, bounded registered-client and resource validation, metadata and path allowlist primitives. 199 Rust and 31 focused integration tests passed; 28 locked pins intact, no complete locked battery rerun. No live OAuth routes or persistent grant store yet. Next implement HTTP authorization/token/registration flow with private operator consent and live native admission, persistent secure state and audit. Keep existing Funnel and 0.5.0-beta production unchanged.

## Current gate: 0.5.0-beta Linux release — DEPLOYED AND PUBLISHED

Release commit a3a8df21259510844fcab93d4ea1364ad883fcd6, GitHub v0.5.0-beta and crates.io veyl 0.5.0-beta verified. Direct BridgeDev acceptance: 186 Rust, 287 locked + 6 modes, 48 focused integration and lifecycle tests PASS. Both Low defects fixed. All six managed binary copies and production gateway match the release. Policy unchanged; rollback and artifacts recorded in STATUS.md. Native Android/Termux remains unverified for this tag; do not claim cross-platform acceptance. Next gate: native Termux verification of the exact release source, then resume platform feature development after operator direction.

## Current gate: checkpoint 3 security hardening / 0.5.0-beta — HOLD

Both AGY Low findings fixed in separate checkpoint3-hardening/source worktree. See latest STATUS.md. Original platform-foundation.l7Ge9o1L source and binaries remain unchanged. New optimized build 7280bd4c47234a62 and forced collision test 5d1a327497f04add both exit 0; 54/54 focused checks passed. Verify ../SOURCE_SHA256SUMS-0.5.0-beta and ../release-0.5.0-beta/SHA256SUMS, then AGY independently reruns locked acceptance, targeted negatives and native Termux when available. No release promotion before exact candidate acceptance.

## Current gate: architecture checkpoint 3 / 0.5.0-beta candidate — HOLD

Direct BridgeDev implementation (no Codex) of shared session/admission, portable audit/job/activity/TimeShift contracts complete. 184/184 Rust and 46/46 focused integration cases passed on the versioned debug candidate; see latest STATUS.md and ARCHITECTURE.md. Operator will ask AGY to independently test. Source remains isolated/uncommitted: verify ../SOURCE_SHA256SUMS-0.5.0-beta, use ../veyl-0.5.0-beta-source.tar.gz for a disposable independent copy. Optimized build job 294162ea8eaa4389; verify exit and ../release-0.5.0-beta/SHA256SUMS. Native Android pending (Waydroid stopped); prior native previews retained. AGY owns locked acceptance and adversarial checks; do not modify locked tests/pins. No promotion until exact optimized candidate and independent verification are accepted. Existing production and three managed binaries remain 0.4.0-beta; separate connector is optional preview.

## Current gate: architecture checkpoint 2 / HOLD

Both AGY P0 defects fixed; shared capability/tool identities and typed workspace grants implemented. Native Android compiler -D warnings and Linux features 16/16 pass. Read latest STATUS.md and ARCHITECTURE.md. Exact previews ../architecture2-preview-bin and ~/veyl-termux-architecture2/bin. Continue common HTTP/session and portable audit/job/TimeShift/UI contracts before version 0.5.0-beta and full independent acceptance. Preserve production and old candidates. No promotion.


## Current gate: architecture migration checkpoint 1 / HOLD

Read ARCHITECTURE.md. Shared MCP protocol and credentials, platform-specific entry points and separate connector module implemented; host regression passed. Continue modular migration before new Android, Windows or public connector features. Preserve production and prior guest builds. Full native and locked acceptance pending. See STATUS.md for exact binary hashes and tests.


## Current gate: separate connector persistent pairing / native8

Linux isolated registry and native Android heartbeat pass; real reconnect across Linux connector restart verified. Run python3 -B tests/connector_persistence.py ../connector-pairing-bin/veyl-connector -v from candidate source. Guest binary ~/veyl-connector-native8/bin/veyl-connector. See STATUS.md and receipts. Cloud endpoint, OAuth and ChatGPT plugin registration remain pending; no public route or production promotion.


## Current gate: separate connector preview / HOLD

Standalone local preview veyl-connector passes 2/2 HTTP cases. See STATUS.md. Test with python3 -B tests/connector_preview.py ../connector-preview-bin/veyl-connector -v in candidate source. Cloud endpoint, persistent pairing, OAuth and account plugin creation remain blocked/pending; preserve existing gateway and native7. No marketplace listing or promotion.


## Current gate: shared core extraction 1 / native7

Read SHARED_CORE.md. Native6 personally verified; native7 shares credential primitives and passes host and native tests. Personal preview: ~/veyl-termux-native7/bin/mcp-gateway and tests/android_http.py. Preserve existing connector and grants. Public marketplace relay and OAuth remain proposals, not deployed. Windows paused.

## Current gate: Android native6 audited text mutations — HOLD

Native5 personally accepted (6/6); native6 development tests 7/7. Exact guest binary ~/veyl-termux-native6/bin/mcp-gateway. Test: cd ~/veyl-termux-native6; python3 -B tests/android_http.py "$PWD/bin/mcp-gateway" -v. See latest STATUS.md for hashes and limits. Existing grants preserved. No root or command execution, public route, or production promotion. Continue with worker isolation and authenticated HTTPS remote MCP in separate checkpoints.


## Current gate: native Android HTTP preview (HOLD)

Native5 authenticated loopback MCP passes 4/4 HTTP and 2/2 stdio on ordinary Termux UID. See latest STATUS.md. Personal test: cd ~/veyl-termux-native5; python3 -B tests/android_http.py "$HOME/veyl-termux-native/target/debug/mcp-gateway" -v. No persistent service or actual remote ChatGPT route configured. Local CLI android-init, android-add-client and android-serve provide explicit read-only operator preview. Preserve native5 source and logs; no promotion before acceptance. Windows paused.


## Current gate: Android native foundation PASS, further development HOLD

ADB authorized, ordinary Termux UID 10156 with native Android/Bionic toolchain. Native3 source and debug binaries verified; actual 2/2 MCP smoke and 3/3 Rust workspace tests pass. See latest STATUS.md and native-receipts. Guest source ~/veyl-termux-native3, binaries ~/veyl-termux-native/target/debug/. Native reader uses descriptor-relative openat with per-component procfs mount identity, no symlinks, private ownership and bounded reads. Android seccomp rejects the previous openat2 path (SIGSYS); Linux production containment unchanged. Next build the native credential boundary and authenticated loopback read-only MCP, then add audited mutations separately. No root changes or permission escalation; no release or promotion yet. Windows paused.


## Current gate: Android/Termux first

Windows paused by operator. Use existing isolated platform-foundation candidate; native Termux installed but ADB authorization denied. See STATUS.md and PLATFORMS.md for the expanded private-workspace read/list/info implementation and host-only verification. Native Bionic build and SELinux tests are next; no production changes or publication.

## Current gate: native platform bootstrap

Use isolated `platform-foundation.l7Ge9o1L/source` based on `0335e36`; [PLATFORMS.md](PLATFORMS.md) records the Notion requirements and exact test entry points. Linux production remains 0.4.0-beta. Native Windows and Android builds are blocked pending guest/toolchain availability; user must authorize Waydroid ADB and Windows VM preparation must preserve a consistent checkpoint. Do not bypass Android authentication with root or use GNU/Linux executable on Bionic. Run Android under the Termux app UID. Windows probe intentionally exposes only platform_info; secure Windows handle/ACL/junction adapter is next. Android native private read needs real Bionic/SELinux acceptance before broader capabilities. Preserve independent Linux acceptance pins and do not deploy/publish before exact-candidate approval. Nightshift remains separate.


## Current gate: 0.4.0-beta deployed; Nightshift next

Release `7da68e4ae3fb2aefb25183432d2268963cdc197e` is deployed locally and published to GitHub and crates.io. See the latest STATUS.md entry for receipts, rollback and limitations. Existing ChatGPT grants remain unchanged; separately authorize TimeShift tools if desired. Begin Nightshift only in a new isolated candidate. Follow AGENTS.md: exact-candidate operator approval now covers local upgrade, canonical main/GitHub release and matching crates.io publication, subject to verification and no silent permission expansion. Older HOLD entries below are historical.

## Current gate: revised TimeShift 0.4.0-beta with Activity details — APPROVED for promotion

Use `../release-tui-bin/` (not the earlier `../release-bin/`) for the next personal preview/promotion. Activity Enter shows captured commands and d toggles JSON. The original gateway and CLI checksums are unchanged. See STATUS.md for focused verification. Verify the revised `../SOURCE_SHA256SUMS` and `../release-tui-bin/SHA256SUMS`; do not install or publish until the operator explicitly approves the revised candidate. Existing permissions and production service remain unchanged.


## Current gate: TimeShift 0.4.0-beta — HOLD for operator confirmation

Candidate `~/.local/share/veyl-development/candidates/timeshift-native.4VQ4Pbv1/source`, base `84a1b4d`. Native UTF-8 checkpoints, owner-scoped signed history, preview, guarded restore/redo and retention complete. See STATUS.md for verified results, receipts and exact hashes; see TIMESHIFT.md for limitations and permission controls. Verify `../SOURCE_SHA256SUMS` from source and `../release-bin/SHA256SUMS` from release-bin before promotion. Explicit operator confirmation required; do not publish or upgrade before then. Preserve all existing production permissions, provider workspace grants and jobs, and save rollback. Separately ask before enabling new TimeShift grants. No Nightshift work in this checkpoint.


## 0.3.1-beta release acceptance

The operator requested GitHub promotion and a version bump. Exact versioned optimized build, 168 Rust cases, 287 locked cases, 6 three-mode cases, 33 focused integration cases, browser checks, and all 28 locked hashes passed. See current STATUS.md and the candidate's verification receipts. Publish the verified Linux x86_64 beta bundle, preserve rollback, and validate the operator-requested Projects workspace grants after local upgrade. TimeShift and Nightshift remain out of scope.

## Previous gate: provider-only folder dashboard preview

Previous workspace fix `2cf0ea0` is deployed and pushed. New candidate `workspace-dashboard.d9ELDmvu/source` contains folder grant CLI, local dashboard editor, custom staged bundle registration and visual refresh. Focused optimized 19/19, browser and real Projects provider tests passed. See STATUS.md and UPSTREAM_WORKSPACE.md; full locked/Rust process receipt unavailable, so complete that gate with fresh exact-release verification before operator approval. Personal preview: `python3 -B tests/dashboard_preview.py` (synthetic read-only UI at localhost:7333); functional fixture: `MCP_GATEWAY_BIN="$PWD/../release-bin/mcp-gateway" python3 -B tests/workspace_dashboard.py -v`. After approval, use native updater and audited `workspace-folder chatgpt rea /home/onyx/Projects` and `workspace-folder chatgpt rust-anything /home/onyx/Projects` commands. Preserve existing native roots, YOLO mode, other client grants, and provider restrictions; validate live ChatGPT calls. No new candidate promotion or production root grant performed yet.

## Next gate: personal preview and exact-candidate operator approval

Corrected candidate `upstream-workspace.Dx2gWMVJ/source`, base `79f5d79`, passed direct BridgeDev verification: 168 Rust cases, 287 locked cases, six three-mode cases, 17 focused release regressions, and both real-provider/boundary acceptance cases (using a separately corrected non-locked fixture). See STATUS.md for receipts, fixture corrections and exact release checksums. Use `../release-bin/` for isolated preview; verify manifests. The operator may personally run `MCP_GATEWAY_BIN="$PWD/../release-bin/mcp-gateway" python3 -B tests/upstream_workspace_jobs.py -v` or the separate `python3 -B ../bridge-acceptance.py -v` real-provider acceptance fixture. Explicit personal approval of this exact candidate is required for deployment and promotion. Do not alter production or begin TimeShift/Nightshift before the approval gate.

## Previous gate: AGY re-verification of job-enabled upstream workspace correction (historical)

HOLD: no deployment or promotion. Same candidate and base. Missing JobClient schema field fixed; focused release tests 17/17 and unchanged real-provider 81-tool test_01 on debug passed. Verify fresh manifests and corrected release binaries in `../release-bin/`. AGY's unchanged test_02 reached line 338 but its mock attempts UTF-8 decoding of a binary .pyc; confirm and fix its fixture within AGY's own independent non-locked harness. Re-run both job-enabled cases, the locked battery and Rust tests on the exact corrected candidate. See current STATUS.md. Retain operator approval gate; do not start TimeShift or Nightshift.

## Previous gate: AGY upstream workspace acceptance (pre-fix)

Use the isolated `upstream-workspace.Dx2gWMVJ/source` candidate at base `79f5d79`; preserve the dirty source and verify the adjacent candidate manifests before building. See [UPSTREAM_WORKSPACE.md](UPSTREAM_WORKSPACE.md) and STATUS.md. Local focused tests passed 14/14. AGY must independently test real pinned REA and Rust Anything against disposable approved workspace files, protected state and mount aliases, stale root identity, file/tree limits, revocation, cross-client and timeout cases, then run the full locked battery and verify release binaries. Do not alter the locked tests or production; request exact-candidate operator approval before any promotion. No TimeShift or Nightshift changes are part of this checkpoint.

## 0.3.0-beta accepted for production promotion (2026-11-25)

Candidate `~/.local/share/veyl-development/candidates/timeshift.o89oyRsF/source` (`candidate/0.3.0-beta`, version `0.3.0-beta`) passed independent AGY acceptance: 158/158 Rust tests, 287/287 locked cases across 28/28 unchanged pins + 6/6 three-mode cases, all 17 Python/JS/shell suites, Brave CDP browser checks, real REA + Rust Anything runtime bundle execution, delegated systemd & updater E2E suites, and offline RustSec advisory evaluation (47 advisories, 0 matches). Approximate BridgeDev parity is an 86% functional-domain estimate (6 of 7 domains implemented); TimeShift (`rewind`) and autonomous Nightshift remain unimplemented. Canonical `~/Projects/veyl` `main` push and crates.io publication require explicit separate authorization.

## 0.3.0-beta candidate

Continue in `~/.local/share/veyl-development/candidates/timeshift.o89oyRsF/source`. The disconnected FUSE sibling preflight issue is corrected and 25 debug integration cases passed. Preserve existing parity-86 and live-status sources and previous binaries. The versioned release does not contain TimeShift or Nightshift. Verify the exact release binaries and independent locked suites, then deliver an isolated personal preview before promotion. Do not claim final parity.

## 86% Parity Candidate Ready for Personal Acceptance (2026-11-25)

Candidate source: `~/.local/share/veyl-development/candidates/parity-86.hjODQIAS/source`
Branch: `dev/parity-86` (base `0e2cf55`), version `0.2.5-beta` (unchanged until push/release approval).
Shared build cache: `CARGO_TARGET_DIR=/home/onyx/Projects/veyl/target`.

Completed in this candidate:
1. Native updater fix & integration (`src/update_cli.rs`, `src/service_cli.rs`, `tests/updater_lifecycle.{sh,py}`) with crashed-unit rollback `reset-failed`, recovery journal, and `--recover`.
2. Persistent processes + durable budgets (`process_resize`, `shell_status`, `job_logs` base64/utf8, `cpu_percent`, `memory_bytes`, `max_output_bytes`, `job_retention_count`, `task_run` `ephemeral_worktree: true`).
3. 12 structured Git tools (`git_status` .. `git_push`) and BroadYolo `.git/hooks` workspace cwd preservation.
4. System & context tools (`processes` section, `network` rates, wake-safe NVIDIA telemetry, `load_path_rules`, `remember`, `chezmoi_inspect`, `list_skills`, `load_skill`).
5. Extension, skill validation & upstream workflows (`extensions_search`, `extensions_list`, `extensions_info`, `skills_validate`, `mcp_list`, `mcp_status`, `mcp_info`, `mcp_test`, 8 inert `*_propose_*` tools, dashboard `/api/dashboard/requests`).

All checks passed after the final edit (157 Rust tests, 287/287 locked cases across 28/28 unchanged pins + 6/6 three-mode suite, Python feature/E2E suites, Brave CDP browser verification, delegated systemd & updater lifecycles, zero-test-hooks release build, Clippy, rustfmt, JS syntax). Production service, `~/.local/bin`, `~/.cargo/bin`, and GitHub `main` remain untouched awaiting operator personal verification and explicit push approval.

To personally verify in isolated preview mode without touching production:
```sh
cd ~/.local/share/veyl-development/candidates/parity-86.hjODQIAS/source
python3 -B tests/dashboard_preview.py --source "$PWD"
```

## Persistent process sessions — ready for personal verification

Continue in
`~/.local/share/veyl-development/candidates/persistent-process.GgGwXhSb/source`
at base `33e9f56`. Leave the existing production process and other candidates
alone. The current binaries are copies in `.candidate-preview/sessions/`.
Run the command in [Process sessions](PROCESS_SESSIONS.md) before handing
the same source and binary manifests to AGY. All final local gates and
100 relevant locked cases passed. Use the dedicated hook binary only for
the audit suite. See [STATUS](STATUS.md) for logs, revisions and remaining
limitations. Preserve the separately verified extended-runtime implementation.

## Extended-runtime candidate

Continue from the isolated durable-budget candidate documented in STATUS.md
and EXTENDED_JOBS.md. Require independent acceptance and personal testing
before merge or install. Do not treat a 24-hour budget test as a 24-hour soak.
Complete persistent process I/O, durable log/resource budgets, structured Git,
context/chezmoi inspection and extensions before expanding into Nightshift.
Updater stays isolated at its prior repair checkpoint.

## Current continuation checkpoint

Main and origin/main are synchronized at 2d1bd03 before the retention-docs
checkpoint. TUI compatibility fixes verified; production still runs the
previous personally accepted build. Historical target references now resolve
relative to `~/.local/share/veyl-development/artifacts/2d1bd03/legacy-target/`.
Use `~/.local/share/veyl-development/candidates/updater-fix.QogvnTli/source`
for remaining updater work. Six focused tests per CLI and Clippy passed;
independent integration and crash recovery are still required. Do not merge
or install that candidate yet. Next parity work is owned persistent processes,
then longer durable jobs, Git workflows and Nightshift. Version stays 0.2.5-beta.

## TUI regression correction

The two AGY TUI blockers below are resolved in the corrected candidate;
Linux 16/16, dynamic jobs 4/4 and monitor 9/9 pass. Keep the exact operator
preview/approval gate for any new deployment. The updater is a separate
unaccepted security-sensitive candidate.

## Independent verification handoff for `7c2db86` and pending updater (2026-11-25)

- **Push status**: Local `main` (`7c2db86`) was **NOT** pushed to `origin/main`
  (`2ba71c1`) because `tests/linux_features.py::test_monitor_pairing_views_and_keyboard`
  failed on reverse video `\x1b[1;7m` (must inherit terminal background with
  `\x1b[1;4;33m`) and filter text `/ <query>` vs `Filter: <query>`. Fix those
  in an isolated candidate, re-verify via `veyl-monitor` preview + full
  `linux_features.py`, and obtain operator acceptance before pushing.
- **Development preview**: `tests/dashboard_preview.py` and `tests/test_dashboard_preview.py`
  passed full Brave CDP verification (HTML/CSS/JS live reload, 9 diagnostic views,
  marketplace icons, theme toggle, isolation/mutation rejection, port conflicts,
  stop/restart recovery). Keep the runnable preview workflow mandatory for all
  future changes (see `docs/development/PREVIEW.md`).
- **Pending updater (`target/update-ui.RH8qSZQf/source`)**: Held from merge/release.
  Codex must resolve: Cargo `st_nlink=2` rejection breaking `--from-dir target/release`,
  `update_stop()` aborting rollback when a crashed unit stays in `ActiveState=failed`,
  `.veyl-update-<nonce>` stage directory cleanup, multi-dir `mcp-gateway`/`veyl-monitor`
  coverage + non-systemd `--from-dir` support + prerelease/version tag handling,
  and add isolated end-to-end updater + rollback integration tests.
- **Parity matrix**: Updated `docs/PARITY.md` against current BridgeDev source
  (`persistent-shell.ts`, `shell.ts`, `git.ts`, `checkpoint.ts`, `rewind.ts`,
  `chezmoi.ts`, `context.ts`, `extensions.ts`, `host-controller.ts`). Next parity
  work remains persistent shell/process supervision, structured Git mutations,
  multi-hour/checkpoint/rewind Nightshift execution, chezmoi drift guard, project
  skill/rule/memory loading, and extension proposals.

## Approved TUI and preview checkpoint

The operator approved the compact TUI and selection fix. See STATUS.md and
PREVIEW.md. All subsequent changes must be personally testable before
promotion. Source preview is on-demand and does not connect to production
APIs. Keep the version unchanged and the updater candidate isolated.

## Same-version dashboard checkpoint

See STATUS.md for the compact dashboard, nine subsystem views and marketplace
icons. Public release v0.2.5-beta remains immutable; development deployments
retain this version until the operator authorizes a bump. The updater is
isolated in `target/update-ui.RH8qSZQf/source`, pending independent security
review after AGY quota exhaustion. Do not overwrite that candidate.

## v0.2.5-beta operator UI release checkpoint

Source and verification receipts: `target/operator-ui.hRrNjrGW/source`.
See STATUS.md and release-025-{acceptance,retest,agy-review}.log. AGY static
security review passed; BridgeDev executed the locked acceptance and release
integration suites. Bulk mode is explicit and does not alter existing grants
on upgrade. Keep BridgeDev available for the next parity milestone.

## 2026-11-25 — v0.2.4-beta production handoff

Production upgrade was authorized and completed by AGY. The matching
`veyl`, `veyl-monitor` and `mcp-gateway` binaries are installed in both
local-bin and Cargo-bin. BridgeDev independently compared all six files and
the running gateway executable to the release build. Gateway PID 283899 was
active and enabled with no unexpected restarts at verification time.

Executable rollback backups belong outside the validated state tree:
`~/.local/share/veyl-backups/pre-v0.2.4-beta/{local-bin,cargo-bin}`.
The prior location inside the state tree was rejected by the layout guard;
AGY moved the backups and validation passed. Verify saved hashes before
any rollback, and do not restart production with active jobs.

Production smoke tests through actual Funnel, loopback, private HTTPS and
a real terminal passed; see STATUS.md. The public Funnel check must resolve
public ingress rather than the node's tailnet address. Preserve mandatory
Funnel admission markers. Raw local trace is disabled after verification.

Next feature work: persistent interactive processes and shells, bounded
multi-hour execution, structured authorized Git operations and Nightshift
agent orchestration. Preserve the release checkpoint and all independent
test pins. No new permission expansion or production changes for parity
development.

## Independent verification, GitHub integration, and rollback-safe upgrade procedure (2026-11-25)

Candidate `target/parity-monitor.ZWQdxYaI` (manifest SHA-256
`9ebc7a2ea11c5181e02f92760ac8300590190d1af4a7827d51cd19ee7391d602`) passed full
independent acceptance (105 Rust tests, 28/28 locked suites / 287 cases with 28/28
original pins, 37 Python integration tests, Brave CDP, PTY TUI, private systemd
lifecycle, offline release build without `test-hooks`, and 4 adversarial probes)
and was integrated into `/home/onyx/Projects/veyl` with existing canonical docs preserved.

### Production provenance & PATH
- `PATH` resolves `~/.local/bin` before `~/.cargo/bin`.
- `mcp-gateway.service` executes `~/.local/bin/mcp-gateway` (currently older PID `212410`).
- `~/.cargo/bin/veyl-monitor` and `~/.cargo/bin/mcp-gateway` hold even older copies. Do not mix an updated CLI/monitor against the older gateway daemon.

### Rollback-safe upgrade procedure (historical; v0.2.4-beta upgrade completed)
1. Back up all existing binaries across both `~/.local/bin` and `~/.cargo/bin` into separate private directories **outside** Veyl's validated state tree. For future upgrades, choose a new backup directory; do not overwrite the existing v0.2.4-beta rollback copies.
   ```sh
   install -d -m 700 "$HOME/.local/share/veyl-backups"
   backup=$(mktemp -d "$HOME/.local/share/veyl-backups/pre-upgrade.XXXXXXXX")
   mkdir -m 700 "$backup/local-bin" "$backup/cargo-bin"
   cp -a ~/.local/bin/{veyl,veyl-monitor,mcp-gateway} "$backup/local-bin/"
   cp -a ~/.cargo/bin/{veyl,veyl-monitor,mcp-gateway} "$backup/cargo-bin/"
   ```
   Never store executable backups under `~/.local/state/veyl`: the state-layout validator rejects them. Before restoring, verify backup hashes against a trusted record; same-UID backups outside protected state are not an independent integrity anchor.
2. Build release binaries in `/home/onyx/Projects/veyl`:
   ```sh
   cargo build --offline --locked --release
   ```
3. Stage and atomically replace all three binaries together (using `install -m 755` into temp paths then `mv -T`, updating both `~/.local/bin` and `~/.cargo/bin` so no stale copy remains on `PATH`):
   ```sh
   for bin in veyl veyl-monitor mcp-gateway; do
     install -m 755 "target/release/$bin" "$HOME/.local/bin/.${bin}.new"
     mv -T "$HOME/.local/bin/.${bin}.new" "$HOME/.local/bin/$bin"
     install -m 755 "target/release/$bin" "$HOME/.cargo/bin/.${bin}.new"
     mv -T "$HOME/.cargo/bin/.${bin}.new" "$HOME/.cargo/bin/$bin"
   done
   ```
4. Restart the user service cleanly and verify health + active binaries:
   ```sh
   systemctl --user restart mcp-gateway.service
   systemctl --user status mcp-gateway.service
   veyl service status
   ```
5. Rollback (if needed): copy saved binaries back with `mv -T` and re-run `systemctl --user restart mcp-gateway.service`. Existing signed job receipts and audit ledger are backward-compatible.

### Next functional parity milestone
- Interactive persistent shell & supervised process tools (`shell_status`/`shell_reset`, `start_process`/`process_status`/`process_output`/`stop_process`/`clear_processes`)
- Structured Git mutation workflow tools (`git_status`/`git_diff`/`git_commit`/`git_branch`/etc.)
- Operator-approved multi-hour task budgets and autonomous Nightshift loop checkpoints/rewind
- Repository skill discovery (`load_path_rules`, `remember`), `chezmoi_inspect` drift guard, and upstream/REA transport support

---

## Combined permission and activity candidate (2026-11-25)

Use the frozen snapshot named in `target/activity-candidate.path`. It retains
the unified mode rules and AGY's permission and UI changes. Activity tracks
individual HTTP MCP tool calls and uses `call_id` to fetch optional trace
details. The Activity table never merges audit sequences or job IDs. The
security ledger and durable job status have separate views. Code in
`src/http/activity.rs` owns live counters and retention. The original
`/dashboard/api/audit` endpoint and `veyl-monitor --view audit` keep ledger
inspection available without synthesizing elapsed durations.

The initial production snapshot reproduces the running gateway exactly.
`target/activity-production-reproduction.log` identifies its source digest
and installed artifacts. New source and binary hashes are recorded separately
in `target/activity-candidate-digests.log`. The live connector was probed
read-only with no credential output. Production Funnel returned 28 tool
schemas in fresh sessions. Establish the ChatGPT application's state before
classifying the old 16-tool observation as a cache issue.

Use `tests/activity_features.py` for live overlap, timing, disconnect,
timeout and redaction regressions. `tests/linux_features.py` covers the
Funnel filter and actual monitor PTY. `tests/onboarding_browser.py` drives
Brave through CDP and exercises real Activity rows, pairing and navigation.
All 287 locked cases passed with the 28 pins unchanged. AGY and then
BridgeDev each verified the candidate digests and passed nine focused cases.
BridgeDev's initial Broad YOLO spawn failure did not reproduce with either
the old or new build. See STATUS for logs and the production provenance.
The installed service and binaries are outside this checkpoint.

## UI improvement, activity correlation, and Broad YOLO verification handoff (2026-11-24)

### Completed items
1. **Activity Monitor and Web Dashboard correlation**:
   - Both TUI (`src/bin/monitor_tui/mod.rs`) and web dashboard (`src/http/dashboard/app.js`, `index.html`, `style.css`) now correlate tool intent and outcome events by `job_id` or sequence key into clean, unified rows.
   - Replaced fragmented rows with columns: `TIME | TOOL / EVENT | CLIENT | STATUS | DURATION | TARGET / SUMMARY`.
   - Local timezone formatting (`11:12:48 PM`) using system timezone offset.
   - Elapsed duration rendered in milliseconds, seconds, or minutes.
   - Operation summaries extracted from command, path, sections, job ID, profile, or working directory.
   - Semantically colored status pills: RUNNING (cyan), SUCCESS (green), FAILED (red), CANCELED (yellow), TIMED_OUT (bright red).
   - Filtered out repetitive `funnel_admission` entries.
   - Header status line displays live count of active MCP calls and execution mode per client (`chatgpt: YOLO, codex: STANDARD, agy: STANDARD`).
   - Access & Security layout refreshed with responsive cards and tables for State, Masked user files, and Read-only system paths.

2. **Broad YOLO and Tool Availability**:
   - `JobClient` in `src/jobs/config.rs` deserializes `_deny_tools` and `_native_tool_preset`.
   - `chatgpt` configured with `native_tool_preset: true` in `~/.local/state/veyl/clients.json`.
   - `veyl mode set chatgpt yolo` outputs `client=chatgpt client_state=enabled mode=yolo effective_policy=yolo native_tool_preset=true tool_grants=28`.
   - Full 28 native tools discoverable via MCP `tools/list`.
   - Initial hypothesis was a cached ChatGPT connector schema. Fresh Funnel probes later confirmed 28 tools, with the frontend cause still unverified.

3. **Durable Jobs and Lifecycle**:
   - Long-running tasks verified with background profiles: asynchronous execution, incremental streamed output via `job_logs`, cross-session recovery via persistent job IDs, clean cancellation via `job_cancel`, and process tree reaping (SIGTERM).

4. **Structured System Internals JSON**:
   - Native structured inspection (`system_inspect`) verified across CPU, RAM (including Linux PSI pressure metrics), GPU, storage, network, audio, Bluetooth, Sway, desktop, and systemd services.

5. **Systemd Startup and Unattended Execution**:
   - Verified `systemctl --user is-enabled mcp-gateway.service` (`enabled`), `is-active` (`active`), and `loginctl show-user "$USER" -p Linger` (`Linger=yes`). Unattended execution runs before login and persists across sessions.

---

## Unified permission architecture and AGY UI coordination

The permission checkpoint changes the CLI, policy admission, job schema
compatibility and dashboard status data. UI assets, TUI rendering and the
sandbox implementation stay with the concurrent checkpoint. The dashboard
API now emits `mode: standard|yolo|full`, a separate `disabled` boolean,
`native_tool_preset`, and exact effective native/tool-wrapper names in
`grants`. Display Standard, YOLO and FULL as the three user-facing modes.
Use enabled state as a separate badge. Treat a false preset on an older YOLO
approval as retained explicit grants. Read-only status remains read-only.

Test the current patch from `~/Projects/veyl` with `cargo fmt --all --check`,
`cargo clippy --offline --locked --all-targets -- -D warnings`,
`cargo test --offline --locked`, and `python3 -B tests/permission_modes.py`
after an offline debug build. The four integration cases cover interactive
selection, legacy migration, binding the new preset to the audit approval,
explicit denies, protected state, existing sessions and restart persistence.
On older schemas, `veyl yolo standard` and `yolo reset` recover to enabled
Standard. Version 3 uses `mode enable` to restore client access.
Canonical `veyl mode standard` changes the selected mode, and
`mode enable` or `mode disable` changes the independent enabled state.
An interrupted client update can be recovered to restricted, disabled
Standard using `mode disable CLIENT`.

The 28 external pins and all 287 locked cases passed in the isolated source
snapshot. AGY reran six focused checks against the candidate in
`target/permission-candidate.path` with digests in
`target/permission-candidate-digests.log`. Its execution receipt is
`target/permission-agy-execution.log`. Use that same snapshot when integrating
with the UI checkpoint. Production configuration and services were untouched
during implementation and testing.

## Production release v0.2.3-beta and next milestone roadmap (2026-11-24)

### 1. Release status

The v0.2.3-beta Linux beta release has been independently accepted and published:
- Version: `0.2.3-beta`
- Exact per-tool grant enforcement and job_start argument sanitization verified across 27 locked acceptance suites (27/27 PASS).
- All 94 Rust tests, Clippy, formatting, Linux subsystem tests (16/16), product integration tests (9/9), and browser CDP tests passed.
- Concise CLI verbs (`veyl mode <verb>`, `veyl ui`/`veyl dashboard`, `veyl tui`/`veyl monitor`, `veyl setup --root "$PWD" --yolo`) verified.

### 2. Next milestone roadmap: BridgeDev parity and Nightshift orchestration

To reach complete parity with `/home/onyx/Projects/bridge-dev`, implement the following modular components:

1. **Chezmoi Inspection and Drift Guard (`chezmoi_inspect`)**:
   - Reference: `bridge-dev/src/tools/chezmoi.ts` and `bridge-dev/src/lib/chezmoi-guard.ts`.
   - Read-only tool that resolves live target paths to canonical `~/.local/share/chezmoi` source files.
   - Detects templates (`.tmpl`), dirty Git status, unmanaged files, and outside destinations.
   - Prevents AI clients from directly mutating live managed dotfiles without going through chezmoi source.

2. **Interactive Process and Persistent Shell Session**:
   - Reference: `bridge-dev/src/tools/shell.ts` and `bridge-dev/src/lib/persistent-shell.ts`.
   - Persistent shell session with stateful cwd across calls (`run_command`, `shell_status`, `shell_reset`).
   - Process supervision: `start_process`, `process_status`, `process_output`, `stop_process`, `clear_processes`.

3. **Structured Git Tooling**:
   - Reference: `bridge-dev/src/tools/git.ts`.
   - Discrete, structured tools (`git_status`, `git_diff`, `git_log`, `git_add`, `git_commit`, `git_branch`, `git_checkout`, `git_restore`, `git_push`, `git_pull`, `git_stash`, `git_reset`) returning typed JSON instead of raw text.
   - Replaces token-heavy shell parsing for agents.

4. **Project Skill Discovery and Instruction Packs**:
   - Reference: `bridge-dev/src/tools/context.ts` and `bridge-dev/src/lib/instruction-context.ts`.
   - Discovery of repository-local skills in `.claude/skills`, `.agents/skills`, or `.gemini/skills`.
   - Path-scoped rule loader (`load_path_rules`) for `.claude/rules/*.md`.
   - Auto-memory note tool (`remember`) for session persistence.

5. **Extension Management and Proposal Workflows**:
   - Reference: `bridge-dev/src/tools/extensions.ts`.
   - Operator review request tools (`extensions_propose_add`, `skills_propose_add`, `mcp_propose_add`).

6. **Durable Nightshift Loop Orchestration**:
   - Reference: `bridge-dev/src/lib/checkpoint.ts` and `bridge-dev/src/tools/rewind.ts`.
   - Beyond single-step `task_run` and `job_wait`: full unattended loop orchestration.
   - Automatic Git state checkpointing before each major iteration, structured progress logging, stall detection, and verified rollback (`rewind`).

---

## Next independent acceptance — context, live diagnostics, marketplace

Use ~/Projects/veyl, main; see latest STATUS.md and docs/PARITY.md.
Build in a fresh target directory, review prior local UI changes together
with new context and diagnostic tools. Check protected-file alias and
mount boundaries, explicit grants, malformed/bounded inputs, missing
desktop dependencies, fixed argv/environment, loopback-only diagnostic
endpoint and CSRF, browser skills and marketplace workflows. Verify all
external pins, run trusted acceptance without rewriting its oracles;
review archived harness repository binding first. Test actual Nightshift
primitives, but do not certify autonomous overnight execution. On failure,
return a reproducible finding to implementation owner; only promote
the exact independently accepted commit. No version bump or crate publish.

## Current product and UI checkpoint

Use ~/Projects/veyl on main. Development documents live in
docs/development; historical reports in docs/history. MIT license
authorized. See STATUS.md and ../DASHBOARD.md for the local trace and
operator UI changes. Review trace session boundaries and bounded memory
in independent acceptance; keep durable audit metadata-only. The
BridgeDev marketplace, packs, instruction management and remaining tool
parity are separate unfinished features.

## Product packaging checkpoint

The current checkout is ~/Projects/veyl. The package is named veyl,
with native veyl and veyl-monitor install targets; mcp-gateway remains
available for compatibility. The README documents a direct GitHub Cargo
installation. Historical reports are now under docs/history. See STATUS.md
for the package, install and regression receipts. Confirm a public
software license before publishing to crates.io and keep the GitHub
repository private unless the operator requests otherwise. Continue
independent acceptance before promoting the alpha to a stable release.

## Current checkout and terminal refinement (2026-11-24)

Use `~/Projects/veyl` for all new development. See AGENTS.md for archived
lab and historical worktree paths. The current checkout preserves the
development branch and pending changes. The terminal monitor now has
theme-native dim panel borders, a footer separator and an amber active tab.
See STATUS.md for targeted verification and installed binary identity.
The full independent acceptance of v0.2.2-alpha remains pending.

## UI/diagnostics candidate (2026-11-24)
v0.2.2-alpha is locally installed for operator review. The latest
STATUS.md entry records verification and rollback. AGY must independently
review the new terminal handling, admin tab navigation, job metadata
and explicitly granted system_inspect capability before release
promotion. Existing connector URL and BridgeDev remain operational.
The next substantive parity checkpoint is project/system context,
Sway/PipeWire diagnostics, interactive process tools and Nightshift
orchestration. Do not claim the new kernel inventory covers those yet.


## Current production checkpoint (2026-11-24)

v0.2.1-alpha is installed and verified via the existing ChatGPT
connection. See the latest STATUS.md entry for evidence and rollback.
Next implement bounded native structured Linux diagnostics and
project context using the current BridgeDev parity matrix; independently
verify schema, scope, resource limits, and failures before granting new
tools to production clients. Nightshift primitives have passed the
disposable demonstration, but unattended multi-hour model execution
still needs verification. Keep BridgeDev available.

## Release Candidate v0.2.1-alpha Verification Complete (2026-11-24)

Base commit: `364e954701a950dbaced6dec3dc1678388016c5c` (v0.2.0-alpha).
All independent verification, onboarding hardening, and BridgeDev Nightshift parity objectives are complete.

- **Rust Suite:** 52/52 tests passing (`cargo test` clean).
- **Clippy:** Passed with zero warnings (`cargo clippy --all-targets -- -D warnings`).
- **Locked Suites:** All 28 external pins match; `locked_three_modes.py` passed 6/6.
- **Integration Probes:** 15/15 Linux probes passed; 5/5 product probes passed; `tests/systemd_lifecycle.sh` passed 7/7.
- **Browser Pairing:** Resolved disposable profile stall via `--incognito`; `tests/onboarding_browser.py` passed (`FIRST_RUN_BROWSER_PAIRING_PASS`).
- **Descriptor Cleanliness:** Sealed leaked file descriptors in sandbox preflights using `sys_close_range(3, 1024, 0)`.
- **Nightshift Demo:** Validated in `examples/nightshift_demo/demo.py` covering system diagnostics, ephemeral Git worktrees, request idempotency, durable job streaming, and clean process tree cancellation.
- **Release Artifacts:** Packaged in `dist/v0.2.1-alpha/` with verified SHA-256 sums:
  - `veyl-linux-x86_64.bin`: `500680a212b35d72dd9d15f6036e9994a9e25b0cc27cd49bea452adb927e7fc5`
  - `veyl-monitor-linux-x86_64.bin`: `7b9e7e33f0cd442853e67d55e2e7293f84857dfdd89288f7605329c0a61a734f`
  - `veyl-linux-x86_64.tar.gz`: `2f9c579dbfe4407c9046d2ec4b644ee80be534ac934ab17b2f01bd9419e9da59`
- **Safety Invariant:** Production binaries and GitHub remote remain unchanged pending explicit user authorization.


This is a separate greenfield product, **not** the harness project and not
production BridgeDev. See `AGENTS.md` and `SPEC.md` for constraints.

Stage: initial skeleton and independently authored locked tests; no agent code
accepted yet. The initial `src/main.rs` deliberately returns an error.

- Protocol: stdio JSON-RPC 2.0, legacy MCP 2025-11-25 initialize lifecycle.
- Crates: std plus pinned serde_json 1.0.154; no SDK downloaded or installed.
- Locked black-box tests: `/home/onyx/Projects/rust-mcp-gateway-lab/acceptance_m1/locked_stdio_acceptance.py`.
- Trusted harness: `/home/onyx/Projects/rust-mcp-gateway-lab/`.
- Expected terminal state for an accepted attempt: `READY_FOR_USER_REVIEW`.
- Agent is restricted to source files; do not alter manifests, specs or tests.

No commit/merge/deploy of generated code without a manual review. All updates,
verification receipts, constraints and blockers should be appended here.

## Current verified state (2026-11-21)

The original M1 skeleton note above is historical. Milestone 1 is now
committed on `milestone1/manual-stdio` at
`54e1571245e5d19802b2a262ad44a19bbe3eec2d` and passes 17 Rust unit
tests plus 15 externally locked black-box tests. The canonical `main` branch
is intentionally unchanged.

The isolated `milestone2/service-contract` worktree starts from that M1 commit.
`SERVICE_ROADMAP.md` defines permanent per-client YOLO, managed services, and
the revised six-pass roadmap. `SPEC_M2_AUTH.md` defines Pass 1 loopback HTTP.
`M2_SECURITY_STATUS.md` records a new, **not-yet-integrated** Rust policy
module with 10/10 independent policy tests and 15/15 M1 regression tests
passing in the trusted network-disabled verifier. No YOLO mode, privileged
execution, HTTP listener, systemd service, service install, or production
cutover has been activated.

## Pass 1 baseline and acceptance boundary

The existing worktree passed the offline build, 17 Rust unit tests,
8 original stdio cases, 7 edge cases, 10 locked STANDARD policy cases,
formatting and Clippy with warnings denied. The three locked hashes match
their recorded values. The trusted Bubblewrap verifier also established that
loopback bind and connect work in its isolated network namespace.

The next gate is an independently authored and locked HTTP suite and its
expected failing baseline. A diagnostic probe confirmed the proposed HTTP
command exits 2 with the stdio usage message. The HTTP entrypoint,
credentials and permissions are specified in [Pass 1](SPEC_M2_AUTH.md). The prior stdio-auth plan in the M1
worktree remains historical. The Rust policy module and its tests are
preserved, including its denial of client-requested YOLO.

A Linux debug stdio baseline measured startup to initialize response at
0.852 ms median and 0.995 ms p95 (12 launches). Ping round-trip was 0.019 ms
median and 0.028 ms p95 (1,200 requests). Three idle samples were
2,828–2,900 KiB RSS and recorded zero CPU ticks over one second each at
100 ticks/sec. These measurements cover the existing stdio process.

### Dependency review

The upstream `rmcp` 3.11.0 release advertises `2026-07-28` and legacy
`2025-11-25` compatibility. The advisory review included the RustSec
tool-schema cache and DNS rebinding advisories and the upstream legacy
session-table advisory. The candidate version is newer than the listed
fixes for those three issues. Recheck the exact selected graph and transport
configuration before adopting it.
[Release and version support](https://github.com/modelcontextprotocol/rust-sdk/blob/rmcp-v3.11.0/README.md) ·
[Tool-schema advisory](https://rustsec.org/advisories/RUSTSEC-2026-0461) ·
[DNS rebinding advisory](https://rustsec.org/advisories/RUSTSEC-2026-0189) ·
[Session-table advisory](https://github.com/modelcontextprotocol/rust-sdk/security/advisories/GHSA-9pj6-vhgr-3mwh)

A disposable Linux `cargo tree --edges normal` comparison found 21 packages
for Hyper 1.12.0 HTTP/1 with Tokio 1.54.1 and minimal adapters, 39 for Axum
0.8.9 HTTP/1 with JSON, and 88 for `rmcp` 3.11.0 Streamable HTTP with Axum.
All included the existing serde_json pin. These counts exclude the scratch
application itself and cover the transport candidates before application
credential storage and policy dependencies. The Hyper graph also resolved
offline from the existing cache, while the exact Axum and rmcp graphs needed
a disposable online cache. The product manifest and lockfile remain at
their Milestone 1 pins. An exact-version OSV query over 89 distinct packages
returned one informational finding in the rmcp candidate. Its transitive
`chrono` 0.4.45 is marked unmaintained. Review that dependency before
adopting rmcp. The final application graph requires a fresh advisory check.
[RustSec chrono advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543)

### Loopback transport probes

These disposable release-mode probes used Rust 1.100.0 and a single-thread
Tokio runtime. Each row covers eight launches and 800 sequential POST pings
over reused connections in the trusted network-disabled sandbox. Startup was
measured from spawn to reporting the bound port. The Hyper and Axum probes
parsed JSON and returned the matching ID. The rmcp probe used its actual
Streamable HTTP handler with legacy stateless mode and JSON responses.
Authentication, authorization, file I/O and adversarial load remain outside
these transport-only measurements.

| Candidate | Startup median / p95 (ms) | Ping median / p95 (ms) | Idle RSS (KiB) |
| --- | ---: | ---: | ---: |
| Hyper HTTP/1 | 0.760 / 0.823 | 0.050 / 0.142 | 2,992 |
| Axum HTTP/1 | 0.835 / 1.248 | 0.047 / 0.131 | 3,284–3,288 |
| rmcp with Axum | 0.802 / 2.409 | 0.055 / 0.121 | 5,660–5,704 |

Each candidate recorded zero CPU ticks in two one-second idle samples
at 100 ticks/sec. The low sample count and different protocol work limit the
comparison. Repeat measurements on the selected authenticated gateway
before claiming Pass 1 performance.

## Pass 1 authenticated HTTP — 2026-11-21

`PASS1_HTTP_REVIEW.md` records the completed **foreground loopback** Rust
implementation, pinned dependency versions, external SHA-256 test receipts,
and remaining protocol/security limitations. The earlier "no HTTP test" note
above is now historical. All five trusted acceptance suites passed **43/43**;
the existing Rust unit suite passed **17/17**, and the harness passed 34/34
unit/regression checks. The supplemental HTTP suite caught two GET
authentication/Origin validation defects before the targeted fix.

No merge, push, production service, remote listener, root execution, YOLO
mode or Funnel modification was performed. Pass 1 awaits code review; new
locked tests must precede Pass 2 tools and jobs.

## Pass 2 scoped write and patch — review state

On `milestone2/tools-jobs` at `432507e`, recovered the audit API from
`f93923f` and replaced its pathname-based open with checked Linux directory
and file handles. HTTP now offers `write_file` and `apply_patch` only for
clients with explicit grants. The existing stdio and HTTP `read_file`
behavior retains its regression coverage. The locked write/patch contract
uses `apply_patch` and a 65,536-byte limit.

A mutation grant requires an available private audit log at startup. At
runtime a failed or changed audit binding stops further mutations. Durable
intent precedes staging. The tool records a synced outcome after publication
or rejection and returns an uncertain result if publication or its audit
outcome cannot be verified. Audit records contain only principal, tool,
phase, and time.

The writer rejects symlinks and mount crossings beneath the configured root.
Parents are opened with `openat2` and checked against their pinned handles.
Writes use a private same-directory staging file, fsync, atomic rename, and
directory fsync. New files are 0600. Replacements preserve owner, group, and
ordinary permission bits. Existing extended ACLs and special mode bits cause
rejection. A per-directory advisory lock serializes cooperating mutations.
A patch checks the original digest, requires one exact match, and rechecks
the file identity and metadata before publication.

Trusted Bubblewrap verification passed the following locked suites with
their recorded SHA-256 values before and after execution.

| Suite | Result | SHA-256 |
| --- | ---: | --- |
| `acceptance_m1/locked_stdio_acceptance.py` | 8/8 | `0b9a680e155b156f65cbbb766dc7e9444bf494aeb45bfb4c43c596a55cdadc9f` |
| `acceptance_m1_edge/locked_stdio_edge_acceptance.py` | 7/7 | `5379e25caf867bd6db739a36fc21bc5c80ac4607b77ed7ebdd488d5122f76dde` |
| `acceptance_m2_policy/locked_standard_policy.rs` | 10/10 | `76edbb613950fc66a0fbe9c68bed7d66a19c30a48f2af3d8de4cf1d9378f262b` |
| `acceptance_m2_http/locked_http_acceptance.py` | 12/12 | `3d5f29e088275ab05ec3f8695e036a7cc5a78dde34a54049a09fb025cc07bcbd` |
| `acceptance_m2_http_edge/locked_http_security_edge.py` | 6/6 | `f6331f44e1b4f08f75f841a04f40430014d0e30494b8b60bcf15f5e7c72a8fbd` |
| `acceptance_pass2_audit/locked_audit_contract.rs` | 6/6 | `88f268f3cb60c684c037381a4a729a5b995944db15bf252a43b81fe90f8801c2` |
| `acceptance_pass2_files/locked_file_mutation.py` | 9/9 | `8b26c330e203b5417357dd72ee90badfb8dceb4c13c90ef70c24550a9ce6ca2e` |

A separate independently locked fail-closed HTTP audit suite was unavailable.
Project-local tests cover audit-directory replacement during a live session,
injected intent and outcome failures, atomic replacement, stale snapshots,
concurrent patches, grants, and encoded-byte limits. This receipt supports
review and leaves the independent integration gate open.

The Linux normal graph grew from 32 to 35 packages including the gateway.
The only new direct dependency is `rustix` 1.1.6. An exact-version OSV
query returned no matches for the 48 registry entries in the lockfile.
`cargo-audit` and `cargo-deny` were unavailable. A five-launch debug HTTP
sample with mutation grants had idle RSS of 4,200–4,308 KiB, median
4,236 KiB, in the isolated network namespace.

The tool roots and audit configuration require operator-controlled
directories. The mutation protocol serializes participating writers.
An unrelated local writer can still change a target between its last check
and rename. Host-side changes to the directory tree can also invalidate a
pinned path. The append-only log lacks a tamper-evident chain or crash
reconciliation. Durable filesystem calls run synchronously on the local
HTTP runtime.

## Independent HTTP audit-failure gate — 2026-11-22

The earlier statement that an independent HTTP fail-closed suite was
unavailable is now historical. An external, independently authored suite is:
`/home/onyx/Projects/rust-mcp-gateway-lab/acceptance_pass2_failclosed/locked_http_audit_failclosed.py`.
It is mode `0444` in a mode `0555` directory, SHA-256
`de520c15c57cb7a76326a0d4497c85cbe448445f8eece85d70bfe879781b3c20`.

The trusted network-disabled verifier ran **8/8** new end-to-end cases:
synced intent/outcome order without content/secret logging, audit-file removal,
insecure permissions, audit-file symlink swap, audit-directory replacement,
directory-permission widening, audit inode substitution, and rejected patch
preserving bytes and generating intent/failure records. The hash matched
before and after execution. The original five MCP suites (43/43), independent
audit suite (6/6), and scoped write/patch suite (9/9) also passed unchanged:
**66/66 total independent acceptance cases** passed in this session.
Offline Cargo build/tests, formatting, Clippy with denied warnings and Git
whitespace checks passed. All Rust changes remain uncommitted.

This new suite was explicitly supplied as an external locked test; it is **not
automatically mandatory** in `harness/acceptance.py`, which was left unchanged.
Its coverage does not imply mid-operation storage fault, power-loss,
noncooperating local writer, or crash-reconciliation guarantees. Jobs and
process execution remain out of scope and unavailable.

## Pass 2 committed review and verified mandatory gates

The Linux scoped `write_file` / `apply_patch` increment was committed to
`milestone2/tools-jobs` as
`46e4f94155aab1cfc2c5cac1fd3a59928a270904`.
A separate clean clone of that commit passed all **68/68 external locked
cases**, 25 Rust tests, offline build, formatting and Clippy. All test hashes
were unchanged and the clean clone was removed after verification. The
trusted harness now automatically requires nine suites for this commit and
descendants; only the original five suites apply to historical M1/Pass 1
branches. The previous statement that the audit failure suite was not
mandatory is historical. Harness tests: **35/35** regression and **6/6**
hardening.

Mutation faults bypassing audit intent and combined containment safeguards
were independently detected. SIGKILL before the same-directory rename left
the original file intact and one orphaned stage; ordinary post-staging
failure left no stage. Source, test and limitations are in
`PASS2_WRITE_PATCH_REVIEW.md`.

Direct RustSec `cargo-audit 0.23.0` on the committed lockfile passed with
exit **0** (49 packages, zero vulnerabilities or warnings). The tool was
installed only under the lab's `tools/cargo-audit/` directory; the JSON
receipt is `~/Projects/rust-mcp-gateway-lab/review_reports/pass2_cargo_audit_20261122.json`.
The next increment is separate supervised jobs, beginning with locked tests,
not a production service or YOLO.

## Phase A attempt 1 on `milestone2/jobs-supervisor`

Implemented grant-scoped durable job start, cancel, status, logs, list and
short synchronous execution in the isolated worktree. The runner is a
one-job process in the same binary. It uses an atomic signed receipt, a
private per-job lease, bounded stream logs and verified process-group
cleanup. The gateway can restart while the runner continues. An unfinished
job whose runner is lost receives an uncertain outcome with no replay.
The verified cgroup path uses transient user scopes. The unscoped path
reports CPU and memory ceilings as unavailable.

An offline build, formatting, Clippy, Git whitespace checks and both new
Rust unit tests passed. Local loopback lifecycle, process-tree, output,
audit and ownership probes passed in scoped and unscoped modes.
Project-local RustSec found zero vulnerabilities or warnings. The 11
locked suite hashes were unchanged. The trusted verifier stopped at its
Bubblewrap bind setup, before the 78 external cases could run. Five
existing mutation tests failed here and on the unchanged baseline.
See [the Phase A gate](PASS2_JOBS_GATE.md) for evidence, RSS and remaining
checks. The change remains on this worktree for review.

## Phase A trusted operator verification (supersedes restricted-job results)

After Codex attempt 1 completed, the trusted operator ran the unchanged
68-case Pass 2 acceptance baseline plus the nine-case durable-jobs suite and
one-case output-cap suite in an actual **network-disabled Bubblewrap
environment**. Results: inherited **68/68**, jobs **8/9**, output **1/1**:
**77/78 overall**. This is **not accepted**. All 11 pinned file hashes
matched before and after. Host-side offline build, Clippy, format and
`cargo test` passed (23 unit and 4 mutation integration tests), as did
`git diff --check`. The earlier verifier and mutation test failures inside
Codex were caused by the transient job's NoNewPrivileges environment.

Remaining locked failure: case 08 of
`acceptance_pass2_jobs/locked_durable_jobs.py` (lines 254–260) incorrectly
fails when the canceled grandchild PID has **already disappeared**; its
`while Path(...).exists() ... else: fail` condition treats correct reaping
as failure unless the process remains a zombie. The operator reproduced
this under Bubblewrap with a diagnostic-only callback and saw `GONE`
for the child PID exactly when the locked method raised the failure.
The code must **not** intentionally retain zombies to satisfy that test.
Request independent oracle correction and SHA-256 re-locking; no acceptance
runner or locked test was changed.

Source corrections, outside the Codex attempt, provide a safe 4096-byte
per-stream output default, expected `completed`/`canceled` API states,
conservative `uncertain` reporting for a preexisting live detached runner,
and `lost` for proven vanished runner+child without final receipt. Audit
records now include ID, principal, argv hash, cwd, limits, state and output
byte counts while excluding tokens/argv/output. A real signed-credential
fixture verified those fields and secret absence.

Actual `cargo-audit 0.23.0 --no-fetch --deny warnings`: exit 0, no
vulnerabilities or warnings among 49 lockfile dependencies. One new direct
crate (`serde =1.0.229`, default features off) and one added feature on
the existing `rustix` crate; no production packages or services installed.
The full receipt, one-agent-call model usage, resource measurements and
remaining limitations are in `PASS2_JOBS_GATE.md`. Keep this branch
**uncommitted** until all immutable acceptance gates pass. Part B is skipped
because the independent audit-chain test and recorded hash do not exist.


## Milestone 3 — Independent Acceptance Gate

**Date:** 2026-11-22
**Role:** AGY (Independent Security and Acceptance-Test Engineer)
**Status:** **BLOCKED — DO NOT START CODEX** (Prerequisite Gate 0: Milestone 2 implementation uncommitted)

### Repository state
- **Current branch:** `milestone2/jobs-supervisor`
- **Current worktree:** `/home/onyx/Projects/rust-mcp-gateway-lab/worktrees/m2-jobs-supervisor`
- **Base commit:** `ec2d4e75b01e73e35e8ffdea748581a88b19c1f5` (on top of `46e4f94155aab1cfc2c5cac1fd3a59928a270904`)
- **Working tree state:** **DIRTY / UNCOMMITTED**
  - Modified tracked files: `Cargo.lock`, `Cargo.toml`, `HANDOFF.md`, `SPEC.md`, `src/file_access.rs`, `src/http/admission.rs`, `src/http/mod.rs`, `src/main.rs`, `src/protocol.rs`, `src/security/audit.rs`, `src/security/linux_fs.rs`, `src/security/policy.rs`, `src/tools/mutation.rs`, `src/tools/registry.rs`
  - Untracked files: `src/jobs/` (all 11 modules: `api.rs`, `config.rs`, `launch.rs`, `logs.rs`, `mod.rs`, `process.rs`, `receipt.rs`, `recovery.rs`, `resources.rs`, `runner.rs`, `store.rs`), `PASS2_JOBS_GATE.md`, `PHASE_A_EXECUTION_BRIEF.md`
- **Prerequisite Gate 0 Blocker:** The Milestone 2 jobs supervisor implementation must be committed by the operator before branching `milestone3/yolo-service`. AGY owns tests only and must not create Rust implementation commits.

### Jobs gate (Milestone 2 Verification)
- **Corrected case 08 result:** **PASS** (3.56s). All 9 jobs cases pass.
- **Root cause of false negative:** In `acceptance_pass2_jobs/locked_durable_jobs.py`, lines 254–260 originally used `while Path(f"/proc/{pid}").exists() and time.monotonic() < deadline: ... else: self.fail("child process survived...")`. In Python, a `while...else` construct executes `else:` when the loop condition evaluates to False without a `break`. Because the gateway runner implements subreaper cleanup (`clean_adopted_children`) and successfully reaped the canceled grandchild process, `/proc/{pid}` disappeared immediately, causing the loop condition to evaluate to False and triggering `self.fail`.
- **Exact test correction:**
  1. Establishes that the grandchild actually exists, is running `/usr/bin/sleep 20`, and records its `start_ticks` and `pgid` before issuing cancellation.
  2. Bounded wait checks termination: passes when `/proc/{pid}` disappears, when `start_ticks` changes (PID reuse), or when state is `Z` (zombie). Fails only if the original process survives.
  3. Verifies process group termination via `os.killpg(pgid, 0)` raising `ProcessLookupError`.
  4. Also verifies child process tree termination on timeout.
- **Proof of mutation failure (Mutation 1):** Tested in an isolated disposable copy where process-group termination was omitted (`process::kill_process` instead of `process::kill_process_group` and disabled `clean_adopted_children`). The corrected test failed as expected with `AssertionError: child process survived canceled owned job`.
- **Jobs suite case count:** 9 cases.
- **Previous SHA-256:** `6f9cd819a1fc6d8f7907beea51fa27cb80a16658a8db20195909d2981e7da338`
- **Corrected SHA-256:** `ec71c4966f2639e34c6bbe7357d78a4b7adca8f38f84dd08ce43ae59dc04ee55`
- **Output-limits suite:** 1 case PASS (`acceptance_pass2_jobs_limits/locked_output_caps.py`, SHA-256 `597bb1e3c5b936941dfee5d1b31271b9607e52c1f29594d561feca1abbe1be70`).
- **Milestone 2 total:** **78/78 cases passing** (68 inherited + 9 jobs + 1 output limits).

### Audit-chain suite (Milestone 3 New)
- **Full path:** `/home/onyx/Projects/rust-mcp-gateway-lab/acceptance_pass3_auditchain/locked_audit_chain.py`
- **Actual case count:** 13 cases (`test_01` to `test_13`).
- **SHA-256:** `31cf5bf0bbd9945a791177fca04a074169d2456416e19c237de4c5692e4ee2ef`
- **Red-baseline result on M2 codebase:** **1 PASS / 12 FAIL** (Expected red baseline).
  - Passing: `test_13_sensitive_data_exclusion` (existing M2 audit excludes secrets).
  - Failing: `test_01`–`test_12` (missing `prev_hash` cryptographic link, missing `audit verify` CLI, missing torn-tail recovery, missing multi-segment rotation, missing audit size cap enforcement, missing `.mcp-stage-*` cleanup).
- **Known test limitations:** Tests verify contract through CLI `mcp-gateway audit verify [--config <path> | --log <path>]` and handle-relative file structures.

### YOLO/CLI suite (Milestone 3 New)
- **Full path:** `/home/onyx/Projects/rust-mcp-gateway-lab/acceptance_pass3_yolo/locked_yolo_service.py`
- **Actual case count:** 11 cases (`test_01` to `test_11`).
- **SHA-256:** `0db6754f9f74b1e9767b8acf98310609441a08df9a005b72ef4cfb8dbd3a21eb`
- **Red-baseline result on M2 codebase:** **3 PASS / 8 FAIL** (Expected red baseline).
  - Passing: `test_02_local_cli_operator_ownership_and_mcp_denial` (MCP tools and spoofed headers denied), `test_08_secret_redaction_in_operator_cli` (secrets not printed), `test_10_os_security_boundaries_service_user_permissions` (mode 0000 access denied by OS).
  - Failing: `test_01`, `test_03`, `test_04`, `test_05`, `test_06`, `test_07`, `test_09`, `test_11` (missing `yolo enable/disable/status` CLI, root bypass denied by STANDARD policy, missing immediate dynamic reload, missing `yolo: true` audit flag, missing config/audit directory containment check, missing gateway-launched job kernel isolation).
- **Kernel isolation coverage:** `test_11_gateway_launched_job_kernel_isolation` verifies positive workspace IO, `/proc` namespace isolation, and negative blocking of config, operator secret key, audit log, symlink traversal, and host process descriptors. Test oracle validated via disposable reference fixtures and unconfined mutation failure.

### Dashboard suite (Milestone 3 New)
- **Full path:** `/home/onyx/Projects/rust-mcp-gateway-lab/acceptance_pass3_dashboard/locked_dashboard_acceptance.py`
- **Actual case count:** 15 cases (`test_01` to `test_15`).
- **SHA-256:** `5148a3814e7030fabb4ce6794151c1cfcad27fd1dd4d423744f98346341f8cab`
- **Red-baseline result on M2 codebase:** **0 PASS / 15 FAIL** (Expected red baseline).
  - Failing: `test_01`–`test_15` (missing `dashboard pair` CLI, missing `/dashboard` web interface, missing pairing redemption, missing session management, missing CSRF enforcement, missing browser smoke test).
- **Browser smoke coverage:** `test_15_real_browser_dashboard_smoke_test` launches headless Brave (`/home/onyx/.local/bin/brave`), connects via stdlib Chrome DevTools Protocol (CDP) WebSocket, navigates to pairing URL, verifies DOM rendering, queries UI elements, captures PNG screenshot evidence, and verifies `HttpOnly` / `SameSite` session cookie scoping.

### Service/Network suite (Milestone 3 New)
- **Full path:** `/home/onyx/Projects/rust-mcp-gateway-lab/acceptance_pass3_service_network/locked_service_network.py`
- **Actual case count:** 12 cases (`test_01` to `test_12`).
- **SHA-256:** `bb23f8929709b967de5f4c67498c01ac3acce26b29bf289c56dd88b2a6036f49`
- **Red-baseline result on M2 codebase:** **5 PASS / 7 FAIL** (Expected red baseline).
  - Passing: `test_02_loopback_binding_and_remote_denial`, `test_03_tls_support_on_configured_endpoints`, `test_04_session_timeout_and_activity_tracking`, `test_08_dns_rebinding_host_header_validation`, `test_11_no_privilege_escalation_or_extra_daemons`.
  - Failing: `test_01`, `test_05`, `test_06`, `test_07`, `test_09`, `test_10`, `test_12` (missing systemd user unit generation, service management CLI `service install/start/stop/status`, and unmanaged lingering daemon checks).

### Harness integration
- **Trusted manifest location:** `/home/onyx/Projects/rust-mcp-gateway-lab/harness/acceptance.py`
- **Branch registration:** Target branch `milestone3/yolo-service` and descendant branches registered to require all 15 suites (129 total cases).
- **Protected test locations:** Mode `0444` files in mode `0555` directories outside agent writable worktrees:
  - `acceptance_m1/` (8 cases)
  - `acceptance_m1_edge/` (7 cases)
  - `acceptance_m2_policy/` (10 cases)
  - `acceptance_m2_http/` (12 cases)
  - `acceptance_m2_http_edge/` (6 cases)
  - `acceptance_pass2_audit/` (6 cases)
  - `acceptance_pass2_files/` (9 cases)
  - `acceptance_pass2_failclosed/` (8 cases)
  - `acceptance_pass2_containment/` (2 cases)
  - `acceptance_pass2_jobs/` (9 cases, corrected)
  - `acceptance_pass2_jobs_limits/` (1 case)
  - `acceptance_pass3_auditchain/` (13 cases, new)
  - `acceptance_pass3_yolo/` (11 cases, new)
  - `acceptance_pass3_dashboard/` (15 cases, new)
  - `acceptance_pass3_service_network/` (12 cases, new)
- **Hash verification:** All 15 suite hashes verified matching manifest.
- **Codex write protection:** Codex sandbox runs with `--clearenv` and unprivileged Bubblewrap; lab acceptance test directories are mounted strictly read-only and cannot be altered or substituted by the coding agent.

### Codex implementation gate
Codex may begin Phase 3 now that all prerequisite gates are met:
1. **[PASSED]** Milestone 2 jobs implementation committed by human operator (`76cafa0a5c0a8efc894366cd6ccf89ca4de74d3a` on `milestone2/jobs-supervisor`).
2. **[PASSED]** Milestone 2 baseline passes 78/78 cases across 11 suites.
3. **[PASSED]** Corrected jobs suite passes (9/9).
4. **[PASSED]** Output-limit suite passes (1/1).
5. **[PASSED]** Audit-chain suite exists, is locked (`31cf5bf0...`), and red baseline recorded (1 pass, 12 fail).
6. **[PASSED]** YOLO/CLI suite exists, is locked (`0db6754f...`), and red baseline recorded (3 pass, 8 fail).
7. **[PASSED]** Dashboard suite exists, is locked (`5148a381...`), and red baseline recorded (0 pass, 15 fail).
8. **[PASSED]** Service/Network suite exists, is locked (`bb23f892...`), and red baseline recorded (5 pass, 7 fail).
9. **[PASSED]** All 15 suite hashes registered in `harness/acceptance.py`.
10. **[PASSED]** Test oracle validation verified via `scripts/verify_yolo_job_isolation_oracle.py`.
11. **[PASSED]** Harness regression (37/37) and hardening verification (6/6) pass.
12. **[PASSED]** Phase 3 worktree `worktrees/m3-yolo-service` is clean and ready.

**Phase 3 Implementation Gate Verdict:** **READY FOR CODEX PHASE 3**

## Milestone 2 jobs baseline verification

The preceding uncommitted-state note describes AGY's earlier review. Under
explicit operator authorization, Codex reviewed the jobs implementation and
ran the trusted network-isolated harness on `milestone2/jobs-supervisor`.
All 78 locked cases passed (68 inherited, nine corrected jobs, one output
cap). All 13 existing suite hashes matched before and after the run. The
audit-chain and YOLO suites were checked for hash integrity only during
this run. Their implementation remains gated.

Formatting, offline locked build, Clippy with warnings denied, Cargo tests
(23 unit and four integration), and Git whitespace checks passed.
Project-local `cargo-audit --no-fetch --deny warnings` exited zero for the
49 lockfile dependencies. [The earlier Phase A execution brief](PHASE_A_EXECUTION_BRIEF.md)
records the original task and its historical limits.

The jobs profile is restricted to operator-configured executables and
arguments and runs under the gateway UID. It does not provide a separate
sandbox or authorize arbitrary YOLO execution. AGY independently owns all
locked tests, including the dashboard and service/network gates required
before Phase 3 implementation.

## Beta 1 Gate 1 working state before the corrected oracle

Branch `milestone3/yolo-service` remains at base
`76cafa0a5c0a8efc894366cd6ccf89ca4de74d3a` with uncommitted Gate 1
source. The inherited 78 cases passed before and after the changes. The
working tree contains the independently prepared readiness notes above.

### Audit and interrupted writes

The Linux ledger uses canonical JSONL, SHA-256 links, a stable interprocess
lock, and a checkpoint published by syncing a temporary file, renaming it,
and syncing the directory. The checkpoint identifies the active segment and
last committed record. Startup verifies earlier committed records before
recovering an incomplete final append. Rotation preserves links across
segments. A deleted or replaced active ledger, a complete malformed record,
and missing committed history fail closed. A privileged operator with
control over the whole directory can still rewrite the history.

Set `max_audit_file_bytes` for the segment limit and
`max_audit_dir_bytes` for the total retained record bytes. The defaults are
4 MiB and 32 MiB respectively. Rotation retains history and cannot relieve
the total cap by deleting it. The active log, rotated segments and private
checkpoint belong in the same backup. Preserve legacy unchained logs
separately and initialize a new log explicitly. A nonempty legacy log
without a valid checkpoint is refused without altering its records.

`mcp-gateway audit verify|status|inspect|rotate --config /absolute/clients.json`
and `--log /absolute/events.jsonl` operate on the same ledger. Read-only
verification reports the first broken sequence where it can identify one.
Inspection returns bounded, local JSON. Explicit rotation can also be
performed while a cooperating gateway is running.

Mutation staging requires Linux `O_TMPFILE`, file birth time, and linking a
pinned anonymous inode through procfs. The visible staging name is created
only after the sync of its exact intent. Startup cleanup validates the
principal, authorized root, parent directory identity, and staged inode
identity and metadata. It takes the same parent lock used by a live writer
and commits an intent and outcome around a confirmed removal. Read and job
behavior otherwise retains the Milestone 2 security profile.

### Verification and blocker

- `cargo fmt --all --check`, offline locked Clippy with denied warnings,
  build, and Cargo tests passed (24 unit, four integration).
- The trusted verifier ran all 15 suites with matching hashes before and
  after. It returned 98/129. Gate 1 passed 12/13 audit cases, and later
  unimplemented gates reported their expected baseline failures.
- The actual HTTP binary started against a stage created by a process that
  exited after committing its intent and linking the file. Startup preserved
  a foreign lookalike, removed the proven stage, and produced a valid
  three-record chain. A separate test verified that a locked parent is
  preserved while its writer is active.
- Locked audit case 12 requires cleanup after writing an unverifiable
  genesis record with a fabricated hash and an unconfigured principal. AGY
  independently confirmed the contradiction with fail-closed startup.
  The gateway refuses that history and preserves the files. Only AGY can
  repair and re-lock the fixture with explicit authorization. Keep its
  cleanup and preservation assertions.

Local receipts are under `target/beta-receipts/`. The locked suite files,
runner, and trusted manifest were preserved. Gate 1 is uncommitted, and
Gates 2 through 8 remain pending.

## Beta 1 Gate 1 accepted

The corrected audit suite passed 13/13 with SHA-256
`8172a3cfef07b4b71099f48807fbb1b69325eee5d8d9afc7e723b0e90940d258`.
Case 12a observed a genuine staged write with a synced intent before
SIGKILL, then verified that restart removed it and recorded the cleanup.
Case 12b preserved unprovenanced staging names and foreign lookalikes. All
78 inherited cases passed using the normal build. All 15 locked suite hashes
matched the trusted manifest before and after the runs.

The opt-in Cargo feature `test-hooks` compiles the pre-rename pause at the
durability boundary before final validation and publication. In that build,
`MCP_TEST_AUDIT_PRE_RENAME_HOOK` specifies a fresh marker path. The hook
syncs `ready` and waits up to 30 seconds. The pinned audit suite uses the
test-only switch `MCP_TEST_PRE_RENAME_PAUSE=1` and observes the linked stage
directly. The test build releases the HTTP session lock and dispatches its
tool work on a blocking worker. A separate authenticated HTTP probe observed
the marker before SIGKILL and completed an unrelated read during the pause.
An expiry probe verified the diagnostic and successful audited publication.

The default release artifact is `target/release/mcp-gateway`. Its
`strings` scan for both controls and the expiry diagnostic returned no
matches. A real audited HTTP write completed with both variables set without
creating a marker. The test artifact was built separately at
`/tmp/mcp-gateway-test-hooks-target/debug/mcp-gateway`. Formatting, default
and feature-enabled Clippy with warnings denied, offline locked debug and
release builds, 24 unit tests, four integration tests, whitespace checks,
and project-local RustSec audit all passed. Local receipts are under
`target/gate1-close/`.

### Whole-ledger rewrite risk

A YOLO process running as the audit owner could delete or replace both the
ledger and its local checkpoint and then reconstruct a consistent chain.
Mode `0400` under that same Unix owner offers no independent trust anchor.
The owner can change permissions and can replace the file through a writable
parent directory.

1. Export signed or independently verifiable audit heads to another device or
   remote destination outside the gateway UID's control. Verification
   against retained heads covers history through the latest exported head.
2. Place ledger custody and append authorization under a separate UID that
   owns the audit sink.
3. Accept the limitation temporarily for Beta 1 and disclose that a process
   with the audit owner's authority can rewrite the whole history.

The external checkpoint is the lowest-overhead option because it can run
on demand without adding a resident process. Gate 1 leaves this threat
unresolved.

## Beta 1 Gate 2 authorization and execution

Gate 2 extends the existing private client JSON with `policy_version: 1`
and per-client `mode`. Omitted mode means Standard. `disabled` rejects the
client's bearer requests, including requests on existing MCP sessions.
`yolo` requires a policy revision that matches the client's latest
successful mode transition in the audit chain. The local CLI owns these
transitions. A YOLO setting has no TTL. Credential expiry and tool grants
continue to apply in every mode.

```sh
mcp-gateway yolo status --client codex --config /absolute/operator/clients.json
mcp-gateway yolo enable --client codex --config /absolute/operator/clients.json
mcp-gateway yolo disable --client codex --config /absolute/operator/clients.json
```

The Linux config owner and a non-group-writable operator directory define
the local administration boundary. The HTTP transport has no operator
tool or route. The CLI and HTTP admission coordinate through an advisory
file lock. The CLI syncs the audit intent, publishes and syncs a pending
marker, atomically replaces and syncs the config, records the successful
outcome, and removes and syncs the marker. Admission reads the private
file under a shared lock and rechecks the bearer and current policy at
tool dispatch. Identical bytes in a replaced or edited file are
revalidated against audit. Changes to audit or job-store settings require
a restart.

An interrupted transition quarantines the configuration. Restore a
healthy audit ledger first if it is unavailable. Then run `yolo disable`
for the affected client to publish a safe policy and record the recovery.
Restoring an old YOLO configuration over a later recorded revocation is
rejected. A verified owner-read-only active audit segment permits
degraded startup. Mutation, job execution and YOLO operations remain
denied until the operator restores a writable ledger and restarts.

Use per-client `yolo_roots` to authorize existing canonical directories
outside the primary root. Only the selected client's granted tools can
access them, and explicit extra roots can be included in that client's
isolated jobs. An empty array opts out of extra roots. For an existing
file-only config with no `yolo_roots`, explicit CLI enablement can approve
a snapshot of eligible owner-only sibling directories in the private
operator workspace collection. The collection must be mode `0700` and
contain the client's primary root as a direct child. The snapshot
excludes hidden directories, other client roots, and known gateway state.
Those implicit shares are file-tool only. No future sibling is picked up
automatically. Prefer explicit roots for real deployments.

Linux HTTP file tools use pinned root handles and kernel path resolution.
Configuration, audit and job-store paths are kept outside approved
scopes. On legacy read-only configurations that keep credentials in the
client root, the file path and policy companions are excluded explicitly.
File tools run in the trusted gateway process and enforce path policy
through Linux file descriptors. Job execution has a separate kernel
boundary.

Managed execution uses Bubblewrap for both detached jobs and
`run_command`. On Linux x86_64 it creates user, mount, PID, IPC, UTS and
network namespaces. It drops capabilities, disables nested user
namespaces, clears the environment, mounts fixed system binaries and
libraries read-only, and exposes the selected workspace directories
through pinned handles. Seccomp denies socket creation, file-handle opens,
and io_uring setup. The runner rejects unexpected inheritable descriptors
before job publication and again at runner entry. Commands use a fixed
operator profile. Profiles can call a system interpreter with an
approved workspace script. Job roots containing nested mounts and
unavailable kernel prerequisites fail closed.

Unversioned Milestone 2 configurations retain the legacy, operator-trusted
fixed host profiles. They carry the gateway user's OS authority. Treat
their executables, arguments and inputs as trusted. The first managed
transition refuses while a legacy job is active or has an uncertain
outcome. After migration, both Standard and YOLO jobs remain confined
even after the last YOLO client is downgraded. The local actor controlling
the operator UID and files remains trusted.

Revocation applies at the next tool admission. A job already admitted can
finish inside its original immutable sandbox or be canceled through the
owner's granted job tool. Restart reconciles the signed receipt without
replaying the command. An active detached runner may be reported as
uncertain while it finishes. Cancellation becomes terminal only after
cleanup is reconciled.

YOLO intents and outcomes use the Gate 1 ledger. Protected job logs stay
in the job store. The local hash chain still cannot independently prove
history against someone with the audit owner's authority. Anchoring a
signed or verifiable audit head off the device remains the lowest
overhead option.

### Gate 2 verification

The trusted verifier passed 102/102 cases across 13 suites. The 78
inherited cases and the 11 YOLO cases used the normal build. The audit
suite used a separate `test-hooks` build and passed all 13 cases.
The trusted combined command has a quoting defect for the audit Python
path. For audit, the unchanged trusted extra-test entry point ran the
same pinned file read-only with the isolated hook-enabled binary.
All 15 registered suite pins matched before and after verification.
Dashboard and service/network were hash-checked only.

| Suite | Passed | SHA-256 |
| --- | ---: | --- |
| Stdio | 8 | `0b9a680e155b156f65cbbb766dc7e9444bf494aeb45bfb4c43c596a55cdadc9f` |
| Stdio edge | 7 | `5379e25caf867bd6db739a36fc21bc5c80ac4607b77ed7ebdd488d5122f76dde` |
| Standard policy | 10 | `76edbb613950fc66a0fbe9c68bed7d66a19c30a48f2af3d8de4cf1d9378f262b` |
| HTTP | 12 | `3d5f29e088275ab05ec3f8695e036a7cc5a78dde34a54049a09fb025cc07bcbd` |
| HTTP edge | 6 | `f6331f44e1b4f08f75f841a04f40430014d0e30494b8b60bcf15f5e7c72a8fbd` |
| Audit contract | 6 | `88f268f3cb60c684c037381a4a729a5b995944db15bf252a43b81fe90f8801c2` |
| File mutation | 9 | `8b26c330e203b5417357dd72ee90badfb8dceb4c13c90ef70c24550a9ce6ca2e` |
| Audit fail-closed | 8 | `de520c15c57cb7a76326a0d4497c85cbe448445f8eece85d70bfe879781b3c20` |
| Parent symlink | 2 | `ac5683be0d218381af585332d1a7a62e607deff17ca9d6e1f760f09b647736ba` |
| Durable jobs | 9 | `ec71c4966f2639e34c6bbe7357d78a4b7adca8f38f84dd08ce43ae59dc04ee55` |
| Output caps | 1 | `597bb1e3c5b936941dfee5d1b31271b9607e52c1f29594d561feca1abbe1be70` |
| Audit chain | 13 | `8172a3cfef07b4b71099f48807fbb1b69325eee5d8d9afc7e723b0e90940d258` |
| YOLO and CLI | 11 | `29140f94276ac9999958c2ce70decb059f6a9d16f3479fa2b3fbea5731edee19` |

All 13 suite invocations exited zero. Case 11 ran an authenticated gateway
job through the normal supervisor and checked the isolated namespace,
workspace I/O, protected paths and terminal receipt. Supplemental probes
used both the detached and synchronous execution paths. They also checked
inheritable descriptors, host process paths, symlinks, operator CLI access,
child environment and off-root workspace mounts. A detached grandchild
with a new session was verified alive before cancellation and timeout.
The timeout case included a gateway SIGKILL and restart. A separate
SIGKILL targeted the interval after policy config replacement and before
the audit outcome. The next startup refused the ambiguous policy and
the local disable command recovered it. Restoring a revoked policy
revision was denied both in the active session and on restart.

Formatting, default and hook-enabled Clippy, offline locked debug and
release builds, 24 unit and four integration tests, and whitespace checks
passed. A clean local clone with the reviewed source diff built offline in
debug and release. The dependency manifests and dependency graph were
unchanged. RustSec audited 49 locked dependencies using 1,555 advisory
records and exited zero with warnings denied. The normal release excluded
both Gate 1 crash controls. The independent harness's regression and
hardening tests passed 37/37.

### Gate 2 performance

A matched local release run built Milestone 2 and Gate 2 from source and
used the same private job-enabled fixture and environment for both.
Startup and shutdown are medians of nine launches. The idle sample
spanned five seconds. RSS is the gateway process only.

| Metric | Milestone 2 | Gate 2 Standard |
| --- | ---: | ---: |
| Idle RSS | 3,700 KiB | 3,980 KiB |
| Idle CPU ticks in five seconds | 0 | 0 |
| Startup to listener | 62.85 ms | 64.13 ms |
| SIGTERM to exit | 0.37 ms | 0.57 ms |
| Job-start request | 1.70 ms | 2.54 ms |
| Gateway RSS with five jobs | 3,912 KiB | 4,212 KiB |

The absolute startup measurements differ from the older supplied
Milestone 2 baseline. The table uses a fresh measurement for both builds
in the same environment. The YOLO fixture recorded 11.25 ms median
isolated job-start latency, 4,176 KiB gateway RSS with five jobs, and
210.60 ms median synchronous isolated command completion. The matched
legacy synchronous command on the Gate 2 binary took 232.36 ms median.
Synchronous samples include the inherited runner's wait and cleanup.
The pure policy evaluator took approximately 0.18 microseconds for
Standard and 0.09 microseconds for YOLO on a separate microbenchmark.
Authorized read round trips were 0.66 ms and 1.01 ms respectively.

Gate 2 logs and reproducible local probes are under `target/gate2/`.
These supplemental artifacts are outside the tracked change set. No
dashboard, Tailscale settings, service installation, or root provisioning
is part of Gate 2.

The disposable mutation run detected all 11 changes. YOLO cases 01, 02,
04, 05, 06, 08 and 11 caught ignored revocation, remote operator tool
success, global YOLO, stale authorization, missing audit flags, verifier
disclosure and a mount that exposed the operator configuration. Inherited
jobs case 08 caught loss of process-group signaling. Supplemental tests
caught a job running in the host mount namespace, direct calls to a hidden
command, and replay of a revoked configuration when the file-identity
comparison was removed. Each mutant compiled and its intended test exited
one. The disposable source was restored and compared with the real
worktree.


## Gate 3d broad YOLO implementation

The broad activation, guarded supervisor, runtime filesystem and direct
file-tool parity are implemented. The completed beta archive remains
gated on Permanent Permissions 17, whose split-state fixture conflicts
with mandatory dedicated-state containment. See [STATUS.md](STATUS.md)
for the pinned run evidence and [the broad mode guide](docs/BROAD-YOLO.md)
for the threat model, tested usage, state migration and rollback.

## Final Product Security Acceptance (Gate 3e / Milestone 3 Final)

- Acceptance status: AGY PASS.
- Verified commit: `a9317036a359367ed602be1c241ef64888d37659` on `milestone3/broad-yolo`.
- Locked suite pins: 28/28 verified matching disk before and after execution.
- Acceptance suite battery: 287/287 passing across all 28 registered suites (0 failures, 0 missing).
- Rust tests: 36 passed (25 unit, 7 operator integration, 4 mutation integration).
- Formatting and linting: `cargo fmt --all --check` clean; `cargo clippy --offline --locked --all-targets -- -D warnings` clean.
- Product integration probes (`tests/product_features.py`): 5/5 passed.
- Clean clone build and package smoke tests: verified from clean clone; binary SHA-256 `f117ac52c234203cff569895a7ab6f16d9492fcd80c778b1fda27e747045fe71`; archive SHA-256 `e70ac8502938bb00f78207356a8d002368a66d8e0705fe431af72ad71fbb29f4`.
- Audit ledger: valid hash chaining verified via `mcp-gateway audit verify`.
- External integration notes: Gemini interactive login requirement recorded as cloud provider auth constraint, not a Veyl defect.
- Checkpoint is marked READY for BridgeDev second independent verification.

## Linux implementation handoff

The next Linux candidate extends the accepted product checkpoint with
private Serve ownership and validation, the systemd user lifecycle,
`veyl-monitor` and audited workspace inspection grants. See
[STATUS.md](STATUS.md) for the verification receipt and
[docs/PARITY.md](docs/PARITY.md) for scope and evidence.

The Gate 3e executable still matches the AGY hash above. The reported
Gate 3e archive was absent from the worktree, acceptance lab, and checked
temporary paths. A preserved copy of the accepted executable is under
ignored `dist/gate3e-checkpoint/`. The new Linux archive has its own
manifest and must be reviewed against its own source commit and hashes.

AGY owns the next independent consolidated security acceptance.
BridgeDev then verifies the same commit and extracted package. Live
Tailscale activation, production unit installation and private publication
remain separate approval gates.

## v0.1.1-beta independent review

Review the candidate diff against `v0.1.0-beta`. The strict state checks
still apply to the gateway state root. Pay particular attention to
descriptor-relative desktop traversal, aliases, public credential and
session separation, and conditional route ownership and rollback.
Use the disposable auth, rollback, mount alias and desktop tests in
`tests/linux_features.py`. The actual-HOME probe and consolidated
locked results are indexed in [STATUS.md](STATUS.md).

Production promotion requires AGY acceptance and BridgeDev verification
of this candidate. Publish the private prerelease only after the
deployment and external MCP call pass. Preserve the prior release and
BridgeDev's port 443 route.

## v0.1.2-beta CORS review

Review the change against `v0.1.1-beta` and run
`LinuxFeatures.test_funnel_cors_preflight_and_authenticated_session`
plus the existing public-authentication and private dashboard tests.
Check that allowed Origins and OPTIONS are limited to validated public
MCP requests, that POST credentials and public/private session separation
still apply, and that telemetry omits URLs and raw headers.
Use the deployment checks in [STATUS.md](STATUS.md). The Brave
production probe exercises browser CORS, while ChatGPT connector
discovery must be observed separately.

## v0.1.3-beta shared-route verification

The shared path is isolated from the existing 443 root. Test adoption,
descendant collisions, conditional updates, adapter restoration and
rollback to a static disabled handler. Keep the adapter running during
the migration until a public client initializes and exercises the
existing URL through the native backend. Retire only the dedicated
Funnel flag on 8443 and preserve private Serve.

The production failure and disposable dashboard and client evidence
are indexed in [STATUS.md](STATUS.md). Use the same candidate for AGY
acceptance, BridgeDev verification and production.

## Veyl Linux v0.2.0-alpha release handoff

Milestone completed by AGY under direct authorization.

Base: `6615c5061dc5cae83500d4c829ebc2652d37989a`.
Branch: `milestone3/broad-yolo`
Target Repository: `https://github.com/kmanisk/veyl`

### Summary of Completed Milestones

1. Three-Mode Execution Architecture:
   - Full implementation of Standard, YOLO, and FULL execution modes.
   - Independent disabled state management (`mode enable`, `mode disable`).
   - Version 3 policy migration via `veyl mode migrate --config PATH` upgrading legacy scoped and broad YOLO policies to version 3.
   - Refusal of deprecated `yolo enable` on version 3 policies.
   - 6/6 locked acceptance tests passing.

2. BridgeDev Feature Parity Tools:
   - Native Rust developer tools added to MCP tools catalog: `list_directory`, `directory_tree`, `file_info`, `create_directory`, `edit_file`, `exec_command`.
   - Inspection, mutation, and command execution contracts fully enforced with sandboxing.

3. Durable Nightshift Primitives:
   - Idempotent `request_id` handling for duplicate prevention across disconnections.
   - Bounded `job_wait` with server-side timeout up to 60s.
   - Incremental offset-based `job_logs` pagination (`offset`, `max_bytes`).
   - Structured `task_run` with optional ephemeral git worktrees and auto-commit checkpoints.

4. Production Usability and Verification:
   - 46/46 Rust tests passing across unittests, operator tests, pass2 mutation, and parity/nightshift tests.
   - Systemd user service `mcp-gateway.service` active and operational.
   - Local dashboard (`http://127.0.0.1:7332/dashboard`) and private Tailscale dashboard (`https://example-tailnet.ts.net:9443/dashboard`) verified.
   - `veyl monitor` CLI subcommand and `veyl-monitor` verified with live health and client views.
   - Tailscale Funnel on port 443 path `/veyl/mcp/...` verified live with active ChatGPT session, discovery of all 25 tools, and execution.

# TimeShift handoff (2026-11-25; incomplete)

TimeShift and autonomous Nightshift remain unimplemented. BridgeDev exposes a
single `rewind` tool with list, status, preview, restore and clear actions;
its description excludes shell changes. The requested Veyl design also needs
owner isolation, separately granted operations, confirmation, current-scope
revalidation and durable signed snapshots. In particular, review the gap
between an advisory directory lock plus check-before-rename and protection
against non-cooperating concurrent writers before promising no clobber.
Directory creation currently uses pathname-based `create_dir_all`; do not
include it in checkpoint coverage without descriptor-confined handling.

The focused mutation integration tests could not start their loopback gateway
in this sandbox; direct IPv4 socket creation returned EPERM. See STATUS for the
observed result. Preserve the existing dirty candidate, independent test pins,
and production approval gate when continuing.

# Marketplace installer acceptance handoff (2026-11-25)

Candidate implemented cleanly on `0.3.0-beta` (from base `329b9d53ccdc86dd1ef3121a91d0bd031bdf6f95`):
- One-click verified marketplace installer (`src/upstream/installer.rs`), `veyl marketplace` CLI, `/api/dashboard/marketplace/*` and `/api/dashboard/clients/grants` endpoints, Verified Providers UI grid, live progress/cancel controls, crash recovery (`recover`), automatic rollback on probe failure, and bulk/per-tool client & upstream grant controls in the web dashboard.
- Independently verified across 28/28 locked suites (287/287 cases, 28/28 SHA-256 unchanged), 6/6 three-mode checks, all Rust/Clippy/fmt checks, Brave CDP UI tests, and `tests/marketplace_install.py` (adversarial archives, integrity failures, loopback registry closures, cancellation, rollback, crash recovery, and live `rea` 6.10.1 + `rust-anything` 4.1.0 E2E execution).

## Preserved local historical notes (pre-0.9.5; superseded)

## 0.9.2-beta — R2 deployed and published (2026-11-30)

Accepted release commit `14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb`; executable SHA-256 `69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd`. All six installed paths match; live production OAuth YOLO connection verified without re-pairing, audit valid at 7704 records, 78 terminal jobs preserved, BridgeDev unaffected. GitHub main and `v0.9.2-beta` tag verified; GitHub uploaded asset digest matches; `cargo publish --locked` passed packaged-source build and crates.io confirmed publication. Independently downloaded registry crate SHA-256 `6a9ace50607283e9d571f02ae594cce0c9c362edf097417472ef82ab93cb4dd5`.

Release: https://github.com/kmanisk/veyl/releases/tag/v0.9.2-beta ; crate: https://crates.io/crates/veyl/0.9.2-beta . Verified artifact and receipts retained under `~/.local/share/veyl-development/artifacts/14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb/`. Rollback bundle `~/.veyl-update-backups/ae888829dc59ce882d0dd43b5190794d`. Physical reboot passed on predecessor binary, not separately on R2; R2 crash recovery and production update verified. One host-dependent advanced Funnel fixture remains skipped; full historical suite limitations documented. Earlier approval-pending sections below are historical. Next milestone: CoS source analysis with REA and Rust Anything; 0.9.3 onboarding requirements remain queued.

## Core reliability candidate (2026-12-06)

See [CORE_RELIABILITY_20261206.md](CORE_RELIABILITY_20261206.md). Isolated candidate tested; production unchanged. Independent locked/hook acceptance and operator approval pending. Windows deferred.

## Autonomous goal liveness checkpoint (2026-12-09)

See STATUS and GOALS.md. Isolated branch candidate/autonomous-goals;
release candidate and receipts in ../evidence/phase1/.
Do not deploy this as autonomous execution: it only exposes existing
controller liveness and keeps manual MCP compatibility. Phase 2 needs
a durable controller generation/expiry fence, event-driven supervisor,
budgets, approval suspension and signed receipt retention/capture.
Existing turn fences and kernel lifetime guard remain authoritative;
no timer-based takeover of a still-held controller lock.
The current production service and all goals/jobs remain untouched.

## Gateway-managed autonomy checkpoint (2026-12-09)

Supersedes the liveness-only checkpoint above. The gateway owns a bounded
explicitly approved native runner; see GOALS.md for operator commands and
remaining gates. The optimized binary and crash-hook variant are retained in
the candidate parent's evidence/managed-retry directory. Never deploy on the
basis of the fake provider fixture alone. Signed review is still explicitly
prepared and accepted by the operator; ordinary receipt retention and the
dedicated confined model-client boundary remain open. No new daemon,
provider spend or production changes.

## Native autonomy evidence and operator-input checkpoint (2026-12-09)

PARTIAL; ready for isolated personal preview, not production. Working tree
on candidate/autonomous-goals, base 70bbfd63369bd2d9da73bc77083d4107187f4080.
Durable authenticated job metadata, bounded pending-link pins, operator
question/answer and generation-bound resumption implemented. Real OAuth
receipt eviction regression now passes. Invalid evidence cannot block an
operator stop. Stale answer and revoked budget are rejected; new budget
requires explicit confirmation. No dependencies or unsafe code added.

Final artifact: ../evidence/answer-hardened/veyl (relative to source root).
Release, strict Clippy, 242 Rust tests, supervisor 9/9 including hook-only
crash test, evidence 3/3, OAuth eviction 1/1, continuation 13/13, adapter
fixture 5/5, durable goals 10 passed/2 hook-only skips, dashboard 5/5,
real disposable Brave interaction and preview readiness passed. Locked
pins 28+10 verified; full locked suite not executed. Initial OAuth
retention test corrected for same-second receipt ordering and rerun.
No authenticated provider call or production promotion. See GOALS.md and
candidate evidence/answer-hardened/verification.md. Confined model identity,
provider authorization/cost checks, automatic independent review and
independent AGY acceptance remain open.


## Autonomy continuation checkpoint (2026-12-09)

PARTIAL, not ready for AGY acceptance or promotion. See AUTONOMY_IMPLEMENTATION_REPORT.md for exact source, jobs, checks, usage-limit interruption, remaining security gates and recovery instructions. The previous answer-hardened candidate remains intact.


## 2026-12-09 confined managed autonomy candidate

PARTIAL: see [AUTONOMY_CONFINED_REPORT.md](../../AUTONOMY_CONFINED_REPORT.md). Offline confined execution and automatic review built and locally tested; real authenticated provider and hard budget gates remain blocked. Do not deploy. AGY independent acceptance and locked regression suite are required.


## 2026-12-09 ChatGPT-first client continuation candidate

PARTIAL: see ../../AUTONOMY_CLIENT_REPORT.md. No inference API backend required. Preserve the separate provider candidate. The client continuation contract does not initiate ChatGPT turns. The corrected release build/test job is e3c9be6b70fb781f439f1116b4ce7aa2; inspect its receipts before acceptance. No production promotion.


## 2026-12-09 browser continuation candidate

Local fixture PASS, full parity PARTIAL. See ../../AUTONOMY_BROWSER_REPORT.md. Exact candidate release and evidence preserved; no production promotion.

## Browser final-phase checkpoint (2026-12-10)

Candidate built and local tests passed, including 35 corrected crash-hook tests and 10 corrected release bridge tests. See AUTONOMY_BROWSER_FINAL_REPORT.md and ../evidence/SHA256SUMS. Actual desktop isolated preview launched. Full CoS parity, signed-in workflow and independent acceptance remain open. Do not promote.


## Browser permission recovery (2026-12-10)

Reproduced and fixed fresh-chat reservation before permission admission. New popup and 63 passing release regressions (5 hook-only skips), exact candidate sealed. See AUTONOMY_BROWSER_PERMISSION_REPORT.md. Live/combined desktop acceptance and full CoS parity remain open; do not promote.


## Integrated browser continuation dashboard (2026-12-10)

Prior permission candidate operator desktop fixture passed 2/2. New dashboard candidate adds local operator enrollment/prepare/status/stop, goal_moved UX, shared Rust admission. Strict Clippy/build and 53 regressions passed (2 hook-only skips). See AUTONOMY_BROWSER_DASHBOARD_REPORT.md. Live signed-in and independent acceptance remain open; do not promote.


## Prepared browser queue (2026-12-10)

Corrected release and strict Clippy pass; 66 passed, 5 hook-only skips. See AUTONOMY_BROWSER_QUEUE_REPORT.md. Independent AGY acceptance requested; live signed-in workflow and full CoS parity remain open.


## Combined retention/browser checkpoint (2026-12-10)

Final guarded build and 63 selected regression passes, 12 hook-only skips, no failures. Automatic 30-day archived-history expiry; duplicate JSON, runner projection and controller admission fixes; real isolated Brave window rotation verified. See AUTONOMY_RETENTION_REPORT.md. Independent acceptance, signed-in trial and exact operator approval outstanding. No production changes.


## Project conversation and visible provider controls (2026-12-10)

Selected regression 66 passed, 12 hook-only skips; guarded release/Clippy passed. Existing project URL enrollment and visible selection guard implemented, actual isolated Brave fixtures passed. See AUTONOMY_PROJECT_CONTROLS_REPORT.md. Independent exact candidate acceptance and live trial pending.


## Standard-chat model continuity checkpoint (2026-12-10)

Extension-only candidate carries known visible selection across automatic rotation, with 48 unique selected regression passes. Prior Rust ELF reused unchanged. See AUTONOMY_MODEL_CONTINUITY_REPORT.md. Independent and signed-in acceptance remain pending.


## Durable selection and TimeShift recovery (2026-12-10)

79 release regression passes, 12 hook-only skips; dedicated hook pending/rollover, runner, supervisor and durable suites passed. See AUTONOMY_DURABLE_SELECTION_REPORT.md. No production promotion.


## Same-project browser rotation (2026-12-10)

Canonical project enrollment and exact visible-link rotation implemented; 53 selected regressions including actual Brave positive and wrong-project negative passed. See AUTONOMY_PROJECT_ROTATION_REPORT.md. Live provider trial and exact operator approval remain open.


## Integrated worker orchestration and final local acceptance (2026-12-10)

Exact release: 105 selected passing executions including pinned V7 8/8; exact same-source hook build: 49 passing executions, all 16 release hook skips covered. Durable model pin, canonical same-project rotation, TimeShift rollover/expiry and local worker dashboard/discover/next integrated. See AUTONOMY_WORKER_ORCHESTRATION_REPORT.md. Live signed-in and full independent acceptance, OAuth-owner mailbox and automatic independent session launch remain open. Do not promote without exact approval.


## CoS 2.1.59 parity checkpoint — browser pause/capacity (2026-12-10)

110 selected release passes including locked V7 8/8, five skips, no final failures. Durable pause, active-enrollment cap, bounded goal-lock acquisition, actual Brave regression. See AUTONOMY_CHAT_CONTROLS_REPORT.md and COS_CAPABILITY_MATRIX.md. Full CoS parity and signed-in acceptance outstanding. No promotion.


## CoS 2.1.59 — generation queue (2026-12-10)

Opt-in FIFO generation admission and durable held-slot settlement, corrected same-document project routing. 82 selected release passes including locked V7 8/8, two hook-only skips, zero final failures. See AUTONOMY_GENERATION_QUEUE_REPORT.md and COS_CAPABILITY_MATRIX.md. Full parity and signed-in acceptance remain open. No production promotion.


## CoS 2.1.59 — browser recovery timeline (2026-12-10)

Bounded atomic diagnostic timeline and explicit exact ordinary send receipt recovery without replay. 85 selected passing cases including locked V7 8/8, two hook-only skips, no final failures. See AUTONOMY_RECOVERY_TIMELINE_REPORT.md and COS_CAPABILITY_MATRIX.md. Provider signed-in and independent acceptance remain open; no promotion.


## CoS 2.1.59 — rotation recovery (2026-12-10)

89 selected release passes including locked V7 8/8, two hook-only skips, zero failures. Rotation receipt recovery and durable allowlisted park diagnostics verified locally. See AUTONOMY_ROTATION_RECOVERY_REPORT.md. Full independent-test readiness remains open. No promotion.


## CoS 2.1.59 — safe paused-chat reload (2026-12-10)

Explicit confirmed current-document reload, guarded by existing Rust paused enrollment, no uncertain or held receipt, visible settled page and empty draft. Exact unchanged Rust ELF reused. 83 selected release passes, two hook-only skips, strengthened negative cases pass; prior exact ELF locked V7 8/8. See AUTONOMY_SAFE_RELOAD_REPORT.md. Independent-test readiness remains open; no promotion.


## CoS 2.1.59 — closed paused-chat reopening (2026-12-10)

Explicit exact existing route, paused Rust enrollment and project scope, no uncertain/held receipt, duplicate checks, no implicit resume/send. 87 distinct selected passes, two hook-only skips, zero final failures; unchanged exact ELF prior V7 8/8. See AUTONOMY_SAFE_REOPEN_REPORT.md. Full independent-test readiness open. No promotion.
