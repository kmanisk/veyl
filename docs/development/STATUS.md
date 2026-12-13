## 2026-12-13 Veyl 1.5.1 goal retention

Veyl 1.5.1 retains eight recent terminal goals and archives older eligible
goals before registry publication. The 128-slot ceiling remains in place.
The original 1.5.0 registry refused admission at capacity. An isolated rehearsal
preserved all 128 goals and their journals, with 18 nonterminal and eight
terminal records in the working set and 102 archived. Repeat cleanup moved zero.
Thirteen focused hooks tests passed, including SIGKILL recovery and receipt pins.

## 2026-12-13 Veyl 1.5.0 qualification

The 1.5.0 release binary has SHA-256 5b4883f11903a629b6a8be5995570c3298f8b6771a293a60d8c9dabec12a6624.
Both optimized Rust profiles passed 245 tests and warning-denied Clippy.
Independent V7 passed 8 cases and M8 passed 29. Supervisor hooks passed 18.
The loaded p95 paired ratio was 0.915 (95% CI 0.876–0.957) over 240 pairs.
The 48-pair read ratio was 0.980 (0.922–1.041). All four allocator regions passed.
The locked build retains Serde 1.0.229. Fresh dependency resolution can select
1.0.230 because the registry yanked 1.0.229.

## CoS 2.1.59 Pass 3 candidate (2026-12-13)

Both guarded, warning-denied Clippy profiles and both guarded release builds
passed. The isolated ELF copies have mode `0700`.

| Artifact | SHA-256 |
| --- | --- |
| `evidence/release/veyl` | `0847c586f2ae5ddf1b3e8547ded638a3c9bb8de47d5a5fa35211d31a0e4c0c1b` |
| `evidence/hooks/veyl` | `eef8b663d6ce9add5975ca288960f637f538731f96c6d9a0e7862508cb1dee59` |

The release passed 51 Python tests with two hook-only skips. The hooks build passed 85 Python tests. The JavaScript unit suites passed 75 tests. The original-image suite includes an isolated Brave profile, disposable HTTPS provider markup and the real native host. The OAuth tests use independent authenticated families and disposable workspace policies.

| Python suite | Release | Hooks |
| --- | ---: | ---: |
| `chronological_events.py` | 3 passed | 3 passed |
| `cos_image_export_nth.py` | 6 passed | 6 passed |
| `cos_image_export.py` | 6 passed | 10 passed |
| `image_export_integrity.py` | 3 passed | 3 passed |
| `image_export_png_formats.py` | 4 passed | 4 passed |
| `view_image.py` | 4 passed | 4 passed |
| `notifications.py` | 6 passed | 6 passed |
| `cos_worker_lifecycle.py` | 3 passed | 3 passed |
| `cos_sessions.py` | 5 passed, 2 skipped | 7 passed |
| `oauth_goal_event_stream.py` | 2 passed | 2 passed |
| `oauth_yolo_lifecycle.py` | 3 passed | 3 passed |
| `dashboard_session_timeline.py` | 2 passed | 2 passed |
| `dashboard_visible_transcript.py` | 4 passed | 5 passed |
| `dashboard_goal_browser.py` | Hooks only | 27 passed |

Three additional release suites passed 13 tests. Dashboard live events
passed 3, dashboard replay passed 2, and provider turns passed 8.

Build and test receipts and the complete changed-file list are in the
candidate's sibling `evidence/pass3` directory.

AGY owns all five locked RED contracts, the full Rust release and hooks unit suites, the allocator builds and matrix, and the `pinned_read_benchmark.py` and `m8_paired_benchmark.py` performance benchmarks. The external signed-in preview and the separate SSH host remain separate acceptance gates. Production promotion awaits independent and operator acceptance.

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
GitHub publication: 2026-12-09T08:51:06Z. All four release asset digests and sizes verified.

AGY independently verified the prior `1.4.3`-based candidate (`evidence/final/veyl`,
SHA-256 `05237748b7bb45586dfcd793301c06edef5069d2f03d89f07236967f522abd77`) and
the finalized `1.4.4` build (`8d1f137d`):
- Reproduced 1.4.3 session exhaustion at slot 129 (`503 Session capacity reached`).
- Strict Clippy (`--all-targets -- -D warnings`, default and `test-hooks`): PASS.
- Cargo suite (`242` tests across `lib`, `bin`, `bridgedev_parity_and_nightshift`, `gate3_operator`, `onboarding`, `pass2_mutation`): 242 passed, 0 failed.
- Locked two-mode V7 (`replay_two_mode_v7.py`): 8/8 PASS, exit 0, skipped 0.
- Historical locked acceptance (`run_locked_acceptance.py` on `05237748...`): 18/34 PASS (exact 1.4.3 parity, zero new failures, all 38 pins intact).
- Capacity and OAuth regression gates on `1.4.4`: `mcp_session_capacity.py` (2/2 PASS), `oauth_session_load.py` (1/1 PASS), `oauth_production_failures_repro.py` (7/7 PASS with `hooks`), `oauth_connectivity_recovery.py` (3/3 PASS with `hooks`), and 5-test independent verification suite (`4,096` live sessions + `600` churn cycles: RSS `13,068 -> 17,168 -> 17,416 KiB`, `8` threads, init p50/p95 `2.21/4.57 ms`, churn p50/p95 `1.85/3.68 ms`; single-timer idle expiry without traffic; `64`-worker saturation `503 Tool workers busy` + queued `DELETE -> 404` + worker recovery; audit fail-closed `503 Gateway audit unavailable`; `512` OAuth sessions across 2 families with `403` isolation and `401` single-client revocation).

Activation receipt (`activate_v144.py`): 191 idle job leases, PID `285939 -> 370689`, `NRestarts=0`, `veyl 1.4.4`, `audit_retain_history=false`, `2` OAuth families / `3` registrations preserved, audit verified against `activation-before.anchor` at `sequence 100288` (`35,690,078` bytes, `9` segments). All four installed/running executables (`~/.local/bin/veyl`, `~/.cargo/bin/veyl`, `/usr/local/libexec/veyl-host-approval`, `/proc/370689/exe`) match `7656b38ca...`.

Live post-deployment verification PASS:
- Public managed Tailscale Funnel (`https://veyl.tail646579.ts.net`): OAuth metadata `200`, protected resource `200`, `OPTIONS /mcp` `https://chatgpt.com` `204`, untrusted `Origin` `403`, unauthenticated `POST /mcp` `401`.
- Local authenticated `1.4.4` MCP (`127.0.0.1:7331`): `256` concurrent sessions opened (`> 128` legacy cap) and `256` closed (`204`); `system_info` (`200`), `exec_command("veyl --version")` (`200`, exit `0`), and `node-utils__sha256_text` (`200`) all succeeded; BridgeDev active on `127.0.0.1:3000` (`401` unauth probe). Audit integrity unchanged (`sequence 100288`).

Remaining limitations: ChatGPT external connector traffic was not directly injected from OpenAI servers during deployment (existing ChatGPT tokens remain hashed in `oauth-state.json`); sustained production multi-hour uptime under 1.4.4 requires live observation; physical sleep and external IPv6 remain unverified; `crates.io` publication remains deferred.
Rollback: `~/.local/share/veyl-development/candidates/session-capacity-20261209/evidence/v1.4.4-final/local-rollback` and `activation-before.anchor`.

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

Local activation receipt: old PID `66518` -> `221321`, `NRestarts=0`, `188`
idle job leases verified before swap, `veyl 1.4.2`, installed binaries and
running `/proc/221321/exe` match `31db7d85...`. Two prior ChatGPT OAuth
families (`3` registry entries), `clients.json` (`audit_retain_history=false`),
systemd units, and aliases preserved. Audit verified at sequence `100280`
(`35,687,482` bytes, `9` segments, hash
`5d398324e5c688e6e2faa378e5f8936baf04103f3360994e08a03600bcd03bd7`).
Live checks passed: IPv4 Funnel metadata (`200`), anonymous & static-token
Funnel `/mcp` (`401`), authenticated localhost YOLO stale-session `initialize`
(`200`), `system_info` (`200`), native supervised job
`75089f7fa1a71caa701526ed0629f971` (`completed`, exit `0`), `DELETE /mcp`
(`204`), post-delete `404`, re-`initialize` (`200`), and post-deploy
`oauth_connectivity_recovery.py` OAuth refresh check (`1/1` against
`/home/onyx/.local/bin/veyl`). Rollback backups of `1.4.1` and `clients.json`
are retained in `/home/onyx/.local/share/veyl-development/candidates/mcp-connectivity-recovery-20261209/evidence/local-rollback`.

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

# Gate 3d status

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

Tailscale 1.106.4 stores a Base64 active preference key such as
`profile-5da0` and a separate `_serve/5da0` route. The v1.3.2 recovery path
compared the stored preference value directly with the route suffix and
refused startup after an unclean shutdown left that route behind.

Veyl v1.3.3 validates the active profile registry and the saved
managed hostname before retiring a stale foreground route. It preserves
the identity lock, ownership checks, private file modes and atomic
rewrite. systemd receives fatal startup errors at error priority when it
owns the stderr stream. Production incident and qualification receipts
are under
`~/.local/share/veyl-development/candidates/managed-tailnet-boot-recovery-20261208/evidence/`.

Production runs the Linux x86-64 executable from
`7f52d31853897c8384cc361e480f3065b2e6ea77`. Its SHA-256
`8d8e5455ca552270da5ae9ec0d5375326744166ea10d1a51046f7a6bab69fbef`
matches both installed binaries, the root helper and PID 77224
(`NRestarts=0`). The release archive SHA-256 is
`febb9ae4674381457cf73547a31f1b2caf89af7e14054864bdfff02f4c4bd29a`.
The crate SHA-256 is
`9c0e17e1b59f063125f5ffeaa5c56c720296cd1ccc98f4cb19168de2c92dd046`.
Both downloads matched the staged files. Building the unpacked crate
reproduced the release executable byte for byte.
[GitHub v1.3.3](https://github.com/kmanisk/veyl/releases/tag/v1.3.3) ·
[crates.io 1.3.3](https://crates.io/crates/veyl/1.3.3)

Warning-denied Clippy passed for release and test-hooks. Rust passed
235 cases in each profile. Final integration passed 327 cases across 69
suites with zero skips, including locked V7 8/8 and M8 29/29 with all
15 M8 pins intact. Independent AGY accepted the exact artifacts and
reran four managed recovery and fail-closed checks. The supplemental
matrix passed 138 cases. Its one historical activity failure reproduces
on v1.3.2 because the test expects an obsolete HTTP 408 for a nine-second
static job wait. The current deadline contract passed 6/6.

The existing ChatGPT app refreshed its OAuth family, executed a native
YOLO canary and recovered the same receipt by request ID. TUI activity
and health views, public OAuth metadata HTTP 200, anonymous MCP HTTP 401,
the separate host Funnel and audit verification passed. Both OAuth
families and all 188 pre-existing job receipts were retained. The release
receipts and v1.3.2 rollback copies are under
`~/.local/share/veyl-development/artifacts/7f52d31853897c8384cc361e480f3065b2e6ea77/`.

Recovery was exercised with disposable systemd and a controlled
LocalAPI fixture, plus separate real `tailscaled` readiness controls.
A physical workstation reboot remains untested. Thirty matched
performance pairs found zero idle CPU ticks for both releases and
identical median private-dirty memory. Median idle PSS rose from 8174
to 8284 KiB from additional clean executable pages. Median p95 read
latency was 0.348 ms before and 0.345 ms after.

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

Prepared `v1.3.2` release commit on canonical `~/Projects/veyl` `main` by
reconciling `v1.3.1` (`ccb4059`), cross-family OAuth goal recovery (`8f6f6f6`),
and OAuth command dispatch deadline (`a87a7ca`), plus tightening `Tool::RunCommand`
in `oauth_command_response_extra` so Standard `command` / malformed arguments keep
the base five-second HTTP budget. Prior Stage 1 independent AGY qualification on
sealed candidate `e72b7c08...` (`859a6b2b...`) passed Clippy (release+hooks),
Rust `233+233`, Locked V7 `8/8`, Locked M8 `29/29` (`15` pins), and `56/56`
Python/locked suites (`286/286` cases, `0` skips, including `connection_code.py`
with retained `v0.8.1-beta`), plus isolated 30-pair AB/BA parity vs `v1.3.1`.
Version bumped to `1.3.2`; final release/hooks build and requalification next.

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

AGY independently requalified sealed candidate `../evidence/http408-fix-b3/release/veyl`
(`4314d5e7d0a5808bff8fee247032c2dfb52da29fc5403346abc4c8f403678c69`) and
`../evidence/http408-fix-b3/hooks/veyl`
(`a65e78f9399e6cfbbbaa45616c1e912f48a5428fe4929fa878b1cac2f8d0117b`) against all
371 entries in `../evidence/http408-fix-b3/SOURCE_SHA256SUMS`
(`80edfd24d57656ccb3268d901898bcd4a6fbde2d31222b9c68c80a64418ad9da`). Full
receipt and probe logs are in `../evidence/agy-acceptance/http408-b3/`.
Production `v1.3.0` (`6ddc0b1085273c81685990d861c1336584795ae9ce1ec7f9e5cec28da2250abe`,
`veyl.service` MainPID `156750`, `NRestarts=0`), canonical repo, permissions, and
locked harnesses remain untouched.

Summary of independent AGY verification:
1. **Confirmed previous blockers fixed vs rejected `6efa038f`:**
   - Under `4096B` full stderr pipe, `6efa038f` froze (`anon_pipe_write.cold`, `12/12` lock-wave / `120` unauth / `90` auth `TimeoutError`), whereas `b3` stayed in `do_epoll_wait` (`12/12` HTTP 408 under lock), failed closed under `96/96` clean queue saturation (`503 Audit unavailable` within `0.002-1.018s`, RSS `10,104 -> 11,372 KiB`), failed closed at `1.002s` on single slow-sink ACK, and recovered to `HTTP 200` after drain.
   - Under mid-flight `EPIPE`, `6efa038f` panicked (`RemoteDisconnected`), whereas `b3` returned `HTTP 408 Request timed out` (`5.003s`), failed closed subsequent valid auth (`503` in `0.001s`), and kept unauthenticated `401` responsive.
   - `Tool::JobWait` (where `6efa038f` hit `408` at `5.002s` for `8s`) passed explicit `8s` (`8.004s`), omitted default (`10.008s`), negative fallback (`10.012s`), max clamp `120 -> 60s` (`60.002s`), concurrent `job_cancel` wakeup (`1.179s`), wrong-session (`403`), cross-client (`isError=true`), `35`-worker saturation (`20/20` + `12/15` `200`, `3` TCP accept-cap `ConnectionResetError` recovery `200`), and `60/60` stress (`post-stress initialize 200` in `0.001s`).
2. **OAuth boundaries & `journald` warning diagnostics:** `OAUTH_WAIT_MAX=2`, `http/mod.rs:2058` (`oauth_identity.is_none()`), and OAuth `job_wait` `0..=2s` caps remain unchanged; `systemd-run --user` transient verification confirmed `<4>MCP_HTTP_DEADLINE budget_seconds=5 tracked_tool_call=false route=static` is retained under host `MaxLevelStore=notice` (`SyslogLevel=6`, `SyslogLevelPrefix=yes`) with `MCP_HTTP_EVENT` filtered and zero canary leakage. Live audit check (`21:25-22:22 IST`, `610/610` `oauth_admission`, `131/131` `oauth_worker_admission`) confirms live health; original intermittent OAuth HTTP 408 on `v1.3.0` remains unattributed.
3. **Full matrix & isolated 30-pair AB/BA benchmark (CPU 6):** Warning-denied Clippy (release+hooks), Rust tests (`233+233=466/466`, `0` ignored), Locked V7 (`8/8`), Locked M8 (`29/29`, `15` pins verified before/after), and Python integration/OAuth/authorization/crash suites (`30/30` suites, `171/171` cases, `0` skips) all passed. Isolated benchmark delta (`-11,720` B binary): startup median `16.053` vs `16.236` ms, idle RSS median `13,064` vs `13,342` KiB, active RSS median `13,290` vs `13,600` KiB (`< 25,600` KiB), `0.0` idle CPU ticks, `read_file` p50 `0.268` vs `0.263` ms, p95 `0.315` vs `0.399` ms, throughput `3,398.0` vs `3,213.3` rps.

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


## HTTP 408 deadline bugfix — AGY independent audit: HOLD / FAIL (blocking stderr & job_wait 408 regressions)

AGY independently audited sealed candidate `../evidence/http408-fix/release/veyl`
(`6efa038f72be41799b0faa20bcd81591e24aa9cfa2e3e0a848b0590292647e86`) and
`../evidence/http408-fix/hooks/veyl`
(`5084ee7f7a8aa04fa78b62474606c40ab28423c90fc88cdfffa13f5a9d82ea64`) against all
369 entries in `../evidence/http408-fix/SOURCE_SHA256SUMS.final`
(`335d29d3b95abe08ec7979c0b6998a7b1891fcc692cd0eb354564d5e45be847a`). Production
`v1.3.0` (`6ddc0b1085273c81685990d861c1336584795ae9ce1ec7f9e5cec28da2250abe`,
`veyl.service` MainPID `156750`, `NRestarts=0`) and canonical repo remain
untouched. Full evidence in `../evidence/agy-acceptance/http408-audit/`.

Summary verdict: **HOLD / DO NOT DEPLOY AS v1.3.1** until the blocking-stderr / `EPIPE` regression in `src/http/mod.rs:1342` (and ideally `Tool::JobWait` HTTP 408 parity) is repaired, rebuilt, and requalified:
1. **Confirmed blocking-log & `EPIPE` panic regression (`src/http/mod.rs:1342`):** Synchronous `eprintln!("MCP_HTTP_DEADLINE ...")` executes directly inside `service_fn` on `tokio::runtime::Builder::new_current_thread()` (`src/http/mod.rs:935`). Under a `4096`-byte undrained `stderr` pipe (`adversarial_http408_probe.py`), `32` `MCP_HTTP_DEADLINE` writes (`5,037` bytes drained later) blocked the sole runtime thread in `write(2)` (`wchan=anon_pipe_write.cold`), hanging even `initialize` (`TimeoutError` at `3.003s`) until `stderr` was drained; matched `v1.3.0` control completed all 3 waves with `0` `MCP_HTTP_DEADLINE` writes (`3,329` bytes) and returned `initialize` HTTP 200 in `0.001s` (`wchan=do_epoll_wait`). Under broken `stderr` (`EPIPE` closed mid-request), `v1.3.0` returned `HTTP 408 Request timed out` (`5.002s`), whereas `6efa038f` panicked inside `eprintln!` and severed the TCP connection (`RemoteDisconnected`).
2. **Remaining `Tool::JobWait` HTTP 408 (`src/jobs/api.rs:470-478` vs `src/http/mod.rs:2050-2056`):** `Tool::JobWait` defaults `timeout_seconds` to `10` (max `60`), yet HTTP deadline extension only covers `Tool::ExecCommand | Tool::TaskRun`; `job_wait(timeout_seconds=8)` on an active `sleep 10` job failed with `HTTP 408 Request timed out` at `5.002s` on `6efa038f`, emitting `MCP_HTTP_DEADLINE budget_seconds=5 tracked_tool_call=true`.
3. **Intermittent ChatGPT OAuth HTTP 408 remains unattributed & unresolved:** `veyl.service` PID `156750` had `0` restarts, `-- No entries --` in Dec 07 journal (`journalctl --user -u veyl.service` / `_COMM=veyl` / `_PID=156750`), clean `1,235/1,235` `oauth_admission` and `270/270` `oauth_worker_admission` audit pairs since `20:00` IST, `33/33` completed jobs since `19:00` IST, and `0.0226s` HTTPS `401` probe on `https://veyl.tail646579.ts.net/mcp`. The `+20s` extension (`src/http/mod.rs:2050`) explicitly excludes `oauth_identity.is_some()`.
4. **Verified passing checks:** Baseline `v1.3.0` reproduced `3/5` failures on `tests/request_deadline.py` (`task_run` 408 at `5.002s`, `exec_command` 408, missing `MCP_HTTP_DEADLINE`); `6efa038f` passed `5/5`, enforced cross-session `403`, ungranted fast error, duplicate `request_id` idempotency, `20s` clamp, and non-secret canary checks. Both guarded Clippy profiles passed (`-D warnings`), guarded Rust tests passed `233/233` (`release`) + `233/233` (`test-hooks`, `0` ignored), Locked V7 passed `8/8` (`0` skips), Locked M8 passed `29/29` (`15` pins verified before/after), `27/28` Python security/OAuth/authorization/crash suites passed `163/163` (`0` skips; extra `permission_modes.py` `3/5` pass + `2` expected `VEYL_BASELINE_BIN` skips), and balanced 30-pair AB/BA benchmark on CPU 6 showed `+864` B binary delta, startup median `16.311` vs `16.291` ms, idle RSS median `13,214` vs `13,486` KiB, active RSS median `13,648` vs `13,734` KiB (`< 25,600` KiB), `0.0` idle CPU ticks, and steady `read_file` throughput `3,222.3` vs `3,177.4` rps.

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

Independently requalified the repaired Linux candidate `../veyl-ssrf-fixed-release`
(`1ae5f11a9a1bb59b1e5f15a9ba29a587078a6ee91aa0f725b907c014ee170557`) and
`../veyl-ssrf-fixed-hooks`
(`46aafe0e34a6d4d405aac4573ec8746d7464ac2531afe68bd33009cbf02adc72`) against all
368 entries in `../evidence/ssrf-fix/SOURCE_SHA256SUMS`
(`17627272a5e0767dbb27b6ea6714e06363c0196561eb7ac3e6b34e9b8e2a6d02`). Windows
and Android remain deferred. Production `veyl.service` (MainPID `6771`,
`3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3`) and
canonical `/home/onyx/Projects/veyl` (`dcde32c2c1f9164c32099134abdd7be7b656aabe`)
remain untouched. Evidence in `../evidence/agy-acceptance/ssrf-requalification/`.

Verified AGY counts (`732` passing test executions + `44` independent adversarial probes, zero failures, zero skips):
- Guarded Clippy (`--release` & `--features test-hooks`, `--all-targets -- -D warnings`): PASS.
- Guarded Rust tests: `233` release + `233` test-hooks = `466` passed, `0` failed, `0` ignored.
- Locked V7: `8/8` PASS (`0` skips; release hash verified before and after).
- Locked M8: `29/29` PASS (`0` skips; `15` harness pins verified before and after).
- Python release/hooks suites: `48/48` suites (`36` release / `142` cases + `12` hooks / `87` cases = `229` cases, `0` skips, `0` failures), including real fresh `rea`, `rust-anything` (GitHub redirect), `sequential-thinking` and tool calls, Brave `marketplace` and `extension_operator` suites, `runtime_bundles`, `marketplace_download_boundary`, `installed_upstreams`, `reviewed_provider_paths`, OAuth, and all SIGKILL crash suites.
- Differential SSRF & DNS challenge (`requalify_ssrf_challenge.py` + `localtest.me`): reproduced loopback TLS ClientHello hits on previous `veyl-final-release` (`e8854535...`) for `https://127.0.0.1:<port>`, `https://localhost:<port>`, and `https://localtest.me:<port>`; confirmed `veyl-ssrf-fixed-release` (`1ae5f11a...`) made `0` socket hits across all `36` private/metadata/alternate-IP/parser-confusion cases, `5` mirror cross-port/redirect escapes, proxy env overrides, and `localtest.me` DNS-to-loopback resolution.
- Balanced 30-pair AB/BA unshared benchmark on CPU 6 (`agy-resource-benchmark-30pairs.json`, `rss-startup-rootcause.json`): unquantized pipe startup median `1.568` ms vs `1.593` ms (`-0.051 +- 0.113` ms; prior `+3.8` ms mean was a `15` ms polling-sleep artifact in `product_features.py:106`). Active RSS median `13,704` vs `12,910` KiB (`+803.2 +- 125.2` KiB, well under `25 MiB`), driven entirely by clean shareable `binary_file` ELF pages (`+804.1` KiB from `+495,848`-byte binary delta), with `anon_heap_stack` (`+4.8` KiB), `Private_Dirty` (`+8.8` KiB), idle CPU (`0.0` ticks), and steady `read_file` latency unchanged.

Stopped at the operator promotion approval gate for ChatGPT's final independent BridgeDev verification. No deployment, commit, push, publish, or service restart performed.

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

Independently audited candidate `../veyl-final-release`
(`e8854535207624fe34e553bd9812eba2dd5bd6610ad6db710239f0302966e6c0`),
`../veyl-final-hooks`
(`4c389fe1a2e609ededa68c320f7bb8a7a2cb7f7176bda9f2406ee0d9a73cd5b8`), and all
366 sealed entries in `../evidence/final/SOURCE_SHA256SUMS.preflight`. Production
`veyl.service` (MainPID 6771, `3d3470af5a93ade883c57b1e8a4d9be3346ea80d6eafac38e0e5196f780f48a3`)
and canonical `/home/onyx/Projects/veyl` (`dcde32c2c1f9164c32099134abdd7be7b656aabe`)
remain untouched. Evidence saved under `../evidence/agy-acceptance/`.

Verified passes:
- Guarded Clippy (`--release` and `--features test-hooks`, all targets, `-D warnings`): PASS.
- Guarded Rust tests: 231 release + 231 test-hooks = 462 passed, 0 failed, 0 ignored.
- Locked V7: 8/8 PASS (0 skips, release SHA-256 verified before/after).
- Locked M8: 29/29 PASS (0 skips, 15 harness pins verified before/after).
- Python extension, OAuth, plugin, platform, crash-recovery, and real-provider suites: 38/38 passed cleanly (187/187 cases, 0 skips), including fresh `rea`, `rust-anything`, `sequential-thinking`, `extension_operator` under Brave (4/4 in 6.437s), all SIGKILL recovery suites, and `platform_probe` / `platform_runtime` fail-closed checks.
- Balanced 30-pair AB/BA unshared resource benchmark on CPU 6 (`matched-resource-benchmark-30pairs.json`): binary delta `+377,496` bytes, median idle RSS `12,882` vs `12,544` KiB (`+378.1 +- 109.0` KiB), active RSS `13,104` vs `12,924` KiB, idle Private_Dirty `472` vs `468` KiB, idle CPU ticks `0.0`, startup `16.30` vs `16.33` ms, `read_file` p50 `0.381` vs `0.396` ms. (Prior `matched-resources.json` baseline PSS was skewed downward by shared text pages with live PID 6771.)

Confirmed product defect blocking deployment:
- Legacy downloader SSRF/redirect gap in `src/upstream/installer.rs` (`validate_download_url`, `fetch_bytes`, lines 677-830): `validate_download_url` accepts arbitrary `https://` loopback, private, link-local, and metadata IPs (`127.0.0.1`, `[::1]`, `169.254.169.254`, `10.0.0.0/8`, etc.) and `https://localhost:<port>/...` (only exact host `"localhost"` without port is blocked), while `fetch_bytes` passes `--location --max-redirs 5 --proto =https --proto-redir =https` to `/usr/bin/curl` without `--noproxy *`, DNS IP validation, `--resolve` pinning, or redirect-target re-validation. Empirically reproduced via `adversarial_audit_probe.py`: both `https://127.0.0.1:<port>` and `https://localhost:<port>` sent TLS ClientHello packets to a local listener during `marketplace/install`. Must be hardened to match `remote_policy.rs` / `repository.rs` and the fixed release/hooks binaries rebuilt and requalified.

Resolved non-defect / fixture findings (no product defect):
- Fresh REA 90s timeout: transient CDN download variance for the 42.26 MB package within the 90s test timeout; AGY observed REA install complete in 10.04s (8.53s download + 1.51s verify/extract/probe) and full `marketplace_real_recipes` (2/2) pass in 16.567s.
- Legacy marketplace browser assertion (`tests/marketplace_install.py:612-614` expecting `84` checkboxes / `78` checked): stale fixture constant; both `v1.2.0` (`3d3470af...`) and candidate (`e8854535...`) render 99 native tool checkboxes and check 93 safe tools (excluding the 6 sensitive batch/review/rewind tools).
- `extension_operator_browser.mjs` under Helium 158: Helium triggered an unsolicited `GET /dashboard#servers` reload at ~2.6s; under Brave (`/home/onyx/.local/bin/brave`) the exact suite passed 4/4 in 6.437s.
- `tests/runtime_bundles.py:91`: fails on immediate re-probe after two intentional probe rejections due to 30s cooldown backoff (`src/upstream/backoff.rs`), not symlink/hardlink enforcement failure.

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

## 1.2.0 — local deployment verified (2026-12-07)

Published Linux ELF 3d3470af... installed, PID 6771. BridgeDev maintenance/readiness and actual ChatGPT command/recovery/replay PASS. Rollback retained, policy unchanged; see CORE_RELIABILITY_20261206.md. Windows unchanged.

## 1.2.0 — qualified Linux release

Version-only rebuild of the accepted Linux core reliability milestone. See [core reliability release evidence](CORE_RELIABILITY_20261206.md#120--linux-core-reliability-release). Production remains on the approved 1.1.0 ELF; no local upgrade or Windows promotion included. Earlier pending approval entries are historical.

## OAuth-owned signed review — deployed and goal completed (v1.1.0)

The namespace-specific review launch denial was reproduced and resolved in candidate `core-review-namespace.z80RrRdw`, binding `veyl-review-artifact-v1` to `dev`/`ino`/`mode`/`size`/`mtime`/`ctime` and read-only `/usr/bin` prefix checks across restricted `1000 1000 1` UID mappings while still denying replacement executables. Qualified release SHA-256 `eff18f120dc392ef374ba5c7b5ec63b0fea7fdc59db01ca448e54575b81fdbde` and hooks `9cc98c65dbd9473afe3075317ce81138fb2598968028839ff203923c58740819`: Clippy (`-D warnings`), guarded Rust tests (`222/222` release + `222/222` hooks = `444` passes), locked V7 (`8/8`), locked M8 (`29/29`, zero skips), `oauth_goal_review.py` (`5/5` hooks including `SIGKILL` publication crash recovery + `4/4` restricted-namespace release checks), and disposable updater verification passed. With explicit operator approval, deployed transactionally with rollback of `de5c9821...` retained; production `veyl.service` runs `eff18f12...` with `VEYL_YOLO_NATIVE_SUDO=1` preserved. Persistent goal `276160a0d1e793095ba693280e33eb52` completed at revision `19` via independent Standard reviewer `veyl-review-core-eff18f120dc3` on clean Git review root `/home/onyx/Projects/veyl-core-review-eff18f120dc3` (signed proof job `ae4e8334e3a8f42a4836cda84a6731b2`, temporary reviewer disabled afterward and verified `401`). BridgeDev and live local MCP verified native sudo (`sudo -n /usr/bin/id -u` -> `"0"`), `request_id` recovery, idempotent replay, conflict denial, foreign-goal isolation, public OAuth discovery (`200`/`401`), and `VERIFY_RESULT=VALID`. External remote ChatGPT UI replay on `eff18f12...` and historical unattributed connector internal error remain unexecuted/unreproduced. No version bump, GitHub publication, or Windows work. See [core reliability](CORE_RELIABILITY_20261206.md#oauth-owned-signed-review-follow-up).

## Transport reliability — installed; BridgeDev live PASS

Exact owner-approved SHA 5fa1e9d4..., installed 1.1.0, PID 101066. Public OAuth and live native task/recovery passed, rollback retained; see CORE_RELIABILITY_20261206.md. Goal revision 9 remains blocked by formal review and historical unattributed error. No publication/version bump; Windows deferred.

## Core reliability request tracing — isolated 1.1.0 candidate

The existing ChatGPT OAuth connection ran a native YOLO task and replayed its
original receipt. The follow-up traces public HTTP/1 from TCP admission through
the response and socket close. See [the reliability receipt](CORE_RELIABILITY_20261206.md#request-and-response-correlation).
The historical intermittent connector error remains unattributed. Isolated
qualification passed 222 Rust tests per profile, warning-denied Clippy,
37 locked cases, 87 affected Python cases, six binding controls and a
disposable upgrade and rollback. BridgeDev independently passed locked V7
and transport/recovery. Production promotion requires owner approval of
release SHA-256 `5fa1e9d49cf2445d3ca6aaf12739c31cbab40e129ba733254848428ade90abe2`. Goal
`276160a0d1e793095ba693280e33eb52` still requires a formal signed review.

## Core reliability — locally installed; BridgeDev live verification PASS

Owner approved exact SHA 645d5ad0..., installed 1.1.0, PID 47419. Live 4137-byte command, request recovery/replay, owner isolation, structured limit rejection and audit verified. See CORE_RELIABILITY_20261206.md. Original intermittent connector issue unresolved; no publication/version bump. Windows deferred.

## Core reliability — BridgeDev qualification PASS; operator approval pending

Exact candidate 645d5ad0...: release/hooks Rust 200/200 each, current V7 8/8 and M8 29/29, 73 distinct repo Python and 12 adapter controls. No code changes during final verification. See CORE_RELIABILITY_20261206.md and ../BRIDGEDEV_QUALIFICATION.json. Original connector failure not reproduced. Windows deferred. Production untouched; exact candidate approval required.

## Linux boot clock readiness — locally deployed

The Linux service now waits for an enabled or active systemd-timesyncd provider before public OAuth initialization. The existing two-second clock-discontinuity and persistent rollback checks remain unchanged. No new dependencies or permanent monitoring. Guarded release Clippy, 221 Rust tests (five new clock tests), three OAuth/permission regressions, and the optimized build passed. The exact binary was deployed locally; existing authorization and native sudo were verified after restart. SHA-256: `e1a75bb648ab50fd94182ec5b25f4a919442fc767f3bb883806e3ed8b785ba91`. Physical dual-boot acceptance and formal performance equivalence remain outstanding. See [CLOCK_STARTUP.md](CLOCK_STARTUP.md). The package version remains 1.1.0; the separate GitHub publication tag is `v1.1.0-clockfix.1`, not an automatic stable-version update.

## Unified YOLO native sudo — verified and deployed (v1.1.0)

The operator requested native sudo without per-job Veyl approval when explicitly enabled with `VEYL_YOLO_NATIVE_SUDO=1`. See [candidate contract](UNIFIED_YOLO_NATIVE_SUDO.md). Follow-up source adds bounded noninteractive sudo signaling only for a `pidfd`-verified, unreaped direct child on `EPERM` inside `native_sudo` workers while preserving Standard sandboxing, `NoNewPrivileges=yes` on the gateway, and existing OS sudo policy. Verified release ELF SHA-256 `3e6b16c265c04cf9ee911668802363eee4064c11d7b5e80adcf6fe9874928a0c` and hooks ELF `fcca0d97ed4755b71eda42feeb4b7cd4e7486ba23ce8693ccdf589508c88db4c`: warning-denied Clippy (release & hooks) passed; guarded Rust tests passed `216/216` release and `216/216` hooks (`432` total, `0` failed, `0` ignored); locked V7 (`8/8`) and locked M8 (`29/29`, zero skips) passed; 18 acceptance/regression suites passed (`110` cases, `0` failures, `2` expected hook-only skips covered in hooks runs), including `native_sudo`, lifecycle/cancellation/timeout/detached-root/downgrade/concurrent/interactive/restart probes, `process_sessions`, `user_session_env`, `host_authority_discovery`, `oauth_yolo_lifecycle`, `oauth_scoped_parity`, `workspace_timeshift`, `live_100_oauth`, and `global_authorization` (`35/35`). Balanced CPU-6 AB/BA comparison against prior `v1.1.0` (`8229ca21...`, 30 core pairs, 30 post-idle pairs, 24 native pairs) passed TOST `[0.90, 1.10]` equivalence on cold start, steady p50/p95/throughput, post-idle p50/p95/throughput, RSS/PSS/`Private_Dirty`, and native `exec_command` (`+1.94%`, `0.0%` idle CPU, `0.0/s` post-idle wakeups, `-76,328` B binary). Transactionally deployed locally with persistent `VEYL_YOLO_NATIVE_SUDO=1` drop-in and synchronized `/usr/local/libexec/veyl-host-approval`; live MCP calls executed harmless sudo commands returning UID `0` without manual approval (`VERIFY_RESULT=VALID`); rollback artifacts for `1.0.0` (`bd4a6b95...`) and prior `1.1.0` (`8229ca21...`) are retained alongside BridgeDev (`MainPID=1011`).

## Veyl 1.1.0 — release qualification

Guarded release build and warning-denied Clippy passed. Six exact-binary OAuth, native execution, D-Bus, scoped isolation and persistent mode tests passed. The approved local gateway and root helper match; the installed 1.0.0 binary remains unchanged. Formal performance parity for the exact D-Bus successor remains unqualified. zsh was unavailable for the shell probe.

## YOLO host authority — live integration

The owner-approved Veyl 1.0.0 gateway is running with executable SHA-256
`80f03268e6118a56341aba713ef3b0763b5fbf79b98516b30f5b4c236fa9dea3`.
The root-owned helper and both installed binary locations match this
hash. The existing ChatGPT OAuth connection reports the corrected helper
visibility, canceled a pending privileged job, and ran `/usr/bin/id -u`
with local approval. It returned UID 0 with a verified signed receipt.
Fresh ChatGPT conversation catalog discovery awaits the account-side check.
See [YOLO host authority](YOLO_HOST_AUTHORITY.md) for evidence and rollback.
BridgeDev is active.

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


## Default workspace / TimeShift candidate

Source implementation complete; guarded local verification and AGY acceptance pending. See [WORKSPACE_TIMESHIFT_1.0.0.md](WORKSPACE_TIMESHIFT_1.0.0.md). Existing production 1.0.0 is unchanged.

## Veyl 1.0.0 live MCP corrective candidate

**PARTIAL.** Exact candidate live MCP and functional acceptance passed.
The historical post-idle p50 performance bound remains open after a
30-pair replay and a 120-pair run. Keep installation and publication on hold.

See [live MCP closure](LIVE_1.0.0_CLOSURE.md) for the exact isolated release,
qualification evidence and remaining approval gates. The installed 1.0.0
service continues running the prior release-review executable
`13f9c44dc7f378be08d570f5a7ba2bd675884879e9d5f96dc30ea8044647184f`.
The Phase 5 lock and preceding Linux release-review evidence remain valid
for their respective sources.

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

**Phase 5C local targeted PASS — 2026-12-03.** Verified archive ownership
transfer removes duplicate gzip input. 10 paired 40MiB archive installs:
additional peak gateway RSS -40908 KiB (~33%), exact byte/call/teardown
parity, no latency improvement claimed. Release
b6af766aa2d5d044f57b467be1655cf64f537f635ee100352a61978db5b07717.
Gzip negatives 4/4 on each ELF, marketplace 2/2, installer Rust 4/4,
dev/release Clippy PASS, real-provider cases 2/2 on each 5B and 5C guest,
zero skips. Both new overlays off and clean on /mnt/Games. Prior install
delay remains unresolved; 5C fresh matched RSS target met, historical
clean-page variation remains, read TOST PASS. See
[PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md). Next 5D final exact
allocator/hooks/locked/crash/deployment and full Rust requalification.
No production promotion.

**Phase 5B local PASS — 2026-12-03.** Embedded schema documents parsed on
demand; complete 99-tool compiled catalog byte-identical. Construction
ratio .6304 (CI95 .6242-.6367), ELF -353456 bytes vs 5A; HTTP, idle RSS
and startup gains not established; read TOST PASS. Exact release
f663c4267f5a9f8777227806c597ef912eb10b4e2e14ce0c3a01303bb42ac844.
202 Rust +84 integration PASS, zero skips; normal/release Clippy PASS;
corrected browser PASS and no-reload RED. Original unit-test RED retained;
corrected optional annotations expectation, rebuilt ELF byte-identical.
See [PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md) and
`../phase5-optimization/schema-5b/`. Next 5C provider-stage and residency
attribution; final allocator/hooks/locked/deployment requalification pending.
No production promotion.

**Phase 5A local PASS — 2026-12-03.** Owner restored verified NTFS
cache mount. Owned MCP response envelope optimization in core/protocol.rs;
exact candidate f61cc7f1e132d613d95e2421ec218aa63ee8dd71813612005b82575160bf470a.
30-pair HTTP discovery ratio .882 (CI95 .849-.917), 64KiB read ratio .924
(.899-.949), dashboard unchanged; strict 4KiB read TOST PASS.
RSS paired +916 KiB below tripwire; size +20472 bytes, no memory reduction
claimed. 201 Rust +39 integration tests PASS, zero skips, normal/release
warning-denied Clippy PASS. [PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md)
contains evidence and tradeoffs. Phase5 open; final allocator, hooks,
locked/crash/deployment requalification pending. Phase4 lock untouched.

**2026-12-03: Phase 4 CLOSED; Phase 5 profiling started.** Owner directed
continuation after Codex acceptance. BridgeDev mx76e6r8-a0sgyi exit0 verified
50 Codex evidence hashes, three overlay disk checks and final case receipts;
no fresh independent guest replay claimed. Two 30-pair Phase5 baseline
profiles passed read TOST, current accepted idle RSS 9822/9718 KiB; historical
RSS direction differs, no optimization attributable to a new implementation.
See [PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md). Build storage preflight
exit75 (missing expected NTFS bind mount); no source changes/builds until
authorized restoration. No production promotion.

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

Current consolidated record: [PHASE3_MILESTONES.md](PHASE3_MILESTONES.md).
**Historical local checkpoint (2026-12-03): Phase 3 CLOSED; Phase 4 functional checks 7/7 PASS (six exact frozen guest cases, three fresh current-contract browser passes; historical browser RED retained).** See [PHASE4_DEPLOYMENT.md](PHASE4_DEPLOYMENT.md). Owner-directed direct BridgeDev browser recheck confirms 99 tools, 93 eligible selections in primary YOLO and secondary Standard, exact six explicit exclusions, cancelled save and reload; configuration unchanged. Frozen case still fails readiness wait and expects historical 84/78 counts. Literal frozen-case success 6/7, historical assertion disposition remains separate; no AGY invocation. Guest disks off and clean under /mnt/Games/VirtualMachines/veyl-phase4, receipts ../phase4-deployment/. Phase 3 lock intact. No production promotion or Phase 5 work.
Use it for the latest Phase 3 progress and remaining gates; sections below retain
historical evidence rather than superseding the consolidated record.

**Latest (2026-12-03): PASS (Ready for Phase 4; RSS optimization deferred to Phase 5).** AGY independently verified `../phase3h-final/release/veyl` (`25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c`) and `../phase3h-final/hooks/veyl` (`f192b525da60bfa89f20d5d68ebb15328c012cf2052b29600b80d32d2784b52e`) built from `d710e4e0` (`359` files, no new AGY Rust edits): Clippy (`dev`/`test-hooks`/`release`), `200/200` Cargo tests, release matrix (`35/35`, `195` pass / `1` intentional skip), hooks matrix (`29/29`, `273/273`), supplemental (`6/6`, `33` pass / `4` intentional skips), V7 (`8/8`), M8 (`29/29`), `verify_marketplace_extra.py` (`10/10`), REA hardening/ELF deps, allocation ceilings (`2112/5675/10815/3308` B on `1fcb0fb1...`), and strict read TOST (`0.9758`, CI90 `[0.9246, 1.0299]`) all pass. Matched RSS (`10438 -> 12704 KiB`, `rss_nonincrease_established: false`) is preserved per owner approval in `COS_RSS_BUDGET.md` for Phase 5 optimization. Seven deferred deployment/platform checks remain mandatory in Phase 4 before any promotion.

**Prior (2026-12-02): PARTIAL / REVIEW HOLD.** Independent AGY delta review: 103/103 targeted and 29/29 pinned M8 replay tests pass. New synthetic interrupted-update recovery RED demonstrates loss of the only existing marketplace bundle; exact matched-cache RSS paired median increase +2454 KiB exceeds the +1536 KiB review tripwire. No further milestone advancement until owner disposition; new recovery defect requires repair and regression verification before Phase 3 closure. See consolidated record and ../POST_PHASE3_BUGFIX_TODO.md. No production code edits or deployment in this review.

## AGY independent Phase 3 acceptance & remediation — 2026-12-02

PARTIAL (remediated candidate `0b51bd3dcf7bffe662705204bc1f18f911ea7acb34c7e856e0497608f65d7916` release, `6a12683c2497222d5e92cb06de340c7e5f0d25daf33912e2b12c0f51243acc84` hooks, `1f3fa19ff5c5f423026ddab52faa21363a2da2de040f8feaba129622238035d3` instrumented). AGY reproduced 4 genuine defects on prior retained release `edb182f4bf3083120c1781aedce6b1bf26ac87257caa3f6c6abe2028614e7e22` (interrupted marketplace install rollback marker mismatch deadlocking policy, marketplace uninstall failing when `oauth.allowed_server_tools` / `oauth.yolo_workspace_roots` reference the provider, AWS IPv6 IMDS `fd00:ec2::254` SSRF gap, and duplicate `Mcp-Session-Id` header reflection bypass) and fixed them in `src/upstream/{mod.rs,admin.rs,installer.rs,http.rs}` with regression tests in `tests/{product_features.py,plugin_marketplace_identity.py}`. Post-fix checks passed: `dev`/`test-hooks`/`release` Clippy `-D warnings`, release Rust `199/199` (0 ignored), release matrix `32/32` suites (`186` passed, `1` intentional `cos_commands` crash skip), twice-run crash-hook matrix `26/26` suites (`257/257`, 0 skips), supplemental matrix `6/6` suites (`33` passed, `4` intentional `mutation_audit_modes_release` skips), V7 replay `8/8`, allocation matrix `4/4` (`2112/5675/10815/3308` B), and strict read TOST (`1.0177`, CI90 `[0.9809, 1.0559]`). Preserved diagnostics: `footprint.jsonl` shows `rss_nonincrease_established: false` (`10480` vs `12924 KiB` vs cold-cached `3D`; `/proc/<pid>/smaps` confirms identical `Private_Dirty` `400` vs `404 kB` and page-cache-warm `Private_Clean` fault-around) and `closure-m8-run1-intermittent-fail` hit 1 intermittent failure in `goal_runner.py::test_04_detached_pause_retry_and_cancel` before clean `closure-m8` passed `29/29`. AGY code fixes require subsequent independent BridgeDev verification; see `PHASE3_MILESTONES.md` and `../phase3e-agy-audit/`.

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

## 0.9.2-beta — post-reboot acceptance & stale foreground crash recovery repair

- **Repaired candidate:** `../release-092-r2/veyl`, SHA-256 `69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd` (test-hooks ELF in `../evidence-092-r2/veyl-test-hooks`). Fixes the operator-confirmed `SIGKILL` stale foreground route recovery defect without weakening route ownership checks: `recover_state` in `src/tailnet/managed.rs` runs only in `Node::start(&home, false)` under the exclusive `tailnet` directory flock after confirming no live socket or `tailscaled` PID, verifies `_serve` / `_serve/<current-profile>` decodes to ONLY `{"Foreground": {...}}` containing exact Veyl-owned dedicated Funnel routes (`TCP` HTTPS `443|8443|10000`, `Web` single `/` `http://127.0.0.1:<port>` pinned to `tailnet.hostname` when `managed_node=true`, `AllowFunnel` true, zero top-level `TCP`/`Web`/`AllowFunnel`/`Services`), and atomically replaces only those stale `_serve*` values with `"e30="` (`0600` temp + `fsync` + `renameat` + `fsync(dir)`). `adopt_preview`, `tailnet login` (`create=true`), `child()`, and any persistent/foreign/ambiguous route continue failing closed.
- **Physical reboot acceptance (prior approved `46516d02...` production service):** Boot ID changed `e03987cb-b75a-4d82-81ce-7df76912f023` -> `f82a2e9b-a71e-433d-815c-aa7580572b3f`. With `Linger=yes`, `veyl.service` started at `6.653s` monotonic (`00:47:10 IST`) before login (`PID 1055`, `NRestarts=0`), managed `tailscaled` (`PID 1168`, `nF8TVXtv5e11CNTRL`, `example-tailnet.ts.net.`) came online in `8.019s`, all 3 public IPv4 relays (`176.58.90.{63,145,46}`) converged in `5.778s - 9.471s`, BridgeDev (`PID 1020`, `nsfYAqLgJb11CNTRL`, `:443` `/` intact) remained unaffected, audit verified (`7620` records), TimeShift (`11` files), goals (`2`), jobs (`70` completed, `8` canceled), ChatGPT client (`642c367e...`), `native_yolo` binding, and isolated post-reboot `grant_type=refresh_token` survived cleanly.
- **Repaired candidate independent verification:** Clippy (`-D warnings`) 0 warnings; Rust tests `158/158` PASS in both default and `--features test-hooks`; `managed_tailnet.py` `6/6` exact-ELF + `6/6` test-hooks (`test_sigkill_recovers_persisted_foreground` & negative controls PASS); `28/28` locked pins + `68/68` foundational locked M1/M2/Pass2 checks PASS; `oauth_discovery_wire` (`4/4`), `independent_ports` (`2/2`), `dedicated_issuer_migration` (`2/2`), `shared_oauth` (`16/16`), `unified_lifecycle_e2e` (`6/6`), `oauth_funnel` (`4/5`, `1` tmpfs skip), `persistent_mode_switch` (`10/10`), `oauth_native` (`17/17`), `oauth_bounded_workspace` (`1/1`), `oauth_scoped_parity` (`1/1`), `oauth_scope_reauthorize` (`1/1`), `oauth_real_workspace` (`1/1`), `installed_upstreams` (`1/1`), `client_lifecycle` (`1/1`), `registry_cli` (`2/2`), `chatgpt_oauth_locales` (`1/1`), `http_header_hardening` (`2/2`), `direct_remote_boundary` (`2/2`), `timeshift` (`9/9`), `durable_goals` (`3/3`), `process_sessions` (`10/10`), `global_authorization` (`35/35`), `systemd_lifecycle.sh` & `unified_service.sh` PASS. Production (`46516d02...`), `main`, GitHub, and crates.io remain untouched awaiting exact-SHA sign-off on `69240a9e...`. See `../evidence-092-r2/ACCEPTANCE_REPORT_092_R2.md`.
- **Next-version requirements (0.9.3 — not mixed into 0.9.2-beta):** Clear YOLO authorization wording explaining persistent Linux user-level access, file modification, command execution, and security boundaries (no implication of root privileges); explicit initial onboarding choices for persistent YOLO and systemd startup.

## 0.9.2-beta — managed user-service namespace correction

Candidate `../release-092/veyl`, SHA-256 `46516d027b6f6e871c47a6ec428557faa2b108bac51fd4a065f6a20dc9883097`. Corrects the actual managed service startup failure (host root maps to overflow UID in the generated user-service sandbox). Fixed-path, invocation-bound executable attestation preserves ProtectSystem and NoNewPrivileges; the generated-unit upgrade preserves the exact old unit. Crash-recovery tests now wait for bounded kernel lease release and handle procfs exit races. Clippy, 155 Rust tests, 9 exact-ELF focused cases (including real systemd namespace with missing/stale negative controls), nested generated-unit migration/lifecycle, updater rollback, and 3 fresh test-hook crash/migration runs PASS. Prior 28 locked hashes intact; historical matrix limitations unchanged. No authenticated managed production/reboot acceptance yet. Existing fallback service and BridgeDev unchanged. See the [managed Tailnet report](MANAGED_TAILNET_2026-11-29.md).

## Managed independent Tailnet production checkpoint

The managed userspace node has an exclusive identity lease and a dedicated foreground Funnel route. The candidate can adopt a stopped preview identity in place, migrate the saved issuer and return to a system-node issuer with a fresh OAuth registry. The live preview identity and BridgeDev remain under their current owners.

Candidate `../release-managed/veyl`, SHA-256 `5ca278348730b291022b45fa924ac832adaa698310bdb66e6e622e522f2c9413`. See the [managed Tailnet report](MANAGED_TAILNET_2026-11-29.md) and release receipt. Production promotion requires exact approval, real ChatGPT acceptance on the managed service, and a physical reboot check.

## 2026-11-29 — Pre-handler transport diagnostics, :443 tombstone cleanup & ChatGPT connectivity root cause

- **Root cause proved (within local/IPv4 observability):** Live `veyl.service` (`0dbc3b3f8e1aee680e1dca20a119ab1d4ccf1a4fb84bf83e70f3437532d42ec1`, PID `208391`) on `https://example-tailnet.ts.net:10000/mcp` passes TLS 1.3 (`TLS_AES_128_GCM_SHA256`), SAN/chain verification, ALPN (`h2` & `http/1.1`), HTTP/1.0, HTTP/1.1, multiplexed HTTP/2 (`0.498 s`), `HEAD`/`GET`/`OPTIONS`/`POST`, and `Expect: 100-continue` across all three public Tailscale Funnel IPv4 relays (`176.58.90.46`, `176.58.90.63`, `176.58.90.145`), emitting `VEYL_OAUTH_HTTP` trace IDs `7..21` (`0 ms` handler time). In contrast, the identical hostname works with ChatGPT on port `443` (BridgeDev currently on `:443`, and Veyl's Nov 28 OAuth session `17602cc7...` on `:443`), while both non-standard ports `:8443` and `:10000` fail ChatGPT's cloud `oauth_config` after `~30.45 s` (`HTTP 500 {"detail":"Request timeout"}`) with zero OAuth trace entries reaching Veyl. Local OS has no IPv6 default route (`IPv6: no, unavailable in OS`), so external `AAAA` (`2a00:dd80:3e::47e`, `2a00:dd80:3e::b3a`, `2a00:dd80:3e::e2c`) reachability on `:10000` was not independently probed from this host, though `:443` shares those exact `AAAA` records. External evidence and OpenAI's custom MCP connector specification indicate OpenAI's cloud discovery service requires standard HTTPS port `443`.
- **Candidate changes (`../release-chatgpt-443/veyl`, SHA-256 `bf71791abefdf8e0ce53522723db4391c5045eb402a3960ef7a7996941c55a1a`):**
  - `src/http_common/oauth_http/diagnostics.rs` & `src/http/mod.rs`: Added separate bounded opt-in `TransportDiagnostics` (`VEYL_OAUTH_HTTP_TRACE=1`, capped at 128 events, static strings only: `VEYL_OAUTH_TRANSPORT event=<...> id=<...> detail=<...>`) logging `tcp_accept`, `busy_drop`, `non_oauth_route`, and Hyper `http_error` (`timeout`, `incomplete`, `body_aborted`, `parse_or_io`) without altering the 128-slot `VEYL_OAUTH_HTTP` budget, plus a concise stderr compatibility notice when binding non-443 Tailscale Funnel ports (`8443`/`10000`).
  - `src/tailnet/oauth_provider.rs` & `src/serve_cmd.rs`: Added `clear_retired_veyl_443_tombstones` invoked only by `veyl serve change-funnel-port --public-port 443 --yes`; safely clears leftover disabled Veyl `:443` placeholders (`/veyl/*`, `/veyl-oauth/*`) via `If-Match` CAS when `/` and all foreign handlers are absent, while refusing fail-closed if BridgeDev `/` or any foreign `:443` handler is present.
  - Verified against `release-chatgpt-443/veyl` (and `--features test-hooks` build where required): `guarded_cargo.py clippy --all-targets -- -D warnings` (0 warnings), `guarded_cargo.py test -- --test-threads=1` (153/153 pass in both dev and `test-hooks`), `test_guarded_cargo.py` (6/6), 28/28 locked pins + `locked_two_mode_v7.py` (8/8), `global_authorization.py` (35/35), `oauth_discovery_wire.py` (4/4), `independent_ports.py` (2/2), `dedicated_issuer_migration.py` (2/2), `shared_oauth.py` (16/16), `unified_lifecycle_e2e.py` (6/6), `oauth_funnel.py` (4/5 + 1 host tmpfs skip), `connection_code.py` (3/3), `oauth_native.py` (17/17), `oauth_bounded_workspace.py` (1/1), `persistent_mode_switch.py` (10/10), `client_lifecycle.py` (1/1), `registry_cli.py` (2/2), `chatgpt_oauth_locales.py` (1/1), `http_header_hardening.py` (2/2), `direct_remote_boundary.py` (2/2), shell suites (`unified_service.sh`, `systemd_lifecycle.sh`, `unified_updater.sh` PASS), `performance_monitor.py` PASS (`10,304 -> 10,864 KiB` RSS, `8,238 -> 8,732 KiB` PSS, `30.0 ms` CPU), and matched benchmark (`10,412 KiB` idle RSS vs BridgeDev `169,932 KiB`; `read_file` p50 `0.328 ms` vs `4.916 ms`). See `../ROOT_CAUSE_REPORT_2026-11-29.md`.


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

## 2026-11-29 — Prior boot readiness candidate

- Installed Veyl failed after host boot; shared OAuth proxy routes persisted without a listening backend. Candidate fixes independently reproduced transient Tailscale startup readiness failure, 15/15 shared OAuth tests pass; exact binary and additional native YOLO/job test outcomes in [boot readiness report](BOOT_READINESS_2026-11-29.md). Existing historical OAuth assertion still fails on both binaries; three migration skips. Actual reboot cause, stale-route mitigation, live reconnect, and full acceptance remain open. Do not promote or alter production without operator approval. CoS source analysis is the subsequent milestone.

## 2026-11-29 — 0.9.1-beta performance checkpoint

- Base: published and installed 0.9.0-beta commit `71a4db3899f6430c0be911bf1bba6aa700d1adf8`. Isolated successor, not deployed. Explicit user request for 0.9.1; retain beta classification until stable acceptance. No new dependencies or authorization, audit, session lifetime, job durability changes.
- Browser: visibility-aware single refresh timer, error backoff, adaptive polling (10 s overview/settings, 2.5 s idle activity/jobs, 1 s active/traced), unchanged-row reuse, in-place telemetry updates. TUI idle activity/jobs refresh at 5 s, audit at 10 s, active/trace retains fast updates; explicit refresh remains. Activity snapshot borrows completed records and moves serialized values. Fixed stale mutable product suite count 106 -> 116 and strengthened manual-provider assertions; locked acceptance lab untouched.
- Live 0.9.0-beta baseline PID 593140: RSS 13496 KiB, PSS 9708 KiB, CPU delta 0 over 5 seconds. Matched disposable browser benchmark (mx11729x-msdpjd): 11 s overview status requests 2 -> 1, 10 s activity and trace requests 10 -> 4 each, overview DOM child-list mutations 16 -> 0, activity DOM child-list mutations 330 -> 0, hidden timer stopped. Gateway CPU 30 ms -> 30 ms, final RSS 6916 -> 7136 KiB, PSS 4323 -> 4984 KiB; browser CPU task time varied and did not show a reproducible saving. Earlier intermediate build produced 66 -> 11 ms activity task time, not repeated by final build. Do not claim sustained CPU/RAM reduction; proven benefit is reduced polling/DOM churn with bounded idle refresh trade-off.
- Final ELF `../release-final/veyl`, version 0.9.1-beta, SHA-256 `d803266de9158960f82dd56afbd338ccf782039a8cddc08f02f11ff75b909d24`; guarded build mx1152m5-pnt8cs PASS. Exact release regression mx11740q-js0zzj 46/46 PASS; guarded Rust all targets 153/153 and Clippy -D warnings PASS mx117euh-zjuss8. Benchmark PASS; concurrent browser launch timed out during compilation, serial real browser rerun mx1199mq-d5nbdh PASS including pairing, all routes, permissions, desktop/mobile, keyboard and design. Earlier dynamic jobs invocation lacked explicit monitor alias; final exact alias test passed. Nonfatal OAuth fixture ResourceWarnings remain.
- No installation/publication before exact operator acceptance. Production 0.9.0-beta and BridgeDev unchanged. Full historical matrix, independent high-risk review, further provider and privileged/autonomous acceptance still outstanding.

## 2026-11-29 — Operator-approved visual direction, final 0.9 beta build

- Removed the header's Local gateway subtitle as requested. No other production asset or runtime code changed from the refined UI source manifest.
- Guarded release build PASS (mx10c7kb-nvffe0, exit 0); version 0.9.0-beta; exact ELF `../release-ui-approved/veyl`, SHA-256 `0b3b21de8f00a4771b91c1bf5db5b04a33b19d3ff3a77fbe805400d2fb4c5a62`.
- Exact ELF verification (mx10ecrx-rt6zcs, exit 0): real browser pairing, final brand assertion, desktop/mobile layouts, keyboard navigation, theme and client permission controls PASS; marketplace authentication/negative URL and real Sequential Thinking tests 2/2; global authorization 9/9; shared OAuth 12/12; unified lifecycle 6/6; client lifecycle 1/1; registry 2/2. Source preview 1/1, JS syntax, package file listing offline and binary checksum PASS. Nonfatal shared OAuth fixture ResourceWarnings remain. Earlier unchanged subsystem evidence retained, not a fresh full locked matrix.
- Await exact binary approval before installing or promoting main/publishing. Production remains 0.8.1-beta; BridgeDev unchanged. New provider integration reviews, independent high-risk acceptance, live autonomous model-provider and privileged controller gates remain open. No stable designation.

## 2026-11-29 — UI refinement, source preview (pending operator review)

- Revised the 0.9 dashboard from repeated elevated cards to a compact Pico/Primer-inspired operator console: neutral GitHub-style surfaces, blue navigation/focus, semantic green primary actions, integrated two-column telemetry, quick-access links, flatter settings and inventory rows. No JS, API, permission or provider changes. The complete 116-entry catalog is retained.
- Preserved 429 pre-refinement HTML elements/attribute sets and all 143 original IDs; preview fixture metadata corrected to avoid undefined labels. Source preview and 12 visible synthetic routes passed real desktop/mobile browser checks, details dialog, quick navigation and theme toggling; OAuth pairing is not exposed by the synthetic fixture and must be checked in the final compiled acceptance suite.
- This is a source-preview iteration, not a rebuilt/deployed release. Prior staged binary d4517e61... is unchanged; prior source versions of the six changed files plus its manifest and receipt are retained and hash-verified under `../ui-v1-snapshot`. Rebuild and run the full embedded-dashboard browser suite on the exact final design after operator visual acceptance.
- Product Design Work workflow unavailable; direct implementation using references. No production services, policy, BridgeDev, version or publication changes.

## 2026-11-29 — 0.9 dashboard and marketplace operator preview

- Isolated successor worktree `release-0.9-ui/source`; preserved and verified all 248 files of the previous 0.9 baseline before editing. Exact staged release `../release-marketplace-scoped/veyl`, version 0.9.0-beta, SHA-256 `d4517e61db3e6959ee4e582c50cc455af9038800a3a5d650067ac6b8496c2008`.
- Full plain HTML/CSS/vanilla JS visual redesign, 13 routes, original 143 IDs and 371 original elements/attributes retained. No new frontend or Rust dependency. Three grouped navigation sections, responsive cards, status pills, native details drawer, thermal indicators, dark/light theme. Real browser pairing/navigation/permissions and new design contract PASS at 1280 and 390 px. Preview HTTP boundary PASS.
- Catalog 106 -> 116 entries. New AST/LSP, memory, sandbox and infrastructure entries are manual-reviewed configurations; archived database references are explicitly identified. Existing catalog entries retain their original IDs. New Sequential Thinking 2.1.1 recipe pins npm root SHA-512 and resolves integrity-checked dependencies without lifecycle scripts. Real disposable install, YOLO discovery, Standard denial, explicit grant, real tool call PASS. YOLO intentionally discovers enabled providers; installing a new provider changes available YOLO tools even without editing explicit grants.
- Scoped npm URL correction allows a literal @ only in the exact official registry path, retains credential/other-host rejection. Real HTTP marketplace CSRF/auth/negative URL test PASS including userinfo and invalid scoped URLs. Source unit assertion added but not separately executed. First installation failed at old URL validation; next revealed an incorrect YOLO test expectation; both resolved. No changes to runtime sandbox or policy.
- Preview on localhost:7333 (synthetic, read-only); source assets in `src/http/dashboard/`. Product Design full Work workflow unavailable; original CSS written directly against the supplied brief. Actual provider runtimes other than Sequential Thinking not newly validated. Earlier 0.9 acceptance evidence inherited for unchanged code, not a complete rerun. No production install/restart, permissions, package installation, main promotion, publication or version bump. Await exact operator approval and independent security review.

## 2026-11-29 — 0.9.0-beta operator-test candidate

- Isolated worktree, pending exact operator approval. Release `../release-final/veyl`, SHA-256 `a2727d7a03c56b0e82ba1343b272d524771b528d7f472a2e5367e2d27ca8389b`. All changes from the verified local parity-final baseline retained.
- Unified lifecycle: systemd ownership verified through either managed installed executable when bytes match; stale/overridden units and mismatched binaries refused. MCP service status selects the unified service; dashboard/TUI integration uses actual runtime and verified shared or dedicated LocalAPI routes. Read-only route queries do not mutate Tailscale. Expanded REA Maven/Gradle and NuGet metadata workspace inputs require separate opt-in and fresh OAuth approval; old bindings do not widen.
- Exact final ELF: unified service and unprivileged-job boundary PASS; shared OAuth 12/12, unified lifecycle 6/6, real upstream workspace 1/1, scope reauthorization 1/1, scoped parity 1/1, atomic batch 1/1, global authorization release 9/9, bounded goal runner 5/5, durable goals 3/3, TUI 1/1, browser pairing/responsive grants/dashboard navigation PASS, dashboard preview 1/1, client lifecycle 1/1, registry 2/2, isolated custom-port update and automatic rollback PASS. Guarded Clippy all targets with warnings denied and Rust tests 153/153 PASS. Historical locked pins unchanged; full historical matrix not rerun. Test invocation with an extraneous positional binary argument stopped after goal_runner; corrected environment-based invocation passed. Shared OAuth test fixture emitted nonfatal ResourceWarnings.
- Actual root-controller/leased privileged jobs and live autonomous model-provider turns are not accepted: non-root/no capabilities/NoNewPrivileges verified instead, bounded controller verified with local deterministic adapters. No root authorization, provider credentials, production scope changes, installation, restart, GitHub push, crates.io publication or BridgeDev change. Crate file listing verified offline; package publish not attempted. Independent high-risk review and operator hands-on acceptance remain required before stable designation.
- Receipt: `../VERIFICATION-0.9.json`; source manifest `../SOURCE_SHA256SUMS-final`. Production stays at parity-final 0.8.1-beta pending exact approval.

## 2026-11-29 — parity-final installed locally

- Exact operator-approved ELF `a8d57a263e9cfa76e5c2531f8ffbf8fcd2c5207b59eba8d83bc85e187b760b3d` installed by native updater (`mx0wppp9-fw5ce0`, exit 0). AGY manifest used a relative directory path; first attempt refused without mutation. Separate `../release-parity-final-install` bundle uses bare `veyl` checksum entry, byte-identical ELF. Rollback `~/.veyl-update-backups/bce684c89b054f477cfcf3b336591d3e` retained. Six aliases and running PID 551149 verified. Policy bytes unchanged; BridgeDev PID 288570 unchanged. No GitHub/crates.io changes.
- ChatGPT OAuth, Codex and AGY authenticated native YOLO commands succeeded; live REA, Rust Anything and Node Utils succeeded. Installed ELF passed isolated scope reauthorization, atomic batch edit and actual provider workspace tests (3/3), TUI and dashboard HTTP; audit VALID 3992 records. Receipt `../PARITY_FINAL_DEPLOYMENT_RECEIPT.json`. Independent prior verification `../bridge-acceptance-final/VERIFICATION.json`; historical locked jobs 8/9 due to out-of-scope fixture (not timing), separate scoped tree cancellation/timeout pass. Full historical matrix and every new crash boundary not independently rerun.
- Optional scopes and fresh ChatGPT pairing still require local operator consent and actual connector discovery/trial. Existing grants preserved. BridgeDev remains untouched; operator alone handles retirement.

### Pre-install AGY candidate report

- **Candidate binary**: `../release-parity-final/veyl` (`veyl 0.8.1-beta`, `13M`, SHA-256 `a8d57a263e9cfa76e5c2531f8ffbf8fcd2c5207b59eba8d83bc85e187b760b3d`, manifest `../release-parity-final/SHA256SUMS`; source manifest `../SOURCE_SHA256SUMS-parity-final`). No production installation, restart, live state change, Git commit/push, version bump, or BridgeDev change performed.
- **Root-cause fixes implemented and verified**:
  - `src/upstream/admin.rs`, `src/http/mod.rs`, `src/http/operator.rs`, `src/serve_cmd.rs`: `veyl mcp-servers` now accepts omitted `--config` (defaulting to canonical `~/.local/state/veyl/clients.json`), validates migrated `state_dir` subdirectories under `~/.local/state/veyl` (including production `oauth-shared-443`), refuses unconfirmed edits to initialized OAuth state without `--reauthorize`, and implements two-phase `@oauth-scope-rebind` / `oauth_scope_rebind` transactional reauthorization (both live via `control.sock` + `PolicyCache::accept_reauthorized_oauth_scopes` and stopped/recovered via `recover_oauth_scope_rebind`) without deleting `oauth-state.json` or invalidating static clients, jobs, or existing registrations.
  - `src/core/oauth.rs`, `src/core/oauth/persistence.rs`, `src/http_common/oauth_http.rs`, `src/http_common/oauth_http/durable.rs`, `src/http/oauth.rs`, `src/http/admission.rs`: Added persistent per-family `YoloOptionalScope` (`timeshift_retention_count`, `workspace_roots`, backward-compatible with legacy snapshots lacking the field) bound to the exact `scope_fingerprint`-verified approval in `local_consent_with_generation`. Pre-existing OAuth tokens never silently inherit newly added optional scopes across reauthorization, refresh, or restart; narrowing (`oauth-timeshift`, `oauth-timeshift off`, `oauth-unworkspace`) immediately clamps or revokes active grants.
  - `src/local_cli.rs`: `veyl connect` interactively displays optional TimeShift retention and approved upstream workspace folders (`rea`, `rust-anything`) on stderr before confirmation.
  - `src/http/mod.rs`: `tools/list` for persistent unified OAuth now advertises `rewind`, `rewind_restore`, and `rewind_clear` alongside batch `edit_file` and authorized upstream tools (`rea__*`, `rust-anything__*`, `node-utils__*`) when explicitly approved and configured; `oauth_timeshift_limit` enforces the per-family minimum against live policy.
- **Verified checks on this candidate**:
  - Guarded Clippy `--all-targets -- -D warnings` and `--features test-hooks -- -D warnings`: 0 warnings.
  - Guarded Rust tests (`guarded_cargo.py test -- --test-threads=1` and `--features test-hooks`): 153/153 passed (47 lib, 84 bin, 3 `bridgedev_parity_and_nightshift`, 9 `gate3_operator`, 6 `onboarding`, 4 `pass2_mutation`).
  - `tests/test_guarded_cargo.py`: 6/6 passed.
  - New `tests/oauth_scope_reauthorize.py` (`OAUTH_SCOPE_REAUTHORIZE_PASS`): verified `oauth-shared-443` state_dir support, fail-closed rejection without `--reauthorize`, live and stopped `--reauthorize --yes`, non-widening of prior OAuth tokens across refresh/restart, interactive PTY `veyl connect` scope display/decline/approval, `tools/list` discovery (`edit_file` batch `edits`, `rewind*`, `rea__*`, `rust-anything__*`, `node-utils__*`), batch mutation + TimeShift checkpoint + approved upstream execution, immediate narrowing/revocation, and selective `veyl disconnect` preserving new registration, static `dev` client, job history, and `veyl audit verify`.
  - Release parity/security/lifecycle runs on `../release-parity-final/veyl`: `oauth_scoped_parity.py` (`OAUTH_SCOPED_PARITY_PASS`), `parity_batch_edit.py` (1/1), `oauth_real_workspace.py` with host bundles (`REAL_REA_AND_RUST_ANYTHING_OAUTH_WORKSPACE_PASS`), `installed_upstreams.py` (1/1), `client_lifecycle.py` (1/1), `registry_cli.py` (2/2), `unified_updater.sh` (`UNIFIED_LIVE_UPDATE_CUSTOM_PORT_PASS`, `UNIFIED_AUTOMATIC_ROLLBACK_PASS`), `unified_service.sh` (`UNIFIED_SYSTEMD_SERVICE_PASS`), `systemd_lifecycle.sh` (PASS), `unified_lifecycle_e2e.py` (6/6), `connection_code.py` (3/3 vs pre-persistent `0.8.1-beta` baseline including real headless browser callback), `persistent_mode_switch.py` (10/10), `oauth_upstreams.py` (3/3), `oauth_commands.py` (2/2), `oauth_bounded_workspace.py` (1/1), `test_dashboard_preview.py` (1/1), `workspace_dashboard.py` (2/2), `context_and_system.py` (3/3), `git_tools.py` (3/3), `timeshift.py` (9/9), `durable_goals.py` (3/3 on standalone rerun after an initial parallel-load 2s cancellation wait reported `uncertain`), `process_sessions.py` (10/10), `dynamic_jobs.py` (5/5 with monitor wrapper), `extensions_and_proposals.py` (3/3), `product_features.py` (9/9), `linux_features.py` (17/17 with monitor wrapper), `tui_operator.py` (1/1), `permission_modes.py` (3 pass, 2 skipped), `unified_yolo.py` (5 pass, 3 skipped), `http_header_hardening.py` (2/2), `direct_remote_boundary.py` (2/2), `chatgpt_oauth_locales.py` (1/1), `oauth_funnel.py` (4 pass, 1 skipped host-tmpfs), plus `tests/global_authorization.py` (35/35 against staged `test-hooks` build).
  - Historical notes: `oauth_yolo_lifecycle.py` fails 1 legacy assertion expecting `process_start` absent from `tools/list` (`test_standard_default_yolo_isolation_and_broad_protections` line 185, 2/3 other subtests pass); `gate3_runtime.py` fails on retired `--mode full`; `prepare_locked_artifacts.py` verified 28/28 locked pins (`19/28` locked executables passed: the 8 retired legacy multi-mode suites failed as expected, and `acceptance_pass2_jobs/locked_durable_jobs.py` hit 1 timing flake waiting for `child_pid` out of 9 subtests).

## 2026-11-29 — scoped OAuth parity candidate installed locally

- Operator approved exact ELF `eba483d137f15ff9988aa73c9986c81fb72084442be07579b15c0599f3cb246b`. Native updater exited 0 (`mx0uunvm-0fnlt9`); all six installed aliases and running PID 518405 match the approved ELF. Rollback retained at `~/.veyl-update-backups/20499b5f8fb71f03eee8eab10c893820`. Policy checksum unchanged, updater journal absent, BridgeDev PID 288570 unchanged.
- ChatGPT OAuth, Codex and AGY real YOLO command execution passed. Live REA, Rust Anything (6 Python files, 0 parse errors), Node Utils calls passed. Installed binary reran batch edit, OAuth scoped TimeShift and actual provider workspace contracts in disposable environments (3/3), TUI and dashboard HTTP passed. Audit VALID (3930 records). Receipt `../LOCAL_DEPLOYMENT_RECEIPT.json`.
- Current OAuth permissions deliberately unchanged; new scoped capabilities not activated in existing binding. Connected ChatGPT tool schema still advertises legacy edit_file arguments. Independent migration acceptance, existing-pair scope reauthorization, connector schema refresh and public release synchronization remain pending. No BridgeDev removal or publication authorized.

### Pre-install verified candidate

- Source `~/.local/share/veyl-development/candidates/parity-workflow/source` preserves verified installed updater-fix. New exact ELF `../release-scoped/veyl` SHA-256 `eba483d137f15ff9988aa73c9986c81fb72084442be07579b15c0599f3cb246b`.
- Atomic edit_file batches of 1–64 exact replacements with optional SHA-256 guard and dry-run, one audited publication, all-or-nothing validation. Legacy single edit retained. New OAuth YOLO provider folders explicitly pinned to durable identity; reviewed REA Python-bytecode/Rust-binary and Rust Anything analyze only, read-only projection. Opt-in workspace TimeShift with grant-family ownership and guarded restore; separate from native preset. Existing policy bindings unchanged by default.
- Local-only pre-pair scope commands refuse any live or initialized OAuth binding; existing-pair scope changes need a safe reauthorization workflow. No live grants widened, no production restart or installation. TimeShift is workspace-scoped native text only. Independent BridgeDev retirement acceptance remains pending.
- Guarded release build PASS; initial new test assumed mandatory isError property on successful provider result, corrected the fixture to match MCP optional isError with positive content assertions. Scoped parity PASS including refresh/restart, family isolation, stale and protected-path refusal; real installed REA/Rust Anything copy host-input and replaced-root denial PASS. Batch edit PASS; release global authorization 9/9, static TimeShift 9/9, workspace 4/4, lifecycle 1/1, registry 2/2, shared OAuth 12/12, unified lifecycle 6/6, durable goals 3/3, goal runner 5/5, context 3/3, TUI 1/1, real browser pairing/responsive grants/keyboard PASS; Clippy -D warnings PASS. Shared OAuth fixture emits non-fatal ResourceWarning for unclosed handles. Raw process receipts `../VERIFICATION.json`. Exact candidate requires explicit approval; do not install earlier `../release/veyl` as the final scoped candidate.

## 2026-11-29 — updater repair installed locally

- Operator explicitly approved exact ELF `d147da3176d1bc8450eff2089c430280be32852daf511238ba89971dc33f6629` for local installation and post-deployment verification. Native updater completed with the absolute verified bundle path, no manual service stop/start; initial relative-path invocation was refused before mutation. Rollback bundle `~/.veyl-update-backups/a477ecf8771802ace52c246ab86f7288` retained. All six binary paths and running PID 503766 match approved ELF; policy checksum unchanged; no active updater journal remains. BridgeDev PID 288570 unchanged.
- Live ChatGPT OAuth persisted in YOLO; Codex and AGY authenticated and each executed a real YOLO command with exit 0. REA artifact inspection, Rust Anything analysis of six Python files, Node Utils SHA256, TUI PTY open/quit and dashboard HTTP all passed. Audit VALID, 3748 records. Receipt `../LOCAL_DEPLOYMENT_RECEIPT.json`. GitHub/crates.io and canonical main were not changed (local-only approval). Upstream OAuth workspace delegation and ephemeral-port live updater support remain open.

### Pre-install verified candidate

- Corrected release ELF: `../release-verified/veyl`, SHA-256 `d147da3176d1bc8450eff2089c430280be32852daf511238ba89971dc33f6629`. Guarded release build and private unified systemd update suite exited 0 (`mx0trziv-8aklvw`): active-job refusal, overridden-unit refusal, live update on custom fixed port, automatic rollback from a deliberately broken binary.
- Legacy updater suite exited 0 (`mx0tubna-6fpugh`): portable update, interrupted transaction recovery, active-job blocking, live legacy systemd upgrade and failed-start rollback. Guarded Clippy -D warnings, service/updater unit tests 13/13, all three multicall alias identities, dynamic jobs 5/5, global authorization release 9/9 and client lifecycle 1/1 passed (`mx0tu47c-a0vp92`); Linux features 17/17 passed using a real monitor symlink (`mx0tv0jm-lf21ju`). Independent locked pins verified unchanged (`mx0tumcl-elm0ll`); historical full matrix not rerun.
- VM shutdown restored ~6.3 GiB available RAM; production remained untouched throughout. Existing service and all three registrations remained active in YOLO, audit VALID. Exact candidate approval required before promotion; no version bump. OAuth-only ephemeral listener live update remains refused; OAuth upstream host folder delegation is not included in this checkpoint. Full production OAuth/Tailscale restart must be verified after authorized installation.

### Earlier updater repair checkpoint (superseded by verified ELF above)

- Exact installed client-lifecycle source copied and verified (242 entries). Worktree `~/.local/share/veyl-development/candidates/updater-fix/source`.
- Unified updater now resolves the generated `veyl.service` or compatible legacy unit, rejects an alternate active unit, drop-ins, stale manager configuration and mismatched executable; retains service-kind sidecar for recovery without changing the legacy journal schema. Fixed listener is verified against the live runtime before stop. Ephemeral listener live updates remain explicitly refused.
- First isolated release build `e51a7032262ead90865e038b9198efb3d08e10e3f43a64dc5a730bb3562aeaeb` passed active-job and overridden-unit refusal but failed restart/rollback readiness: the normal runtime receipt is published only after the journal commits. **Do not install that ELF.** Patched source now verifies the actual process's fixed loopback listening socket before journal commit, with guarded `cargo check --bin veyl` PASS (`mx0tob0d-an85ad`). A fresh release build and full isolated `tests/unified_updater.sh` rerun are required before acceptance.
- Test harness preserves `veyl-monitor` alias via `.absolute()` instead of `.resolve()` in dynamic_jobs.py and linux_features.py. Actual installed symlink regression passed (`mx0topsm-twybn2`).
- Host Windows VM active (~6 GiB RSS), available RAM ~0.5 GiB with memory/I/O pressure. No additional release build or production restart undertaken. Current production still client-lifecycle ELF `048e7427c57e32ff51a21a287c9683d941baa7948769a761f5770f36ec51b5f0`, YOLO and three client registrations intact. REA/Rust Anything host workspace delegation for unified OAuth remains a distinct open scoped-authorization change; do not bypass sandbox or broaden grants. Public release synchronization remains pending.


## 2026-11-29 — client lifecycle and dashboard candidate

- Live old static ChatGPT registration removed via audited, validated candidate command; remaining Codex/AGY static and ChatGPT OAuth grants unchanged. No service restart. Audit VALID (3510 records at removal); actual connected OAuth system_info reports yolo and persistent_connection=true.
- Bare `veyl mode` one-line behavior preserved. Top-level help now includes `mode`, `disconnect`, `update`; `disconnect ID` uses established single-client revoke path, explicit confirmation and exact/unambiguous identity. Legacy managed logout unchanged. `clients remove ID` requires disabled Standard static identity, refuses config references and active/uncertain jobs, retains audit disable tombstone.
- Local dashboard groups active OAuth/static entries before revoked entries, labels Disconnect/Remove explicitly, excludes disabled clients from editable tool grants and identifies OAuth pairing separately.
- Exact candidate ELF SHA-256 `048e7427c57e32ff51a21a287c9683d941baa7948769a761f5770f36ec51b5f0`. Guarded build, live disposable client lifecycle 1/1, registry 2/2, authorization 9/9, real browser pairing, global mode, disconnect/remove, responsive tabs/keyboard passed. Earlier build caught type mismatch; first removal test caught structural-key false positive; both corrected and rerun. Live installed one-line binary TUI PTY verified; isolated TUI suite passed on earlier candidate with identical TUI source.
- Actual OAuth Veyl native command exit 0, REA inspect_rust_binary on /usr/bin/true and Rust Anything analyze on /usr/lib/python3.14/json succeeded. All upstream probes ready. Arbitrary host workspace paths remain unavailable to sandboxed upstreams without an explicit provider input grant; no grants widened.
- New candidate staged, not installed/published. Existing unified updater service detection bug remains; no release version bump or overwrite. Exact candidate requires operator acceptance.


## 2026-11-29 — one-line mode candidate and local r8 upgrade

- Published r8 (commit `71c6421`, ELF `d2419ee9af7450551b3ba118a8922a8ff03681025ce5b1e185a11c1e849eabf7`) installed in both user bin directories; all aliases verified. Production service active PID 468443, policy bytes unchanged, all three static clients and one active OAuth family remain YOLO, audit VALID. Thirty signed job receipts terminal (26 completed, 4 canceled). Rollback retained at `~/.veyl-update-backups/eb92f1f45a8131f2ac13a007599622ad`.
- Updater defect: legacy `mcp-gateway.service` lookup rejects an active unified `veyl.service` as foreground. For the approved r8 installation only, verified idle state and held policy admission lock while stopping the exact user service, ran the native checked local-bundle updater, and restarted the original service. No changes to the service unit, BridgeDev, permissions or jobs. The updater defect remains open.
- New isolated candidate `mode-one-line`: remove automatic `mode` -> `mode list` normalization; bare `veyl mode` prints exactly `Yolo` or `Standard`, including fresh state. `veyl mode list` preserves detailed per-client state. Global mode semantics and all existing validation unchanged.
- Candidate ELF SHA-256 `3eae5c6ff51721c816abfcef4a26849e17fe3f6ecc73868fbb54ac6b32387b4e`; guarded release build, registry 2/2, global authorization release-only 9/9, Rust onboarding 6/6, live read-only candidate `mode` output `Yolo`. Initial fixture failure revealed CLI normalization and was fixed; rerun passed. Pending explicit acceptance of this exact candidate; no new publication/version bump/install.


## 2026-11-29 — Final connect-r8-authorization release candidate & verification

Candidate source in `~/.local/share/veyl-development/candidates/connect-r8-authorization/source` (base `a52f470ee1a0b6428198bbeeb5abdf2e883b44fd` over r7 baseline). Version remains `0.8.1-beta`. No commit, push, install, or production deployment performed.

- **Operator-approved build-guard update**: Removed the 38 GiB minimum build-admission requirement (`START_FREE`) from `tests/guarded_cargo.py`, `tests/test_guarded_cargo.py`, and `AGENTS.md`, while retaining the 15 GiB emergency cutoff (`STOP_FREE`), shared `guarded-cargo.lock`, serial offline `--locked -j 1` execution, and 0.5 s resource monitoring.
- **Authorization, stale-decision, recovery, and init repairs**:
  - Live CLI `global_mode` (`src/mode_cli.rs`, `src/http/mod.rs`, `src/mode_cli/transition.rs`, `src/http/operator.rs`) now reads and sends `expected_generation` and `expected_policy_sha256` preconditions and validates `AuditPhase` imports and `last_interrupted_global_generation` after parsing `settings.audit_log`. Stale/held competing requests return HTTP 409 (`"Stale global authorization decision; inspect current mode and retry"`).
  - Live quarantined OAuth recovery (`src/http_common/oauth_http.rs`, `src/http_common/oauth_http/durable.rs`) allows live `recovering && Standard` transactions (`state.failed == true`) to reload and verify `oauth-state.json` via `Durable::recover_global` (preserving clock, binding, checksum, audit, and `interrupted == "global_mode"` checks), publish Standard mode cleanly, clear deliveries/poison state without daemon restart, and keep quarantine intact on any verification failure.
  - `veyl init` (`src/local_cli.rs`) now initializes `"default_mode": "standard"` consistently with `ensure_minimal_empty_registry`.
  - Candidate regression suite (`tests/global_authorization.py`) covers stale `HeldControl` race rejection, real `.oauth-admission-lock` (`LOCK_SH`) 3-case boundary tests (elevation kill, downgrade kill, and live quarantine recovery with `--release-only` support), `--workspace-jobs` and `XDG_RUNTIME_DIR` runtime scope isolation, and `"@global-authorization"` marker compatibility.
- **Release artifact & checksums**:
  - Executable: `../release-0.8.1-beta-connect-r8/veyl` (`veyl 0.8.1-beta`)
  - Executable SHA-256: `d2419ee9af7450551b3ba118a8922a8ff03681025ce5b1e185a11c1e849eabf7` (manifest: `../release-0.8.1-beta-connect-r8/SHA256SUMS`; source manifest: `../SOURCE_SHA256SUMS-0.8.1-beta-connect-r8`).
- **Verified checks**:
  - Guard unit tests (`tests/test_guarded_cargo.py`): `6/6` pass.
  - Guarded Clippy (`--all-targets -- -D warnings`) and `--features test-hooks -- -D warnings`: `0` warnings.
  - Guarded Rust unit & integration tests (both default and `--features test-hooks`, `--test-threads=1`): `152/152` pass (`46` lib, `84` bin, `3` `bridgedev_parity_and_nightshift`, `9` `gate3_operator`, `6` `onboarding`, `4` `pass2_mutation`).
  - Authorization & contract suites: `tests/global_authorization.py` (`35/35` with `test-hooks`; `9/9` `--release-only` on release ELF), `../bridge-authorization-contract.py` (`6/6` on both), `../bridge-durable-boundary.py` (`3/3` on both).
  - Release-ELF OAuth, lifecycle, service, updater, TUI, and upstream suites: `persistent_mode_switch.py` (`10/10`), `connection_code.py` (`3/3` with `0.8.1-beta` baseline), `shared_oauth.py` (`12/12`), `chatgpt_oauth_locales.py` (`1/1`), `unified_lifecycle_e2e.py` (`6/6`), `registry_cli.py` (`2/2`), `installed_upstreams.py` (REA & Rust Anything pass), `unified_service.sh`, `systemd_lifecycle.sh`, `updater_lifecycle.sh` (with hardlinked multi-call aliases), `linux_features.py` (`17/17`), `dynamic_jobs.py` (`5/5`), `durable_goals.py`, `goal_runner.py`, `process_sessions.py`, `tui_operator.py`, `http_header_hardening.py`, `timeshift.py`, `permission_modes.py`, `extended_jobs.py`, `job_streams.py`, `product_features.py`, `git_tools.py`, `activity_features.py`, `context_and_system.py`, `direct_remote_boundary.py`, `durable_identity.py`, `durable_identity_loopback.py`, `oauth_jobs.py`, `oauth_commands.py`, `oauth_interactive.py`, `oauth_native.py`, `oauth_upstreams.py`, `oauth_bounded_workspace.py`, `oauth_managed_login.py`, `unified_oauth_yolo.py`, `oauth_funnel.py`, `extensions_and_proposals.py`, `upstream_workspace.py`, `upstream_workspace_jobs.py`, `workspace_dashboard.py`, `runtime_bundles.py`, `unified_yolo.py`, `platform_probe.py`, `test_dashboard_preview.py` (`1/1`), `test_chatgpt_plugin_package.py` (`3/3`) — all passing.
  - Locked acceptance pins (`28/28` SHA-256 verified): `19/28` suites pass; `9` historical suites (`locked_durable_jobs.py` `test_08`, `locked_full_file_tools.py`, `locked_migration_safety.py`, `locked_persistence_policy.py`, `locked_audit_anchors.py`, `locked_permanent_permissions.py`, `locked_broad_gateway.py`, `locked_yolo_service.py`, `locked_mode_suites.py`) and historical `locked_three_modes.py` (`0/6`) fail only on superseded 0.7.0 `FULL`/broad/legacy cases documented in `LEGACY_FAILURES.md`.
  - Pre-existing historical test discrepancies (unrelated to connect-r8): `oauth_yolo_lifecycle.py` (`2/3`; asserts `'process_start' not in tools_b` under old BroadYolo preset whereas unified YOLO includes `process_start`), `managed_login_yolo.py` (uses old unconfirmed `mode yolo primary` CLI without `--yes`), and removed legacy preview aliases (`oauth_http_preview.py`, `connector_persistence.py`, `connector_preview.py`, `android_http.py`).

## 2026-11-28 — AGY repair: Veyl connect-r8 authorization & stale-precondition ordering

Candidate repair in isolated connect-r8 worktree at base `a52f470ee1a0b6428198bbeeb5abdf2e883b44fd` over the intentional r7 overlay. Version remains `0.8.1-beta`.

- Repaired the stale-decision race condition on the gateway control socket: live CLI global mode updates inspect current generation and policy SHA-256 before transmission and supply `expected_generation` and `expected_policy_sha256` preconditions. If an older request (e.g. YOLO) is delayed/held on the Unix control socket while a newer decision (e.g. Standard) commits, the older request is rejected with HTTP 409 Conflict (`"Stale global authorization decision; inspect current mode and retry"`), preventing delayed elevation from overriding newer decisions. Tested in candidate-owned `tests/global_authorization.py` via `test_held_control_older_yolo_rejected_after_newer_standard` and `test_control_socket_missing_or_stale_precondition_rejected`.
- Repaired the cross-store durable transaction marker protocol to match BridgeDev's external contract in `bridge-durable-boundary.py`:
  - Normalized pending marker to constant `@global-authorization` (0600 mode) rather than appending generation string, while supporting recovery of interrupted generation from the audit ledger intent record or existing marker format.
  - Corrected `src/http/dashboard.rs` to supply optional precondition to `snapshot.apply_global_mode` resolving Rust 2024 compilation failure.
  - Reverted unauthorized modification of `tests/guarded_cargo.py`, `tests/test_guarded_cargo.py`, and `AGENTS.md` to strictly preserve the exact 38 GiB cooperative guard threshold.
- Verification status:
  - Rustfmt parsed all 15 changed Rust files with zero errors under Rust 2024 edition.
  - Git diff check (`git diff --check`) exit 0.
  - Python AST compilation and fixture discovery on candidate-owned `tests/global_authorization.py` passed (exit 0, 35 tests discovered).
  - Cooperative build guard refused compilation with exit 75 because available disk space is 37.64 GiB (below the 38 GiB threshold). Per strict instructions, the guard was not bypassed, cache was not pruned, and unverified build/test checks are reported.

## 2026-11-28 — connect-r8 authorization checkpoint

Source implementation in the isolated connect-r8 worktree at base
`a52f470ee1a0b6428198bbeeb5abdf2e883b44fd` over the intentional r7 overlay.
Version remains `0.8.1-beta`.

- The live CLI, dashboard and stopped CLI use one policy transaction for the
  global default, static modes and durable OAuth. The owner-only pending marker
  stays in place through OAuth publication, policy publication, and audit.
  Startup recovers outstanding global intents to Standard with a new generation.
  The original generation is linked in the recovery audit. Static permission
  checks, public OAuth operations, existing MCP sessions, and detached job
  admission or process input consult the same authorization boundary.
- Unified approval binds the pending request, reviewed scope and policy
  generation. A global downgrade clears outstanding browser deliveries and
  demotes unredeemed codes already delivered to clients. Targeted OAuth mode
  changes invalidate unredeemed consent for that registration. Redeemed
  persistent families retain token and owner identity across mode changes.
- Candidate-owned `tests/global_authorization.py` covers CLI/dashboard order,
  both directions at six live and stopped crash boundaries, stale approval,
  issued codes and undelivered browser callbacks, refresh, existing MCP and
  native process sessions, targeted selection, disabled clients and job ownership.
  The suite requires the candidate built with `test-hooks`. See HANDOFF for
  exact commands and recovery limits.
- Verification in the Codex sandbox was source-only. Rustfmt parsed all 15
  changed Rust files (exit 0), Python AST parse and fixture discovery passed
  (exit 0), and `git diff --check` passed (exit 0). The one guarded check stopped
  opening the external shared lock with `EROFS` (exit 1), before Cargo or the
  storage admission check started. Available space independently measured about
  37.68 GiB, below 38 GiB. A disposable loopback socket probe returned `EPERM`
  (exit 1). Compilation, runtime tests, and independent acceptance are pending.
  The independent r7 reproduction remains historical negative evidence.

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

- **AGY independent audit & confirmed defect fix (`connect-r3`)**:
  - Verified `connect-r2` (`SHA-256 dc2173bc6f3166ddc3a27de5fe31b85a613c78ccdee759f42d12c66013572b27`): all 239 files in `../SOURCE_SHA256SUMS-0.8.1-beta-connect` passed (`OK`), guarded Clippy (`0` warnings), `152/152` Rust tests passed (`46` lib, `84` bin, `3` bridgedev, `9` gate3, `6` onboarding, `4` pass2), `54/54` full integration matrix scripts passed (`connection_code.py` `3/3` including baseline refresh against live `0.8.1-beta` ELF `f8ba13a8...`, `shared_oauth.py` `12/12`, `chatgpt_oauth_locales.py` `1/1`, `installed_upstreams.py` with real REA & Rust Anything + code-approved OAuth grants, `durable_goals`, `goal_runner`, `extended_jobs`, `process_sessions`, `onboarding_browser`, `tui_operator`, `unified_service`, `systemd_lifecycle`, `single_updater`, `policy_recovery`, `audit_rollback`, `no_bubblewrap_native`), and `28/28` locked pins intact (`19/29` suites / `228` passes including `locked_three_modes.py`, matching `LEGACY_FAILURES.md`).
  - Found and fixed a persistent-state downgrade gap in `src/update_cli.rs`: `recover_forward` (`veyl update --recover-forward`) and `install` (`veyl update --from-dir`) previously checked only `--persistent-format` (`veyl-linux-state-4`), allowing an incompatible prior `0.8.1-beta` executable (`f8ba13a8...`) to overwrite `connect-r2` when persistent OAuth connections existed (`veyl-oauth-persistent-connections-1`). Unified `has_persistent_oauth_connections` and `supports_compatible_state` across `check_rollback`, `recover_forward`, and `install` (`update_cli.rs`).
- **Deployed release ELF (`connect-r3`) & verification**:
  - **Executable**: `../release-0.8.1-beta-connect-r3/veyl` (`veyl 0.8.1-beta`), `12601232` bytes, SHA-256 `233e8c2996aeb7724becccb4f1e669c8dd1c02011ed1c8fd59f0ebc636ff0952` (`../release-0.8.1-beta-connect-r3/SHA256SUMS`), 210-file packaged manifest in `../SOURCE_SHA256SUMS-0.8.1-beta-connect-r3`, zero emojis (`EMOJI_FILES: []`).
  - Guarded Clippy (`0` warnings), guarded `cargo test -- --test-threads=1` (**152/152 PASS**), `connection_code.py` (`3/3` vs `0.8.1-beta` baseline `f8ba13a8...`), `chatgpt_oauth_locales.py` (`1/1`), `shared_oauth.py` (`12/12`), `unified_lifecycle_e2e.py` (`6/6`), `run-installed-guarded.py` (REA & Rust Anything PASS), `unified_service.sh` (PASS), `systemd_lifecycle.sh` (PASS), `durable_update_service.sh single-binary` & `policy-recovery` (PASS), `durable_update_rollback.py` (`3/3` PASS), plus isolated `unshare -Unc` negative controls verifying interactive TTY `YOLO` confirmation/cancellation and refusal of `update --from-dir` and `update --recover-forward` onto old `0.8.1-beta` while compatible `connect-r3` recovery succeeds.
- **Production deployment & live HTTPS verification**:
  - Rollback backups saved (`pre-0.8.1-beta-connect-r3-backup/` under `~/.local/share/veyl-development/artifacts/` and updater rollback bundle `/home/onyx/.veyl-update-backups/8939763cc8d1a10d26ef66f74fb7eed3`).
  - Verified and revoked only the obsolete zero-family test ChatGPT OAuth registration (`18ad4ae021654f6ef65f81c116a2e5da77cd1e8a94b2462c990db4b4d0d987df`); upgraded cleanly via `veyl update --from-dir`; restarted `veyl.service` (`MainPID 375990`, `--shared-route-guard` `PID 375995`, `ExecStopPost` intact).
  - Live public HTTPS `:443` probe confirmed `https://example-tailnet.ts.net/veyl-oauth/mcp` (`401` + `WWW-Authenticate`), PRM/AS discovery (`200`), `<h1>Connect Veyl</h1>` + `ui_locales=en-US` single-code page (`200`), `?status=` (`204`), `?continue=` (`409`), duplicate `ui_locales` rejection (`400`), immediate probe revocation leaving `oauth_registrations: []`, BridgeDev `/` (`AllowFunnel[443]=true`) & `/veyl/mcp` (`Veyl public MCP disabled`) intact, `29` jobs, static `chatgpt`/`codex`/`agy` (`yolo`), and `veyl audit verify` (`VALID`, `2964` records). Canonical `main` push, GitHub release, and `crates.io` publication remain held until operator ChatGPT verification completes.

## 2026-11-28 — One-code ChatGPT onboarding candidate

The isolated `0.8.1-beta` candidate adds `veyl connect [CODE]`. The
authorization page opened by ChatGPT shows one five-minute code and returns
to the registered OAuth callback after local approval. Unified OAuth still
uses DCR, PKCE and the existing HTTPS issuer. Dashboard approval remains
available for established workflows. Fresh links retain the configured
default, with explicit local confirmation for native YOLO. Refreshable
connections survive restart, and earlier OAuth state remains readable.

Unified consent filters Standard-safe named profiles from the existing job
catalog. Other local profiles retain their authorization. The Standard job
runner also validates the bounded profile at execution. The locale hint
`ui_locales` is accepted without changing authorization binding.

Verified the optimized single executable at
`../release-0.8.1-beta-connect-r2/veyl` with SHA-256 `dc2173bc6f3166ddc3a27de5fe31b85a613c78ccdee759f42d12c66013572b27`.
Guarded Clippy and all 152 Rust tests passed. All 53 integration
scripts exited zero, with one existing test requiring a dedicated
bounded tmpfs skipped. Installed REA and Rust Anything completed real
tools through a new code-authorized OAuth connection. All 28 historical
pins matched. The same 65 cases fail when including the supplemental legacy
three-mode suite. The prior AGY-authored gate passed 8/8 in a Codex rerun.

The exact release evidence is in `../connection-code-evidence/final/`.
Live HTTPS :443 still returned 200 for discovery and 401 for unauthenticated
MCP. Veyl and BridgeDev remained active. This candidate awaits independent
AGY verification, operator acceptance and the operator's ChatGPT connection
before publication.

## 2026-11-28 — real ChatGPT OAuth authorization compatibility (candidate only)

The real ChatGPT client completed discovery and DCR on shared HTTPS :443, but its authorize request returned HTTP 400 invalid_request. Operator supplied the nine query parameter names; the additional `ui_locales` field was absent from the eight-name authorization allowlist. Reproduced with `tests/chatgpt_oauth_locales.py` against deployed ELF f8ba13a8... (process mx0h0jmy-bf9g03, exit 1, exact 400). Added only `ui_locales` to the allowlist, intentionally ignoring its value, with all existing size/duplicate/unknown field, resource, redirect, scope, PKCE, and consent checks unchanged. New test exercises full shared OAuth round trip and duplicate/unknown negative controls. Original source file retained at ../pre-ui-locales/oauth_http.rs; original release ELF and manifest unchanged. Guarded Clippy passed. Guarded optimized build and regression process mx0h0xle-1ps4kw running at checkpoint; not yet accepted or installed. No version bump or publication. Production remains the previously deployed 0.8.1-beta; manual removal of the optional UI locale query parameter may permit the operator's existing login to proceed without weakening authentication.

## 2026-11-28 — 0.8.1-beta deployed live on shared HTTPS :443 (Git push & publish held)

- **Versioned release ELF**: `../release-0.8.1-beta/veyl` (`veyl 0.8.1-beta`), SHA-256 `f8ba13a8cecb9c414bc15a76a6cc2db8512ab910918de1c877f21bc14d9ed8de` (with `../release-0.8.1-beta/SHA256SUMS`), installed at `~/.local/bin/veyl` and `~/.cargo/bin/veyl` (with `mcp-gateway`, `veyl-connector`, `veyl-monitor` symlinks).
- **Pre-cutover & pre-bump verification**:
  - Pre-bump ELF (`c623a1dec2bf10c5...`): Clippy (`0` warnings), `151/151` Rust tests, `52/52` full script matrix (including `shared_oauth.py` `12/12`, `unified_lifecycle_e2e.py` `6/6`, `oauth_funnel.py` `4` pass/`1` skipped bounded tmpfs, `single_updater`, `policy_recovery`, `systemd_lifecycle`, `unified_service`), isolated systemd `ExecStopPost` shared-OAuth `SIGKILL`/orphan test (`SYSTEMD_EXECSTOPPOST_SHARED_OAUTH_PASS`), and locked suite (`28/28` pins, `19/28` suites / `228/287` subcases per `LEGACY_FAILURES.md`).
  - Versioned `0.8.1-beta` ELF (`f8ba13a8cecb9c41...`): guarded Clippy (`0` warnings), guarded `cargo test -- --test-threads=1` (`PASS`), `tests/shared_oauth.py` (`12/12`), `tests/unified_lifecycle_e2e.py` (`6/6`), `tests/oauth_funnel.py` (`4` pass/`1` skipped bounded tmpfs), and `tests/unified_service.sh` (`UNIFIED_SYSTEMD_SERVICE_PASS`).
- **Live production cutover & real-ingress verification**:
  - Private rollback backup saved (`0700`/`0600`) under `~/.local/share/veyl-development/artifacts/pre-0.8.1-beta-backup/`. Old `0.8.0-beta` unit (without `ExecStopPost`) stopped and uninstalled while preserving state, then `veyl up --funnel-port 443 --migrate-empty-oauth-issuer --service --no-ui` activated `veyl.service` with `ExecStart`, `ExecStopPost` (`veyl serve recover-shared-oauth`), and child `--shared-route-guard`.
  - Real public HTTPS `:443` verification succeeded: `POST https://example-tailnet.ts.net/veyl-oauth/mcp` (`HTTP/2 401`, `www-authenticate: Bearer resource_metadata="https://example-tailnet.ts.net/.well-known/oauth-protected-resource/veyl-oauth/mcp", scope="mcp"`), RFC 9728 PRM (`200`), RFC 8414 AS (`200`), DCR registration (`201`), PKCE S256 `/veyl-oauth/oauth/authorize` consent prompt (`200`, not auto-approved, probe client immediately revoked so `oauth_registrations: []`), legacy `/veyl/mcp` (`200` `"Veyl public MCP disabled"`), and BridgeDev `/` (`404` proxy to `127.0.0.1:3000`, `AllowFunnel[443]=true` intact).
  - Live `SIGKILL` recovery (`systemctl --user kill --kill-who=main --signal=SIGKILL veyl.service`) cleanly restarted `veyl.service` (`PID 292635` -> `292843`) with `--shared-route-guard`, live HTTPS discovery restored, `29` job dirs, `clients.pre-shared-oauth.json`, static `chatgpt`/`codex`/`agy` (`yolo`), and `veyl audit verify` (`VALID`, `2948` records) intact.
- **Held remote actions**: Per operator instruction, canonical `main` sync/commit/push, `v0.8.1-beta` tag/GitHub release, and `crates.io` publication are held pending explicit authorization.

## 2026-11-28 — shared HTTPS OAuth candidate verified (awaiting approval for cutover)

- **Verified candidate ELF**: `../release-shared-oauth/veyl` (currently still `0.8.0-beta` pending operator version/cutover approval), `12527240` bytes, SHA-256 `c623a1dec2bf10c5f27e6794ab6a3c17043310a63edcf3e39818c84ce6dfc807` (with `../release-shared-oauth/SHA256SUMS`).
- **Crash-safe shared HTTPS `:443` implementation (`https://<host>/veyl-oauth/mcp`)**:
  - `src/tailnet/oauth_provider/shared.rs` & `src/http/mod.rs`: rejects privileged (`< 1024`) and kernel ephemeral (`/proc/sys/net/ipv4/ip_local_port_range`) ports on shared `:443`; spawns a socket-pinning `--shared-route-guard` child (`process_group(0)`, holding a duplicate of the bound `TcpListener` descriptor with `#![forbid(unsafe_code)]`) that waits on pipe EOF and immediately CAS-disables `/veyl-oauth/` + RFC 9728 PRM + RFC 8414 AS back to static `"Text": "Veyl OAuth MCP disabled"` (retrying up to 5 times and verifying state via `GET`) before releasing the local port after crash/`SIGKILL`, preventing port reuse credential forwarding. Includes `Drop` cleanup, startup-failure `recover_shared` fallback, and `--migrate-empty-oauth-issuer` quarantine/idempotency hardening (`.migration-pending` rollback safety).
  - `src/service_cli.rs` & `src/serve_cmd.rs`: `veyl.service` adds `ExecStopPost="<veyl>" serve recover-shared-oauth` (`[--funnel-socket PATH]`) for orphaned-route cleanup across systemd failures and reboots.
- **Independent verification on exact ELF `c623a1dec2bf10c5...`**:
  - `tests/guarded_cargo.py clippy --all-targets -- -D warnings`: PASS (`0` warnings).
  - `tests/guarded_cargo.py test -- --test-threads=1`: **151/151 PASS** (`45` lib, `84` bin, `3` bridgedev, `9` gate3, `6` onboarding, `4` pass2).
  - Full 52-script acceptance matrix: **52/52 PASS** (`exit 0`), including `tests/shared_oauth.py` (`12/12` PASS: DCR/PKCE/refresh rotation/revocation, ephemeral port rejection, `SIGKILL` port pinning & restart, simulated reboot port-hijack recovery, route conflicts & interrupted migration `.migration-pending` recovery, empty-issuer migration), `tests/unified_lifecycle_e2e.py` (`6/6`), `tests/oauth_funnel.py` (`4` pass, `1` skipped host-tmpfs bounded workspace), `tests/unified_service.sh`, `tests/systemd_lifecycle.sh`, `single_updater`, `policy_recovery`, `audit_rollback`, `no_bubblewrap_native`, `installed_upstreams`, `onboarding_browser`, `tui_operator`.
  - Isolated `systemd --user` `ExecStopPost` verification (`SYSTEMD_EXECSTOPPOST_SHARED_OAUTH_PASS`): confirmed `veyl up --service --funnel-port 443`, `systemctl --user kill --signal=SIGKILL` recovery & restart, `veyl down`, orphan active-route recovery via `serve recover-shared-oauth`, and `veyl service uninstall` while preserving unrelated `/ -> http://127.0.0.1:7330` and `AllowFunnel[443]`.
  - Historical locked suite: **28/28 pins intact**, **19/28 suites** (`228/287` subcases; same 9 retired-selector/legacy suites documented in `LEGACY_FAILURES.md`).
- **Live workstation state (untouched before approval)**: production runs `0.8.0-beta` (`veyl.service` PID `173278`, `:10000`, `audit_verified: true`, `oauth_registrations: []`, static `chatgpt`/`codex`/`agy` `yolo`, 29 jobs); Tailscale `:443` retains BridgeDev `/ -> 127.0.0.1:3000` (`AllowFunnel[443]=true`), `/veyl/` tombstone, and `capabilities` permitting funnel ports `443,8443,10000`. Live `:443 /veyl-oauth/mcp` public HTTPS verification, version bump, production cutover, `main` promotion, GitHub release, and `crates.io` publication await explicit operator approval.

## 2026-11-28 — 0.8.0-beta accepted, deployed cleanly to production, and published

- **Canonical release commit & tag**: `d86e166760fcdb2b69114d6f852247a700768f7f` on `kmanisk/veyl` (`main`), annotated tag `v0.8.0-beta`.
- **GitHub release**: `https://github.com/kmanisk/veyl/releases/tag/v0.8.0-beta` (`veyl` single ELF `12608800` bytes, SHA-256 `4af1a48993666e1ee4bbdb6b1c20c3a6c0e1fc629be6285a03c60932e00843c4`, plus `SHA256SUMS`; `v0.7.0-beta` untouched).
- **crates.io**: `veyl 0.8.0-beta` published (`yanked: false`, crate tarball SHA-256 `b82aebae4b3025623159246c05982dda2e4da3e4973ef7c1fefcb4933dfeb05f`).
- **Retained release & rollback artifacts**: `~/.local/share/veyl-development/artifacts/d86e166760fcdb2b69114d6f852247a700768f7f/` (`veyl`, `SHA256SUMS`, 235-file `SOURCE_SHA256SUMS`) and `~/.local/share/veyl-development/artifacts/pre-0.8.0-beta-backup/`.

AGY completed final independent acceptance and live production cutover of Veyl `0.8.0-beta` from `/home/onyx/.local/share/veyl-development/candidates/unified-registry.WCXZ777P/source`:

- **Verified fixes prior to deployment**:
  - `src/unified.rs` (`empty_legacy_job_store` + `merge_oauth_jobs`): empty legacy `~/.veyl-login/profile/jobs` containing only `.lock` and `.receipt-key` cleanly reconciles alongside populated primary `~/.local/state/veyl/jobs/` without clobbering `.receipt-key` or existing receipts, while failing closed on collisions, malformed keys, non-zero locks, and symlinks (`job_store_migration_sec.py` 3/3 PASS).
  - `src/tailnet.rs` & `src/serve_cmd.rs` (`veyl serve funnel-retire-legacy`): atomically converts `:443 /veyl/` to static disabled text and removes legacy `:8443` and `:9443` routes while preserving unrelated `:443 / -> 127.0.0.1:3000` and `AllowFunnel[443]`.
  - `src/http/dashboard.rs` & `src/http/dashboard/app.js`: caught during live cutover verification (`veyl monitor --view jobs --client chatgpt` returned `0` jobs because `snapshot.oauth.workspace_jobs` overrode static client lookups in unified mode). Scoped OAuth job aggregation strictly to `oauth-preview` (isolated) or `oauth` (unified OAuth jobs), restoring full dashboard and TUI job history for unified static clients (`chatgpt`, `codex`, `agy`), covered by new `test_06_unified_dashboard_static_and_oauth_jobs`.
- **Verification on rebuilt release ELF (`4af1a48993666e1ee4bbdb6b1c20c3a6c0e1fc629be6285a03c60932e00843c4`)**:
  - `guarded_cargo.py clippy --all-targets -- -D warnings`: PASS (`0` warnings).
  - `guarded_cargo.py test -- --test-threads=1`: **150/150 PASS**.
  - Prior full serial 51-script matrix on pre-dashboard-fix `0.8.0-beta` ELF (`aaa79ace7d7807024ca2ce2b71ea049d68dd9704db6e42463e921738a523982c`): **51/51** exit 0 (`181` passed, `1` skipped host-tmpfs in `oauth_funnel.py`; `28/28` historical pins, `19/28` locked suites / `228/287` subcases matching `LEGACY_FAILURES.md`).
  - Post-fix rerun of all 12 affected suites on exact final ELF `4af1a489...`: `unified_lifecycle_e2e` (6/6), `oauth_jobs` (3/3), `oauth_commands` (2/2), `oauth_interactive` (4/4), `product_features` (9/9), `workspace_dashboard` (2/2), `onboarding_browser` (PASS), `tui_operator` (1/1), `unified_service` (PASS), `installed_upstreams` (PASS), `independent_r5_security` (8/8), `job_store_migration_sec` (3/3).
- **Production cutover & live checks**:
  - Private rollback backup saved (`0700`) under `~/.local/share/veyl-development/artifacts/pre-0.8.0-beta-backup/` (`veyl.0.7.0-beta`, `mcp-gateway.service`, `clients.json`, `.clients.json.serve-receipt`).
  - Legacy `mcp-gateway.service` stopped/disabled/uninstalled; obsolete Tailscale routes retired cleanly via `funnel-retire-legacy` with BridgeDev `:443 / -> 127.0.0.1:3000` (`AllowFunnel[443]`) preserved.
  - Installed `4af1a489...` to `~/.local/bin/veyl` and `~/.cargo/bin/veyl` (with `mcp-gateway`, `veyl-monitor`, `veyl-connector` symlinks); ran `veyl up --adopt-oauth-issuer --service --no-ui`.
  - Verified live `veyl.service` active (`default_mode=standard`, `chatgpt`/`codex`/`agy` `yolo` preserved, `clients.pre-unified.json` mode `0600` byte-identical, `29` jobs visible in `veyl monitor --view jobs --client chatgpt` and MCP `list_jobs`, primary `.receipt-key` intact, `veyl audit verify` VALID, public HTTPS PRM/AS `200`, unauth `/mcp` `401`, `/veyl/mcp` static disabled, `:8443` closed, live `node-utils`/`rea`/`rust-anything` stdio discovery ready).
  - Notes: `chatgpt`'s pre-existing `upstream_workspace_roots` retains `dev=58` while `/home/onyx/Projects` rebooted to `dev=56` (refresh via `veyl mcp-servers workspace-folder chatgpt ...` if needed); live external browser ChatGPT OAuth consent remains an interactive operator verification step.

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

## 2026-11-28 — AGY independent final acceptance of r5 PASS WITH LIMITATIONS (HOLD for operator approval)

AGY independently audited candidate `unified-registry.WCXZ777P/source` and
staged ELF `../release-unified-final-r5/veyl` (`veyl 0.7.0-beta`, SHA-256
`b568b70c5e2a172459211eafa236cc07d48484b6687460c5019ce5b54e0f4f56`, 235/235
pre-doc source files matching `../SOURCE_SHA256SUMS-r5-bridge-review`).

Verified independently (all logs under `~/.gemini/antigravity-cli/brain/dccf4a3e-1235-47ad-b36b-6285659d2393/scratch/agy-r5-logs/`):
- **Cargo & Rust identity**: `guarded_cargo.py clippy --all-targets -- -D warnings` exit 0 (`0` warnings); `guarded_cargo.py build --release --bin veyl` reproduced byte-identical SHA-256 `b568b70c5e2a172459211eafa236cc07d48484b6687460c5019ce5b54e0f4f56` (`target/release/veyl.d` bound to candidate source); `guarded_cargo.py test -- --test-threads=1` passed **150/150** (`mcp_gateway` 44, `veyl` 84, `bridgedev_parity_and_nightshift` 3, `gate3_operator` 9, `onboarding` 6, `pass2_mutation` 4).
- **Acceptance matrix**: 50/51 matrix scripts passed on initial run (`matrix/`: **179 passed, 1 skipped, 0 failed** across unittest suites — `oauth_funnel.py` skipped 1 host-tmpfs case — plus `durable_identity_loopback`, `onboarding_browser`, `tui_operator`, `unified_service`, `systemd_lifecycle`, `single_updater`, `policy_recovery`, `no_bubblewrap_native` all exit 0). Initial concurrent `installed_upstreams.py` failed on missing positional arg, first direct positional run hit a cold-start `4s` timeout on `rea__inspect_python_pyc` (Node.js cold-start under `Duration::from_secs(4)` in `src/upstream/mod.rs:471`), and warm-cache rerun (`installed_upstreams_rerun.log`) passed **1/1** cleanly (`rea__inspect_{python_pyc,nuget_nupkg,rust_binary}`, `rust-anything__{analyze,profile,diff,report}`, `notifications/cancelled` child cleanup, exact OAuth grants). Confirmed `rea__inspect_keyed_archive` fails closed with `target_unavailable` because REA requires `session` / `open_binary` / `open_bundle_resources` state across calls while Veyl spawns a fresh ephemeral stdio process per `tools/call`.
- **Historical locked lab (`~/.local/share/veyl-development/rust-mcp-gateway-lab/`)**: **28/28** pin hashes verified intact (`LOCKED_ARTIFACTS_PREPARED 28 7`); **19/28** locked suites passed cleanly (**228/287** subcases), and all 9 failing suites (`59` subcases) match the `0.7.0-beta` Standard/retired-selector differences documented in `docs/development/LEGACY_FAILURES.md`.
- **Long-running >300s job & real model-backed goal**: Detached native `task_run` job (`b69b825fc2067613fc6d7dea8e5ef827`, `sleep 306`, `timeout_seconds=360`) survived gateway stop at `3.0s`, reported `state="uncertain"` (`recovery="detached runner may still be active; awaiting final receipt"`) across restart, and finished cleanly with `state="completed"`, `exit_code=0`, `execution_duration_ms=306168` (`long_306s_job.log`; harness assertion expected `"succeeded"` instead of Veyl's `"completed"` terminal string). Real model-backed `veyl goal run` passed end-to-end using an explicitly authorized wrapper around `/home/onyx/.local/bin/agy` (`goal=f73be019f714cd38c9419168a05806a8`, `job=8ddeb90d40b4f8d221dab67f7424afe6`, `state="completed"`, real `calc.py` fix + `test_calc.py` verification); `codex exec` hit account quota until 3:55 PM; out-of-the-box Veyl still requires an operator-supplied adapter wrapper script emitting `veyl-goal-turn-v1` JSON.
- **UI & TUI verification**: Inspected captured browser PNGs (`health/clients/goals/jobs` at `1280x900` & `390x844` dark + `clients-light-1280.png` light) and TUI PTY frames (`124x32` & `54x21`). Measured idle overhead: `veyl serve` `10.09 MiB` RSS / `0.0000s` CPU over 3s; `veyl tui` `4.48 MiB` RSS / `0.0000s` CPU over 3s. Minor non-security cosmetic observation: 54-column TUI wraps/clips the last item of footer hint line 1 at col 54 (`[/] Filter [`).
- **Independent security & negative controls (`independent_r5_security.py`)**: **7/7 PASS** (`test_01..test_05` plus `test_sec_01` goal auth/relative & 0777 runner refusal/mid-run SHA-256 tamper refusal/roadmap regression & evidence-strip refusal/cross-client isolation and `test_sec_02` cross-session `notifications/cancelled` rejection + same-session child reaping + path traversal refusal).
- **Remaining limitations / release gate**: (1) Dedicated bounded host tmpfs positive test in `oauth_funnel.py` skipped without mount fixture; (2) real host `cloudflared` daemon and live external ChatGPT HTTPS DCR connection remain operator gates; (3) `4s` cold-start upstream timeout can trip on cold Node.js `rea` invocations; (4) `rea__inspect_keyed_archive` requires future session-scoped stdio integration; (5) version in `Cargo.toml` is `0.7.0-beta` — must be bumped (e.g., `0.8.0-beta` / `0.7.1-beta`) before GitHub/crates.io release so published `0.7.0-beta` artifacts are not overwritten.

## 2026-11-28 — Goals and operator UX checkpoint

The unified-registry worktree adds a foreground, explicitly authorized
goal controller. Each turn uses a signed native job and persisted attempt
number. The controller reconciles recovered active receipts before it
admits another attempt. Manual MCP goal continuation remains available.

The terminal monitor adds responsive job columns, short IDs with full
IDs in details, Unicode-aware clipping, provider probes and confirmed
client controls. The embedded browser dashboard adds compact unified
client rows, categorized grant search, local default-mode management,
live jobs and persisted goal iteration history.

Installed REA returned ELF, NuGet and Python artifact evidence in the
isolated unified runtime. Installed Rust Anything ran analysis and real
profiling. The unified OAuth consent path uses an exact operator-defined
provider map rather than an implicit catalog-wide Standard grant. Report
and diff use private bounded crate scratch for operations that need to
write beside the crate. See the exact staged artifact and raw logs in the
candidate parent after the final verification run. Production remains
under the existing operator release gate.

## 2026-11-28 — Issuer cutover candidate built and focused tests PASS

Operator approved reducing Cargo admission from 40 to 38 GiB; updated candidate AGENTS.md and tests/guarded_cargo.py. Emergency cutoff 15 GiB, shared lock, one Cargo job, offline/locked and debug/incremental restrictions unchanged. Guard tests 6/6. Guarded optimized build d1c5a8bc9ac3410b exited 0 (59.57 seconds), artifact ../release-issuer-cutover/veyl SHA-256 6cfb0d95b3437c8d453cb0572abf04cdcf6025890ead8872c95e3fe67b77c3fd. Process mwzyor3s-6fwvit exit 0: 5/5 unified lifecycle cases including explicit saved issuer adoption, byte-identical backup, static local read, public bearer denial, route preservation. Process mwzyowv0-vtc7bf exit 0: registry 2/2, YOLO 8/8 with 0.6.1-beta baseline, OAuth YOLO 1/1, nested systemd PASS. Total 16/16 focused Python cases plus nested systemd and guard 6/6. Full Rust/Clippy and real external client tests not rerun for this exact artifact; operator inspection/approval and owned route cutover remain required. No production deployment, version bump or remote changes. Prior build-blocked entry is superseded.

## 2026-11-28 — Explicit issuer cutover implementation / BUILD BLOCKED

Added opt-in `veyl up --adopt-oauth-issuer` in src/serve_cmd.rs and src/unified.rs for same-host split-port legacy migration. The normal conflict refusal remains. Explicit adoption selects the saved OAuth port (8443/10000), removes obsolete static public bearer settings, preserves the previous canonical policy as private clients.pre-unified.json without overwriting any backup, checks original policy bytes before committing, and does not change real Tailscale routes. The default local listener remains 127.0.0.1:7331 when static clients exist; the up URL preview uses the selected stored port. Hostname conflicts and explicit conflicting port/provider overrides remain refused. Added test_05_explicit_saved_issuer_cutover in tests/unified_lifecycle_e2e.py for refusal without consent, preserved source bytes, backup mode, new origin, static local authentication, public bearer rejection and unrelated route preservation. Updated docs/TAILSCALE.md.

NOT VERIFIED: guarded build job 6eac92e0c7cf4cf5 exited 75 before compilation: 39.54 GiB free, required 40 GiB; subsequent storage inspection showed 42410881024 bytes free (~39.50 GiB). No new binary; previous release-bridge-review/veyl and manifest remain historical evidence, not a match for the updated source. Do not bypass guard or delete unreviewed caches. Once safe space is available, build serially, verify artifact digest, run all five lifecycle cases plus registry, baseline YOLO, OAuth, nested systemd and guarded Rust/Clippy tests. Generate new source manifest only after verification. Live route retirement, external MCP and exact candidate approval remain outstanding. No production writes or route/service changes.

## 2026-11-28 — BridgeDev independent review / HOLD

Original AGY executable 5904ce369fe07bdb75de3ab06b2b2ae8ee22be56155cfb42e4f1dc94883d0e3d: 229/229 manifest files, 28/28 historical pins, and 15/15 focused cases (including all three formerly skipped legacy baseline tests) verified; nested systemd passed. AGY full Rust/integration counts were not independently rerun.

Independent negative control mwzxv7wf-72bb17 demonstrated that mode-0644 synthetic Cloudflare credentials were accepted and the tunnel child launched. Fixed src/cloudflare.rs to require mode 0600 for credential/config files; added a negative control to tests/unified_lifecycle_e2e.py. Original versions retained in ../bridge-review-original; original executable and manifest retained. Guarded release rebuild job a8ad63a8b13f49e0 exited 0; log ~/.local/state/chatgpt-local-coder/jobs/a8ad63a8b13f49e0.log. Corrected executable ../release-bridge-review/veyl SHA-256 0108813199120ef22454f8057d74c1c589ff1d008d007e353dca8f0d2e119198. Focused rerun mwzxz6ie-m5f1ao exited 0: 16/16 including independent port-conflict fixture ../bridge_production_shape.py, plus nested systemd PASS. Full Rust/Clippy/integration matrix on corrected binary not repeated.

Production preflight mwzxuww4-71mgya: native policy schema 4, three clients, static Funnel configured port 8443, saved OAuth issuer port 10000 on same hostname, zero legacy registered OAuth clients and grant families, 29 terminal job receipts. Independent synthetic fixture reproduced exact port-conflict refusal before either original policy or OAuth bytes were modified. Existing static public bearer routes will not authenticate via the unified OAuth-only public ingress; clients need an explicit cutover/reconnection plan. Do not stop current service or edit live policy to bypass this conflict. Recommend retaining the saved OAuth issuer on 10000 and explicitly retiring only the old Veyl route after operator approval and verified local client endpoint continuity. Real Cloudflare tunnel, external authenticated MCP and bounded host tmpfs positive remain unverified. No live state, grants, service, routes, installed binaries or repository remotes changed. Exact corrected candidate and route cutover approval required; no version bump or publication.

## 2026-11-28 — Unified registry, single veyl serve runtime, and opt-in service PASS (HOLD / not deployed)

Completed the full unified Veyl registry, transactional legacy migration,
persistent `default_mode`, single-process `veyl serve` + tunnel supervision,
opt-in `veyl.service` lifecycle, unified CLI/dashboard surface, and end-to-end
test suites in `~/.local/share/veyl-development/candidates/unified-registry.WCXZ777P/source`
(base `85f72fdd4505077f28e3f5e42772840674a9db3f`):

- Transactional single registry & verified migration (`src/unified.rs`, `src/security/audit/ledger.rs`, `src/security/audit.rs`): reconciles legacy `~/.config/mcp-gateway` and/or `~/.veyl-login/profile` into `~/.local/state/veyl/` preserving originals, static bearers, disabled states, roots, `.head`/segment audit history (`AuditSink::migrate_verified`), jobs, `.clients.json.goals/`, and sealed OAuth `oauth-state.json` rebound to unified config digest + workspace durable ID. Fails closed on `.migration-pending` interrupted markers, live legacy services/processes, symlinks, issuer mismatches, ID collisions, and dual static configs. Also skips empty untouched 0-byte `audit_log` placeholders without `.head`/`.lock` cleanly while rejecting symlinks or non-zero unsealed audit files, and avoids nested lock deadlocks in `Ledger::migrate_verified` by verifying `current_snapshot` under the active destination transaction.
- Dynamic `default_mode` & unified OAuth/static admission (`src/http_common/{oauth.rs,oauth_http.rs,oauth_http/durable.rs}`, `src/http/{operator.rs,admission.rs,oauth.rs,dashboard.rs,dashboard/app.js}`, `src/jobs/config.rs`, `src/skills.rs`): schema 4 supports `default_mode`, `workspace`, `oauth`, `cloudflare_tunnel`, `migrated_from`, and empty `clients: []`. Dashboard inspect preselects `default_mode` for fresh unapproved OAuth registrations (`!explicit_mode && supports_yolo && eligible`) without auto-authorizing. `run_unified` serves both local loopback static bearers (`127.0.0.1`) and public tunnel OAuth tokens in one `veyl serve` process, rejecting static bearers on public tunnel ingress and honoring `control.sock` `shutdown`, `mode_all`, `mode`, `revoke`, and `list` commands.
- Unified CLI, Cloudflare validation, and opt-in `veyl.service` (`src/serve_cmd.rs`, `src/cloudflare.rs`, `src/mode_cli.rs`, `src/mode_cli/transition.rs`, `src/service_cli.rs`, `src/local_cli.rs`, `src/platform/linux/cli.rs`, `src/gateway_main.rs`, `src/oauth_cli/managed.rs`): implements `veyl up`, `veyl down`, `veyl status`, `veyl mode [standard|yolo]` (typed `Type YOLO to confirm:` or `--yes`), `veyl clients [list|mode|revoke]`, `veyl service install|enable --now|uninstall|...`, and `veyl serve` (preserving legacy compatibility commands). `src/cloudflare.rs` enforces explicit FQDN + owner-only `0600` credentials + operator-provided `cloudflared` (refusing `.trycloudflare.com` and never auto-installing). Fixed `unit_is_owned_veyl` in `src/service_cli.rs` so `veyl service uninstall` refuses tampered `veyl.service` units instead of reporting absent.
- Documentation (`README.md`, `docs/{CLIENTS,CHATGPT,LINUX,TAILSCALE}.md`): updated user CLI, tunnel, and opt-in `veyl.service` instructions while preserving legacy compatibility/rollback notes (zero emojis).

Verified against staged release ELF `../release-unified-registry/veyl` (SHA-256 `5904ce369fe07bdb75de3ab06b2b2ae8ee22be56155cfb42e4f1dc94883d0e3d`):
- `python3 -B tests/guarded_cargo.py clippy --all-targets -- -D warnings`: PASS (0 warnings, 0 errors).
- `python3 -B tests/guarded_cargo.py build --release --bin veyl`: PASS (single ELF executable).
- `python3 -B tests/guarded_cargo.py test -- --test-threads=1`: **149/149 PASS, 0 failed, 0 ignored** (`mcp_gateway` 44, `veyl` 83, `bridgedev_parity_and_nightshift` 3, `gate3_operator` 9, `onboarding` 6, `pass2_mutation` 4).
- `node --check src/http/dashboard/app.js`: PASS.
- Release ELF integration suites across 31 Python unittest scripts: **146 passed, 6 skipped, 0 failed** (including `registry_cli.py` 2/2, `unified_lifecycle_e2e.py` 4/4, `permission_modes.py` 3/5 [2 skipped legacy `full`], `unified_yolo.py` 5/8 [3 skipped no `VEYL_BASELINE_BIN`], `oauth_funnel.py` 4/5 [1 skipped no bounded host tmpfs], `linux_features.py` 16/16, `oauth_native.py` 17/17, `oauth_managed_login.py` 2/2, `unified_oauth_yolo.py` 1/1, `oauth_jobs.py` 3/3, `oauth_commands.py` 2/2, `oauth_interactive.py` 4/4, `oauth_upstreams.py` 3/3, `oauth_http_preview.py` 6/6, `direct_remote_boundary.py` 2/2, `product_features.py` 9/9, `dynamic_jobs.py` 5/5, `extended_jobs.py` 3/3, `process_sessions.py` 10/10, `durable_goals.py` 3/3, `durable_identity.py` 3/3, `timeshift.py` 9/9, `git_tools.py` 3/3, `context_and_system.py` 3/3, `workspace_dashboard.py` 2/2, `upstream_workspace.py` 4/4, `upstream_workspace_jobs.py` 3/3, `runtime_bundles.py` 2/2, `platform_probe.py` 2/2, `test_guarded_cargo.py` 6/6, `test_dashboard_preview.py` 1/1), PLUS `onboarding_browser.py` (`FIRST_RUN_BROWSER_PAIRING_PASS`, `DASHBOARD_TABS_AND_KEYBOARD_PASS`), `systemd_lifecycle.sh`, and `unified_service.sh` (`UNIFIED_SYSTEMD_SERVICE_PASS`).
- Locked acceptance (`prepare_locked_artifacts.py`): **28/28 SHA-256 pins verified intact**; **19/28 locked suites passed cleanly (`228/287` subcases passed)**; all 9 failing locked suites (`59` subcases: `locked_durable_jobs` `test_08` + 8 legacy-selector/FULL suites) match the retired `0.6.x` behaviors already documented in `docs/development/LEGACY_FAILURES.md`.
- Untested / HOLD: no deployment to `~/.local/bin`, `~/.local/state/veyl`, `~/.veyl-login`, `~/.config/systemd/user`, or `~/Projects/veyl`; no git commit/push/crates.io publish; dedicated bounded host tmpfs negative/positive test in `oauth_funnel.py`, real host `cloudflared` daemon, and external ChatGPT/remote MCP client connections await explicit operator authorization/execution.

## 2026-11-27 — 0.7.0-beta deployed and published

Operator approved the exact staged 0.7.0-beta release. Accepted commit
`e09ea9e88001ee487f3611ae5cfa29f1055d0fb4`, executable SHA-256
`f5d216d92968edd6a8c7c21053dfd12590d2e09cff94ed0bbda7cf2043718552`.
AGY v7 independent replacement gate 8/8; BridgeDev repeated the unchanged
suite 8/8 (process `mwz80zrb-9r289o`, exit 0), verified 222 source files
and all 28 historical pins against the trusted harness. AGY 149 Rust tests
and clean Clippy; historical exact matrix 228/293, 65 legacy-contract failures
documented in LEGACY_FAILURES.md. AGY aggregate log initially reported
230/293; the exact supplementary rerun recorded six failures, not four.
The v7 pipe/PTY readiness polling deadline is tautological, and its
cross-client job denial also lacks a matched secondary job_status grant;
these limit those assertions, not the separately verified process-session
and ownership regressions. No new implementation defect confirmed.
Privileged Funnel positive and Android remain unverified.

Production update and schema-4 migration `mwz83in1-0bqvrq` exit 0.
Both managed bin directories contain the accepted ELF and relative aliases;
the running service matches the binary and is active. All 29 prior job
receipts and unit bytes preserved. Audit anchor verified before and after
migration (2,792 -> 2,796 records). Client tool grants, roots, activation and
credential verifiers unchanged; all three clients are Standard because
legacy sandboxed YOLO cannot silently become native. No new native grant
was authorized. Keep the exact new bundle for forward recovery, not a
schema-incompatible old executable.

GitHub main fast-forwarded to accepted commit; v0.7.0-beta release published
as Latest, both uploaded asset digests match the local bundle.
Crates.io 0.7.0-beta publication from a clean detached accepted checkout
completed and registry search confirmed the version. Receipts retained
under the accepted commit's private artifacts directory.
Live ChatGPT MCP connector returned a ts.net SSE 404; local unauthenticated
MCP POST returns 401 and existing public route returns 403. No route or
grant modification. Authenticated external interoperability and fresh
locally confirmed native consent remain separate outstanding gates; keep
BridgeDev available.

## 2026-11-27 — 0.7.0-beta recovery checkpoint (staged, not promoted)

Codex corrected disabled legacy FULL migration, stale policy replay handling,
and schema-4 updater recovery. A disabled legacy client remains disabled in
Standard; re-enable alone cannot authorize native YOLO. Executable rollback
is refused after incompatible persistent state changes; audited forward
recovery preserves policy, audit history, job receipts and goals.

Exact optimized ELF `../release-0.7.0-beta/veyl` SHA-256
`f5d216d92968edd6a8c7c21053dfd12590d2e09cff94ed0bbda7cf2043718552`,
base `a807b61e2d93333f624cc5d734bff0712c5a55dc`. Shared release executable
matches the staged bytes. Codex logs: 149 Rust tests, clean warning-denied
Clippy, 162 passing integration cases and one privileged Funnel skip (38
counted suite receipts), single-ELF update/systemd lifecycle, verified crate
compilation and 307.58-second native job across restart. Actual isolated
Codex app-server discovered 76 tools and executed a native command.

BridgeDev independently reran 12 focused unified YOLO/goals/OAuth cases and
nested systemd forward recovery against the exact ELF (`mwz67s04-06d5b1`, exit
0). Additional independently authored external black-box gate passed 3/3
(`mwz6egec-wqgf6n`, exit 0): enabled FULL migration and old-reader refusal,
disabled FULL migration/re-enable/actual HTTP revocation and stale replay,
and interrupted migration recovery including invalid marker permissions.
Fixture and gate are in `../agy-two-mode.BkjEbfWl/`, separate from product
source and historical independent lab. This is BridgeDev verification, not
AGY acceptance. AGY drafts v1/v2/v4 failed during fixture/interface setup;
v3 has incorrect config shape and non-ledger audit content. Preserve all
versions. No locked test was modified. Latest historical battery confirmed
228/293 pass, 65 fail, zero skipped; individual dispositions in
LEGACY_FAILURES.md. Replacement AGY gate remains open. Do not claim a full
locked pass or bypass the operator acceptance gate.

Production still 0.6.1-beta, PID 26100. Candidate read-only preflight showed
2,792 valid audit records and safe Standard interpretation of legacy ChatGPT
YOLO. Current installed grant remains legacy YOLO. No production state,
route, binary or main changes. Before promotion require independent gate
closure and explicit acceptance of exact artifact. After approved update,
perform audited migration, obtain fresh local confirmation for native YOLO
and verify the actual ChatGPT connection. Keep the new bundle for forward
recovery; old executables cannot read schema 4.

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

### Optimized candidate verification

Candidate `../candidate/veyl` is one Linux ELF built with the guarded Cargo
release profile. SHA-256
`7ce8ceddfea19f4beadb3db65622b08ae96c19ca9824bb076c7c22b1c4675275`.
The isolated source has base commit `a807b61e2d93333f624cc5d734bff0712c5a55dc`.
The candidate receipt and source checksum manifest identify the working
tree used for this trial.

- Formatting, warning-denied all-target Clippy, JavaScript syntax, and
  149 Rust tests passed. New black-box regressions covered native and
  OAuth admission, downgrade, descendant cancellation, pipe and PTY,
  normalization of legacy grants, goal ownership, restart, and corruption.
- Standard refused execution when the Bubblewrap binary was replaced in
  the disposable namespace. Native execution, real Git writes and local
  socket access succeeded in the same fixture.
- A deadline-free native job completed in 307.66 seconds across gateway
  restart. The repeated request returned its original job ID, and the
  final logs included output from before and after the restart.
- Brave browser pairing and Goals UI passed. A paired PTY monitor exercised
  navigation, pause, resume, and confirmed cancellation.
- Four isolated single-ELF updater scenarios passed, including rollback
  after failed startup and refusal of foreign alias paths.
- A real isolated Codex app-server discovered 76 candidate tools and ran
  the native command canary. The production Veyl app connection still uses
  the deployed binary and returned `Broad job denied: Protected directory
  has a hardlink alias` on its command canary. Candidate verification with
  the actual ChatGPT client is pending operator-approved routing.
- The 28 independent pins remained byte-identical. Across the 293 cases,
  including the supplemental three-mode suite, 228 passed and 65 failed.
  The old selectors, policy schemas, and sandbox assumptions conflict with
  the candidate. See [legacy gate disposition](TWO_MODE_ACCEPTANCE.md).
  Applicable failure examples and exact outputs are in `../locked-logs/`.
  This run is development verification. AGY owns the replacement gate.

### Loopback performance

Comparison used the installed release and optimized candidate with 100
audited writes, 40 reads, 24 status requests, and 16 trivial commands in
separate disposable profiles.

| Measurement | Installed median | Candidate median |
| --- | ---: | ---: |
| Dashboard status | 4.911 ms | 0.962 ms |
| MCP read | 0.570 ms | 0.497 ms |
| Native exec round trip | 244.640 ms | 218.871 ms |

Native exec p95 moved from 249.494 ms to 255.687 ms. Both idle samples
recorded zero scheduler ticks over two seconds. Resident memory moved
from 8,428 KiB to 9,456 KiB. The status route now reads the live cached
policy and checks ledger availability. Full audit verification remains
an explicit operation. Raw timing and test outputs are alongside the
candidate. The production PID, executable, configuration and routing
remain in place.

## 2026-11-27 — 0.6.1-beta single-executable release deployed and published

Operator explicitly accepted bundle `single-binary.WbADoDZC/release-0.6.1-beta` (veyl SHA-256 `b534c40338a9a52e2d9e7805ee551051bbb88ce0655cbffdc23d37b9ffea9a39`). BridgeDev verified 214 source manifest entries, 28 locked pins, 13 focused integration cases and four isolated migration/rollback scenarios against this exact ELF. AGY reported 153 Rust and 293 locked/supplementary cases passing and warning-denied Clippy clean. One privileged host-tmpfs Funnel case was skipped; external ChatGPT and Android remain unverified.

Production upgrade process `mwz1z62j-s8a6ej` exit 0: 0.6.1-beta installed in both managed bin directories, each containing one regular `veyl` executable and relative `mcp-gateway` and `veyl-monitor` symlinks. Existing unit and configuration hashes unchanged. Service active PID 26100, all 2590 audit records verify against pre-upgrade anchor, ChatGPT YOLO/Codex Standard/AGY Standard grants unchanged. Updater rollback bundle `~/.veyl-update-backups/938f20130c352c2eb26eff80e0ab10d4` retained; private deployment receipts and prior binaries in candidate parent `production-upgrade-0.6.1-beta.Fukd25vv`.

Accepted source committed and promoted to main at `ac2c3f8cb9fdf21e1b2858fafeeecaf11c95e7db`, tag `v0.6.1-beta` published. GitHub Latest API confirms v0.6.1-beta; exactly two uploaded assets (`veyl`, `SHA256SUMS`), both remote SHA-256 digests verified, with automatic GitHub source archives. Historical releases preserved. Crates.io 0.6.1-beta published and confirmed by registry search from a clean detached checkout of accepted commit (`cargo publish --locked --no-verify` after independent full acceptance). Final deployment/publication verification `mwz20mtx-7b6rai` exit 0; no active update journal. Existing TUI processes may require reopening. Next gate: real client interoperability and opt-in BridgeDev replacement trials.

## 2026-11-27 — Independent AGY acceptance PASS on `0.6.1-beta` single-executable candidate (`single-binary.WbADoDZC`); operator release acceptance pending

Completed independent verification, code/security audit, version bump to `0.6.1-beta`, guarded rebuild, and release staging in candidate `single-binary.WbADoDZC/source` (base `46527bfd94974703a30237b2df71d2cdaec9d54e`, dirty candidate working tree with single-ELF changes + `0.6.1-beta` bump) and optimized single-ELF bundle `../release-0.6.1-beta/`:
- Single-executable distribution & integrity: `cargo metadata --no-deps --offline --locked` reports `veyl 0.6.1-beta` with exactly one binary target `veyl` (`src/main.rs`) and library `mcp_gateway` (`src/lib.rs`). `../release-0.6.1-beta/` contains only `veyl` (`11462664` bytes, SHA-256 `b534c40338a9a52e2d9e7805ee551051bbb88ce0655cbffdc23d37b9ffea9a39`) and `SHA256SUMS` (`sha256sum -c` PASS). Invoking `veyl --version`, `veyl monitor --version`, and `veyl connector --version` prints `veyl 0.6.1-beta`, `veyl-monitor 0.6.1-beta`, and `veyl-connector 0.6.1-beta`.
- Code & security audit (`src/gateway_main.rs`, `src/monitor.rs`, `src/connector/mod.rs`, `src/local_cli.rs`, `src/platform/linux/cli.rs`, `src/service_cli.rs`, `src/update_cli.rs`): verified internal `veyl-monitor`/`--monitor-worker` and `veyl-connector`/`connector` dispatch, relative compatibility symlink validation (`is_alias` requiring exact target `veyl`, `st_uid == geteuid()`, `st_nlink == 1`, rejecting foreign symlinks), alias-aware `PrivateStage`, rollback journal (`original_alias`), `clean_private_dir` cleanup, and preserved legacy systemd unit matching via `render_existing`/`verified_gateway_alias`.
- Clippy & Rust suite (`tests/guarded_cargo.py`): `clippy --all-targets -- -D warnings` PASS (0 warnings); `test -- --test-threads=1` **153/153 PASS** (0 failed, 0 ignored: `lib` 43, `veyl` 86, `bridgedev_parity_and_nightshift` 3, `gate3_operator` 11, `onboarding` 6, `pass2_mutation` 4).
- Locked acceptance (`tests/prepare_locked_artifacts.py` + `rust-mcp-gateway-lab`): **28/28** locked test pins verified intact before and after execution; all 28 pinned suites **287/287 PASS** (including `--features test-hooks` `locked_audit_chain.py` **13/13** crash-injection `case 12a`) plus `locked_three_modes.py` **6/6 PASS** (**293/293 locked/supplementary cases**, 0 failed, 0 skipped; temporary staging dir removed).
- Upgrade, rollback, systemd, durable identity & OAuth/gateway integration (`../release-0.6.1-beta/veyl` with temporary harness aliases removed after runs):
  - `tests/durable_update_service.sh ... single-binary` (`0.6.0-beta` `release-0.6.0-beta-final.KH9o63jx` -> `release-0.6.1-beta`): **PASS** (`SINGLE_ELF_LEGACY_MIGRATION_PASS`, `SINGLE_ELF_REINSTALL_PASS`, `SINGLE_ELF_FAILED_START_ALIAS_ROLLBACK_PASS`, `SINGLE_ELF_FOREIGN_SYMLINK_REFUSED_PASS`).
  - `tests/durable_update_rollback.py` (`0.5.0-beta` -> `release-0.6.1-beta`): **3/3 PASS**.
  - `tests/systemd_lifecycle.sh`: **PASS**; `tests/updater_lifecycle.sh`: **PASS** (4/4 lifecycle stages); `tests/gate3_runtime.py ... full`: **PASS**; `tests/test_guarded_cargo.py`: **6/6 PASS**.
  - `tests/durable_identity.py`: **3/3 PASS**; `tests/durable_identity_loopback.py`: **PASS** (Btrfs `126 -> 127`, ext4 `1792 -> 1793`, tmpfs strict `st_dev`).
  - Private-namespace `tests/oauth_bounded_workspace.py`: **1/1 PASS**; `tests/oauth_funnel.py` (host UID 1000): **4 PASS, 1 skipped** (`test_funnel_advanced_exact_consent_and_family_boundary` skipped without privileged `VEYL_TEST_BOUNDED_WORKSPACE` host tmpfs mount, as non-privileged userns remaps root `/usr/bin` to overflowuid).
  - OAuth & browser: `oauth_yolo_cross_gateway` **2/2**, `oauth_yolo_lifecycle` **3/3**, `oauth_managed_login` **2/2**, `managed_login_yolo` **1/1**, `oauth_native` **17/17**, `oauth_jobs` **3/3**, `oauth_commands` **2/2**, `oauth_interactive` **4/4**, `oauth_upstreams` **3/3**, `onboarding_browser.py` (`FIRST_RUN_BROWSER_PAIRING_PASS`, `DASHBOARD_TABS_AND_KEYBOARD_PASS`).
  - Connector, dashboard & core feature suites: `oauth_http_preview` **6/6**, `connector_preview` **2/2**, `connector_persistence` **2/2**, `platform_probe` **2/2**, `product_features` **9/9**, `permission_modes` **5/5**, `dynamic_jobs` **5/5**, `extended_jobs` **3/3**, `job_streams` **1/1**, `linux_features` **16/16**, `activity_features` **3/3**, `context_and_system` **3/3**, `git_tools` **3/3**, `process_sessions` **10/10**, `timeshift` **9/9**, `extensions_and_proposals` **3/3**, `workspace_dashboard` **2/2**, `upstream_workspace` **4/4**, `upstream_workspace_jobs` **3/3**, `marketplace_install` **4/4**, `runtime_bundles` **2/2**, `direct_remote_boundary` **2/2**, `http_header_hardening` **2/2**, `test_dashboard_preview` **1/1**, `test_chatgpt_plugin_package` **3/3** (`android_http.py` 5/5 is Termux/Android target only).
- Packaging & credentials preflight: `cargo package --offline --locked --allow-dirty --no-verify` verified cleanly (`veyl-0.6.1-beta.crate`), `gh auth status` (`kmanisk`) and `~/.cargo/credentials.toml` present.
- Release gate (`AGENTS.md`): production `mcp-gateway` and canonical `~/Projects/veyl` remain untouched pending explicit operator acceptance of `../release-0.6.1-beta/` before local upgrade, production verification, `main` promotion, GitHub `v0.6.1-beta` release (`veyl` + `SHA256SUMS` only, marked Latest), and `crates.io` publication.

## 2026-11-27 — Single-executable distribution candidate (not yet released)

Operator requested a single Veyl binary and correct GitHub Latest metadata. Published `v0.6.0-beta` was marked a regular GitHub release with Latest explicitly set; API confirms `v0.6.0-beta`. Its tag and verified assets remain unchanged for legacy updater compatibility.

Isolated source `single-binary.WbADoDZC/source` at base `46527bfd94974703a30237b2df71d2cdaec9d54e`: one Cargo binary target, internal monitor/connector dispatch, test-only copies with legacy invocation names for the pinned lab, single-ELF bundle support, strict relative compatibility symlinks (`mcp-gateway`, `veyl-monitor` -> `veyl`) within each existing managed bin directory, alias-aware transactional backup/recovery, and exact legacy systemd unit compatibility. Fresh source installs build one executable. Old published updater refuses the new layout before mutation; first upgrade must use the verified new bundle CLI. No production changes.

Guarded optimized build `90862329657440a7` exit 0, preview `../single-elf-preview.x1SxkMfo/veyl` SHA-256 `a74f1582742afbd0034b0e145f61c8beafbe9a9fac2a5919a51cf8ea8cca0e8b`. `mwz04ytp-an8pw5`: four isolated service scenarios passed (legacy migration, reinstall, failed-start alias rollback, foreign symlink refusal), then incorrect connector test invocation failed. `mwz06jq1-rkz550`: connector, permission and product checks passed, then incomplete compatibility fixture lacked sibling `veyl`. Corrected fixture rerun `mwz07mfc-caymnz` exit 0: OAuth cross-gateway 2, lifecycle 3, connector preview 2, persistence 2, permission modes 5, product features 9, dynamic jobs 5, Linux features 16 (44 cases). `mwz08uqd-2t4h26` exit 0: live paired `veyl monitor --view health` with only single bundle ELF, Cargo metadata exactly one binary, all 28 locked pins intact, Latest API verified. Production PID 48528 unchanged. No full Rust/locked acceptance on this refactor yet; free space below 40 GiB admission threshold, guard not bypassed. Pruned only inspected inactive Veyl package build cache under shared lock after verifying accepted bundle; no production files removed.

Next: authorize a new version (suggest 0.6.1-beta), full guarded acceptance and exact candidate approval before publishing. Do not replace already published version or remove legacy release assets needed by old updaters. New release should upload only `veyl` and `SHA256SUMS`; GitHub generates source archives. Set Latest explicitly and keep beta in version/title.

## 2026-11-27 — 0.6.0-beta deployed and published

Operator explicitly accepted source `f204dc257b1bdd8bde8c11811d84bf5b6e58a9cd` and bundle `release-0.6.0-beta-final.KH9o63jx`. BridgeDev repeated the rollback, durable identity, and cross-gateway tests (8/8), plus three isolated systemd scenarios; verified 28 locked pins and 287 locked case receipts. AGY's full acceptance was 228 Rust, 293 locked/supplementary and 150 Python cases. The verified new updater completed production installation; all six installed binary copies match, service active, policy and unit byte-identical, existing ChatGPT YOLO/Codex Standard/AGY Standard grants unchanged, audit head v2 and all 2,590 records verified against the pre-upgrade anchor. Rollback bundles retained. Main fast-forwarded, tag `v0.6.0-beta` resolves to the accepted commit, GitHub prerelease published with all eight asset digests verified, and crates.io `veyl 0.6.0-beta` published and confirmed by registry search. Packaging used a clean detached checkout and `--no-verify` after full independent acceptance, avoiding ignored bytecode files. Deployment receipts retained privately under the accepted commit's artifacts directory. Next: actual external-client interoperability and BridgeDev parity trials; do not retire BridgeDev yet. No host reboot or Android verification performed.

## 2026-11-27 — Independent AGY final acceptance PASS on 0.6.0-beta (`f204dc257b1bdd8bde8c11811d84bf5b6e58a9cd`); operator release acceptance pending

Completed full independent verification and security audit of `fix/0.6.0-beta-durable-rollback` at commit `f204dc257b1bdd8bde8c11811d84bf5b6e58a9cd` and optimized bundle `../release-0.6.0-beta-final.KH9o63jx/`:
- Manifest & checksum integrity: 215/215 files in `../SOURCE_SHA256SUMS-0.6.0-beta-final.KH9o63jx` (`sha256sum -c` PASS), all four binary digests in `../release-0.6.0-beta-final.KH9o63jx/SHA256SUMS` PASS (`veyl` `ad75f7985f2bfc8b302a62c3ac8d38773104f13bec37f42a9aa3914481102002`, `mcp-gateway` `be8b7ad89bc8218ead7987109c27bd4c9b67229b13a33ed7c260fb209cfd90dc`, `veyl-monitor` `7ecebd5ca3d4776a38fd9d4ab6025335f4abf9de3bc28402631eed3359fa6933`, `veyl-connector` `0b5b18758f42f0798e524b5fc4b4f53c7387a5482e4ac541d0ef5f34badd41e6`), `veyl --version` / `mcp-gateway --version` report `0.6.0-beta`, 28/28 locked pins intact.
- Independent rollback & migration audit (`src/update_cli.rs`, `src/security/audit/ledger.rs`, `src/http/mod.rs`, `src/service_cli.rs`): verified legacy updater refusal before unsafe migration (`startup_transaction` rejects missing `legacy_audit` when `.head` is `v1`), verified prefix & `policy_sha256` checking in `restore_legacy_audit` / `restore_legacy_tip` (never rewrites tip backwards or drops history, rejects `staging.fs` and open stages), exclusive `PolicyFile::lock`, listener binding + admission delay while `active.json` is present, and clean service restart recovery. Confirmed zero remaining defects; note operational packaging detail that running `tests/*.py` without `-B` creates untracked `tests/__pycache__` (`rm -rf tests/__pycache__` keeps clean `cargo package` tree).
- Clippy & Rust suite: `cargo clippy --all-targets -- -D warnings` PASS (0 warnings); `cargo test -- --test-threads=1` **228/228 PASS** (0 failed, 0 ignored: `lib` 43, `mcp_gateway` 75, `veyl` 75, `veyl-monitor` 11, `bridgedev_parity_and_nightshift` 3, `gate3_operator` 11, `onboarding` 6, `pass2_mutation` 4).
- Rollback, systemd, durable-identity, loopback & bounded-tmpfs integration (`../release-0.6.0-beta-final.KH9o63jx/`):
  - `tests/durable_update_rollback.py` (against preserved `release-0.5.0-beta`): **3/3 PASS** (interrupted migration recovery, wrong-prefix refusal, changed-policy refusal, YOLO grant preserved).
  - `tests/durable_update_service.sh` (isolated nested `systemd --user` + network namespace): **PASS** (`LEGACY_UPDATER_REFUSED_UNSAFE_MIGRATION_PASS`, `FAILED_START_AFTER_MIGRATION_ROLLBACK_PASS` after induced post-migration startup failure restoring `v0.5.0-beta` and `v1` head cleanly, `SUCCESSFUL_LEGACY_UPGRADE_PASS`).
  - `tests/durable_identity.py`: **3/3 PASS**; `tests/durable_identity_loopback.py`: **PASS** (real kernel Btrfs `118 -> 119` remount recovery, Btrfs snapshot subvolume rejection, ext4 `1792 -> 1793` remount & copied-FS rejection, volatile `tmpfs` strict `st_dev` check; all mounts cleaned).
  - Production read-only verification (untouched `~/.local/state/veyl/clients.json`, PID `1012`): `audit verify` PASS (`VERIFY_RESULT=VALID records=2590 segments=1 bytes=844995`), `mode list` PASS (`chatgpt yolo`, `codex standard`, `agy standard`).
  - Disposable 64 MiB / 4096-inode host `tmpfs` `tests/oauth_funnel.py`: **5/5 PASS** (0 skipped, cleanly unmounted).
  - Remaining 32 Python integration suites (`oauth_yolo_cross_gateway` 2, `oauth_yolo_lifecycle` 3, `oauth_native` 17, `oauth_interactive` 4, `timeshift` 9, `upstream_workspace` 4, `permission_modes` 5, etc.): **139/139 unittest cases PASS** (150 total unittest cases in integration run) plus `tests/onboarding_browser.py` (`FIRST_RUN_BROWSER_PAIRING_PASS`, `DASHBOARD_TABS_AND_KEYBOARD_PASS`).
- Locked acceptance (`tests/prepare_locked_artifacts.py`): **28/28** pin hashes intact; all 28 suites **287/287 PASS** (`locked_audit_chain.py` 13/13 with `--features test-hooks`), plus `locked_three_modes.py` **6/6 PASS** (**293/293 locked/supplementary total**, 0 skipped, staging dir cleaned).
- Packaging & release readiness preflight: `cargo package --offline --locked --no-verify` succeeded on clean commit `f204dc257b1bdd8bde8c11811d84bf5b6e58a9cd` (`veyl-0.6.0-beta.crate`, 189 files, 598.9 KiB compressed); `gh auth status` (`kmanisk`) and `~/.cargo/credentials.toml` verified present.
- Release gate (`AGENTS.md`): local installation using `../release-0.6.0-beta-final.KH9o63jx/`, production verification, `main` promotion, GitHub `v0.6.0-beta` release, and `crates.io` publication await explicit operator acceptance of this exact verified candidate.

## 2026-11-27 — 0.6.0-beta migration rollback checkpoint PASS (BridgeDev focused verification)

Implemented the missing legacy audit rollback transaction after the independent
review in `../DURABLE_ROLLBACK_REVIEW-2026-11-27.md`. The updater captures the
verified v1 prefix and policy SHA-256 in its private journal before stopping
the service, validates the complete current ledger and compatible history on
rollback, and atomically restores the legacy head format with the current tip.
It never copies an old head over newer records. Recovery rejects changed policy,
wrong prefixes, incompatible staging proofs, and unresolved staging records
without restoring old executables. Both failed-start rollback and explicit
`update --recover` use this path. Legacy updater startup is refused before
incompatible migration; the new service binds its listener but delays request
admission until the pending update journal is cleared. Use the verified new
bundle CLI for the one-time upgrade and retain it for recovery.

Final optimized bundle `../release-0.6.0-beta-final.KH9o63jx/`:
- veyl: ad75f7985f2bfc8b302a62c3ac8d38773104f13bec37f42a9aa3914481102002
- mcp-gateway: be8b7ad89bc8218ead7987109c27bd4c9b67229b13a33ed7c260fb209cfd90dc
- veyl-monitor: 7ecebd5ca3d4776a38fd9d4ab6025335f4abf9de3bc28402631eed3359fa6933
- veyl-connector: 0b5b18758f42f0798e524b5fc4b4f53c7387a5482e4ac541d0ef5f34badd41e6

Guarded release build `0c3f9ed3a3d242bf` exit 0; warning-denied all-target
Clippy `7adb551a29684235` exit 0. Process `mwyyfvz4-53lp8a` exit 0:
33/33 focused unittest cases (rollback 3, durable identity 3, cross-gateway 2,
YOLO lifecycle 3, native OAuth 17, permission modes 5) plus three real isolated
systemd scenarios: old updater refused/old service restored, new startup fails
after actual audit migration/old service restored, successful new updater
upgrade. Existing YOLO authorization verified with actual v0.5.0-beta binaries
in the ordinary-user recovery fixture; nested service fixture uses Standard
because nested broad isolation probing is unavailable. Negative control
`mwyyfg1q-kt0cjb` fails against the prior build lacking the old-updater guard.
All 28 locked hashes intact. Prior AGY 228 Rust/293 locked/real loopback results
apply to the earlier durable candidate, not a fresh full acceptance of this
checkpoint. No real reboot or production migration performed. Older binaries
cannot read v2 metadata outside the validated upgrade rollback contract.
If recovery detects incompatible new state, it fails closed for operator review.

Production v0.5.0-beta PID 1012 and canonical main remain unchanged. Operator
requested a push; publish this tested source on the separate
`fix/0.6.0-beta-durable-rollback` branch. Main promotion and version publication
require acceptance of the exact updated artifact and remaining release checks.

## 2026-11-27 — Veyl 0.6.0-beta reboot-safe durable identity blocker resolved and verified; renewed operator acceptance pending

Resolved the Btrfs reboot `st_dev` blocker identified in `../AUDIT_REBOOT_HANDOFF-2026-11-27.md` (`st_dev` `58 -> 56 -> 58` while inode `20901595` remained unchanged) while retaining the original `../release-0.6.0-beta/` bundle untouched and staging the corrected candidate separately in `../release-0.6.0-beta-durable/`:
- Shared reboot-stable filesystem identity (`src/security/durable_id.rs`, `src/security/mod.rs`): added safe `DurableFs` (`Persistent { fs_type, fsid }` vs `Volatile { fs_type, device }`) and `DurableObjectId` under `#![forbid(unsafe_code)]` via `fstatfs` and `fstatvfs`. Supported persistent filesystems (`btrfs`, `ext2/3/4`, `xfs`, `f2fs`, `bcachefs`, `jfs`, `reiserfs`, `zfs`) with non-zero `f_fsid` survive reboot device-number renumbering, while Btrfs `f_fsid` folds the subvolume `treeid` so snapshot/subvolume substitutions fail closed; volatile mounts (`tmpfs`, `ramfs`, `overlayfs`) and zero-`f_fsid` filesystems remain strictly bound to live `st_dev`. Same-boot descriptor/race/session/job/updater/tmpfs guards retain strict `(st_dev, st_ino)`.
- Audit ledger & explicit recovery (`src/security/audit/ledger.rs`, `src/security/audit.rs`, `src/audit_cli.rs`, `src/http/operator.rs`): versioned `Head` `v2` stores `durable: DurableObjectId` alongside `active: [st_dev, st_ino]` and exact `tip`. Same-`st_dev` `open()` safely upgrades legacy `v1` checkpoints to `v2` after full genesis-to-`tip` verification without modifying records or resetting history; mismatched-`st_dev` `v1` fails closed until explicit `veyl audit recover-identity --config PATH | --log PATH`, which requires a persistent FS, exact `inode` match, and 100% intact cryptographic hash chain, upgrades `.head` to `v2`, and logs `audit_identity_recovery`. Corrupted ledgers, inode mismatches, `tmpfs` remounts, and already-`v2` mismatches are rejected.
- Persistent bindings & migrations across other subsystems: updated `Rule` (`src/protected_paths.rs`, plus audited `veyl protected-paths migrate` in `src/protected_cli.rs`), durable OAuth `veyl-native-oauth-v2` root binding with safe exact-`dev` `v1 -> v2` migration (`src/http/oauth.rs`, `src/http_common/oauth_http.rs`, `src/http_common/oauth_http/durable.rs`), provider-only `upstream_workspace_roots` grants (`src/upstream/workspace.rs`, `src/upstream/admin.rs`), and optional `StageProof.fs` (`src/tools/filesystem.rs`, `src/tools/timeshift.rs`).
- Verified against separate candidate `../release-0.6.0-beta-durable/` (`veyl` `f5458e8d24cf1a9f835f1feb2cf5cdc179d96dc69adc06136f704984d790f3a0`, `mcp-gateway` `5af26d6f182fdb1f9ed2df7cbeadbdfe79adb4c50455c89af4a4482e8fdba89c`, `veyl-monitor` `7ecebd5ca3d4776a38fd9d4ab6025335f4abf9de3bc28402631eed3359fa6933`, `veyl-connector` `d8ef920fe99a82c82f8c62854b97ab15c54c07c3717b366d462f05e247355c2`):
  - `cargo clippy --all-targets -- -D warnings`: pass (0 warnings).
  - `cargo test -- --test-threads=1`: 228/228 pass, 0 failed, 0 ignored.
  - `tests/durable_identity.py`: 3/3 pass (`v2` device tolerance, `v1` stale rejection & `audit recover-identity`, `protected-paths migrate`, `mcp-servers workspace-folder` durable grant).
  - `tests/durable_identity_loopback.py`: pass across real kernel loop mounts (Btrfs `st_dev` `118 -> 119` remount recovery, Btrfs snapshot subvolume substitution rejection, ext4 `1792 -> 1793` remount recovery & copied-FS rejection, volatile `tmpfs` strict `st_dev` rejection; all disposable mounts cleanly unmounted).
  - Production read-only compatibility check (untouched `~/.local/state/veyl/clients.json` & PID `1012`): `audit verify` passed (`VERIFY_RESULT=VALID records=2590 segments=1 bytes=844995`) and `mode list` confirmed existing grants intact (`chatgpt yolo`, `codex standard`, `agy standard`).
  - Disposable 64 MiB/4096-inode host `tmpfs` `tests/oauth_funnel.py`: 5/5 pass, 0 skipped, clean unmount verified.
  - All 32 additional Python integration suites + `onboarding_browser.py`: 139/139 unittest cases + browser probe pass (147 unittest cases total + loopback + browser probe).
  - Locked acceptance via `tests/prepare_locked_artifacts.py`: 28/28 pin hashes verified; all 28 suites 287/287 pass (`locked_audit_chain.py` 13/13 with `--features test-hooks`), plus `locked_three_modes.py` 6/6 pass (293/293 locked/supplementary total, 0 skipped, staging dir cleaned).
  - Crate & release preflight: `cargo package --offline --locked --allow-dirty --no-verify`, `../SOURCE_SHA256SUMS-0.6.0-beta-durable`, and `../veyl-0.6.0-beta-durable-source.tar.gz` verified; `gh auth status` (`kmanisk`) and `~/.cargo/credentials.toml` ready.
- Operator acceptance gate (`AGENTS.md`): local `veyl update` / install, production restart, canonical `~/Projects/veyl` `main` promotion, GitHub `v0.6.0-beta` release, and `crates.io` publish await renewed explicit operator acceptance of `../release-0.6.0-beta-durable/`.

## 2026-11-27 — Veyl 0.6.0-beta candidate verified (OAuth YOLO state isolation, re-consent clamp, 293/293 locked + bounded tmpfs PASS); release HOLD

Prepared and verified release candidate `0.6.0-beta` (target tag `v0.6.0-beta`) in
`public-connector.b64EhS58/source` and staged optimized binaries in `../release-0.6.0-beta/`:
- Cross-gateway state isolation (`src/protected_paths.rs`, `src/jobs/broad.rs`, `src/http/oauth.rs`, `src/skills.rs`): added `CONTROL_PLANE_DIRS` (`.veyl-login`, `.local/state/veyl`, `.local/state/mcp-gateway`, `.config/mcp-gateway`, `.veyl-update-backups`) and `.veyl-update.lock` to mandatory protection (`is_mandatory`) and `Broad::prepare` masking, plus top-down `--dir` creation in `Broad::command` for absent ancestor directories before `bwrap --tmpfs` binds. Added `is_mandatory_for_skills` so `Skills::parse` preserves the default sibling `~/.local/state/veyl/skills` store initialized by `veyl init` / `veyl setup` while keeping raw file tools, git, upstreams, and protected-path rules blocked across all control-plane dirs.
- Privilege resurrection prevention (`src/http_common/oauth_http.rs`, `src/core/oauth.rs`): `operator("/approve")` now calls `state.grants.downgrade_oauth_client(&oauth_client_id)` when approving `ConnectionMode::Standard`, permanently clamping all earlier grant families for that client so subsequent fresh `Yolo` approvals cannot resurrect old family privileges. Added unit test `reconsent_to_standard_clamps_old_yolo_families_across_later_yolo_grant`.
- Version bump and preflight (`Cargo.toml`, `Cargo.lock`, `README.md`): bumped `veyl` package version to `0.6.0-beta`; verified `cargo package --offline --locked --allow-dirty --no-verify` (`veyl-0.6.0-beta.crate`, 193 files) and release credentials presence (`gh auth status`, `~/.cargo/credentials.toml`).
- Verified against `../release-0.6.0-beta/` (`veyl` `74e49fbc89432144ad6ed196cf49fdb1726ea1f616ed86d7a06c0fd8c1ebc244`, `mcp-gateway` `005a248ac1f6df38384499b86c2efa3538cf28978098317118bbe254ddf7f3c8`, `veyl-monitor` `7ecebd5ca3d4776a38fd9d4ab6025335f4abf9de3bc28402631eed3359fa6933`, `veyl-connector` `64f719f780818375d5f70932fcfea333477f4d0f15f8322e707f38835c8446a`):
  - `cargo clippy --all-targets -- -D warnings`: pass (0 warnings).
  - `cargo test -- --test-threads=1`: 222/222 pass, 0 failed, 0 ignored.
  - `tests/oauth_yolo_cross_gateway.py`: 2/2 pass (`test_native_state_is_masked`, `test_reconsent_never_revives_old_yolo`).
  - `tests/oauth_yolo_lifecycle.py`: 3/3 pass.
  - Disposable host `tmpfs` (64 MiB, 4096 inodes, UID/GID 1000, mode 0700, `nosuid,nodev`) `VEYL_TEST_BOUNDED_WORKSPACE` run of `tests/oauth_funnel.py`: 5/5 pass, 0 skipped, clean unmount/removal verified.
  - Locked acceptance via `tests/prepare_locked_artifacts.py`: 28/28 pin hashes verified; all 28 suites 287/287 pass (`locked_audit_chain.py` 13/13 with `--features test-hooks`), plus `locked_three_modes.py` 6/6 pass (293/293 locked/supplementary total, 0 skipped, staging dir cleaned after run).
  - Remaining Python integration suites: 134/134 unittest cases plus `onboarding_browser.py` (`FIRST_RUN_BROWSER_PAIRING_PASS`, `DASHBOARD_TABS_AND_KEYBOARD_PASS`) across 31 suites against `../release-0.6.0-beta/` (total 144 Python unittest cases across 34 scripts + browser probe passing).
  - Explicit non-applicable/held checks: `tests/android_http.py` requires `target_os = "android"` (Termux); `tests/updater_lifecycle.py` stops at the foreground live-instance guard because production `mcp-gateway` PID `1042` remains untouched.
- Operator acceptance gate (`AGENTS.md`): local `~/.local/bin` install, production service restart, canonical `~/Projects/veyl` `main` promotion, GitHub tag/release `v0.6.0-beta`, and `crates.io` publish await explicit operator approval of this exact verified candidate.

## 2026-11-27 — Direct OAuth onboarding, genuine per-connection YOLO, mode switch, and selective logout PASS; external-client HOLD

Completed the remaining direct OAuth onboarding and per-connection permission
architecture in candidate `public-connector.b64EhS58/source`:
- Simplified `veyl login` (`src/oauth_cli/managed.rs`, `src/oauth_cli/onboarding.rs`, `src/tailnet/oauth_provider.rs`, `src/http/mod.rs`): interactive TTY workspace selector (default CWD, validated outside `~/.veyl-login`), actionable Tailscale MagicDNS/HTTPS/Funnel prerequisite guidance, automatic `--managed-login` job profile initialization (`Standard` read-only default), best-effort MCP URL clipboard copy (`wl-copy`/`xclip`/`xsel`), and `--no-ui` control.
- Per-connection mode persistence & genuine OAuth Broad YOLO (`src/core/oauth.rs`, `src/core/oauth/persistence.rs`, `src/http_common/oauth.rs`, `src/http_common/oauth_http{,/durable}.rs`, `src/http/{admission,oauth,mod}.rs`, `src/jobs/{mod,broad,launch,runner,receipt,session,api}.rs`): new DCR registrations and approvals default to `Standard`; local approval (Dashboard `#oauth` and `veyl oauth`) allows explicit `YOLO` (`BroadYolo`) bound to mode-specific `scope_fingerprint`. Fixed `Broad::command` masked-ancestor containment check (`src/jobs/broad.rs`) so `~/.veyl-login/profile` inside masked `~/.veyl-login` validates properly. OAuth `BroadYolo` reuses `Tool::in_yolo_preset`, `Broad::prepare` protected-path masking/read-only binds, native audit logging (`oauth-job-v1-...`), and systemd job resource ceilings (`MemorySwapMax=0`, `TasksMax=128`, `CPUQuota<=100%`, `256 MiB`, `300s`), enforced pre-spawn under `.oauth-admission-lock` via `active_family_guard_with_mode(..., required_yolo)`. `FULL` remains disabled over OAuth.
- Persistent mode switching & selective logout (`src/mode_cli.rs`, `src/local_cli.rs`, `src/oauth_cli.rs`, `src/oauth_cli/managed.rs`, `src/http/dashboard/app.js`, live `control.sock` IPC): `veyl mode` (`list`, `get`, `standard`, `yolo`), `veyl oauth mode`, and Dashboard `#oauth` persist mode changes atomically. Escalation (`standard -> yolo`) revokes existing Standard grant families and requires fresh OAuth authorization; downgrade (`yolo -> standard`) immediately clamps active families and denies elevated operations. `veyl logout` supports live and offline single-client (`--client ID`, TTY disambiguation) and explicit `--all` revocation.

Verified cleanly on optimized candidate artifacts in `../preview-oauth-yolo/` (`SHA256SUMS` all 4 OK: `veyl`, `mcp-gateway`, `veyl-monitor`, `veyl-connector`):
- Clippy `--all-targets -- -D warnings`: PASS (exit 0).
- Rust suite (`guarded_cargo test -- --test-threads=1`): 221 passed, 0 failed (`mcp_gateway` lib 38, `mcp-gateway` 74, `veyl` 74, `veyl-monitor` 11, `bridgedev_parity_and_nightshift` 3, `gate3_operator` 11, `onboarding` 6, `pass2_mutation` 4).
- New & existing Python integration suites: `tests/oauth_yolo_lifecycle.py` 3/3, `tests/oauth_managed_login.py` 2/2, `tests/managed_login_yolo.py` 1/1, `tests/oauth_funnel.py` 4/4 + 1 skipped (dedicated host tmpfs), `tests/oauth_native.py` 17/17, `tests/oauth_http_preview.py` (`veyl-connector`) 6/6, `tests/oauth_jobs.py` 3/3, `tests/oauth_commands.py` 2/2, `tests/oauth_interactive.py` 4/4, `tests/oauth_upstreams.py` 3/3, `tests/permission_modes.py` 5/5, `tests/direct_remote_boundary.py` 2/2, `tests/dynamic_jobs.py` 5/5, `tests/process_sessions.py` 10/10, `tests/git_tools.py` 3/3, `tests/timeshift.py` 9/9, `tests/context_and_system.py` 3/3, `tests/product_features.py` 9/9, `tests/test_dashboard_preview.py` 1/1, `tests/test_guarded_cargo.py` 6/6, `tests/runtime_bundles.py` 2/2, `tests/platform_probe.py` 2/2, `tests/onboarding_browser.py` PASS. (`tests/updater_lifecycle.py` stopped on live production PID 1042 guard as expected.)
- Locked acceptance: 28/28 pin hashes verified intact; 21 applicable non-hooked locked Python suites passed 209/209 cases; `locked_audit_chain.py` passed 12/13 (subcase `12a_genuine_interrupted_write` requires `--features test-hooks`).
- Canonical `~/Projects/veyl` clean; production PID `1042` untouched; no version bump, commit, or push.

## 2026-11-27 — Managed login/logout and native YOLO isolation PASS; release HOLD

Operator authorized continued compilation and isolated YOLO testing. Reclaimed
only inspected inactive dev build intermediates (361.2 MiB and 1.3 GiB logical);
verified release backups and left the 40 GiB build guard unchanged. First build
found a String error conversion, fixed; optimized build 9e86da1c5933410a passed.
Staged preview-managed-login.xtuheNeW passed 37 integration cases, one advanced
bounded tmpfs positive case skipped. Additional security review found that
native broad YOLO could read the new managed OAuth directory. New regression
tests/managed_login_yolo.py failed against that earlier binary at the intended
read-denial assertion. Added mandatory managed state mask to Broad and path
conflict checks. Guarded optimized build 8050e43db3134ce8 exited 0. Exact
artifacts: ../preview-managed-isolation.9MrrYGsG; all four SHA256SUMS pass.
BridgeDev ordinary-user regression mwy2s57n-sr7h0b exited 0: 38 passed,
one skipped (dedicated bounded tmpfs needed). Managed login/logout 2/2,
native permission modes 5/5, dynamic YOLO confinement 1/1, new managed-state
isolation 1/1 (direct read/write denial, command mask including socket),
native OAuth 17/17, Funnel 4/4 + one skip, boundary 2/2, OAuth HTTP 6/6.
28 locked pins verified; pre-doc tree fe6eb1095802dd4051780cc3588f65fed7fc47dc2048699005aa1946908c08a9.
Production PID 1042 unchanged; canonical main clean. No AGY delegation,
public route, version bump, commit or push. Native YOLO tests are NOT proof of
remote OAuth YOLO. The managed Standard profile remains read-only; real
per-connection mode selection and broad OAuth admission are unimplemented.
Do not run sensitive managed profiles alongside an unpatched native broad
gateway; previously admitted old jobs and explicitly broad/full native roots
need separate migration review. Actual external client acceptance, full
new-candidate acceptance and exact operator approval remain pending.

## Historical — Managed login/logout draft; initial compile BLOCKED

Implemented a managed Standard-only CLI lifecycle in src/oauth_cli/managed.rs,
a private same-UID Unix shutdown listener in the existing foreground runtime,
and exclusive stopped-profile durable revoke-all with interrupted-revoke
recovery. Managed path ~/.veyl-login/profile; first login uses cwd or --root
and explicit public confirmation, later login resumes the saved issuer.
Logout stops only the managed runtime, waits for its lifetime lock, revokes
registrations and grants under the durable store lock, preserves workspace
and audit, and clears the pending marker after successful revocation.
Added tests/oauth_managed_login.py for duplicate login, live and offline
logout, interrupted durable revoke, and reconnect. Genuine OAuth YOLO and
per-connection mode changes, interactive workspace selection, Tailscale
login guidance and clipboard automation remain unimplemented.

rustfmt parsed/formatted the new module, Python AST parse and git diff
--check passed, all four previous optimized checksums passed (mwy2dy6c-tnl24u).
Guarded compile e5fb9f690c0642b4 refused admission (exit 75, 39.91 GiB free).
New Rust code has not been compiled or runtime-tested; do not deploy.
No cache deletion, version bump, commit or push. Operator requested routine
implementation and verification through BridgeDev, not automatic AGY
delegation; candidate AGENTS.md updated accordingly.

## 2026-11-27 — Onboarding UX correction requested (historical)

Operator wants one-command login/logout and easy per-connection mode
selection, with Standard default and explicit local YOLO selection.
See the new onboarding checkpoint in DIRECT_REMOTE_PLAN.md. Live CLI inspection
confirms only low-level oauth setup/run and local consent/list/revoke currently
exist; native OAuth explicitly rejects non-Standard policy. Existing native
mode CLI is not proof of OAuth mode support. No Rust code, binaries or
production settings changed for this design correction. Do not release the
old workflow as the final onboarding experience. Next implement managed
profile lifecycle, local consent/mode selection and safe revocation; preserve
existing broad YOLO semantics, resource boundaries and client independence.
Independent acceptance of changed security paths and live-client tests remain
required.

## 2026-11-27 — Direct OAuth release scope confirmed; live acceptance HOLD

Operator chose the existing client-independent direct OAuth MCP architecture.
Hosted relay and standalone plugin packaging are deferred, not release
gates. Existing experimental artifacts are preserved; no Rust or runtime
change is needed for this scope decision. Direct live preview HTTPS discovery
passed from the host. The private package was created but offered desktop
launch; web custom creation failed before successful OAuth client registration.
Actual read/write/command, revocation/reconnect and Android client checks remain
unverified. See DIRECT_REMOTE_PLAN.md for the short concrete acceptance matrix.
Preserve 293 locked/supplementary, 217 Rust and full mounted 5/5 independent
acceptance evidence; do not rerun the full suite for documentation only.
BridgeDev regained access; HEAD 66995f1c6e700dcf19e57fd5086df69648fe83f5,
all four preview-resource-final checksums passed, canonical main clean,
production mcp-gateway PID 1042 observed, 41 GiB available (mwy1tseh-9xi26n).
No isolated preview process was observed in the process list. Production
promotion remains on HOLD until live acceptance and operator release approval.

## Advanced mounted acceptance — independent PASS; live client HOLD

AGY completed the outstanding full advanced simulated Funnel suite against unchanged preview-resource-final binaries, with a disposable operator-authorized 64 MiB/4096-inode host tmpfs (UID/GID 1000, mode 0700, nosuid,nodev). Full 5/5 PASS, zero skips; fixed bounded namespace launcher 1/1 PASS. Raw evidence: ~/.gemini/antigravity-cli/brain/dccf4a3e-1235-47ad-b36b-6285659d2393/scratch/advanced_funnel_host_tmpfs.log. BridgeDev independently verified that log, exact pre-documentation-update tree e56eeaed59c7563a8a37cabba39e6678b5915b0980c27e91e4f7dcdb65cb5028, all four binary hashes, 28 pins, fixture absence and no remaining mount (mwxxg1rd-n9y7p2). Production PID 203133 unchanged; canonical main clean, 41 GiB available. All local/simulated gates closed; actual isolated HTTPS/DCR/Plugin Creator operator test remains, then exact release approval and versioned deployment. No new host mount or public route authorized by this report.

## AGY resource-hardening acceptance — local/simulated PASS; promotion HOLD

AGY report accepted locally, not for live public promotion. BridgeDev verified the exact pre-edit tree SHA-256 3b68480fffd08500fca86722ee47003e589333e1712935e2e7daf2be8d734fac, HEAD 66995f1c6e700dcf19e57fd5086df69648fe83f5, 28 pins, all four optimized checksums and raw clean 293-case log (~/.gemini/antigravity-cli/brain/dccf4a3e-1235-47ad-b36b-6285659d2393/scratch/locked_293_clean.log). Test-only fix moves private namespace re-exec before fixture import to preserve the binary argument. Direct invocation with one binary argument passed; 12 focused tests passed (bounded workspace 1, interactive 4, Funnel 4, plugin packaging 3), full mounted advanced positive case skipped (mwxx6aeg-wg4cho exit 0). Runtime code/binaries unchanged. No rebuild or complete locked rerun required for this test-only correction, but new working tree identity differs. AGY found immediate tmpfs remount can reuse device/inode: do not reuse durable authorization across a recreated mount; fresh profile/authorization required as operator precaution; automated mount-generation binding remains unimplemented. Root-owned executable checks must not be weakened to accommodate user namespace overflow UID. A temporary operator-authorized host tmpfs and exact full advanced simulated test are outstanding, followed by real isolated HTTPS and private plugin connection, then release approval. No live route, host mount, version change, install or publication performed.

## 2026-11-26 — Resource-hardening checkpoint: local PASS; promotion HOLD

Implemented zero swap and a maximum of 128 tasks in verified systemd job scopes; public writable OAuth profiles now require a private dedicated tmpfs (at most 256 MiB/16384 inodes, nosuid,nodev, UID-owned mode 0700). Admission, consent, recovery and signed detached job receipts enforce the bounded workspace. This is volatile storage; no persistent quota-backed workspace or global multi-profile resource quota is implemented. Trusted upstream effects are outside the workspace limit.

Local evidence: 217 Rust tests passed (before readiness correction and test-module relocation); after the readiness correction all 28 unchanged pinned suites passed, 287 cases, plus six supplementary three-mode cases. Receipt: ../locked-resource-final/receipt.json; pinned run: ../locked-resource-final-results.log. Targeted OAuth: 13 passed, one full advanced mounted-workspace positive case skipped; guard 6/6, packaging 3/3. Private namespace 1 MiB aggregate ENOSPC positive test passed twice, including staged binary. Four updater lifecycle scenarios passed. First nested namespace invocation failed ENOSPC; direct ordinary-user unshare passed. Locked permission fixture required its intended umask 022 instead of inherited 077; no locked tests changed. Readiness record partial-write race fixed. Clippy passed after test-only module relocation; the final guarded release build completed with exit 0 (job dcd1322e085b4028; optimized compile 2m20s). Four exact optimized executables preserved and SHA256SUMS verified in ../preview-resource-final/; previous preview checksums still pass. Documentation-only updates followed the runtime build. The final source needs independent AGY restaging, including the full bounded advanced positive test. Actual external OAuth and ChatGPT Plugin Creator acceptance, operator review of exact candidate and promotion authorization remain required. Production unchanged.

## 2026-11-26 — Advanced direct-remote candidate: implementation PASS; release HOLD

Candidate: `/home/onyx/.local/share/veyl-development/candidates/public-connector.b64EhS58/source` (uncommitted; canonical main unchanged). Optimized preview: `../preview-advanced-release/`; all four SHA256SUMS entries verified.

- Durable OAuth admission lock serializes grant writes with worker spawn and IPC input admission; deterministic real-worker denial/positive-control regression passed.
- Explicit `--funnel-advanced` with `--funnel` and selected job/upstream grants enables managed Standard capabilities with exact local consent and matching recovery flags. Existing defaults unchanged. Simulated Funnel passed; no live route opened.
- Private ChatGPT package generator: `tests/chatgpt_plugin_package.py`, with strict HTTPS discovery/issuer/resource/PKCE/DCR validation, no credentials, and fixture tests. Actual Plugin Creator upload awaits a verified live preview endpoint and operator authorization.
- Final Rust: 215/215; focused Python: 98/98 across 19 suites; guard/package: 9/9; browser pairing and dashboard keyboard/tabs passed; Clippy all-targets -D warnings and optimized build passed. First regression process disconnected after 71 integration cases; remaining suites rerun separately. All 28 locked hashes matched; full independent locked execution is not claimed.
- Evidence: `../final-advanced-regressions.log`; tail process `mwxuradv-rri5i0` exit 0; compilation job `df1964b6f0a742c6`, release `6742e933333c474c`, Clippy `a65e3e86670f43bb`. Logs under ~/.local/state/chatgpt-local-coder/jobs/. Disk 40.08 GiB free; do not bypass guarded build thresholds.
- Remaining gates: AGY independently verifies exact candidate, including complete locked acceptance; operator-approved isolated actual HTTPS/ChatGPT OAuth private plugin test; then explicit release version approval, production deployment and rollback verification. Arbitrary writable workspace has no disk quota: use a bounded dedicated workspace/filesystem before live advanced testing. Trusted upstreams may have side effects/shared state. No live endpoint, plugin creation, version bump, commit, push or production change.

## Runner launch authorization hardening — local PASS / public HOLD (2026-11-26)

Added optional signed receipt `oauth_launch` with original native policy revision and access/native credential deadline; legacy/noninteractive receipts omit it and stable session identity is unchanged. Before spawning an OAuth interactive workload, the runner requires this authority, acquires the nonblocking native policy snapshot lock and holds it through spawn, verifies durable family again, and rechecks the deadline. Missing authority, stale policy, active writer, expired deadline or invalid family fail closed. A revocation after the last durable family read is revocation of an already-admitted workload; the read and spawn are not an atomic OAuth transaction. Existing running sessions retain their admitted sandbox and fresh IPC authorization. No public scope widened.

Storage: removed only inspected obsolete compiler intermediates in canonical and candidate targets, actual +3.47 GiB available; original candidate executables' four hashes verified. Guarded single-job builds used shared canonical cache, no incremental/debug info. First process record mwxtijho-kquc8y disappeared after compilation. Recoverable job 918bbaa4c48b4aeb compiled and new negative control passed; 8 unrelated filesystem tests returned ENOSYS in restricted system-job execution (exit 101). Ordinary UID1000 rerun mwxtl8p1-u2qfgt: 73/73 PASS. Full guarded `test --no-run` job 34f8596f8f6a4d32 exit 0; ordinary direct execution mwxtncvi-u84uqn all nine targets 215/215 PASS (34+73+73+0+11+3+11+6+4). Runtime process mwxtlgka-aooeou: OAuth interactive 2/2, native sessions 10/10, OAuth commands 2/2 PASS; parity 3/3 separately mwxtm6y6-ci3npe. Clippy all-targets warnings denied job b1ff5ec9f17f498e exit 0. All 28 locked hashes and diff check PASS (mwxtofuh-lnmyqf); production PID 203133 still installed binary, main clean. Durable build logs ~/.local/state/chatgpt-local-coder/jobs/{918bbaa4c48b4aeb,34f8596f8f6a4d32,b1ff5ec9f17f498e}.log.

Preserved exact fresh debug executables and SHA256SUMS in `../preview-runner-launch/` (copy receipt mwxtornv-tbv367). No release build or complete locked battery rerun in this checkpoint; independent AGY acceptance pending. New negative test directly exercises launch authority check (current policy, stale revision, expired deadline, busy exclusive writer); it does not deterministically interleave live worker spawn with OAuth revocation. Next: targeted worker race control and full locked acceptance, then separately reviewed public capability admission. No commit/push/install/routes/grants changed.

## Takeover checkpoint — focused runtime verification PASS / full build HOLD (2026-11-26)

ChatGPT/BridgeDev rechecked the dirty candidate at base `66995f1c6e700dcf19e57fd5086df69648fe83f5` without rebuilding: existing debug binary passed OAuth interactive 2/2 (process mwxszzpr-09p9q1), legacy process sessions 10/10 and OAuth dynamic commands 2/2 (mwxt3kit-41tqnf); all 28 locked pins verified unchanged (mwxt3pyj-y56cbo). These are focused integration reruns, not independent AGY acceptance or a fresh build-to-source receipt. The previous 213 Rust, 96 focused and 105 locked cases remain reported historical results; 15 locked suites and optimized release are still outstanding.

Added candidate-only `tests/guarded_cargo.py` and `tests/test_guarded_cargo.py`, plus candidate AGENTS.md guidance. Six guard tests PASS and live preflight refused a build at 37.08 GiB free (mwxt350w-5rkdyl, exit 0 for the verification wrapper). The guard serializes cooperating builds via a shared lock, selects canonical target/build cache, uses one Cargo job, disables incremental/dev/test debug symbols, puts scratch on that disk, refuses below 40 GiB and stops its own process group below 15 GiB. It is not a filesystem quota and does not control unguarded processes. No Rust rebuild, production change, public activation, deletion, commit or push.

Source review clarification: runner pre-spawn checks durable OAuth family and sandbox/receipt/resource conditions; the native policy revision and request deadline are checked in Channel::step on signed IPC. The runner launch record does not carry the native revision/credential deadline, so the prior report's claim of both checks at both boundaries is not established. Review the admitted-launch/revocation race and add a targeted negative control before considering public interactive admission. Durable OAuth snapshot integrity is an unkeyed SHA-256 checksum, not a MAC or a defense against arbitrary outside same-UID processes. Public activation remains HOLD.

## Direct remote MCP — local OAuth interactive sessions PASS / public activation HOLD (2026-11-26)

Explicit `--workspace-interactive` on fresh setup and recovery alongside `--workspace-jobs` adds persistent pipe and PTY process sessions (`process_start`, `process_input`, `process_resize`, `shell_status`, `shell_reset`) in the existing offline, writable Standard workspace sandbox with mandatory systemd resource ceilings (`300s` max runtime, `100%` CPU, `256 MiB` RAM, `65536` bytes per stream, `4096`-byte UTF-8 input frames, no `extended_runtime`, no public `--funnel`). Reuses native `src/jobs/session.rs`, `src/jobs/session/channel.rs`, `src/jobs/session/terminal.rs`, and `src/jobs/runner.rs` without adding a parallel execution engine. Each session is bound to its OAuth grant family (`oauth-job-v1-<sha256>`), `Channel::step` and runner preflight validate both native `clients.json` (`PolicyFile::input_snapshot` + `expires_at`) and sealed durable `oauth-state.json` (`verify_active_family`: client registration, active family digest, `access_until_ms`, `family_until_ms`, non-interrupted snapshot), and OAuth interactive calls record metadata-only durable audit entries without logging raw stdin or bearer credentials. Non-interactive `--workspace-jobs` and `--workspace-commands` defaults remain unchanged (interactive/PTY profiles and `process_*`/`shell_*` tools still refused without explicit `--workspace-interactive`).

Verification (`CARGO_INCREMENTAL=0 -j 2`, `../target/debug/{veyl,mcp-gateway,veyl-connector,veyl-monitor}`): `cargo clippy --all-targets --offline --locked -- -D warnings` PASS; `rustfmt --check` on touched Rust files and `node --check src/http/dashboard/app.js` PASS; `cargo test --offline --locked -- --test-threads=1` 213/213 PASS (including 5 new tests across `durable.rs`, `jobs/config.rs`, and `jobs/session.rs`); 19 focused Python suites (`tests/oauth_interactive.py` 2/2 plus `oauth_commands.py`, `oauth_upstreams.py`, `oauth_jobs.py`, `oauth_native.py` with Chromium CDP, `oauth_funnel.py`, `oauth_http_preview.py`, `connector_preview.py`, `connector_persistence.py`, `direct_remote_boundary.py`, `http_header_hardening.py`, `linux_features.py`, `product_features.py`, `dynamic_jobs.py`, `extended_jobs.py`, `job_streams.py`, `process_sessions.py`, `permission_modes.py`, `activity_features.py`) totaling 96/96 PASS; `tests/onboarding_browser.py` (`FIRST_RUN_BROWSER_PAIRING_PASS`, `DASHBOARD_TABS_AND_KEYBOARD_PASS`) PASS; 28/28 locked SHA-256 pins intact; 13 applicable locked acceptance suites (`105/105`, including `locked_durable_jobs.py`, `locked_output_caps.py`, `locked_mode_suites.py`, `locked_three_modes.py`, `locked_dashboard_acceptance.py`, `locked_managed_job_cleanup.py`, `locked_protected_path_blockers.py`) PASS. Remaining 15 locked suites (e.g. `locked_audit_chain` requiring `test-hooks`, stdio/HTTP legacy M1/network suites) and optimized `--release` builds were not run in this incremental pass. Production `~/Projects/veyl` and live services untouched; public Funnel interactive access remains disabled.

## Direct remote MCP — local OAuth dynamic-command PASS / public activation HOLD (2026-11-26)

Explicit `--workspace-commands` on fresh setup and recovery, in addition to `--workspace-jobs`, permits exec_command/task_run in the existing offline, writable Standard workspace sandbox. Exact profile opt-in and consent fingerprint, family job ownership, durable receipts and mandatory systemd resource ceilings retained. Dynamic execution uses workspace root only, no ephemeral worktree or alternate roots, maximum 300s/100% CPU/256MiB/65536 bytes per stream, at most 2s synchronous wait. New launches fail closed when systemd scope is unavailable. Interactive sessions remain excluded pending separate runner-side authorization review. No public jobs or broader mode.

Build d25d0b2522e64aa8 exit 0, ~/.local/state/chatgpt-local-coder/jobs/d25d0b2522e64aa8.log: fmt, JS syntax, Clippy all-targets, four binaries, nine Rust test executables. New tests/oauth_commands.py 2/2 PASS (mwxqyifp-rx8ixk), real commands, durable family isolation, workspace escape/socket/alias denial, resource limits, explicit restart option, no-scope launch refusal. Consolidated ../oauth-command-final.log verified 208/208 Rust and 8/8 initial command/upstream/jobs integrations; native browser test then failed because optional chaining readiness was true when DOM nodes did not exist. Fixed the readiness predicate to require both elements present and visible, retaining the exact pairing-fragment removal assertion. Reran interrupted and remaining 68/68 cases using ../verify-command-tail.py (mwxr0cl3-tsfb9h exit 0, ../oauth-command-tail.log). Total 76/76 focused integrations, both browser probes and all 28 pinned hashes PASS. Locked lab unchanged. Full independent locked acceptance and external public HTTPS clients remain untested. Next interactive process gate; signed runner IPC admission must preserve OAuth family ownership and grant expiry/revocation semantics. Production unchanged; no deployment or permission expansion.

## Direct remote MCP — local OAuth upstream providers PASS / public activation HOLD (2026-11-26)

Explicit local `--workspace-upstreams --upstream-manifest ABSOLUTE_FILE` for setup and `--workspace-upstreams` on run. Strict unique JSON manifest, owner-controlled file, 1–4 configured providers with 1–16 named tools each. Offline trusted system stdio without external script mounts or runtime bundles; credential-free loopback HTTP only. No provider workspace mounts, private CA or inherited credentials. Exact consent scope and durable policy bind each grant; upstream discovery/calls audited under family-derived principal. Fresh upstream transport sessions are not provider-side tenant isolation; trusted providers may share application state and have side effects. Existing non-upstream consent contract unchanged. Public upstream grants remain disabled.

Build 5c59a0d46958442e exit 0, four binaries, Clippy all-targets, nine test executables. Native upstream tests 3/3 (mwxqgrx1-g51qnx). Consolidated ../oauth-upstream-final.log records 208/208 Rust and 74/74 focused integrations, including 3 upstream cases, previous 71 regression cases. Tracker disappeared after integration total; after verifying no remaining test process, separate ../oauth-upstream-browser.log confirms both real browser probes, all 28 locked hashes and diff check PASS. Actual upstream stdio and loopback HTTP invocation, exact grants, refresh/restart, revocation and policy change tested. No independent full locked acceptance, external client interoperability or live public route. Production unchanged; no release or permission expansion.

## Direct remote MCP — local OAuth named commands and jobs PASS / public activation HOLD (2026-11-26)

New explicit local `--workspace-jobs --job-profiles ABSOLUTE_FILE` onboarding and recovery with `--workspace-jobs`. Seven named command/job tools, exact profile consent fingerprint, writable offline workspace, bounded profiles and mandatory systemd CPU/memory/runtime backstop; no arbitrary shell/interactive tools or public jobs. Domain-separated per-family job owner, signed receipt marker, exact job/list/log/cancel ownership and local authenticated operator aggregate recovery after revocation. Descriptor-scoped workspace scan before admission and runner launch rejects multiply-linked regular files, special files and mount crossing within bounded traversal; external same-UID races remain out of scope. Existing job receipts omit new field for legacy mode, and non-job OAuth consent response is unchanged. No production permission change.

Initial implementation build mwxpnevd-p5h4lr and two OAuth job cases passed. Hardened resource-ceiling variant build f02219ad7f3d45f5 passed; test initially referenced an incorrect status key, corrected to assert exact resource_ceilings. 3/3 new tests passed (mwxpyxec-c15fao). Regression exposed additional fields in non-job consent scope, fixed without weakening old tests. Final build 161836e041224523 exit 0, log ~/.local/state/chatgpt-local-coder/jobs/161836e041224523.log: fmt/diff/Clippy all-targets -D warnings, four binaries and all nine Rust test executables. Final exact-source run mwxq4fsu-wwl2wv exit 0: ../verify-jobs-compat-final.py and ../oauth-jobs-compat-final.log record 208/208 Rust, 71/71 focused integrations (3 new OAuth jobs, 17 native OAuth, 3 Funnel, 14 connector/HTTP, 16 Linux, 9 product, 5 dynamic jobs, 3 extended jobs, 1 job-stream), browser pairing/tabs, all 28 locked hashes intact. No full independent locked acceptance or actual external OAuth/TLS test. Next explicit upstream capability group and independent review before adding broader dynamic commands or public jobs. No Codex delegation.

## Direct remote MCP — foreground Funnel provider PASS (fixture) / public activation HOLD (2026-11-26)

Implemented dedicated foreground Tailscale LocalAPI provider, explicit `oauth setup/run --funnel`, authorized free 8443/10000 port detection, ETag conditional update and exact foreground ownership/read-back, private dashboard boundary and lease-driven teardown. Existing route configuration is preserved. Restart recovers the exact persisted issuer and refuses a different hostname or port; local-only profiles cannot silently switch origins. Native OAuth remains mandatory regardless of proxy metadata, including private Serve clients using the same hostname. No production changes, extra grants, new daemon or dependencies. Real external TLS and actual live-daemon route cleanup remain unverified; test fixture models that behavior.

Final fmt, Clippy all targets -D warnings and four debug binary build passed (mwxo5fnt-hxlvyw exit 0). Final exact source regression: 208/208 Rust tests and 20/20 native OAuth/Funnel cases (../oauth-funnel-final.log; process tracker disappeared only after these completed). After verifying no leftover test process, unfinished 39/39 integration cases plus real browser pairing/tabs and all 28 locked pin hashes passed (mwxoets7-wjdrzz exit 0, ../oauth-funnel-tail.log). Total 59/59 focused integrations. Installed Tailscale 1.104.7 read-only IPN initial event and strong conditional config version compatibility: mwxo5uv1-vhq93f exit 0, ../verify-real-ipn-readonly.py; actual Serve configuration digest unchanged before/after. No public route was created on the real daemon. Existing production service PID 203133 observed unchanged. Full independent locked acceptance, actual external client OAuth and exact release approval remain outstanding. Next native capability expansion must preserve per-OAuth-family job ownership and explicit operator approval; do not automatically enable broad execution or upstream grants.

## Direct remote MCP — scoped workspace-tools PASS / public activation HOLD (2026-11-26)

After the directory safety and bounded-worker gate, added explicit `--workspace-tools` on fresh `veyl oauth setup` and matching `veyl oauth run`. This grants exactly nine native Standard tools: read_file, write_file, apply_patch, edit_file, create_directory, list_directory, directory_tree, file_info, search_files. Default read-only and previous four-tool workspace-edit remain unchanged. Exact scope fingerprint, durable policy/root binding, local consent and strict mutation admission remain mandatory. Wrong restart profile and ungranted exec are denied. No jobs, extra roots or broad modes enabled. Shared inspection now bounds list output to 512 items and scans to 16384 entries/deadline; tree visits to 512 entries/deadline, with explicit truncation; file_info hashing to 1 MiB with no-follow, nonblocking open and size/link checks. No guarantee against arbitrary concurrent same-UID file changes.

Build mwxnewnz-tmn1oq exit 0: all-target Clippy -D warnings and four debug binaries. Native OAuth 17/17 (mwxnicwo-ai3lku, ../oauth-workspace-tools-initial.log), Linux 16/16 and product 9/9 plus browser probes (mwxnj5p3-v38jxl, ../oauth-workspace-tail.log), remaining connector/HTTP 14/14 (mwxnk7hj-d0dka9, ../oauth-workspace-http.log). Total 56/56 focused integration cases for expanded source; 28/28 locked hashes verified unchanged. Previous bounded-worker checkpoint 208/208 Rust unit/integration harness tests; not rerun in full after workspace expansion. No full locked acceptance or public web-client acceptance yet.

Next implementation: fixed-origin dedicated tunnel provider with ownership receipts, collision checks and disposable activation/rollback fixtures; review separate job/command and upstream capability groups with per-registration/family ownership before exposure. Public activation remains on hold until actual HTTPS OAuth interoperability and AGY acceptance. Existing production remains untouched. ChatGPT implements directly; AGY independently verifies. Operator requested continuous implementation without routine confirmation pauses.

## Direct remote MCP — directory safety and bounded OAuth workers PASS (2026-11-26)

Directory gate mwxmvpes-ynmn50 exit 0: two focused native Rust tests plus real HTTP parity (1/1), including symlink escape and audit checks. Prior draft reviewed/imported with 193-entry manifest. Same-UID external rename race and partial creation on error remain documented; no claim of atomic recursive mkdir.

Moved OAuth HTTP mutex acquisition and durable lifecycle commits to bounded spawn_blocking work (8 public, 4 operator slots per server). Native pre-body policy, credential and durable admission audit and dashboard consent use the same slots; tool dispatch retains its existing separate bounded workers. Permits owned by actual workers survive request cancellation, and state remains serialized with commit-before-response and fail-closed storage. No new service or dependency. A slow transaction can still delay serialized OAuth operations; admin has reserved worker capacity, not independent state. A timed-out admitted transaction may finish, so inspect before retrying.

Build mwxn4rxm-gz6wvp exit 0: fmt, all-target Clippy -D warnings, nine test executables, four binaries. ../verify-blocking-final.py and ../oauth-blocking-final.log record 208/208 Rust (zero ignored/failed) and 30 completed focused integration cases (16 native OAuth, 6 connector OAuth HTTP, 2 connector preview, 2 connector persistence, 2 direct boundary, 2 header hardening). Tracker disappeared during Linux suite; verified no process remaining and reran only missing cases with ../verify-blocking-tail.py (mwxncqcb-13picu), ../oauth-blocking-tail.log confirms 16 Linux + 9 product + real browser onboarding PASS, 28 pins intact. Total 55/55 focused integrations. No full locked suite or public acceptance yet. Next expand explicit scoped filesystem tools with bounded inspection and verify before broader commands/jobs. ChatGPT implements, AGY independently accepts; no Codex.

## Operator workflow correction and directory safety review (2026-11-26)

Only ChatGPT via BridgeDev implements and integrates; AGY alone independently
verifies. No further Codex delegation. Earlier separately launched Codex
directory draft had already exited 0 before this instruction. Original
193-entry baseline was verified and only src/tools/filesystem.rs,
src/tools/mutation.rs and tests/bridgedev_parity_and_nightshift.rs were
reviewed/imported (process mwxmv2a5-2z5a95 exit 0). Directory creation now
uses descriptor-relative mkdirat, no-symlink/no-mount-crossing opens,
identity revalidation and audit intent before mutation. OAuth grants still
exclude create_directory. Outside same-UID rename races and partial trees
on error remain documented limitations. Normal-user focused tests:
process mwxmvpes-ynmn50; local acceptance is pending until its actual exit
and output are inspected. Existing production remains unchanged.

## Direct remote MCP — scoped workspace-edit OAuth PASS / public activation HOLD (2026-11-26)

Added explicit `--workspace-edit` to fresh onboarded setup and repeat on run. Default stays read_file-only. Edit profile permits only read_file/write_file/apply_patch/edit_file under Standard, no extra roots, no jobs; legacy raw operator fixture stays read-only. Exact durable policy/root binding retained. Local consent displays native workspace, Standard mode and sorted tool list, and edit approval requires matching scope_fingerprint from inspection. Dashboard sends it; CLI accepts it with the existing exact binding fields. No new dependency or mode escalation.

Negative control on initial build exposed legacy Standard atomic hardlink detach accepted by write_file. New OAuth-only strict_alias_scope reopens and checks pinned workspace identity and rejects multiply-linked mutation targets via the existing descriptor-relative target metadata guard; legacy behavior untouched. New tests exercise real write/patch/edit, traversal, absolute, symlink and hardlink denial (including patch/edit), unchanged outside content and inode, missing/wrong fingerprint, denied create_directory/exec, restart flag and durable revoke. Source review also identified create_directory's path-based create_dir_all as an unresolved symlink/race risk; not enabled for OAuth, needs independent disposable reproduction and descriptor-relative fix before wider exposure.

Initial build 1d4d2aaaf60545bd exit 0; initial integration 15 passed, one expected negative failed (hardlink); fixed as above. Final build 37cc2f7ec88041f4 exit 0 (log ~/.local/state/chatgpt-local-coder/jobs/37cc2f7ec88041f4.log), all-target Clippy, fmt, JS syntax, four debug binaries and nine test executables. Ordinary process mwxk01ia-zhoah7 exit 0, ../oauth-edit-final.log and ../verify-edit-final.py record 203/203 Rust, 55/55 focused integrations (16 native OAuth), existing browser pairing/tabs PASS, 28 locked pins verified. Full locked acceptance battery and cloud interoperability pending. Production inspected active PID 203133 NRestarts=0; no installation, version bump, grants or network changes.

Candidate public-connector.b64EhS58/source, base 66995f1, uncommitted. Next independent Codex task: safely fix scoped directory creation and test aliases/renames without widening OAuth; then blocking persistence isolation, additional capability groups, real tunnel/provider integration and client acceptance. AGY independently audits frozen candidate; BridgeDev verifies and owns subsequent integration. See DIRECT_REMOTE_PLAN.md.

## Direct remote MCP — automated local onboarding PASS / public activation HOLD (2026-11-26)

Operator prioritized onboarding ahead of wider native capabilities. Added `veyl oauth setup --root ABSOLUTE_EXISTING_WORKSPACE --profile ABSOLUTE_NEW_DIRECTORY [--open-ui]` and `veyl oauth run --profile ABSOLUTE_EXISTING_DIRECTORY [--open-ui]`. Fresh descriptor-relative non-replacing private profile creation, existing parent ownership and no-follow checks, mode 0700 directories/0600 state, separate workspace, one managed Standard read_file client, generated native credential verifier (raw token not retained), private audit, durable OAuth state, internally generated per-launch operator credential. Both listeners ephemeral loopback, fixed synthetic https://veyl.example origin, no tailnet; optional existing one-use dashboard pairing via xdg-open. Onboarded runs disable legacy bearer operator routes, while explicit older fixture mode remains compatible. Restart uses existing state only; duplicate setup, concurrent run, unsafe paths and missing state fail closed. Partial initialization is retained for inspection, never automatically overwritten/deleted. No service or public route enabled.

Implementation in src/oauth_cli/onboarding.rs, src/oauth_cli.rs, src/http/{mod,oauth,dashboard}.rs; user-facing README and DIRECT_REMOTE_PLAN.md updated. Build b1bd5a37641a478f exit 0: fmt, diff check, all-target Clippy -D warnings, four binaries. Initial 15/15 native OAuth integration PASS, including automated setup/browser opener argument capture and paired approval, real native read, restart/revoke, no raw bearer, no default state adoption, refusal of unsafe/duplicate/missing state. Final test build 6e27107363c44b77 exit 0; logs ~/.local/state/chatgpt-local-coder/jobs/{b1bd5a37641a478f,6e27107363c44b77}.log. Ordinary UID1000 process mwxjk3w5-ercchs exit 0, ../verify-onboarding-final.py and ../oauth-onboarding-final.log record 203/203 Rust, 54/54 focused integrations (15 native OAuth, 6 connector OAuth HTTP, 2 connector preview, 2 connector persistence, 2 direct boundary, 2 header hardening, 16 Linux, 9 product), existing first-run real-browser pairing and dashboard keyboard/tab probe PASS, 28/28 locked pins intact. Full locked acceptance suite not rerun. No new dependencies, version bump, production installation, service restart, route changes or production grant changes.

Candidate public-connector.b64EhS58/source, base 66995f1, uncommitted. Local onboarding is complete for isolated read-only preview; actual web-client onboarding is still blocked by broader capability review, blocking persistence isolation, tunnel provider integration and cloud interoperability. No official plugin or public connector URL created. See DIRECT_REMOTE_PLAN.md.

## Direct remote MCP — local dashboard and CLI OAuth consent PASS / public activation HOLD (2026-11-26)

Added local OAuth connections dashboard tab, exact binding inspection and explicit approve/deny/revoke UI, and Linux `veyl oauth list|inspect|approve|deny|revoke --listen 127.0.0.1:PORT --config ABSOLUTE_POLICY`. Both new interfaces use existing one-use dashboard pairing/session/CSRF controls, exact local admin Origin, singleton CSRF and cookie validation, strict bounded JSON, no query/forwarding markers. Native policy read lock held through consent transaction; approval revalidates live policy/root/audit. Denial and revocation remain possible after policy becomes ineligible. No mode or grants created. CLI auto-pairs using explicit preview config, accepts operation details over stdin and signs out. New CLI pairing supersedes an outstanding unredeemed pairing code, consistent with existing pairing semantics. UI uses textContent for unverified names, clears review on input change/logout and confirms exact ID/callback/resource/native client. Disabled on normal gateway startup; public MCP cannot access admin OAuth endpoint. Legacy separate bearer operator fixture endpoints remain isolated and must be consolidated/retired before public exposure.

Implementation in src/http_common/oauth_http.rs, src/http/oauth.rs, src/http/dashboard.rs, dashboard/index.html and app.js, src/oauth_cli.rs and Linux CLI dispatch. Initial build 535b0c2c573e4b3a exit 0; initial integration found a test expected 404 where public Origin enforcement returns 403; corrected test and added no-Origin 404 assertion. Second 11/11 native and 12/12 with real disposable Brave browser PASS. Final build a4f270c6d8a0419b exit 0 (log ~/.local/state/chatgpt-local-coder/jobs/a4f270c6d8a0419b.log), fmt, JS syntax, all-target Clippy -D warnings, nine test binaries and all four debug executables. Final ordinary UID1000 process mwxj8zol-jr5r4p exit 0; ../oauth-consent-final.log and ../verify-consent-final.py record 203/203 Rust and 52/52 focused integration tests (13 native OAuth including real browser, 6 connector OAuth HTTP, 2 connector preview, 2 connector persistence, 2 direct boundary, 2 header hardening, 16 Linux, 9 product); 28/28 locked pins unchanged and diff check. New tests cover local pairing/CSRF, exact binding, denied cross-origin/proxy/duplicate headers, policy change, CLI confirmation, real browser cancel/approve/deny/revoke/logout and untrusted names, durable revoke and default-disabled behavior. Full locked suite not rerun. Production inspected active PID 203133 NRestarts=0; no new dependencies, version bump, installation, service/tunnel changes or grants.

Candidate public-connector.b64EhS58/source, base 66995f1, uncommitted. Next expand native OAuth tool capability admission incrementally under existing per-client grants and modes, with negative controls and policy/session invalidation; consolidate fixture operator paths and move blocking persistence off async loop before cloud-client/tunnel acceptance. See DIRECT_REMOTE_PLAN.md.

## Direct remote MCP — durable native OAuth PASS / public activation HOLD (2026-11-26)

Added src/core/oauth/persistence.rs and src/http_common/oauth_http/durable.rs, owner-private native oauth-state.json support in src/platform/private_store.rs, and opt-in state_dir/initialize_state stdin fields in src/http/oauth.rs. No implicit initialization or overwrite. Persistent active families retain only SHA-256 digests, exact registered resource/client/redirect binding, absolute expiry and spent refresh history; pending consent, unredeemed codes, browser state, raw credentials and MCP sessions remain volatile. Restart restores unexpired access/refresh families, not expired access or family TTL. Revocation and invalid-grant replay removal persist. Native binding uses exact policy digest/path, native client and root device/inode; changes deny live calls and mismatched recovery. Requires isolated state dir, one pre-existing Standard read-only client and no jobs; prior volatile native and connector registration-only modes remain compatible.

State changes use durable interrupted-intent publication followed by atomic commit with the bounded last 2048 lifecycle receipts (operation/status/time/sequence and resolved client ID). Dirty or malformed state refuses startup; storage failures latch denial. Recovery after a dirty intent requires fresh explicit state and approval, not replaying a previous snapshot. Clock rollback before saved time rejected; detected >2s wall/monotonic discrepancy fails closed, restart uses absolute deadlines. Checksum is corruption detection, not defense against arbitrary same-UID rewriting/rollback. Native tool admission still separately requires existing audit ledger. Blocking fsync under preview state lock and bounded audit retention are intentional development limitations; no production exposure before moving persistence off the async loop, reviewing audit/recovery behavior and interoperability.

Initial build bebc58e3670645b3 exit 0, 31 library tests, all-target Clippy and bins. Initial normal-process tracker lost; checked no remaining process. Attempt via system_job 7e151769cb5e4e28 failed because NoNewPrivileges service context rejects native root fixture; not a candidate pass. Reran using ordinary UID1000 process mwxih3qs-h1ub4f, durable-oauth-http-initial.log records 7 native + 6 HTTP connector tests exit 0. Final build d7c695776b534043 exit 0, log ~/.local/state/chatgpt-local-coder/jobs/d7c695776b534043.log: formatting, all-target Clippy warnings denied, nine test executables and four debug bins. Final ordinary process mwxin0nr-j0ixyc exit 0; ../durable-oauth-final.log and ../verify-durable-final.py record strict totals 203/203 Rust and 47/47 integrations (8 native OAuth, 6 HTTP OAuth, 2 connector preview, 2 connector persistence, 2 direct boundary, 2 header hardening, 16 Linux, 9 product), 28/28 locked pins and diff check. Native tests include abrupt termination after acknowledged rotation, replay/revocation persistence, pending/session loss, valid receipt history/no raw secrets, dirty intent, corruption and write-failure latch, policy/credential/root replacement denial and no implicit reset; core tests include synthetic expiry, rollback, duplicate digest and code replay. Full locked suite not rerun. Production 0.5.0-beta PID 203133 active NRestarts=0 at inspection; no dependency, version, install, grant, tunnel or release changes.

Candidate public-connector.b64EhS58/source, base 66995f1, uncommitted. Next: authenticated local dashboard and CLI consent with CSRF and exact client/redirect confirmation, then broaden native capabilities under existing policy, test actual web-client flow and only then tunnel providers. See DIRECT_REMOTE_PLAN.md.

## Direct remote MCP — native read-only OAuth integration PASS / public activation HOLD (2026-11-26)

Moved shared HTTP authorization server to src/http_common/oauth_http.rs and private descriptor-relative store to src/platform/private_store.rs; existing connector preview CLI and durable registration behavior preserved. Added src/http/oauth.rs and explicit Linux-only `http --oauth-preview-origin https://node.example:8443` fixture mode. Requires both loopback listener ports ephemeral, no tailnet settings, reserved .example origin, pre-existing Standard read-only client with no extra roots, distinct operator bearer, available native audit ledger. Dedicated MCP listener in this mode uses OAuth only; local operator endpoints remain separate on admin listener. No mode/grant creation or widening.

Actual native read_file dispatch now works. Session scope includes stable per-authorization grant-family identity, surviving refresh but rejecting separate families even with same OAuth registration and native client. Live native policy (identity, credential verifier, root, expiry, mode, grants) and OAuth bearer revalidated at admission and blocking worker. Native audit intent/success required at each admission; detached ledger causes 503 before further reads. Native preview still volatile; registration persistence remains connector-only. No durable OAuth token family recovery, durable OAuth transition audit, dashboard consent UI, real cloud-client interoperability, or new public tunnel.

Final build 9c3ba2290d484f35 exit 0, log ~/.local/state/chatgpt-local-coder/jobs/9c3ba2290d484f35.log: fmt, warning-denied all-target Clippy, nine Rust test executables and four debug binaries. Final process mwxi3f5b-53tkk7 exit 0: 200/200 Rust, zero ignored/failed, 43/43 focused integration (4 native OAuth, 6 OAuth HTTP, 2 connector preview, 2 connector persistence, 2 direct boundary, 2 header hardening, 16 Linux, 9 product). Native positive real scoped file read plus traversal/symlink/write denial, cross-family session denial, refresh/replay/revoke, live native credential change, distinct operator secret, startup guards, detached audit ledger rejection. Initial Rust guard-borrow and Clippy errors corrected; initial fixture rejected overlapping audit/client root, fixture corrected without relaxing policy. Full locked acceptance battery not rerun; 28 original pins verified unchanged before final tests. Production remained PID 203133, active, NRestarts=0 at pretest inspection. No new dependency, version bump, deployment, tunnel change or grant change.

Candidate public-connector.b64EhS58/source, base 66995f1, uncommitted. Next implement durable owner-private hashed token-family state/replay recovery and OAuth lifecycle audit, then authenticated dashboard/CLI approval and reviewed broader tool capabilities. Keep native preview isolated and production unchanged. See DIRECT_REMOTE_PLAN.md.

## Direct remote MCP — HTTP OAuth preview + durable registration PASS / native admission HOLD (2026-11-26)

Added Linux-only explicit foreground `veyl-connector oauth-preview PORT ADMIN_PORT HTTPS_ORIGIN [PRIVATE_STATE_DIR]` and `oauth-state-init DIR HTTPS_ORIGIN`. Two loopback listeners: exact public-facing OAuth discovery, DCR, authorization/code or access_denied callback, token exchange/rotation, admission check; separate bearer-authenticated local inspect/approve/deny/revoke endpoints. Strict JSON/form duplicate and malformed input rejection, exact Host, no Origin/proxy trust, bounded bodies/connections/rate budgets, no-store/referrer/CSP headers, fixed diagnostic labels. Fixture client label is NOT a native grant. Valid OAuth access reaches deliberate 503 at /mcp; no actual MCP execution or public TLS/tunnel enabled.

Registration v1 snapshot persists client IDs, names, HTTPS redirects and exact resource in separate canonical owner-private oauth-registry.json. Reused Store descriptor-relative opening, exclusive directory lock, mode 0600/single-link check, atomic fsync and readback; no token or consent handle stored on disk. Revocation persists across restarts; all token families intentionally invalidated on restart. External state modification detected on next registration/revocation mutation latches failure; startup rejects unsafe, malformed, noncanonical or wrong-origin state. Active token persistence and durable security audit still pending. First HTTP test run found case-sensitive test header lookup and incorrect duplicate-approval status; corrected both. Added standard access_denied callback and safe state encoding.

Final build job 1ab4465d7599492d exit 0, ~/.local/state/chatgpt-local-coder/jobs/1ab4465d7599492d.log: fmt, all-target Clippy -D warnings, nine Rust test binaries, four debug executables. Final ordinary UID1000 process mwxhgh9p-v0a9tp captured 200/200 Rust (zero ignored/failed) and complete six OAuth HTTP + two connector preview + two connector persistence + two direct boundary + two HTTP hardening cases. Tracking record lost during Linux integration; verified no surviving process before rerunning only Linux and product suites (mwxhhja2-2jj0am exit 0, 16/16 + 9/9). Total final focused integration 39/39; full locked battery not rerun, all 28 locked hashes verified unchanged (mwxheqgr-8olxwe). Existing production active PID 203133 NRestarts=0. No new dependency this checkpoint, version bump, installation, service/tunnel change or release.

Next: extract preview handlers into shared HTTP auth adapter, wire live native admission and per-OAuth-grant MCP session identity/revalidation, authenticated dashboard/CLI approval, durable hashed token families and audit; prove actual native tool calls and revocation/reconnect before any tunnel. Candidate remains public-connector.b64EhS58/source, base 66995f1, uncommitted. See DIRECT_REMOTE_PLAN.md.

## Direct remote MCP — OAuth domain checkpoint PASS / public activation HOLD (2026-11-26)

Operator changed priority to self-hosted direct OAuth and tunnel first, hosted connector last. See DIRECT_REMOTE_PLAN.md; PUBLIC_CONNECTOR_PLAN.md retained as deferred alternative. Existing loopback MCP, separate dashboard, bounded admission, audit and owned Funnel routing already meet the transport baseline; no rewrite or new public route.

Added src/core/oauth.rs: bounded in-memory S256 authorization-code lifecycle, explicit local approval/denial transition, exact client/redirect/resource binding, one-use codes, hashed access/refresh tokens, rotation, replay-family invalidation, per-native-client revocation and expiry/capacity. Added src/http_common/oauth.rs: explicit HTTPS origin, exact route allowlist, metadata/challenge construction, bounded public-client registration, exact callback and resource matching, fixed mcp scope, local registration revocation. HTTP-specific URI parsing stays outside portable core. Added only cached base64 0.22.1 to manifest/lock. No version bump. Preview defaults: 5 min pending, 60 s code, 15 min access, 24 h fixed family, 128 entries, 256 rotations; not final production settings. Strict HTTPS DNS callback subset, no callback query, no CIMD or confidential registration. Current objects are not wired to live handlers and do not authorize tools. Storage is in memory and restart invalidates grants; persistent mode/grant policy remains unchanged.

Direct BridgeDev build d2489e5c2bae4e75 exit 0, log ~/.local/state/chatgpt-local-coder/jobs/d2489e5c2bae4e75.log: fmt, all-target Clippy -D warnings, all nine Rust test binaries compiled and four debug executable builds passed offline/locked. Initial OAuth core run 23/23 (8 new); registry run 28/28 (5 additional) before two Clippy findings (collapsible if and argument count), corrected with let chain and typed AuthorizationParameters. Final ordinary UID 1000 process mwxgnstu-5n3pra exit 0: all 199 Rust tests (13 new, zero ignored/failed) and 31/31 focused Python cases (2 direct boundary, 2 header hardening, 16 Linux, 9 product, 2 connector preview). New boundary test uses disposable dedicated and shared Funnel fixtures and confirms incomplete OAuth routes and public dashboard are rejected, existing bearer handshake works. 28/28 original locked hashes verified; full 287 locked cases not rerun on this development checkpoint. No production restart, tunnel alteration, app update, package publication or grant change.

Candidate ~/.local/share/veyl-development/candidates/public-connector.b64EhS58/source, base 66995f1, uncommitted. Next gate: implement HTTP parsing/handlers, authenticated local approval, durable owner-private state/audit and live policy admission in disposable instances, then test real OAuth web client interoperability. No OAuth public exposure before complete end-to-end security acceptance. Existing 0.5.0-beta remains deployed.

## 0.5.0-beta — LINUX DEPLOYED AND PUBLISHED (2026-11-26)

Operator explicitly authorized direct BridgeDev acceptance and release without another AGY run. Exact release commit `a3a8df21259510844fcab93d4ea1364ad883fcd6` matches the 178-file hardened source manifest; GitHub tag v0.5.0-beta resolves to that commit. All six prerelease assets match GitHub SHA-256 digests. Both prior Low findings fixed. Cargo publish --locked -j 1 completed (job ec9d6d9fac504f82 exit 0); cargo info independently downloaded veyl 0.5.0-beta. Downloaded crate embeds the exact release commit and all 152 non-generated/non-normalized files match the candidate source; archive SHA-256 c410a680e984f4b64680fc065b81ab16298539bfa2b175bf20ab9664e4e4a167. Direct crates API returned 403, so verification used Cargo's downloaded archive instead.

Exact hardened candidate: fmt, warning-denied all-target Clippy, 186/186 Rust cases, 287/287 locked cases across all 28 unchanged pins plus 6/6 three-mode, 48/48 focused integration, JS syntax, updater lifecycle (including active-job block, interrupted recovery and broken-service rollback), isolated systemd lifecycle all PASS. Direct strict locked runner rejects skips/expected failures; Python group 264 cases (includes six modes), build-dependent group 29. Fresh test-hooks binary used only for locked audit chain. Rust acceptance process mwxdweg3-twjx2p exit 0; locked groups mwxdw0cb-bagem4 and mwxdwu92-ntmf1e exit 0; integration mwxdxavo-s28jw3 exit 0; corrected systemd lifecycle mwxdykhf-9zgikb exit 0. Initial acceptance tracker was lost during compile; recovered compilation job b72c42357eba4088 exit 0; corrected legacy fixture binary path and systemd script argument without modifying source or locked tests. Previous AGY report is for the earlier checkpoint 3 candidate, not independent certification of these hardening changes.

Local native updater succeeded (mwxe0i88-k21omh), all three managed binaries in both ~/.local/bin and ~/.cargo/bin equal the optimized release; running gateway PID 203133, active, NRestarts=0; exact original policy checksum unchanged; updater blocked active jobs by design and retained rollback bundle ~/.veyl-update-backups/4e2d594df03b0c710497bf8ca2c69ec8. Existing live MCP service_status and system_info passed. Artifacts, locked receipts, source manifest, optimized binaries, published crate and build/publish logs in ~/.local/share/veyl-development/artifacts/a3a8df2/. No grant widening or connector service installation.

Linux x86_64 beta only. Native Android/Termux 0.5.0-beta remains unverified (Waydroid stopped, ADB absent), and Windows remains unverified/fail-closed. Connector is optional foreground preview, not automatically installed by managed updater. These limits are explicit in the GitHub release notes. No fresh AGY acceptance requested by operator. Previous HOLD sections are historical and superseded for the Linux release.

## 0.5.0-beta checkpoint 3 hardening — focused PASS / release HOLD (2026-11-26)

AGY accepted the previous Linux candidate (184 Rust, 287 locked, 6 mode, 46 focused integration cases) with two Low findings; BridgeDev verified the prior source and four optimized binary hashes, reran 37 cases, reproduced duplicate Authorization (200/401 depending on order) and confirmed the dashboard collision defect. Operator requested both fixes. This separate detached worktree was copied from all 177 verified files of platform-foundation.l7Ge9o1L, preserving the original source/archive/binaries.

Linux HTTP now uses shared exact-singleton header parsing for Authorization, Content-Type, Mcp-Session-Id and Mcp-Protocol-Version; duplicate credentials pass through existing denial/rate-limit handling, duplicate session/version return 400 and duplicate content type returns 415. Public proof, admission order, body limits and policy revalidation remain unchanged. Dashboard rejects a live session ID collision under its mutex before pairing-code redemption. The deterministic test forces a collision, asserts no redemption or cookie and unchanged existing session, and confirms fresh-ID success. No new dependency, grant, version bump or native feature expansion.

New tests/http_header_hardening.py failed against original optimized binary (four assertion failures, expected negative control mwxd2pk2-hecqe4). Hardened optimized four-binary build, fmt and all-target Clippy -D warnings passed (job 7280bd4c47234a62, exit 0). Forced dashboard collision test passed (job 5d1a327497f04add, exit 0). Optimized integration 29/29 (2 new header, 16 Linux, 9 product, 2 connector preview; mwxd7jvw-doz7wq exit 0); 24/24 locked HTTP/mode tests and all 28 pins verified (mwxd7r24-byi3ze exit 0). Total focused checks 54/54. Original manifest remained intact. No full 287-case rerun on the hardened candidate yet.

Candidate: ~/.local/share/veyl-development/candidates/checkpoint3-hardening/source. Optimized bundle ../release-0.5.0-beta/SHA256SUMS, source manifest ../SOURCE_SHA256SUMS-0.5.0-beta and archive ../veyl-0.5.0-beta-source.tar.gz. Durable build/test logs ~/.local/state/chatgpt-local-coder/jobs/{7280bd4c47234a62,5d1a327497f04add}.log. AGY must independently verify this new exact candidate (including mutation sensitivity, full locked battery, updated Rust test counts and native Android). Android was unavailable at prior verification; no guest changes. Production 0.4.0-beta remains active; no promotion, install, commit or publication.

## 0.5.0-beta architecture checkpoint 3 — implementation PASS / release HOLD (2026-11-26)

Operator explicitly requested direct BridgeDev implementation, no Codex, and will request AGY independent acceptance. Shared session/HTTP primitives, audit phase/action, job state/exit reason, activity records, TimeShift checkpoint IDs and typed preview regions now have actual Linux/Android/connector consumers. See ARCHITECTURE.md. Linux public/private scope and old ID lengths remain unchanged; collisions fail closed. Linux admission, native job/audit/TimeShift storage and enforcement, Android guarded journal, connector role/replay checks remain adapter-owned. No new dependencies, grants, platform execution claims or service. Manifest/lock version 0.5.0-beta; optional fourth connector binary, existing updater manages original three. README documents this distinction.

Direct verification under UID 1000: format/diff check, all-target Clippy -D warnings and 184/184 Rust cases (15 library, 67 each gateway entrypoint, 11 monitor, 3 parity, 11 operator, 6 onboarding, 4 mutation) passed, no ignores/failures, process mwxbuj7s-3sq6b0. Exact versioned debug binaries report 0.5.0-beta. Focused integration 46/46 across Linux features 16, product 9, activity 3, workspace jobs 3, TimeShift 9, connector preview 2, connector persistence 2 and platform probe 2 across processes mwxbxbjf-8lv69d, mwxbyfrw-tjkfw7, mwxbz3fe-xvo47r. Two repository-owned fixture corrections: tool-name source path moved to core/tools.rs (68/81/84 inventory assertions unchanged), native connector runtime version expectation now reads Cargo.toml (old replay message retained). Initial TimeShift fixture failures and stale 0.4.0-beta expectation reproduced before correction. No locked suite or pin modified. Previous checkpoint's tests also passed but are not substituted for versioned acceptance.

Initial shared-cache build linked old library metadata; isolated target ../target-architecture3 solved it without cache deletion. Restricted system_job caused connector persistence fixture filesystem denials; ordinary unprivileged start_process rerun passed. Volatile release build tracker mwxbuj7s-3sq6b0 was lost after all Rust tests passed; checked no cargo/rustc process and no release binaries before recoverable retry. Optimized build/staging job 294162ea8eaa4389, log ~/.local/state/chatgpt-local-coder/jobs/294162ea8eaa4389.log, expected ../release-0.5.0-beta/{veyl,mcp-gateway,veyl-monitor,veyl-connector,SHA256SUMS}; check status and hashes before use, not yet certified. Source manifest ../SOURCE_SHA256SUMS-0.5.0-beta and archive ../veyl-0.5.0-beta-source.tar.gz to be generated after this documentation update.

Waydroid session STOPPED, no ADB devices; no new native Android build, no guest changes. Prior native architecture2 binaries preserved. AGY must independently verify exact source manifest, all 28 locked pins and 287 cases + six mode cases, security negatives, optimized integration and lifecycle, native Android when available. No commit, promotion, install, publication, production restart or grant change. Windows, public connector hosting and Android feature expansion remain paused.

## Architecture checkpoint 2 — native and host PASS / release HOLD (2026-11-26 IST)

Operator approved continuing toward 0.5.0-beta. Fixed AGY's stale repository-owned TUI test (command/target, d JSON toggle, reverse toggle, mouse/keyboard); focused original release test reproduced before fix and passed after. Extracted unchanged Linux 71-tool metadata into src/core/tools.rs, Action/ExecutionMode into src/core/capability.rs, typed private-workspace tools/grants/read argument contract into src/core/workspace.rs. Linux policy enforcement and native mutations remain separate. Gated Linux legacy file/tools modules and their tests to Linux, Android HTTP directly consumes shared Session; no lint suppression or new grants. See ARCHITECTURE.md. Initial Android-only refactor syntax error fixed before native build.

Host all-target warning-denied Clippy, 8 library tests and 67 gateway tests passed (mwx046ty-wgz2nf exit 0). Android ordinary Termux UID: cargo rustc --offline --locked --bin {veyl,mcp-gateway,veyl-connector} -- -D warnings all passed; native lib 8/8, stdio 2/2, HTTP 5/5, connector 2/2 passed (mwx067ys-yw6sne, native receipt ../native-receipts/architecture2-build.log). Exact guest directory ~/veyl-termux-architecture2/bin; hashes veyl b80781dba93f4fa5fc9e0a6653e8caf446ed89b6b90e879f26f9d5aaaf2c0435, gateway 692194bdefc16bddb4b3a9eb0c2628737d8c46b6faa7d2fec091a810d0017fe6, connector 368070d526c421a1db773fcf8a414ef2bd4ca5edb3fd97cfe40e81ee8a598626. Archive 01aaec044a9953d99893458fa10813860b3ba8f880ab00400003a6f705b9cb65, 173 source files. Native Clippy itself not run; compiler warnings denied. ADB reverse removed.

Fresh Linux four debug binaries built, staged and checksum-verified in ../architecture2-preview-bin (recoverable build ab4e19db7d7b4c95 exit 0, log ~/.local/state/chatgpt-local-coder/jobs/ab4e19db7d7b4c95.log; earlier volatile process record lost, confirmed no build running before retry). Against exact new binaries: Linux features 16/16, product 9/9, connector preview 2/2, persistence 2/2, platform probe 2/2, locked three modes 6/6 passed (mwx09ich-ztd4nm exit 0). No locked test/pin changed. Full 287 locked cases, release optimization, native cross-device reconnect and independent AGY rerun pending for this checkpoint. Version remains 0.4.0-beta in source pending completion. Remaining: common HTTP/session admission, portable audit/jobs/TimeShift/UI contracts, release packaging/update lifecycle and full acceptance. No deployment, GitHub push, crate publication, root or permission change. Android/Windows feature development and public plugin hosting paused. Prior verified builds retained.


## Architecture migration checkpoint 1 — host PASS / HOLD (2026-11-26 IST)

Operator paused Android feature expansion and plugin work to establish one modular architecture. See [ARCHITECTURE.md](ARCHITECTURE.md) for dependency direction, actual layout, compatibility contracts and staged remaining migration. Extracted portable MCP session lifecycle and dispatch into src/core/protocol.rs; Linux and Android gateway adapters and standalone connector now consume this shared implementation, alongside shared credentials. Kept legacy gateway tool callbacks and Linux state/policy enforcement intact. Linux CLI native routing moved to src/platform/linux/cli.rs; Android HTTP moved to src/platform/android/http.rs; connector code moved into src/connector/{mod,agent,store}.rs with thin binary entry point. No new dependencies, package split, version bump, permission expansion or public route. Connector now requires complete MCP initialize parameters (capabilities and clientInfo), consistent with gateway. Preserve existing native7/native8 guest binaries and production.

Host all-target Clippy -D warnings and fmt passed (mwwyyvu8-6uxhul; later test/build process record was lost, so actual idle state checked before bounded rerun). Library 6/6, gateway 67/67, debug builds passed (mwwz0ur2-flcvqz exit 0); connector preview 2/2, persistence 2/2, platform probe 2/2 and Linux product 9/9 passed (mwwz1fcw-kr4n4n exit 0). Exact binaries ../architecture-preview-bin/mcp-gateway SHA256 9d044f637a4d9a397920aa35e2a67b57d3953d7cada3344b7a60df28eb30da08 and veyl-connector SHA256 2c7255f3c6bc5e8cd19abcc16fcbe48ac3b84fe14d0219edc5784b5b64ff5bec. Initial unused-import and redundant-closure lint defects corrected. Native Android compile/regressions and full independently locked Linux suite not rerun for this refactor yet; no completion or parity claim. Next: shared authorization/capability contracts, connector domain/transport separation, job/audit lifecycle boundaries, then native regression and operator review. Android/Windows feature work and hosting paused.


## Separate connector pairing checkpoint — native8 PASS / HOLD (2026-11-26 IST)

Operator requested continuation toward separate plugin. Added Linux-only persistent connector registry (src/bin/connector/store.rs): explicit owned mode-0700 directory, descriptor-relative openat2, exclusive state flock, owned singly-linked mode-0600 registry, bounded JSON, synced staged snapshots, no-clobber initialization, atomic replacement, fail-closed uncertain persistence. Local state-init/state-pair/state-revoke commands, explicit account-to-device mapping; revocation requires stopping the connector first. Persist last accepted heartbeat sequence before acknowledgment, restore counters but not online sessions at restart. New cross-platform foreground heartbeat client (src/bin/connector/agent.rs) reads token on stdin, retrieves current sequence from authenticated device-only endpoint, reports compiled native OS/runtime version, bounded request/response and 10-second deadline. Still loopback-only; no arbitrary forwarding, shell, root, background agent, OAuth, public endpoint, user-facing pairing codes or cloud account integration. Registry provisioning uses local operator-supplied verifier hashes, not consumer self-service pairing. Existing gateway and native7 unaffected.

Linux preview regression 2/2, persistent registry integration 2/2, connector-only Clippy/fmt/build passed (mwwyo2bx-ylg1f8, mwwyoo0u-fmxl62 exit 0). Real Termux x86_64 native connector build passed, SHA256 9633b9a74b50a5182a069cdf70b2cfb632f2eefe615ad078ce9ce96f9a60a8ff (guest ~/veyl-connector-native8/bin/veyl-connector). Linux candidate ../connector-pairing-bin/veyl-connector SHA256 0201beb4418cf5324460f15afd63cd34e0b3670c80a78600e87b1d8a0f1aa80a. Real Android-to-Linux authenticated heartbeat, restart and reconnect with persistent sequences 1 then 2 passed (mwwyr9ev-774d3y exit 0); isolated test owner/device, temporary ADB reverse and disposable credentials only, both forwarding rules removed and test server stopped. Initial process handle lost after BridgeDev/ADB interruption; inspected actual guest build receipt and reconnected instead of rebuilding blindly. Native8 source archive and manifest retained. Same-UID interference outside threat model; no durable audit/migration/recovery protocol for connector yet. No full locked battery or ARM64/Windows tests. Plugin hosting still unavailable; no fake endpoint, account plugin, public route, production restart or publication. Next: operator preview, stable HTTPS hosting, review-compatible OAuth and real account pairing, then separate private ChatGPT plugin creation and mobile smoke. Windows paused.


## Separate Veyl Connector preview — local PASS / plugin registration BLOCKED (2026-11-26 IST)

Operator requested a separate plugin first. Added standalone experimental binary src/bin/veyl-connector.rs, independent of the existing local gateway, reusing shared credential verification. Connector preview binds only 127.0.0.1, accepts a bounded disposable registry over stdin (separate account/device verifier hashes and explicit owner mapping), authenticates both roles independently, accepts typed version-1 device heartbeats with monotonically increasing sequences, and exposes a stable MCP catalog of list_devices and device_health. No file access, execution, arbitrary URL relay or permission changes. Device visibility and MCP session ownership are account-scoped, no online assertion before a valid heartbeat, 30-second heartbeat freshness, 30-minute idle sessions, bounded requests/connections. In-memory heartbeat/session state; no durable pairing, OAuth, real device agent, public route or cross-restart replay protection yet. API version separate from native runtime version. Tests simulate device agents using two independent HTTP clients, not actual paired hardware.

Host connector build, warning-denied Clippy, formatting and 2/2 HTTP integration cases passed (mwwyd6l8-jy4wm6 and mwwydp5v-4ka7d5 exit 0); covered authentication role separation, cross-tenant device/session denials, offline initial status, incompatible API/replayed sequence rejection, malicious Host/Origin, oversized messages, unsupported command denial and stable tool schemas after simulated runtime update. Exact debug binary ../connector-preview-bin/veyl-connector SHA256 7a69d73822c7fab3a60b4de2f82cdaaa6ba781970d7d8b81ea09ab431aec1556. Test command: python3 -B tests/connector_preview.py ../connector-preview-bin/veyl-connector -v. Local preview only; protocol duplication must be reconciled with shared protocol before production. Plugin creator can create a private package but cannot host the new endpoint; Sites backend unavailable. No fictitious endpoint, placeholder account plugin, public exposure or marketplace submission performed. Next: stable hosted HTTPS + OAuth and actual outbound native device pairing, then private plugin registration and mobile verification. Existing Linux production PID 76586 unchanged, no version bump or promotion; native7 preserved. Full locked battery and native compilation of new connector binary not run. Windows paused.


## Shared core extraction 1 — native7 PASS / HOLD (2026-11-26 IST)

Operator personally verified native6 HTTP 5/5 and requests stable mobile marketplace plugin and one common core for all OSes. Design recorded in [SHARED_CORE.md](SHARED_CORE.md). Extracted shared credential token validation, SHA-256 verifier decode/digest and constant-time all-verifier selection in src/core/credential.rs; Linux and Android admission use it, preserving existing on-disk format, local grants, Linux expiry and Android enabled semantics. Ambiguous active matches now fail closed. No new dependency, no permissions/endpoint migration. Host library 5/5, gateway 67/67, all-target Clippy/fmt passed (mwwy2rzc-v6pqxr exit 0). Actual Termux native7 compilation, 2/2 stdio, 5/5 HTTP, 5/5 library tests passed (mwwy4iua-q38dyj exit 0). Guest source ~/veyl-termux-native7, exact bin/veyl SHA256 84747b04fac32ca445b52e02e2ed97e4e281e75c8f653b39274b1139e4d91793, bin/mcp-gateway 2e784b1d3f5da7ceabea0b0cc1ea0dbfcc05ab63eda731a4c912b1f2040829c3. Source archive 47a9b17e0b7b5468b1d41bc2f577d0c023589ba183d1375e6f3132ebb09656ac, manifest ../SOURCE_SHA256SUMS-core1. Prior personally verified native6 remains in its own bin directory. Six existing Android warnings, no full locked battery rerun. Marketplace relay/pairing, OAuth, approved mobile connector, full shared policy/job/UI extraction not implemented. Public listing eligibility unconfirmed; review-compatible narrow catalog and isolated demo proposed, not direct exposure of private admin gateway. No public endpoint, root change, Linux production restart, version bump, push, or publication. Windows remains paused.


## Android native6 audited text mutation — PASS / HOLD (2026-11-26 IST)

Operator personally ran native5 stdio 2/2 and HTTP 4/4 (screenshots), now requests Android connector and execution; logged into ChatGPT in Waydroid. Native6 adds explicit HTTP write_file and apply_patch grants, exclusive creation with null expected_sha256, guarded replacement with exact prior SHA-256, and unique literal replacement. Private descriptor-relative paths, no hidden mutation targets, symlink/hardlink and mount checks; bounded UTF-8, staged sync, exclusive link publication for new files and rename for existing files, directory sync. Per-client private intent/outcome records persist operation IDs, hashes, metadata without raw contents/tokens, maximum 128 pairs, fail closed on malformed, unpaired or uncertain records. No automatic eviction or recovery CLI. State lock excludes a second server or CLI add-client during service. Audit is not a signed/hash-chain ledger, and same-UID external races remain out of scope. Existing read-only clients do not gain grants; older state requires separate explicit audit setup for new write clients. No command execution, job sandbox, root, public routing, or remote ChatGPT endpoint added; YOLO/FULL must not imply automatic root (existing permission contract).

Host all-target cargo check, formatting and source integrity passed (mwwxqd66-wc3f65); native Android/Bionic compilation and stdio 2/2 + HTTP 5/5 passed (mwwxrmux-q11211 exit 0). New test covers positive exclusive creation, guarded patch/replace, stale hash, path escape, symlink/hardlink, client denial, durable audit after restart, orphan fail-closed and competing server denial. Six existing dead-code warnings per bin; no new locked Linux suite, full Clippy or Android ARM64 acceptance. Exact native6 archive SHA256 df4d82149c9fbb21e3fbbc8edcae8f449989f8fa79ad279d8dcbfd5641a0b803. Guest ~/veyl-termux-native6/bin/{veyl,mcp-gateway}, hashes 8214056784276d4d521d14237935b082cf1c7bffe2ca7de0a6f23f353ad10069 and 21fd562d51569a36053c531689522f3752fe18a0a73c0c4109f136be8fa9496d respectively. Prior native5 preserved in ~/veyl-termux-native5/verified-bin. Source ../SOURCE_SHA256SUMS-native6; guest log /sdcard/Download/veyl-termux-native6-build.log. No Linux production or published release change. Next: Android worker isolation and separately authenticated HTTPS remote connector, actual mobile smoke before enabling broader permissions. Windows paused.


## Android authenticated loopback MCP — native5 PASS / HOLD (2026-11-26 IST)

Implemented Android-only foreground HTTP transport (src/android_http.rs), explicit operator-created private state and per-client private workspace/grant files. New CLI: android-init veyl-android-NAME; android-add-client STATE CLIENT TOOL[,TOOL]; android-serve STATE PORT. Credentials are random 256-bit bearer tokens displayed only by local client-add; stored as SHA-256 hashes in owned 0600 singly-linked files. State/workspaces are private directories. Policy is loaded at startup; local changes require restart, not dynamic reload. No silent grants, no public bind, no Linux mode parity. Session IDs random and owner-bound, 32 sessions max with 30-minute idle expiry, 16 concurrent connections, 10-second connection deadline, 64 KiB HTTP request body bound. Exact loopback Host and no Origin required; POST JSON and DELETE sessions; SSE, OAuth, TLS, public routing and external MCP not yet accepted. Existing native descriptor reader reused. Local policy files are exclusively created and synced; interrupted partial creation fails closed, no atomic policy-update/recovery CLI yet. Same-UID local interference remains outside the threat model. No durable audit or mutations/jobs.

Host fmt, all-target Clippy and 3/3 reader unit tests passed (mwwk0psn-odunhc). Native4 built both binaries and passed 2/2 stdio plus 3/4 HTTP tests; fourth failed only because Android Python lacks os.link. Native5 changed only that new test fixture to actual Termux ln plus nlink==2 assertion; 4/4 native HTTP tests and 2/2 stdio passed (mwwk39ko-6pdye7), gateway SHA256 c8fe3f1bcc489d3f6c38dddd63ed5327754598b01d327a44b30cd5b92dc74556. Exact source archive SHA256 e8aee8c64c1379aa8377e44e044e1a7927153193344f603a2dbb1ac8b87d2f42, guest ~/veyl-termux-native5, build cache ~/veyl-termux-native/target/debug/. Source manifest ../SOURCE_SHA256SUMS-native5. Prior native 3/3 security tests passed before HTTP addition; no fresh native lib suite or full Linux locked rerun for this narrow checkpoint. Six existing native dead-code warnings per binary. Test servers stopped and disposable test states cleaned, temporary ADB reverse removed. ChatGPT login not necessary for local tests; actual remote connector/Tailscale and ARM64 acceptance pending. No public route, root changes, Linux production upgrade, version bump, push or release. Next: operator personal preview; then audited mutations and remote transport acceptance in separate gates. Windows remains paused.


## Android native first build — PASS / HOLD (2026-11-26 IST)

Waydroid ADB authorized at 192.168.240.112:5555, Android 13 API 33 x86_64, Termux app UID 10156 (non-root). Operator provided native Rust/Cargo 1.96.0, Clang 21.1.8 targeting Android API 30, Python 3.13.13. ADB run-as denied by Android. Transfer verified source archive using a one-shot loopback HTTP response through ADB reverse, removed forwarding after transfer. Initial shared Downloads archive was unreadable due scoped storage; no permissions changed. Build and tests invoked in foreground Termux app via ADB input, not as shell/root. Serial build, locked dependencies. First native compile found Linux-only HTTP policy reference; compile HTTP and legacy CLI only on Linux, no Android remote service. Native2 compiled both binaries but optional workspace test terminated SIGSYS (-31). Native3 replaces openat2 in experimental private workspace adapter with bounded O_NOFOLLOW descriptor component walk, procfs mount-ID checks on each scoped component, UID and permission checks, regular-inode reopen. Linux production adapter unaffected. This is a separate Android-specific security boundary, not equivalent to the Linux openat2 atomic path resolution; outside same-UID concurrent relocation remains out of scope. Native3 passes actual MCP protocol, private read/list/info, traversal/symlink/unsupported tool denials 2/2 and native Rust security tests 3/3 (hardlinks, FIFO, oversized data, bounded listing, pinned root). Host 3/3 and all-target Clippy pass. Native compile has six dead-code warnings per binary because Linux registry/legacy helpers remain compiled; no native warnings-denied or full locked suite rerun, release build, ARM64 device, remote authentication or writes tested. Exact native3 archive SHA256 fa5f433389b301139a6328ac2c11d5b00ddbae5a33ba430852f940c124ca7e6b; gateway SHA256 c7a4cd382f81ebb9711f97b0b975cc395a115e83ce1aa8240ea94da3a42b714e. Source in Termux ~/veyl-termux-native3; shared private build cache ~/veyl-termux-native/target/debug/{veyl,mcp-gateway}. Source manifest ../SOURCE_SHA256SUMS-native3 and native logs ../native-receipts. No root/config/package installation, production restart, push or publication. Host production active PID 76586, NRestarts=0, canonical main clean. Next: native credential storage and authenticated loopback read-only MCP; native remote and write/job capabilities remain disabled. Windows paused.


## Android-first refinement — HOLD

Operator prioritized Termux; Windows paused. Termux app com.termux confirmed installed in running Waydroid, but ADB still unauthorized. Added descriptor-relative private HOME child selection, bounded list_directory and file_info with native Android smoke assertions. Host verification: 3/3 workspace security unit tests, 2/2 platform smoke tests, 9/9 Linux product integration tests, Clippy and formatting passed (mwwia0vu-4lhbaw, exit 0). Android target/runtime not compiled or tested. Linux-only debug candidate in ../termux-stage2-host-bin; do not transfer this executable to Android. No package, root, service, version or release changes. Next gate: authorize Waydroid ADB and inspect actual Termux app UID/toolchain; run native tests/platform_termux.sh.

## Windows / Android foundation — development checkpoint, HOLD

Operator requested both ports using the Notion roadmap, Waydroid and the existing Windows test environment. Isolated candidate `~/.local/share/veyl-development/candidates/platform-foundation.l7Ge9o1L/source`, base `0335e36f9bcce549dd8c09bc481f78468cb3f3cf`. No version bump. Shared native platform capability CLI and restricted foreground MCP probe implemented; Android private workspace read adapter uses pinned descriptors and fails closed, Windows file and job adapters not yet implemented. Non-Linux legacy root and HTTP entry points deliberately refuse startup until native security acceptance. See [PLATFORMS.md](PLATFORMS.md) for native build scripts, requirements and limitations. Linux production 0.4.0-beta remains unchanged.

Host Rust 1.100.0 has only Linux x86_64 standard libraries; both Android targets and Windows GNU/MSVC targets are absent. Waydroid active; ADB connection to current Waydroid endpoint failed authorization (do not bypass using root). Windows native compiler/runner not verified. The native guest scripts are authored, not executed; no Android/Windows binary or parity claim. Host Clippy all targets, formatting, debug build and two kernel reader unit tests passed (process `mwwhv0pq-a452d4`). The first platform smoke test contained a Python true/True typo; fixed only the new test fixture, then 2/2 smoke cases passed against Linux (process `mwwhxoox-zmf8a2`). The corrected run also passed 67/67 gateway Rust tests, 9/9 Linux product integration tests, shell syntax and diff checks (exit 0). No locked acceptance suite or pin changed; the full locked battery has not been rerun for this bootstrap. Nightshift deferred to separate checkpoint.


## 0.4.0-beta — DEPLOYED AND PUBLISHED (2026-11-25)

Operator explicitly approved the revised TimeShift + Activity details candidate and authorized local upgrade, GitHub and crates.io publication. Release commit `7da68e4ae3fb2aefb25183432d2268963cdc197e`; GitHub tag `v0.4.0-beta` resolves to that commit, prerelease contains five verified assets. Cargo `publish --locked -j 1` verified the packaged crate, uploaded it and confirmed registry availability (job `df392a8b75254165`, exit 0); independent `cargo info veyl@0.4.0-beta --registry crates-io` downloaded the published crate. Local updater installed all three approved binaries in both ~/.local/bin and ~/.cargo/bin, running gateway PID 76586, active, NRestarts=0, all installed hashes match. Original policy file checksum unchanged, valid state layout, all jobs idle before upgrade. Native service_status, Node Utils SHA-256 and Rust Anything repository analysis passed through the existing ChatGPT connector (81 authorized tools). TimeShift grants remain opt-in, not automatically enabled. Standalone systemd lifecycle passed; updater lifecycle passed with the required fresh debug >32 MiB fixture, including interruption recovery, active-job blocking and broken-service rollback. The first updater probe used an incorrectly small optimized fixture; the full corrected rerun passed without source/test changes. Original release binaries and receipts in ~/.local/share/veyl-development/artifacts/7da68e4/; native rollback ~/.veyl-update-backups/e56230a2f12f0f2ca5043f833d123313. Initial transient Cargo publish tracker was lost; verified no active process and absent registry version before successful recoverable retry. Previous sections describe historical candidate states, not current production. Nightshift remains next.

## Activity command detail refinement — approved for promotion (2026-11-25)

Operator requested a TUI improvement before approving 0.4.0-beta. Activity Enter now opens a readable command/target detail view with status, client, local time, duration, call ID, captured command or exact argv, requested working directory, configured profile or file target where available. d toggles full JSON. Escape restores the selected activity. Missing/expired traces and non-command operations are labeled explicitly. Existing opt-in local trace, TTL, retention, permissions and metadata-only audit are unchanged; interactive process input remains uncaptured. No dependency or version changes.

Monitor-specific Clippy, Rustfmt, 11/11 monitor Rust tests and 5/5 dynamic job tests (including actual optimized-monitor PTY command capture, Enter, JSON toggle, trace disable and selection restore) passed, process `mwwgnrfq-5gbn6p`, receipt `../verification/tui-command-details.json`. Optimized monitor SHA-256 `733f4146bea6dc33c7c9192fcd2ddb795c49456415d963593b748fd3ccaa51bb`. The gateway and CLI are byte-identical to the prior verified candidate. Revised bundle `../release-tui-bin/`; previous `../release-bin/` preserved. Previous gateway acceptance remains attributable to its unchanged binaries; the full locked battery was not rerun for the monitor-only change. Production remains untouched and exact revised candidate approval required.


## TimeShift 0.4.0-beta — verified candidate; HOLD (2026-11-25)

Isolated worktree `~/.local/share/veyl-development/candidates/timeshift-native.4VQ4Pbv1/source`, base `84a1b4d784861f993f32c805b8a4dde0e7afdfa5`, detached/uncommitted. Version 0.4.0-beta selected for the new native feature; no new dependencies. See [TIMESHIFT.md](TIMESHIFT.md) for the exact interface, permission opt-in, snapshot format, retention, security assumptions and limitations. 71 native tools; 84 including the previous 13 upstream tools in the all-granted fixture. Existing client grants unchanged. Nightshift not started.

Verification against this candidate:
- Rustfmt, JS syntax, all-target Clippy with warnings denied, debug build and TimeShift 9/9 passed (process `mwwg0584-xhep0r`, observed exit 0 before BridgeDev tracker restart).
- All three optimized 0.4.0-beta binaries built offline/locked, serially (job `17609d6c5feb47d4`, exit 0, log `~/.local/state/chatgpt-local-coder/jobs/17609d6c5feb47d4.log`); exact release SHA256SUMS in `../release-bin/`.
- 168/168 Rust cases, 287/287 locked cases across 28 original suites, 6/6 three-mode cases, and 86/86 focused Python integration cases (18 unittest suites, including TimeShift 9/9), actual browser onboarding and all three gate3 runtime probes passed. Exact release used for Python integration and locked Python tests except the fresh test-hooks binary for locked_audit_chain; Rust suites use fresh compiled code. No ignored/skipped tests in the counted suites. Persistent logs and per-suite receipts in `../verification/`. This is direct implementation-side verification, not fresh independent AGY certification. Standalone systemd_lifecycle and updater_lifecycle end-to-end scripts not rerun for this checkpoint.
- Initial process receipts lost due BridgeDev tracker restarts; confirmed no remaining owned processes before reruns. Locked permanent-permissions negative control initially failed because the inherited umask 0077 transformed its intended 0755 test directory into 0700; corrected only the disposable runner umask to 0022, not host permissions, source assertions or hash pins. All 28 original pins verified unchanged before/after batches. Initial marketplace browser timeout passed on isolated rerun and full 4/4 rerun; real REA/Rust Anything passed. Initial gate3 probe incorrectly received -v instead of a binary path; corrected explicit optimized binary and full/standard/legacy probes all exited 0. Original failed logs retained.
- Release hashes: mcp-gateway `b0eb638d3c911922c003a27ce507886c40fce0bf9ba46e8a1db59c5a8f6d1ceb`; veyl `0065476d044e06f5ea662a889506c00d8e4399ff4d3c2d4603b951fd40192092`; veyl-monitor `f1639035ba0c8b0f92287debd7fa4343e5b5cea42d7c74a0ff654ebc35ee6b66`.

HOLD for explicit operator approval. Production remains 0.3.1-beta, PID 58394, zero service restarts during this checkpoint. No production grants/config/state change, canonical source change, commit, push or deployment. Approve the exact candidate before promotion and verify the rollback and connector after deployment. TimeShift is opt-in after deployment; never bulk-enable restore or clear.


## 0.3.1-beta versioned release verification (2026-11-25)

Operator explicitly requested promotion and a new GitHub release. Selected patch beta 0.3.1-beta; no dependency changes. Exact release binaries in adjacent `release-0.3.1-beta-verified/` with SHA256SUMS: mcp-gateway `165bc98354bd9010ed64ee6dac94f84ad55806fea8f392acdd88927133da0f6c`, veyl `eadad41b29ae0ad983b4aaa22d7b91ba25949f58dce9c37c3fbaef4d1f7aaaec`, veyl-monitor `3e9c484d43ac2a924c804e129debf9eb9f34c7bcc6dbda0ef1dc6788163964b5`. All report 0.3.1-beta; no test-hooks marker. Formatting, JS syntax, all-target Clippy and offline locked optimized build passed. Temporary process tracker lost during initial compile; recoverable job `3b15138645e2494e` built all release binaries successfully but six Rust cases returned ENOSYS in its restricted environment. Normal UID1000 process `mwwf1dhj-txdfiz` reran all 168 Rust cases successfully, no skips. Exact versioned debug library/test-hook build `mwwf3cj5-ksgtbr` passed; the hook binary is used only for locked audit-chain cases. Three bounded locked batches `mwwf3w30-gv2xaf`, `mwwf47l7-ervjke`, `mwwf4ruc-a9w94q` exited zero: 287/287 locked cases plus 6/6 modes, all 28 hash pins unchanged before and after each batch. Persistent per-suite logs and receipts in `../verification-0.3.1-beta-verified/`. Exact release focused regression process `mwwf57on-cmpr35` verified 19 cases and browser pairing/tab/keyboard. Additional release process `mwwf5uum-vvla4k` passed 14/14 (runtime bundles 2, modes 5, extensions 3, marketplace 4 including real REA/Rust Anything and browser). Total focused 33/33. No security check was relaxed.

## Provider-only Projects scope and dashboard editor (2026-11-25) — historical pre-version checkpoint

Operator approved the preceding checkpoint; deployed/pushed `2cf0ea0a96569e6952b9e161aebeb738e66aef36` to canonical and GitHub main. Native updater installed all six expected user executable paths; running mcp-gateway SHA-256 `53a4d1d10850fb5c9df3a8a15e20ca40e163cf3d1a837588c4128c1cdcd74f77`, PID 35773, zero restarts, state valid, ChatGPT 81 tools and Node Utils invocation verified. Rollback `~/.veyl-update-backups/68d3b7ec6d4e5c90d9ffb4175ac338cf`, archived artifacts `~/.local/share/veyl-development/artifacts/2cf0ea0/`.

Follow-up isolated worktree `~/.local/share/veyl-development/candidates/workspace-dashboard.d9ELDmvu/source`, base `2cf0ea0`: audited `workspace-folder` command adds a distinct provider-only read-only folder grant, with persisted device/inode, no native root or mode change, protected-path checks, and stale-root revocation. The older `workspace` remains native-root-scoped. Local dashboard adds Workspace folders editor (absolute path entry, scope, grant, revoke, current folder), Custom integration link and staged bundle transport, responsive visual refresh and updated browser assertions. Only reviewed REA/Rust Anything path schemas receive projected files; generic custom providers remain bundle-only. No production workspace grants applied yet because the existing shared client root is a descendant of Projects and native extra-root overlap is forbidden.

Verified debug and optimized: 19/19 focused cases (folder editor 2, job-enabled workspace 3, workspace 4, product 9, dashboard preview 1); real Chromium pairing/tab/keyboard and new editor UI assertions; all-target Clippy, fmt, JS syntax, optimized build. Receipts `mwwehx96-l8falo`, `mwwekpl3-lok8c6`. Real provider disposable instance granted actual `/home/onyx/Projects`: Rust Anything analyzed 20 units under veyl/tests; REA inspected a unique synthetic .pyc created and cleaned under Projects; 81 discovery and unchanged native scope verified on debug and optimized (processes `mwwejv9r-0nachb`, `mwweoaiw-wpuz3t`). Full Rust/locked rerun process `mwweny54-41ih11` became unavailable in BridgeDev; process and cargo/rustc no longer running, no exit receipt, not certified. Do not silently reuse earlier acceptance for this new source. Release SHA-256: mcp-gateway `94cb6f2db7da5e33ada85cc980319ffc0363df6a887e3c019432403972c1d104`, veyl `42304449ad90c290e80a74532e49f334d9c5c90bd51d011a45e99e703d012d54`, veyl-monitor `4261ac966a449831b6c355299c4955d13307fa065612676322aa0d7f68584126`. No test-hooks marker in release. Full locked/Rust verification and explicit exact-candidate approval remain before new promotion. Production stays at 2cf0ea0; no version bump, unrelated config or service change.

## Upstream workspace acceptance (2026-11-25) — PASS, operator approval pending

At operator direction, ChatGPT performed the remaining verification through BridgeDev under UID 1000, without requesting another AGY run. Corrected release binaries unchanged. Rust tests 168/168; locked battery 287/287 across 28 unchanged pins plus six three-mode cases; focused release regressions 17/17 (preceding checkpoint). The locked runner used the exact corrected release executable, with a fresh test-hooks build only for locked_audit_chain.py. Process `mwwdwcf4-upds4f`, exit 0. Real-provider job-enabled 81-tool acceptance passed on corrected release in `mwwdwwvw-v61xey` (test_01); test_02 subsequently passed in `mwwdy0mv-s2tazl`, exit 0.

The separate `../bridge-acceptance.py` copy preserves the independent original and its assertions, corrects binary mock decoding, saves the actual process handle, allows the client to observe the gateway timeout, and removes v3-only YOLO metadata when constructing the v2 Standard legacy fixture. Added assertions verify recovered byte content and actual timeout duration. The first copied run failed at legacy fixture startup; the corrected fixture passed. No locked suites or pins were edited. Logs are retained in `../bridge-acceptance-receipt.json`. This is direct verification by the implementing assistant, not a fresh independent AGY certification.

Release SHA-256 remains `53a4d1d10850fb5c9df3a8a15e20ca40e163cf3d1a837588c4128c1cdcd74f77` for mcp-gateway. Personal isolated preview and explicit exact-candidate operator approval are still required before production promotion, GitHub push or publication. No change to production or version was performed.

## Upstream workspace job-schema correction (2026-11-25) — historical pre-acceptance checkpoint

The initial workspace candidate was blocked by AGY: the strict `JobClient` deserializer rejected `upstream_workspace_roots` when job_profiles were present. Reproduced before the fix using a new disposable 81-tool job-enabled fixture (process `mwwdod8b-8vq6zt`, exit 1 at workspace grant with the reported exit 2). Fixed only the job schema in `src/jobs/config.rs`, accepting an optional typed map while retaining deny_unknown_fields and upstream admission validation. Added `tests/upstream_workspace_jobs.py`: 81 exact tool names, grant/reload/restart/revoke, real native command plus synthetic read-only upstream calls, invalid grant denial, Broad YOLO stale inode denial and restored-inode recovery.

Corrected debug: all 17 focused cases passed across runs (processes `mwwdopu7-k9yeun`, `mwwdroyl-otysj3`). Corrected release: 17/17 focused cases passed in one run; all-target Clippy with warnings denied, formatting, git diff check, and offline locked optimized build of all three binaries passed (process `mwwdpj0j-0dsjzs`). AGY's unchanged test_01 with real pinned providers and 81-tool discovery passed against corrected debug (process `mwwdq6tl-wb8wgd`). Unchanged test_02 reached the restored-inode assertion at line 338 but failed: the mock PEER reads a binary .pyc via read_text(); a separate binary decoding probe reproduced UnicodeDecodeError (`mwwds0l9-5hlxak`). Our distinct text-canary stale-inode test passed in debug and release; AGY must independently resolve its fixture and rerun test_02. No independent acceptance file was edited. Previous 287 locked cases and 168 Rust tests apply to the pre-fix candidate; repeat acceptance on corrected artifacts.

Corrected preview SHA-256: `01bfdc6caaa0d1b2ecda1b164d0c5f7adbd09d50786b13d6e192fd9309fc2235`. Optimized binaries are in `../release-bin/`: mcp-gateway `53a4d1d10850fb5c9df3a8a15e20ca40e163cf3d1a837588c4128c1cdcd74f77`, veyl `eb0213186610048b7a070f0d3685cb54fd806fb64fed73a0f67b23cc2a091ea4`, veyl-monitor `4261ac966a449831b6c355299c4955d13307fa065612676322aa0d7f68584126`. Verify adjacent SOURCE_SHA256SUMS, BINARIES_SHA256SUMS (preview) and RELEASE_SHA256SUMS (release). Production PID 1044, zero restarts, original executable hash, canonical main clean. No deployment, promotion, commit, policy edit, or version change.

## Upstream workspace corrective candidate (2026-11-25) — historical pre-fix checkpoint

Base `79f5d797f8b5e09b0e843c64baf9ab89d1a4f253`, isolated worktree `~/.local/share/veyl-development/candidates/upstream-workspace.Dx2gWMVJ/source`. Direct BridgeDev implementation: explicit per-client provider root grants, descriptor-pinned read-only file projection, reviewed path translation, mount-alias and protected-state checks, local grant/revoke CLI, and bounded authenticated scoped-call timeout extension. See [UPSTREAM_WORKSPACE.md](UPSTREAM_WORKSPACE.md) for limitations and fixture invocation.

Local verification against `../preview-bin/mcp-gateway`: workspace 4/4, runtime bundle 2/2, permission mode 5/5, extensions/proposals 3/3; 14/14 total, no skips. Debug build, focused Clippy with warnings denied, cargo fmt and git diff checks passed. Process receipts: `mwwcqfu7-dlq8vf`, `mwwcrp65-o6a3hh`. Debug executable SHA-256 `6558f45c928d1aa4a1f18e32b1518cd9e9c6115259c6d891c747f68d016f43ed`. Real pinned providers, adversarial independent acceptance, complete locked battery, optimized build and operator approval remain pending. No version, production config, installed executable, GitHub, or service changes. Production remained PID 1044 with original binary hash and zero restarts. No commit was made.

## 0.3.0-beta final independent acceptance (2026-11-25)

Candidate `~/.local/share/veyl-development/candidates/timeshift.o89oyRsF/source` (branch `candidate/0.3.0-beta`, base `0e2cf55`, version `0.3.0-beta`). Includes the parity-86 capability surface (68 native MCP tools, ~86% functional-domain estimate across 6 of 7 BridgeDev domains), opt-in read-only runtime bundles (`veyl mcp-servers add-bundle`), compact live TUI MCP status, and the verified `ENOTCONN` FUSE sibling projection skip in Broad YOLO. TimeShift (`rewind` checkpoints) and autonomous Nightshift orchestration are NOT implemented and remain excluded from `0.3.0-beta`.

Independent AGY verification (UID 1000):
- Trusted harness fix: corrected `harness/acceptance.py` `GATEWAY_GIT_DIR` from missing `rust-mcp-gateway/.git` to `~/Projects/veyl/.git`, added explicit error on missing canonical repository so relocation cannot silently return zero suites, and supported `refs/remotes/origin/` milestone resolution (`harness/tests`: 37/37 PASS; `candidate/0.3.0-beta` selects all 28/28 locked suites).
- Formatting & lints: `cargo fmt --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, and `node --check src/http/dashboard/app.js` PASS; zero emojis in code/docs/tests.
- Rust suite (`cargo test --offline --locked -- --test-threads=1`): 158/158 PASS (lib 0, legacy_main 62, main 62, veyl-monitor 10, bridgedev_parity_and_nightshift 3, gate3_operator 11, onboarding 6, pass2_mutation 4; zero `#[ignore]`).
- Locked acceptance: 28/28 original SHA-256 pins verified unchanged before and after execution; 28/28 locked suites (**287/287** cases) PASS; `acceptance_pass4_three_modes/locked_three_modes.py` **6/6** PASS against `preview-bin/mcp-gateway` (`test-hooks` binary used only for `locked_audit_chain.py`).
- Integration, browser, provider & lifecycle suites (all PASS under UID 1000 against candidate binaries): `process_sessions.py` 10/10, `extended_jobs.py` 3/3, `dynamic_jobs.py` 5/5 (real PTY `veyl-monitor`), `git_tools.py` 3/3, `context_and_system.py` 3/3, `extensions_and_proposals.py` 3/3, `runtime_bundles.py` 2/2, `bundled-provider-probe.py` (REA 11,133 files / 27 tools + `inspect_python_pyc`, Rust Anything 22 tools + `analyze`), `linux_features.py` 16/16, `product_features.py` 9/9, `permission_modes.py` 5/5, `activity_features.py` 3/3, `job_streams.py` 1/1, `test_dashboard_preview.py` 1/1, `gate3_runtime.py`, `onboarding_browser.py` + `dashboard_tabs.mjs` (Brave CDP), `systemd_lifecycle.sh`, `updater_lifecycle.sh` (all 4 delegated systemd phases).
- Advisory scan: `cargo-audit` binary unavailable; offline RustSec check against `~/.cargo/advisory-db` (`55e1c3dfbd834237a05bbbf7b50ba3b5be27b662`, 2026-11-21) evaluated all 86 crates.io lockfile packages across 47 non-withdrawn advisories with 0 vulnerability matches and 0 informational matches.

## 0.3.0-beta release candidate (2026-11-25)

Candidate `~/.local/share/veyl-development/candidates/timeshift.o89oyRsF/source`, base `0e2cf55`. Includes the previously operator-tested parity-86 and live-status/runtime-bundle candidates. TimeShift and Nightshift are NOT implemented and are excluded from this release scope.

Broad YOLO preflight diagnosis: a disconnected FreeRDP FUSE mount in `/tmp` returned ENOTCONN; basic Bubblewrap isolation succeeded. A diagnostic-only stderr probe reproduced the exact failure. The final fix skips only ENOTCONN in unprotected projection siblings; all other lookup errors, protected paths, required ancestors and cwd identity remain fail-closed. No host mount or security configuration changed. The diagnostic stderr change was reverted. Debug regression suites passed: extensions 3/3, dynamic jobs 5/5, runtime bundles 2/2, process sessions 10/10, permission modes 5/5 (process `mwvy466n-g00d92`).

Manifest and lockfile version bumped to 0.3.0-beta. Previous parity-86 release executables preserved under `~/.local/share/veyl-development/artifacts/parity-86-0e2cf55/release-bin/`, with verified checksums. The production version remains 0.2.5-beta pending the exact versioned candidate gate.

## 86% parity milestone & native updater integration (`parity-86`, 2026-11-25)

Base `0e2cf55da417d2bc580c786a7d0e784fdec8cb9f` on branch `dev/parity-86`, version `0.2.5-beta`.
Candidate source: `~/.local/share/veyl-development/candidates/parity-86.hjODQIAS/source`.
Production service (`mcp-gateway.service`), canonical `main`, and crates version remain unchanged pending operator approval.

Integrated verified capabilities:
- Native updater (`src/update_cli.rs`, `src/service_cli.rs`) with `reset-failed` on crashed-unit rollback, `REMOTE_LIMIT` (32 MiB) vs `LOCAL_LIMIT` (128 MiB), `~/.veyl-update-backups/active.json` recovery journal, `--recover`, and 4-phase delegated systemd E2E suite (`tests/updater_lifecycle.sh`).
- Persistent processes & durable execution budgets: `process_resize`, `shell_status`, `job_logs` `encoding` (`utf8`/`base64`), configurable `cpu_percent` / `memory_bytes` / `max_output_bytes` (up to 16 MiB) / `job_retention_count`, and `task_run` `ephemeral_worktree: true`.
- 12 native structured Git tools (`git_status` .. `git_push`) with hardened git worker (`--tmpfs /repo/.git/hooks`, RO `.git/config` memfd mask), exact per-tool grants, explicit `confirm: true` destructive/network confirmation, and fixed BroadYolo `.git/hooks` workspace cwd inode preservation (`src/jobs/broad.rs`).
- System & context inspection: `system_inspect` 10th subsystem `processes` + top processes in `resources`, TX/RX interface rate sampling in `network`, wake-safe `nvidia-smi` telemetry in `gpu` (invoked only when PCI NVIDIA GPU `power/runtime_status == "active"`), plus `load_path_rules`, `remember`, `chezmoi_inspect`, `list_skills`, `load_skill`.
- Extensions, validation & upstream workflows: `extensions_search` (offline 106-entry catalog), `extensions_list`, `extensions_info`, `skills_validate`, `mcp_list`, `mcp_status`, `mcp_info` (`provider_fingerprint`), fingerprint-bound `mcp_test`, 8 inert `*_propose_*` operator-review tools, and dashboard `GET/POST /api/dashboard/requests`.

Independent verification results (2026-11-25, release + debug + test-hooks builds):
- `cargo fmt --check`: PASS.
- `cargo clippy --offline --locked --all-targets -- -D warnings`: PASS (0 warnings).
- `cargo test --offline --locked -- --test-threads=1`: 157 tests PASS (lib 0, legacy_main 62, main 62, monitor 9, bridgedev_parity_and_nightshift 3, gate3_operator 11, onboarding 6, pass2_mutation 4; zero failures).
- Release build (`cargo build --offline --locked --release --bins`): PASS; zero `test-hooks:` symbols confirmed (`mcp-gateway` `2a94fd0e...`, `veyl` `52eca707...`, `veyl-monitor` `ece4de60...`).
- Locked acceptance battery: 28/28 original SHA-256 pins unchanged before and after; 28/28 locked suites (287/287 cases) PASS; `acceptance_pass4_three_modes/locked_three_modes.py` 6/6 PASS.
- Feature & runtime suites (all PASS): `process_sessions.py` 10/10, `extended_jobs.py` 3/3, `dynamic_jobs.py` 5/5 (including real PTY monitor timing), `git_tools.py` 3/3, `context_and_system.py` 3/3, `extensions_and_proposals.py` 3/3, `linux_features.py` 16/16, `product_features.py` 9/9, `permission_modes.py` 5/5, `activity_features.py` 3/3, `job_streams.py` 1/1, `test_dashboard_preview.py` 1/1, `gate3_runtime.py` PASS, `onboarding_browser.py` + `dashboard_tabs.mjs` (Brave CDP on release binary) PASS, `systemd_lifecycle.sh` PASS, `updater_lifecycle.sh` (all 4 delegated systemd phases) PASS.
- JS syntax: `node --check src/http/dashboard/app.js` PASS.
- Release benchmark: idle RSS `6348` KiB (`6464` KiB post-calls), 1 s idle CPU `0` ticks, `read_file` median latency `0.164 ms` (`p95 = 0.324 ms`).
- Security advisory limitation: `cargo-audit` is unavailable in this environment (`error: no such command: audit`).

## Persistent process sessions — isolated candidate (2026-11-25)

Base `33e9f56cd2b51dc4f0878237b7971592b9e8c1ff`, version `0.2.5-beta`.
Candidate source remains uncommitted. The previous pass left closed stdin
and the operator-verified extended-runtime code. This checkpoint preserves
that code and adds separately granted `process_start`, `process_input` and
`shell_reset`, reusing signed job status, logs, cancellation and resource
scopes. Standard and Broad YOLO pass real pipe and PTY probes. The runner
accepts sequenced input through MAC-authenticated Unix datagrams with a
peer proof before input, current policy and expiry checks, bounded writes,
backpressure, EOF or terminal hangup, and reconnect across gateway restart.

The final build passed formatting, Clippy with warnings denied, offline
builds and 115 Rust tests. Process sessions 9/9 (13.655 s), extended jobs
2/2, dynamic jobs 4/4, product 9/9 and Linux 16/16 passed. Ten selected
locked suites passed 100/100, including 13/13 audit cases with the dedicated
hook executable. All 28 manifest pins matched. The first locked permission
run inherited umask 077, which turned its intended 0755 negative fixture
into 0700. Under umask 022, both the old and current binaries reject the
actual 0755 fixture, and the final permission suite passed 17/17. Suites
and harness files were unchanged.

Binary and source manifests and raw logs are under `.candidate-preview/logs/`.
`mcp-gateway` SHA-256 `dec223ef6dc9f09293ea9fa01e980f2d9a24f163b19dfd75e80fc38e072abe68`.
Source-manifest SHA-256 `f5e86b51ab299d6fdd19ab2c606c7f5eb4156dd5cbfbf36b6e9aafd02f55358a`.
Final logs are `cargo-session-peer-proof.log`, `peer-proof-*.log`,
`locked-jobs-peer-proof.log`, `locked-audit-chain-peer-proof.log` and
`abstract-peer-binding.log`. The final verification commands exited zero.
See [Process sessions](PROCESS_SESSIONS.md) for the runnable personal check.

FULL interactive sessions are unavailable. PTY uses a fixed 24×80 terminal,
a merged UTF-8 output preview and hangup for EOF. The 24-hour budget was
admitted and exercised without a full-day soak. Personal verification and
AGY acceptance are pending. No commit, deployment, production restart,
push, or version change occurred.

## Extended durable execution — isolated candidate (2026-11-25)

Base 33e9f56; source `~/.local/share/veyl-development/candidates/durable-budget.18J5Kerc/source`.
Explicit managed per-client job runtime limit up to 86400 seconds, optional
extended named profile opt-in and client-specific task_run schema. Default
300-second budget, short exec/run limits, exact grants and confinement remain.
Extended jobs require the existing systemd scope and signed runner.
Final debug build, formatting, Clippy, extended job integration 2/2,
dynamic jobs 4/4 and Linux 16/16 passed (`extended-jobs-final-retry.log`).
Tested actual job execution, cross-client denial, limit reduction, session
and gateway restart recovery, logs and cancellation with extended budgets;
not a full-day soak. See EXTENDED_JOBS.md for isolated personal acceptance.
No production configuration or service change, commit, push or version bump.
The independent locked suite and AGY acceptance remain pending. Other partial
parity domains and updater repairs remain separate, unaccepted checkpoints.

## Artifact retention and updater repair checkpoint (2026-11-25)

`2d1bd03` was pushed and remote main verified. Both TUI regressions passed
Linux 16/16, dynamic jobs 4/4 and monitor 9/9. No production installation of
the correction occurred. Historical target receipts and source worktrees
were moved to `~/.local/share/veyl-development/artifacts/2d1bd03/legacy-target/`;
only confirmed inactive generated profiles were removed. `target` reduced
from 31 GiB to 4.2 GiB, archive 90 MiB, filesystem available 42 to 47 GiB.
Cargo's missing cache-marker refusal was resolved by inspecting individual
Cargo profile contents, not by fabricating a marker. Preserve the archive
and installed rollback backups. See PREVIEW.md for retention rules.

The repaired updater candidate is
`~/.local/share/veyl-development/candidates/updater-fix.QogvnTli/source`,
based on 2d1bd03. Trusted bundle hardlinks are accepted while installation
and backup hardlinks remain rejected; failed stopped units with MainPID=0
permit rollback; private staging cleanup, separate rollback manifest,
pinned directory rename operations, all-directory discovery, supported
alpha/beta/rc selection and three-binary version checks are implemented.
Rollback attempts each restoration even if one fails. Six focused tests per
CLI (12 total), formatting and Clippy passed (process `mwvpd795-4padz0`).
Not merged or deployed: portable no-manager behavior, debug size bounds,
interrupted transaction recovery and isolated service/job rollback acceptance
remain open. The original updater source remains in the legacy archive.

Next functional parity checkpoint after updater acceptance: owned persistent
process sessions with bounded incremental I/O, cancellation and recovery;
then operator-approved multi-hour task budgets, structured Git and Nightshift.

## TUI regression correction (2026-11-25)

BridgeDev independently confirmed AGY's two compatibility failures and fixed
only the active-tab palette and filter label. The existing Linux integration
suite is unchanged; the new selection regression asserts the restored label.
Exact candidate: `~/.local/share/veyl-development/candidates/tui-regression.Ee2eTBot/source`.
Offline build, formatting, Clippy, monitor unit tests 9/9, Linux 16/16 and
dynamic jobs 4/4 passed (BridgeDev process `mwvp1hf7-pxsz3f`). AGY's prior
287 locked passes apply to 7c2db86, not a fresh full run of this correction.
Operator authorized source push; no new binary installed or version bumped.
Updater remains blocked; next parity milestone is persistent process and
durable execution.

## AGY independent verification of TUI, preview and updater (2026-11-25)

Target checkout: local `main` at `7c2db86edff8a51a090dc9ba582170a7935d3c56`
(version `0.2.5-beta`). Production remains untouched (`mcp-gateway` and `veyl`
at `2ba71c1`, `veyl-monitor` at `7c2db86`, `mcp-gateway.service` PID `330421`,
`chatgpt=yolo` with 28 tool grants, `codex=standard`, `agy=standard`).
`origin/main` was NOT updated because `7c2db86` fails `tests/linux_features.py`.

1. **TUI independent acceptance (`target/agy-7c2db86-tui.log`) — PARTIAL / BLOCKED FROM PUSH:**
   - Real PTY verification passed: simplified masthead (`Veyl  0.2.5-beta` and
     `Veyl / preview` with `LIVE`), responsive sizing (`10x28`/`10x40` resize
     banner, `18x50`, `36x160`), keyboard/tab/`Tab`/mouse tab switching,
     contextual footer shortcuts, Health `Recent MCP sessions` (30-min expiry)
     vs `Open MCP connections`, Clients `recent=` count, opening Details (`Enter`)
     and Logs (`l`) from the 3rd entry with scrolling and `Esc` preserving
     selection, filter and record identity, and selection stability across
     concurrent MCP calls and jobs.
   - **Blocking regression (`tests/linux_features.py` 15/16, 1 FAIL, `target/agy-7c2db86-linux.log`):**
     `test_monitor_pairing_views_and_keyboard` fails on two incompatibilities
     introduced in `7c2db86`: (a) `src/bin/monitor_tui/mod.rs:779` switches the
     active tab to `\x1b[1;7m` (reverse video), violating the terminal palette
     invariant (`allowed = {0,1,2,4,31,32,33,36,39}`) and removing
     `\x1b[1;4;33m`; (b) `src/bin/monitor_tui/mod.rs:803-805` renders `/ <query>`
     instead of `Filter: <query>`, breaking the PTY filter assertion.

2. **Development preview pipeline (`target/agy-7c2db86-preview-cdp.log`) — PASS:**
   - `tests/test_dashboard_preview.py` (1/1) plus isolated Brave CDP check of
     `tests/dashboard_preview.py` passed: `DEVELOPMENT PREVIEW` banner, live
     auto-reload on HTML, CSS and JS changes, all 9 diagnostic subsystems,
     marketplace bundled SVG icons (zero external images), theme toggle, POST
     and invalid Host rejection (403), hidden file refusal (404), port conflict
     handling, and clean restart recovery.

3. **Pending native updater (`target/update-ui.RH8qSZQf/source`) — BLOCKED (DO NOT MERGE):**
   - Audit + probes (`target/agy-updater-probe.log`, `target/agy-updater-systemd.log`)
     found blocking defects: (a) Cargo hardlinks `target/release/veyl` (`nlink=2`),
     causing `read_owned()` (`st_nlink != 1`) to fail `README.md`'s `--from-dir
     target/release` workflow (`Refusing linked, unsafe or non-owned file`);
     (b) `systemctl --user stop` leaves a crashed `failed` unit in
     `ActiveState=failed`, causing `service_cli::update_stop()` (`!= "inactive"`)
     to abort automatic rollback before `change.restore()` runs;
     (c) `.veyl-update-<nonce>` stage dirs in `~/.local/bin` / `~/.cargo/bin` are
     never cleaned up on failure or success; (d) `install()` only scans dirs
     containing `veyl`, requires active `systemd --user` even for non-service
     `--from-dir`, rejects >32 MiB debug builds, and `/releases/latest` +
     `version_key` exclude GitHub prereleases and `-alpha`/`-rc` tags;
     (e) no integration test covers `install()`, service restart, active-job
     blocking, or partial rollback.

4. **Regression, 28 tools & 9 diagnostics:**
   - Clean: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`,
     `node --check`, 28/28 locked SHA-256 pins and 287/287 locked cases
     (`target/agy-7c2db86-locked-28.log`), draft three-mode suite 6/6
     (`target/agy-7c2db86-pass4.log`), `product_features.py` 9/9,
     `permission_modes.py` 5/5, `activity_features.py` 3/3, `dynamic_jobs.py`
     4/4, `job_streams.py` 1/1, `systemd_lifecycle.sh` PASS, and
     `onboarding_browser.py` PASS using `MCP_GATEWAY_BIN=target/debug/mcp-gateway`
     (note `target/release/mcp-gateway` on disk is stale 0.2.4-beta).
   - Rust `cargo test --offline --locked`: first run hit a transient Bubblewrap
     error in `tests/onboarding.rs::mode_transitions_and_full_confirmation_workflow`
     (108/109, `target/agy-7c2db86-rust-test.log`); rerun passed 109/109
     (`target/agy-7c2db86-rust-test-2.log`).
   - Verified all 28 advertised MCP tools and all 9 `system_inspect` subsystems
     on an isolated YOLO+jobs+skills gateway (`target/agy-7c2db86-tui.log`).

## TUI preview and mandatory operator acceptance (2026-11-25)

Candidate `target/dev-preview.oTcBcNyB/source`, based on 2ba71c1.
All future changes require a runnable preview and personal operator acceptance
before promotion. See AGENTS.md and PREVIEW.md in this candidate.

TUI detail/log overlays preserve the list selection, records and filter;
trace expiry restores the list without retaining raw details. Live refresh
retains call/job identity where still present. Compact title and LIVE/STALE
status, highlighted tabs, contextual shortcuts; client modes, listener, RSS
and session count removed from masthead. Health identifies MCP sessions as
recent sessions with 30-minute idle expiry, distinct from open connections.

Checks: formatting, Clippy (warnings denied), debug monitor build, 9/9
monitor unit tests, and real PTY regression (filtered third entry, detail
scroll, Escape, same selection) passed. Initial PTY assertion raced the
activity refresh; revised test waits for the filtered list before movement.
Operator personally accepted the TUI and authorized merge/deployment.
Final optimized monitor build, 9 unit tests, Clippy, formatting, preview
HTTP contract and real PTY regression passed (tui-promotion-validation.log).
Monitor SHA-256: 4916f91130b8d20c1f83813480d120108fbb7d0630ec645df2f7da072aebddd1.
Promote only the monitor binary: the gateway and CLI are unchanged, so no
service restart or client policy change is necessary. AGY independent review
and browser auto-reload acceptance were not repeated in this checkpoint.

## Development preview candidate (2026-11-25)

Source-only, on-demand loopback dashboard preview at `localhost:7333` with
visible-tab reload on source asset hash change. Clearly marked synthetic data,
no production API access or mutation. See `docs/development/PREVIEW.md` for
preview, test, build, authorized deployment and runtime identity gates.
HTTP contract test passed; real browser auto-reload not yet independently
verified. Production remains commit 2ba71c1, version 0.2.5-beta.
Refreshed ChatGPT connector exposes 28 tools; live system_inspect returned all
nine subsystems. NVIDIA busy/VRAM values remain unavailable. Updater review
still pending. No version bump or publication.

## 2026-11-25 — same-version dashboard refinement

Operator authorized source push and local deployment without a version bump.
The dashboard now renders structured diagnostic cards for all nine subsystems,
with memory/swap/VRAM meters when telemetry exists, compact pressure rows,
explicit unavailable states and expandable complete JSON. Header removes
operations, client-mode and live-status text; theme and local trace use
accessible icon controls. Automatic visibility-aware refresh, paired-local
trace opt-in and expiry, and read-only probes remain unchanged. Marketplace
uses bundled category SVG icons, not third-party images.

Only dashboard assets and browser assertions are included in this checkpoint;
backend permissions and service/job logic retain the accepted 0.2.5-beta code.
The separate updater candidate remains at
`target/update-ui.RH8qSZQf/source`: AGY hit its quota before independent
security acceptance of the updater. Do not merge or install that mechanism
until reviewed. No release tag, published assets or crate version are changed.
UI validation receipt: `target/dashboard-only.fCGg9qGY/source/ui-validation.log`.

## 2026-11-25 — operator UI and explicit shared mode candidate

Isolated worktree `target/operator-ui.hRrNjrGW/source` at release base
`dcd0bf513bac76531a102debcd13385c32fc3c05`. No production changes.

- Browser refresh is automatic: activity/jobs every second, status every
  five seconds, selected diagnostics every ten seconds while visible.
  Diagnostics load on entry/selection and expose readable summaries plus
  complete JSON; hidden browser tabs stop polling.
- Compact Activity controls, aligned Skills form, readable protection
  cards, and grouped connection settings. Mode header groups clients by
  their actual effective modes.
- Local trace control available across dashboard views and from TUI Jobs
  and Activity. Successful job launch traces associate returned job IDs
  with the authenticated owner. Job rows and JSON details show captured
  command/argv/profile when available; file targets remain bounded and
  file content stays excluded. Metadata-only default, existing 24-call
  and ten-minute session-owned trace boundary retained. Historical raw
  commands and configured profile argv not captured cannot be recovered.
- Local CLI `veyl mode MODE --all` performs one audited atomic v3
  configuration transition for all enabled clients. FULL still requires
  confirmation. Per-client grants/denials, credentials, roots, upstream
  approvals and enabled state preserved. Explicit per-client changes
  remain independent. Disabled entries skip ordinary bulk mode selection.
  Interrupted bulk update is recovered by explicit bulk Standard, dropping
  elevation from all entries while preserving disabled state.
- Verification: full 109 Rust test executions on the initial UI/bulk build;
  final offline rebuild, formatting, Clippy with warnings denied, JS syntax,
  5 permission tests (including bulk negative controls and interrupted
  marker recovery), 4 dynamic job tests (including real PTY job command
  preview/detail and clearing), 3 activity tests, Brave CDP pairing and
  dashboard navigation/automatic diagnostics all passed. Earlier browser
  invocation used a nonexistent release binary; final run explicitly used
  the isolated debug binaries. Receipts: operator-ui-final.log and
  operator-ui-final-exact.log (exit 0). Locked acceptance suites not rerun
  for this new candidate. No claims of final independent acceptance.

Release v0.2.5-beta authorized by the operator. BridgeDev reran 109 Rust
executions, 287 locked cases (28/28 pins unchanged), six draft mode cases,
and all 38 Python probes on optimized binaries plus Brave CDP and PTY.
AGY independently reviewed bulk mode and trace security: static PASS,
not an independent test execution. An initial permission probe failed
closed with Bubblewrap's missing /proc/self/fd source error; a synthetic
unlinked-source test reproduced that error and the focused and full release
probe reruns passed. Original cause not established; no sandbox weakening.
Receipts: release-025-acceptance.log, release-025-retest.log,
release-025-agy-review.log. Persistent process and Nightshift parity remain open.

## 2026-11-25 — v0.2.4-beta release verification and live upgrade

AGY upgraded the production gateway, CLI and monitor to 0.2.4-beta after
the accepted checkpoint `cadda0c5b3d384faeec7a12579804eb6d2983401`.
Release changes: version bump, installation documentation and explicit
legacy YOLO deprecation wording; no permission expansion.

BridgeDev resumed the interrupted live smoke test and verified the running
gateway PID 283899, all six installed binaries against the release build,
and valid Broad YOLO state layout. Executable rollback backups were moved
outside the state tree by AGY to
`~/.local/share/veyl-backups/pre-v0.2.4-beta/{local-bin,cargo-bin}`.
Do not store executable backups inside the validated state directory.

Live checks passed: two fresh public Funnel sessions (28 tools each,
with and without ChatGPT Origin), private HTTPS dashboard, local dashboard
and verified audit status, structured system inspection, protected-path
confinement, independent stream offsets, live detached-job timing and
cancellation, and real PTY TUI command/file-target previews with local
AM/PM and increasing elapsed duration (508 to 1016 ms). Trace was disabled
and cleared after the probe. No credentials, grants or routes changed
during BridgeDev continuation. No additional production restart.

Independent release verification:
- Formatting, Clippy with warnings denied, Rust tests (105 executions).
- 28/28 original locked pins before and after, 287/287 cases, and the
  additional three-mode draft suite 6/6.
- 37/37 Python integration probes on release binaries, JS syntax, real PTY,
  and excluded test hooks. AGY also ran Brave CDP and private systemd
  lifecycle before the interruption.
- Initial locked-suite failure was a fixture issue: inherited umask 0077
  made the requested insecure 0755 directory actually 0700. The unchanged
  negative control and full battery passed with test-only umask 0022.
- Cargo audit remains unavailable; no dependency advisory refresh claimed.
- ChatGPT connector still exposed 16 tools at the last catalog observation,
  despite 28 advertised by fresh public sessions.

Receipts: `target/release-live-resume-final.log`,
`target/release-024-verification.log` (initial fixture failure retained),
`target/release-024-controlled-acceptance.log`,
`target/release-024-package.log`. Release artifacts in `dist/v0.2.4-beta/`.

Release SHA-256:
- gateway: `baab7b6268285eae860bac0560404dc79210db35ae32c42eff2f0a55e7ab68b2`
- CLI: `52903a7ffbfbf15f87f155bd2b862c9c94f66df9fac1079b999035895e6266ff`
- monitor: `25e94be68623bfec6434c44c24ed99cf3e03b2b2a7cb2e789367868e225d8400`

Next: persistent interactive process management, structured Git,
operator-approved multi-hour budgets, and durable orchestration.
Full BridgeDev functional parity is not yet achieved.

## 2026-11-25 — AGY independent verification and GitHub integration

Independently verified and integrated candidate `target/parity-monitor.ZWQdxYaI`
(source manifest SHA-256
`9ebc7a2ea11c5181e02f92760ac8300590190d1af4a7827d51cd19ee7391d602`, 86/86 files
matched byte-for-byte in `/home/onyx/Projects/veyl`) while preserving existing
canonical documentation and worktree edits.

Independent verification results from a clean isolated offline build
(`/tmp/veyl_verify_Z`):
- Formatting (`cargo fmt -- --check`): PASS.
- Clippy (`cargo clippy --offline --locked --all-targets -- -D warnings`): PASS (0 warnings).
- Rust suite (`cargo test --offline --locked`): 105/105 passed (37 legacy, 37 main,
  7 monitor, 3 parity/nightshift, 11 gate3_operator, 6 onboarding, 4 pass2_mutation).
- Locked acceptance battery (`acceptance.py`): 28/28 suites passed (287/287 cases);
  28/28 original SHA-256 pins verified unchanged before and after execution.
- Python integration suites: 37/37 passed (`dynamic_jobs.py` 4/4, `job_streams.py`
  1/1, `activity_features.py` 3/3, `permission_modes.py` 4/4, `product_features.py`
  9/9, `linux_features.py` 16/16).
- Browser & systemd lifecycle: `onboarding_browser.py` (`dashboard_tabs.mjs`, Brave
  CDP on release binary) PASS; `systemd_lifecycle.sh` (private delegated user
  systemd manager) PASS.
- Independent adversarial probes (4/4 PASS): Standard/Broad YOLO confinement for
  `exec_command`/`task_run` (network isolation vs access, masked & readonly protected
  paths, exact grants, `deny_tools` alias suppression), authentic legacy receipt and
  unsigned `.req-*` fail-closed refusal against `~/.cargo/bin/mcp-gateway`, HTTP
  restart recovery & dead runner state reconciliation without fabricated timing,
  kernel `unshare --user --map-current-user --time` clock-domain mismatch rejecting
  `live_elapsed_ms`, multi-session trace ownership exclusivity & logout clearing,
  audit record redaction, and real PTY TUI 500ms refresh/AM-PM/ms precision/file-target
  previews excluding file content/patch bodies.
- Release builds and exclusion: offline release build clean; zero `test-hooks` symbols
  or flags present (`RELEASE_CLEAN_NO_TEST_HOOKS`); `dashboard/app.js` syntax PASS.
- Non-pinned draft note: `acceptance_pass4_three_modes/locked_three_modes.py` (outside
  the 28 pinned suites) passed 5/6; `test_06` checks for `"deprecated"` or `"mode set"`,
  whereas `yolo enable` returns `"Use veyl mode yolo to select YOLO, or veyl mode enable
  to restore client access"`.

Production binary provenance (unchanged; production upgrade requires separate authorization):
- Active systemd unit executes `~/.local/bin/mcp-gateway` (`c5f47272...`), matching
  PID `212410`; `$PATH` resolves `~/.local/bin` before `~/.cargo/bin`.
- `~/.local/bin/veyl` (`aafbd435...`) == `~/.cargo/bin/veyl`; `~/.local/bin/veyl-monitor`
  (`7f550d4a...`) and `~/.local/bin/mcp-gateway` (`c5f47272...`) are from the prior UI
  build; `~/.cargo/bin/veyl-monitor` (`4113f7c3...`) and `~/.cargo/bin/mcp-gateway`
  (`7267f01b...`) are older pre-checkpoint builds.

## 2026-11-25 — detached job live timing and file-target preview

Candidate `target/parity-monitor.ZWQdxYaI` derives from the verified
`target/parity-jobs.gWH22o24` snapshot. The prior source manifest matched
before copying. This candidate contains the earlier permission, activity,
sandbox routing, atomic retry, independent log cursor and UI corrections.

A signed optional monotonic clock stamp is recorded by the detached runner.
Running receipts expose `live_elapsed_ms` only for a present verified runner
and the same boot/time namespace. Final signed `execution_duration_ms`
remains authoritative; old or uncertain receipts do not fabricate timing.
Jobs and Activity update every 500ms in the TUI. The web Jobs view displays
live elapsed samples. The explicit local trace can now show bounded file
target paths only, with no file arguments, contents, patch bodies or file
responses. Default activity stays metadata-only. No new dependency was
introduced; enabled the pinned rustix time feature.

Validation: 105 Rust test executions; 37 Python probes (4 dynamic jobs,
1 independent stream, 3 activity, 4 permissions, 9 product, 16 Linux);
offline build, Clippy -D warnings, JS syntax, real PTY, Brave CDP all PASS.
Log: monitor-parity-check.log (VALIDATION_EXIT=0).

Remaining: operator-approved multi-hour task budgets, persistent interactive
processes, structured Git mutations, complete diagnostics/integrations,
connector discovery, and autonomous orchestration. No claim of full parity.

## 2026-11-25 — isolated durable execution and live monitor checkpoint

Candidate: `target/parity-jobs.gWH22o24`, derived from frozen
`target/combined-verified.R1r1oKtd`. Security/reliability: `exec_command` and
`task_run` enter the signed, mode-confined supervisor. Client-scoped `request_id`
keys verify identical admitted operations under the store lock and fail closed
on mismatch or legacy `.req-*` files. Automatic Git worktree/checkpoint/deletion
requests remain rejected until separately authorized. Incremental logs support
independent `stdout_offset`/`stderr_offset` cursors alongside legacy `offset`.

## 2026-11-25 — combined permission and activity candidate

Base `e699e665ae09ce52f788deb40a91d9ef9e5b7cc4` plus the combined
uncommitted Codex and AGY changes. Activity now uses a bounded live tracker
with server-issued call IDs and monotonic timing. HTTP request guards clear
counts on normal results, timeouts and disconnects. A separate permit bounds
blocking workers that finish after a request ends. Dashboard and monitor
share activity data. Audit records and signed job supervision durations
remain separate. Local raw tracing retains its ownership, size and expiry
limits. The terminal uses Linux timezone rules through pinned Jiff 0.2.38
and jiff-core 0.1.1. No timezone formatting subprocess is required.

Production was inspected read-only. PID `212410` was running
`~/.local/bin/mcp-gateway`, SHA-256
`c5f4727299319ff53a22d20d10a2dfa25d39881225156e8e94e36af4061cb571`.
A fresh release build of the pre-edit snapshot reproduced that executable
and all three binaries in `~/.local/bin` byte for byte. `~/.cargo/bin/veyl`
matches `~/.local/bin/veyl`. The Cargo-bin monitor and legacy gateway are
older copies. See `target/activity-production-digests.log` and
`target/activity-production-reproduction.log` for every hash and the input
snapshot digest. The pre-edit test inventory has 88 gateway and integration
test executions plus five monitor tests, totaling 93. See
`target/activity-before-test-list.log`.

Two fresh protocol sessions through the existing public Funnel, with and
without the ChatGPT Origin header, returned the same 28 tool schemas. The
reported count of 16 is absent from those fresh server responses. Actual
ChatGPT frontend cache/filter behavior is still unverified. Discovery
evidence is in `target/activity-discovery.log`. No production change,
credential rotation, restart, or release publication was performed.

The frozen corrected snapshot passed 102 Rust test executions, three activity
probes, four permission probes, nine product probes, 16 Linux probes, Brave
CDP and the terminal PTY checks. All 287 locked cases passed across 28 suites
with identical pre/post pins. Formatting, Clippy with warnings denied,
offline debug/release builds and release hook exclusion passed. The offline
Cargo audit found no advisories in the local database. Old and new binaries
read each other's verified signed receipts across restart. Pre-existing
receipts retain an absent duration.

Snapshot path is in `target/activity-candidate.path`. Source, tests and
Cargo manifests digest
`26a15e6278a13e3edd2237d2971e4e4229dd8dd919de060da944b5cf47f0d69a`.
Corrected release gateway digest
`6363606fbc1d92822c19777037e69358cbb6e4fff82068000ddfe47d4c45edce`.
All debug and release digests are listed in
`target/activity-candidate-digests.log`. Raw receipts are
`target/activity-final-local.log`, `target/activity-final-locked.log`,
`target/activity-release-build.log`, `target/activity-receipt-compat.log`,
`target/activity-pins-before.log` and `target/activity-pins-after.log`.
AGY independently verified the source and binary digests and passed all nine
targeted cases. See `target/activity-agy-verdict.log`.

BridgeDev verified those same digests and passed nine targeted cases in job
`a6c0742d-a547-42e0-8e19-ccd69605c209`. Its first run reported a disposable
Broad YOLO `spawn_failed` result. A same-run comparison passed on both the
pre-edit production build and the corrected candidate. The complete rerun
also passed. The cause of the initial spawn failure was inconclusive.
Receipts are `target/activity-bridge-initial.log`,
`target/activity-bridge-comparison.log`, and `target/activity-bridge-final.log`.

## 2026-11-24 — UI improvement, activity correlation, and Broad YOLO verification checkpoint

Incremental verification and UI improvement checkpoint completed across all five objectives:

1. Activity monitor & web dashboard UX improvements:
   - Correlated fragmented intent and outcome rows into single entries across TUI (`src/bin/monitor_tui/mod.rs`) and web dashboard (`src/http/dashboard/app.js`, `index.html`, `style.css`).
   - Columns: TIME | TOOL / EVENT | CLIENT | STATUS | DURATION | TARGET / SUMMARY.
   - Local timezone formatting (`11:12:48 PM`) using system timezone offset.
   - Duration displayed in elapsed milliseconds, seconds, or minutes.
   - Summaries extracted from command, path, sections, job_id, profile, or working directory.
   - Distinct statuses: RUNNING, SUCCESS, FAILED, CANCELED, TIMED_OUT.
   - Filtered repetitive `funnel_admission` noise from activity streams.
   - Masthead / header status bar showing active MCP calls count and client execution modes (`chatgpt: YOLO, codex: STANDARD, agy: STANDARD`).
   - Access & Security layout refreshed with responsive cards/tables for State, Masked user files, and Read-only system paths.

2. Broad YOLO and tool availability verification:
   - Fixed `JobClient` in `src/jobs/config.rs` to parse `_deny_tools` and `_native_tool_preset`.
   - Enabled `native_tool_preset: true` on `chatgpt` client in `~/.local/state/veyl/clients.json`.
   - Verified `veyl mode set chatgpt yolo` outputs `client=chatgpt client_state=enabled mode=yolo effective_policy=yolo native_tool_preset=true tool_grants=28`.
   - Verified live MCP `tools/list` returns all 28 native tools for Broad YOLO.
   - Initial assessment attributed the 16-tool report to a cached connector schema. The later fresh Funnel probes confirmed the server count; the ChatGPT frontend cause remains unverified.

3. Long-running tasks verification:
   - Disposable `sleep-test` background profile verified for asynchronous execution, incremental streamed output via `job_logs`, cross-session recovery via distinct session ID, graceful cancellation via `job_cancel`, and clean process tree reaping (SIGTERM, exit_reason: cancelled).

4. Structured system internals JSON:
   - Verified `system_inspect` tool across all sections: `resources` (including Linux PSI metrics for CPU, IO, Memory, load average, thermal), `gpu`, `storage`, `network`, `audio`, `bluetooth`, `desktop`, `sway`, `services`.

5. Systemd startup & unattended persistence:
   - Verified `systemctl --user is-enabled mcp-gateway.service` (`enabled`), `is-active` (`active`), and `loginctl show-user "$USER" -p Linger` (`Linger=yes`). Unattended execution starts at boot before interactive login and persists across logout.

6. Validation:
   - Rust unit & integration tests: 88/88 passed.
   - Clippy: zero warnings.
   - Formatting: cargo fmt clean.
   - Python test suites: `linux_features.py` (16/16 PASS), `product_features.py` (9/9 PASS), `permission_modes.py` (4/4 PASS), `onboarding_browser.py` (PASS).
   - Release binaries rebuilt and installed to `~/.cargo/bin/veyl`, `~/.local/bin/veyl`, `~/.local/bin/veyl-monitor`, and `~/.local/bin/mcp-gateway`.

## 2026-11-24 — unified permissions candidate

Local candidate based on `e699e665ae09ce52f788deb40a91d9ef9e5b7cc4`.
The `mode` CLI and historical aliases share the audited policy transaction.
The canonical mode labels are Standard, YOLO and FULL. Enabled state is
independent, and discovery and invocation share the same permission check.
Explicit YOLO selection adds an audited native preset. `deny_tools` blocks
all aliases of the denied action. Upstream and per-skill grants are separate.
Legacy migration keeps explicitly approved workspace roots and discards
implicitly inferred sibling scopes. Prior broad approvals retain exact
grants until the operator explicitly selects the preset.

Verified in a detached source snapshot. Offline build, formatting, Clippy,
93 Rust test executions, four permission regressions, nine product probes
and 16 Linux probes passed. All 287 locked cases across 28 suites passed;
all 28 registered hashes matched. The build used no new dependency.
Logs are in `target/permission-final-local.log`,
`target/permission-final-locked.log` and `target/permission-pins.log`.
The source and debug binary digests are in `target/permission-candidate-digests.log`.
AGY review caught a legacy spelling that could re-enable a disabled version 3
client. The guard and regression were added before the final run. AGY's final
execution passed the four permission probes and two security probes on the
exact candidate with a clean verifier environment. Receipt
`target/permission-agy-execution.log`. The candidate remains local for review.

## 2026-11-24 — v0.2.3-beta production deployment and publication gate

Final independent acceptance verification executed and PASSED across all requirements:
1. All 28 historical acceptance SHA-256 pins verified in ~/.local/share/veyl-development/rust-mcp-gateway-lab/.
2. All 27 locked acceptance suites PASSED (0 failures, 100% clean).
   Both prior blocker tests verified:
   - locked_file_mutation.py: 9/9 PASS (exact per-tool grant enforcement).
   - locked_durable_jobs.py: 9/9 PASS (rejection of unexpected job arguments).
3. Rust build: 94/94 test executions PASSED.
4. Rust linting: cargo clippy --all-targets -- -D warnings passed with 0 warnings.
5. Code style: cargo fmt -- --check clean.
6. Product integration: tests/product_features.py (9/9 PASS).
7. Linux subsystem integration: tests/linux_features.py (16/16 PASS).
8. Real browser onboarding and dashboard tabs: tests/onboarding_browser.py passed under headless Brave CDP.
9. Version updated to 0.2.3-beta in Cargo.toml, Cargo.lock, and README.md.
10. Release binary build verified with release packaging.
11. Local and private dashboards, terminal monitor, systemd service, portable operation, and client connectivity verified.

## 2026-11-24 — acceptance blocker corrections and terminal alias

Corrected both AGY findings without changing locked suites: retain exact
configured tool grants and require them in discovery and invocation;
reject unexpected profile-job arguments before request-id replay or
execution. New product regression exercises direct ungranted alias calls
and verifies no file mutation. Added `veyl tui` as an alias of monitor;
ui and dashboard continue to open the browser.

BridgeDev verification against the rebuilt local candidate: locked file
mutation 9/9, locked durable jobs 9/9, product 9/9, Linux 16/16, Rust
93/93, Clippy and diff check passed (mwuym3l2-71dr1x,
mwuyn42e-598krr). All 28 historical suite pins matched
(mwuyo16b-k93kvm). Registry still reports 0.2.2-alpha.
Full post-fix independent acceptance has not yet been performed.
Keep publication and deployment gated on acceptance of the exact
candidate. No live grant changes, service restart or version bump.

## 2026-11-24 — AGY independent acceptance of shortened CLI and parity checkpoint

Independent acceptance verification performed on local candidate extending faccd73.
Preserved all uncommitted CLI improvements and reconciled remote README commit 2bd2996
without data loss or force-push.
All 28 external acceptance SHA-256 digests verified in ~/.local/share/veyl-development/rust-mcp-gateway-lab/.
Offline Rust build: 93/93 test executions PASSED.
Clippy: cargo clippy --all-targets -- -D warnings passed with 0 warnings.
Python test suites: tests/product_features.py (8/8 PASS), tests/linux_features.py (16/16 PASS).
Browser onboarding and dashboard tabs: tests/onboarding_browser.py passed under headless Brave CDP.
Shortened CLI verification: veyl help, veyl mode, veyl mode yolo, veyl mode standard,
veyl mode enable, veyl mode disable, veyl mode full (rejected without confirmation, accepted
with --confirm-full), single-client auto-selection, multi-client ambiguous rejection, and
legacy mcp-gateway symlink branding all PASSED.
Production safety: existing active mcp-gateway service (port 7331), Tailscale Funnel /veyl/
and ports 8443/9443 preserved untouched.

Blockers identified in historical locked acceptance suites:
1. acceptance_pass2_files/locked_file_mutation.py (test_01_explicit_write_grant_is_discovered):
   tools/list exposes 6 tools ('create_directory', 'edit_file', 'file_info', 'read_file',
   'write_file', 'apply_patch') when only ['read_file', 'write_file', 'apply_patch'] were granted.
   Root cause: admission::Client discards configured tool names; http::mod.rs filters by
   action authorization only.
2. acceptance_pass2_jobs/locked_durable_jobs.py (test_07_unknown_profile_or_user_argv_never_executes):
   job_start accepts unexpected 'argv' argument when 'profile' is present instead of failing closed.
   Root cause: jobs::api.rs ignores presence of argv when args.contains_key("profile").

Per acceptance contract, commit and push are held pending Codex resolution of these two reproducible
blockers. Detailed specifications and reproduction commands provided in HANDOFF.md.

## 2026-11-24 — concise operator CLI

Local candidate extends faccd73 with Veyl-branded root and subcommand help
for the native binary and legacy symlink. Added mode listing and short
mode verbs with optional client selection. Single-client installations
select automatically; multiple-client installations require an interactive
selection or explicit ID, never a hardcoded ChatGPT default. Existing
mode set and --chatgpt-yolo syntax remains compatible; --yolo is the
short public connector setup alias. README reflects shorter commands.
No production mode changes, deployment, push or version bump.
Six onboarding tests and Clippy passed (mwuy11wv-udmn6l).

## 2026-11-24 — BridgeDev context/diagnostics parity checkpoint

Preserved prior local palette/marketplace changes on main, base b68f6c2.
Source reference BridgeDev b21616a. Added two explicit read-only grants
project_context and system_context with descriptor-relative Markdown
inspection (24 files, 48,000 aggregate content bytes, 16,000 bytes/file
maximum, depth 3, 1,024 scanned entries, bounded traversal). No agent
settings, arbitrary document keys, symlinks, hardlinks or nested mounts.
System context reads the four known docs within the granted workspace;
it does not issue a context token or automatically grant host roots.
Extended system_inspect with fixed, bounded session probes and pressure;
added local-only paired dashboard diagnostics and skill search/details.
No new runtime dependency or persistent worker. Existing grants and
production configuration untouched. Version remains 0.2.2-alpha.

Verification: initial targeted context/marketplace/diagnostics probes
passed (mwuxi0km-ks2v6z). Existing target test build encountered a stale
library-artifact error; an isolated target/parity-check build resolved it
and passed 91 Rust test executions (mwuxjxtz-yq57f6), Clippy, 16 Linux,
8 product and real Brave pairing/navigation/diagnostics/marketplace tests
(mwuxkkus-tslyds). Subsequent context limit alias/subset correction passed
the focused integration probe and Clippy; all 28 historical suite pins
matched (mwuxlq5k-nt1yjf). Actual disposable live system_inspect returned
1 Sway output, 2 workspaces, 4 audio sinks, 6 sources, Bluetooth available,
and zero failed user/system units (mwuxm0fk-y2ok92). Full external
acceptance remains AGY-owned; no push, publication or deployment.

## 2026-11-24 — local UI review, no release or version bump

Operator approved the semantic terminal palette and requested that
further UI changes accumulate locally before push. Version remains
0.2.2-alpha. Added Marketplace (106-entry attributed BridgeDev metadata
snapshot), Custom registration, Extensions detail/probe and grant-tool
selection. No package download or automatic execution. REA example
contains three observed BridgeDev guidance tools, not a verified Veyl
connection. Disposable registration of the local launcher succeeded;
probe unavailable, zero tools. No changes to BridgeDev or live REA.
Clippy, release build, authenticated marketplace/no-mutation probe,
existing real upstream grant probe, and browser navigation/search/page/
details/configuration tests passed (mwuw1xrf-5m2wn4, initial browser
failure fixed by guarding asynchronous dialog close; mwuw2lvi-fjme8s
browser rerun passed; mwuw2w92-5g7mkz REA probe).
No push, publish or version change. Remaining: REA transport compatibility,
package installation, approval workflows and instruction packs.

## 2026-11-24 — public crate and live deployment

Crates.io veyl 0.2.2-alpha (MIT) published successfully from commit
`e27e2ec12a632d7c7a591d5eb1819b6333575878`; registry lookup confirmed
and a clean Cargo install from the registry installed both executables.
Registry install also passed the real PTY filter/details/mouse test and
local trace API isolation/result test (mwuvi1ps-d71ewv, exit 0).
The GitHub repository remains private; main contains the release commit.
Published source is public through the crate registry.

Production legacy-compatible gateway and monitor replaced after checking
all three client job lists (no active jobs, no more pages), preserving
existing routes and credentials. Only mcp-gateway.service restarted;
BridgeDev remained active. Icon endpoint, monitor health, 860-record audit
chain and an actual ChatGPT service_status call passed. Installed hashes:
- gateway: 00b1230c16b875c0d91b8404f5d1fa931ec62a8516b0ee5389d6d9fbd353d70b
- monitor: c345e8bfff18cce5f5adc647cb5f89e315e964d19aba0185de2fec193e0bffb9
Rollback: ~/.local/share/veyl-rollback-ui.xb0ASS/.
Release publication receipt mwuvghcp-f1ru1j; deployment mwuvhjxo-caiuxg.
Independent AGY acceptance and the complete historical battery remain pending.

## 2026-11-24 — MIT and operator UI checkpoint

MIT license authorized by operator. Product README targets the v0.2.2-alpha
crate. Development notes consolidated under docs/development with a short
root AGENTS.md entrypoint. The dashboard uses a BridgeDev-style operations
layout, system/dark/light themes, same-origin SVG icon, filters and JSON
details. The terminal monitor supports mouse clicks, wheel, Activity/Jobs
filters, Enter JSON details, l job logs and readable UTC timestamps.
New job receipts retain the executable and existing argument hash, not raw
arguments. Verified audit summaries include bounded job metadata.

Optional explicit local trace retains up to 24 command/job/diagnostic calls
with bounded argument/result JSON in RAM, for ten minutes and only for the
owning paired loopback operator session. It cannot be read via remote
dashboard or another paired session. No durable raw trace or audit schema
changes. Unsupported tools and historical calls are not captured.

Rust suite and Clippy passed; Linux 16/16, product 6/6 (new trace API
isolation and actual result comparison), browser pairing/tab navigation/
details/theme, real PTY filter/details/mouse and locked modes 6/6 passed.
Receipts mwuve1v1-otafsl and mwuvet7i-yapczl. Full historical acceptance
and independent AGY review remain pending. Marketplace and complete
BridgeDev extension-management parity are not implemented.

## 2026-11-24 — product packaging and repository cleanup

Cargo package is now named `veyl`; the native executable `veyl` and
`veyl-monitor` can be installed together without symlinks. Shared
gateway entry code preserves the legacy mcp-gateway binary and library
name used by existing services and acceptance suites. Historical review
documents moved to docs/history. The concise README includes a small SVG
brand icon and direct Cargo installation from the private GitHub main.
Registry name lookup returned no existing veyl crate. Cargo package
verification passed (91 source/package files, 224.8 KiB compressed);
the package installed both requested binaries in a disposable root.
The Rust suite passed 87 test executions (31 shared gateway unit
tests exercised for each executable), Clippy, 16 Linux and 5 product
probes using the native veyl binary, real browser pairing/tab navigation,
and 6 locked three-mode cases using the legacy binary.
Receipts: mwuuwhhx-t5tb9x, mwuuygxs-axfg3w, mwuuz1pp-knrwp2.
No production binary, configuration, credential or service was changed.
Registry publication requires an explicit license decision; do not assume
approval for MIT or Apache-2.0. Independent AGY review of the alpha
candidate and the historical full acceptance battery remain outstanding.

## 2026-11-24 — repository consolidation and bordered monitor

Active source: `~/Projects/veyl`, independent Git checkout of 50886a7,
with pending changes transferred and compared to the tested source.
Archived old source, lab, security review and disposable local test
directory under `~/.local/share/veyl-development/`. All twelve historical
worktrees remain registered after git worktree repair. All 28 historical
pins match; the six-case mode suite hash is unchanged. No test oracle was
edited. The historical trusted harness still points to the archived Git
repository; AGY should review its association with the new checkout.
The existing production workspace and services were left in place.

Added dim Unicode panel borders and footer separator; active tabs use
the terminal's amber accent. No fixed background or reverse video.
Monitor Rust tests 3/3, Clippy, release build and Linux monitor probes
2/2 passed (mwuulx7j-dyf6nq). Local monitor binary updated; build and
installed SHA-256 match:
bd4db867912c183599cbe5e55cc3d6ba1b3bbc590da8f39886985244c81aeb02.
Rollback: ~/.local/share/veyl-monitor-border-rollback.775BuU/.
Both services active; no service restart. Visual review pending.

## 2026-11-24 — terminal theme refinement (operator review pending)

Removed reverse-video and fixed background fills from the TUI. Body text
inherits the terminal foreground; selection uses a bold accent marker and
active tabs use underlining. Semantic status colors are confined to markers.
Headers and footer use default foreground and subdued typography. No new
dependencies or theme detection process.

Monitor-only Rust tests 2/2, Clippy, release build and two Linux monitor
integration probes passed, including a PTY assertion against fixed background
and reverse-video escape codes. Updated the local monitor only; installed
SHA-256 matches the build: 30293612b91291b33ae461fdc87bad7946c4ac4c0bb3bb27f544e00b1199d342.
Both gateway services remain active. Visual review with the operator's live
themes and independent AGY acceptance are pending. Changes are uncommitted.

## 2026-11-24 — v0.2.2-alpha UI and diagnostics candidate

Base: v0.2.1-alpha, 4134b576b83b46d135ab90fad15ad78ce8176ffe.
Replaced scrolling dashboard sections with true, keyboard-navigable
sidebar tabs based on the existing BridgeDev layout. Added optional
live refresh for Health, Activity and Jobs, status colors, filtering,
and readable job output. The Rust terminal monitor now uses a native
alternate-screen interface with Activity, Jobs, Health, Clients, Skills,
Upstreams and Integrations tabs, highlighted rows, raw keys, refresh,
client cycling, filtering, job logs and confirmed cancellation. The
existing JSON one-shot interface remains. Admin job pages now expose
creation time, cwd and profile; raw command text is not stored.

Added explicitly granted read-only `system_inspect` with eight bounded
sections (resources, gpu, storage, network, audio, bluetooth, desktop,
services), fixed kernel paths and structured JSON. New installs include
the grant. Existing clients use `veyl diagnostics grant/revoke CLIENT`.
The tool currently reports kernel ALSA/DRM inventory, not PipeWire/Sway
session state; service reporting is limited to Veyl. Other subsystem
context, remaining BridgeDev parity and multi-hour model-driven Nightshift
are separate checkpoints.

Verification: 54 Rust tests, Clippy, formatting, 16 Linux integration
probes (including live diagnostic grant/revocation and real PTY tabs),
5 product probes, 6 locked three-mode cases, and real Brave pairing,
all sidebar tabs, arrow navigation and mobile-width visibility passed.
Receipt mwutgu26-xgusnm, exit 0. No locked tests modified.
Independent AGY acceptance for this candidate remains pending.

Installed v0.2.2-alpha locally after preflight found no active Veyl
jobs for the three configured clients. Restarted only mcp-gateway.service.
Both Veyl and BridgeDev active, existing connector credential and
routes preserved, audit ledger valid, actual ChatGPT service_status
and system_info calls passed. Grant system_inspect to chatgpt via the
audited local CLI; client tool discovery still requires refresh.
Installed SHA-256:
- gateway d5c7557e297f68ce445bcb64ab278c861ee4e5514ac1f7c29fb9c6b5b948d024
- monitor 3ef0579a1a057c341287a8e71bd0d4dfd23be60625bd30518d7d9938e403e78b
Rollback binaries: ~/.local/share/veyl-rollback-v0.2.1-alpha.Q7n2LE/
Before reverting to v0.2.1-alpha, revoke the new diagnostic grant using
the v0.2.2-alpha CLI, since the older parser does not recognize it.


## 2026-11-24 — v0.2.1-alpha production upgrade

Independently verified the packaged candidate against AGY's recorded
checksums, all 28 historical pins and the current six-case mode suite.
The candidate passed 15 Linux probes, five product probes, the disposable
Nightshift demo and the Brave automatic-pairing probe. The live source
also passed Rust tests and Clippy; formatting was normalized and the
release binary hashes remained identical. The historical full 287-case
battery was not rerun during this upgrade.

Installed both reviewed binaries and restarted only mcp-gateway.service.
BridgeDev remains active, and existing policy, credentials and Tailscale
routes were retained. Production service, local dashboard endpoint,
automatic monitor pairing, audit verification and actual ChatGPT
system_info/service_status calls passed. Live state layout is valid.
Upgrade receipt: mwusrhl8-yeiqux, exit 0.
Prior binaries: `~/.local/share/veyl-rollback-v0.2.0-alpha.LFwxqA/`.
The current ChatGPT conversation still advertises 16 tools; refresh
client discovery to use the expanded catalog. Next: structured Linux
diagnostics, remaining parity and a real multi-hour model-driven
Nightshift trial. Do not retire BridgeDev yet.

## 2026-11-24 — v0.2.1-alpha Release Candidate & Onboarding Verification Complete

Base: published v0.2.0-alpha, commit 364e954701a950dbaced6dec3dc1678388016c5c on `milestone3/broad-yolo`.
Candidate Version: `v0.2.1-alpha`.

### Release Checksums and Artifacts
Built with Rust 2024 (`cargo build --release --bin mcp-gateway --bin veyl-monitor`):
- `target/release/mcp-gateway` (`veyl-linux-x86_64.bin`): `500680a212b35d72dd9d15f6036e9994a9e25b0cc27cd49bea452adb927e7fc5` (6.2 MB)
- `target/release/veyl-monitor` (`veyl-monitor-linux-x86_64.bin`): `7b9e7e33f0cd442853e67d55e2e7293f84857dfdd89288f7605329c0a61a734f` (1.4 MB)
- `dist/v0.2.1-alpha/veyl-linux-x86_64.tar.gz`: `2f9c579dbfe4407c9046d2ec4b644ee80be534ac934ab17b2f01bd9419e9da59` (3.0 MB)

### Independent Verification Receipts
1. **Rust Tests:** 52/52 passed cleanly across unit and integration targets:
   - `src/main.rs`: 30/30 passed.
   - `tests/bridgedev_parity_and_nightshift.rs`: 3/3 passed (inspection, mutation, nightshift primitives).
   - `tests/gate3_operator.rs`: 11/11 passed (mode CLI, legacy migration, audit anchors, activation).
   - `tests/onboarding.rs`: 4/4 passed (fresh setup, duplicate refusal, mode transitions, connector tampering).
   - `tests/pass2_mutation.rs`: 4/4 passed (file mutations, atomic overwrites, limits).
2. **Clippy:** `cargo clippy --all-targets -- -D warnings` passed with 0 warnings.
3. **Locked External Acceptance:**
   - All 28 external acceptance files match their pinned SHA-256 digests.
   - `acceptance_pass4_three_modes/locked_three_modes.py`: 6/6 PASS in 1.38s.
4. **Product & Linux Probes:**
   - `PYTHONPATH=tests python3 -m unittest tests/product_features.py`: 5/5 PASS in 2.81s.
   - `PYTHONPATH=tests python3 -m unittest tests/linux_features.py`: 15/15 PASS in 4.77s.
   - `tests/gate3_runtime.py`: 3/3 modes PASS (FULL supervised UID 1000, Standard TCP denied, Legacy TCP denied).
   - `tests/systemd_lifecycle.sh`: 7/7 user manager lifecycle steps PASS in 5.13s.
5. **Browser Pairing Timeout Investigation:**
   - Root cause identified: disposable `--user-data-dir` launches in headless Brave block virtual time waiting for CRX3 extension updates and D-Bus portal SecretService calls.
   - Resolution: `--incognito` bypasses network updates while maintaining isolated cookies and storage.
   - Result: `tests/onboarding_browser.py` completes in ~1.5s with `FIRST_RUN_BROWSER_PAIRING_PASS`.
6. **Leaked Descriptor Isolation:**
   - Bubblewrap Broad YOLO preflight (`check_inherited_fds`) rejects non-CLOEXEC file descriptors from parent environments. Added `pre_exec` syscall `sys_close_range(3, 1024, 0)` in test runners to guarantee descriptor cleanliness.
7. **Nightshift Demo Project:**
   - Implemented in `examples/nightshift_demo/demo.py` and `examples/nightshift_demo/README.md`.
   - Verified end-to-end execution: `system_info` and `service_status` diagnostics, `task_run` with `ephemeral_worktree: true` creating automatic branch checkpoint and cleaning up worktree, `task_run` with `request_id` returning `idempotent_replay: true`, `start_job` and `job_logs` streaming, and `cancel_job` cleanly terminating the child process tree.

### Upgrade and Rollback Protocol
- **To Upgrade (when authorized):**
  1. Stop service: `systemctl --user stop mcp-gateway.service`
  2. Backup binary: `cp ~/.local/bin/mcp-gateway ~/.local/bin/mcp-gateway.v0.2.0-alpha.bak`
  3. Install release: `install -Dm755 target/release/mcp-gateway ~/.local/bin/mcp-gateway` and `install -Dm755 target/release/veyl-monitor ~/.local/bin/veyl-monitor`
  4. Restart service: `systemctl --user restart mcp-gateway.service`
  5. Check status: `veyl service status`
- **To Rollback:**
  1. `cp ~/.local/bin/mcp-gateway.v0.2.0-alpha.bak ~/.local/bin/mcp-gateway`
  2. `systemctl --user restart mcp-gateway.service`
  3. State directory `~/.local/state/veyl/clients.json` retains backward-compatible version-3 policy.

Note: Installed production binary (`~/.local/bin/mcp-gateway`) and GitHub remote remain UNMODIFIED.

Base: published v0.2.0-alpha, commit 364e954701a950dbaced6dec3dc1678388016c5c.
Installed binaries matched release checksums. Independently reran the six
three-mode locked cases and three parity/Nightshift integration cases.
All passed. ChatGPT's existing connector still advertised the old 16-tool schema.

The working tree now implements native `init`, `setup`, `connect`, automatic
browser and monitor pairing, default config lookup, `service on`, `run`,
and `portable`. Fresh public setup discovers the signed-in Tailscale node,
creates separate credentials, selects explicitly requested YOLO, and
provisions its own collision-checked 443 Funnel route. Existing shared
routes are retained. The README describes both local and remote first-run flows.

A pre-existing v0.2.0-alpha regression treated private Tailscale user
headers as public Funnel requests. Restored strict Funnel marker
classification. The rebuilt candidate passed all 15 Linux integration
probes and all 5 product probes (process mwuqnr3a-dbz93p, exit 0).
The onboarding candidate previously passed 49 Rust tests and Clippy;
the final marker-only correction still requires a confirmed full Rust
regression receipt. Browser pairing CLI and private verifier generation
were exercised; the original headless browser probe timed out. Real
first-run public provisioning and service/foreground transitions still
need end-to-end independent acceptance. No locked suite was changed.

Do not promote or replace the installed release until the independent
acceptance and live ingress checks are complete. No host service, route,
or existing credential was changed by this checkpoint.


Base: `ca1167356d512a3fd62d30b1f782cc68752a07d6` on `milestone3/broad-yolo`.
The 28 pins matched. Session 50143 ran the correct hook build for audit
(13/13). Required baseline was 218/229 in the trusted namespace.
There were ten broad-mode failures and a systemd user-manager runtime
failure in service preparation case 07.

## A — Persistent state admission

Broad activation is a distinct stored `broad_yolo` approval and keeps
`mode=yolo` in CLI status. Legacy enable still selects scoped YOLO.
Activation verifies the entire private directory containing the config,
audit and job state. It rejects unsafe ownership, modes, links and
overlapping workspaces. Runtime file/job entry points remain gated
until the dedicated launcher is verified.

Targeted session 29735 passed 37/45, including Broad Gateway 01–05, 13
and 14 and all 14 migration cases. Broad Gateway 06–12 await the
runtime. Permanent Permissions 17 still uses separate sibling cfg,
audit and job directories. Their common ancestor also contains the
client workspaces, so admission correctly rejects the fixture. Its
negative control passes. Exact output is in `target/gate3d/admission/`
and full baseline output in `target/gate3d/baseline/`.

Next: build and verify whole-directory masking under the existing
Bubblewrap and supervisor boundaries.


Checkpoint A: `bafbe812e1dba31697efe11afc57b96c7f9efd28`.

## B — Verified sandbox filesystem preflight

Explicit activation now starts an inert process using the production
mount assembly and execution guard. Safe host developer mounts are
projected, HOME ancestors of protected paths are private, and final
directory masks and read-only mounts are verified after assembly.
The guard verifies a changed mount and PID namespace, an empty tmpfs
at each mask, capability drop, non-root UID and NoNewPrivileges.
The launcher refuses visible bind aliases and unexpected kernel
filesystem mounts.

Session 81155 passed 21/28. Broad activation and persistence case 14
passed through real Bubblewrap preflight, as did all migration
controls. Broad workload cases 06–12 remain gated until C connects
the supervisor. Logs: `target/gate3d/sandbox-verified/`.


Checkpoint B: `d4d67a970ddef964d240f64175fa6f1b412fa173`.

## C — Supervised broad networking

The signed receipt now binds the admitted broad mount policy. The
gateway checks state before publishing the job, and the runner checks
state again just before launching Bubblewrap. The broad child shares
host IP networking and retains the private mount, PID, user and IPC
namespaces. Seccomp still rejects kernel file handles, io_uring and
host Unix-domain socket creation. Existing scoped modes keep both
network namespace isolation and socket denial.

Session 67661 passed 36/36 across Broad Gateway, Modes, Durable Jobs
and Managed Jobs Cleanup. Real MCP jobs proved off-root file writes,
state and home masking, loopback networking, NoNewPrivileges and
descriptor isolation. Logs: `target/gate3d/execution/`. Direct broad
file operations remain gated for checkpoint D.


Checkpoint C: `4f7e6cddc1ed5d3e23980ade117d68876865bc86`.

## D — Protected objects and durable mode parity

Broad reads, writes and patches use the same protection plan as
jobs, with checks against pinned parent and resolved object identities.
The job's working directory is checked against the admitted descriptor.
Private namespace projection also protects ancestors of masked paths,
so moving an ancestor is confined to the job's namespace.

Session 20597 passed 49/49 targeted locked cases. Supplemental sessions
63223 and 28406 passed the real MCP and runtime probes: direct off-root
read/write/patch, restart persistence, denial of protected and read-only
objects, hardlink rejection before publishing a receipt, and cancellation.
Real jobs verified empty state tmpfs, mountpoint EBUSY, namespace-local
ancestor rename, persistent path write denial, TLS and UDP loopback,
NoNewPrivileges, zero effective capabilities, and rejection of filesystem
and abstract Unix sockets. An isolated bind-alias probe rejected the
aliased state before activation. See `target/gate3d/runtime-final.log`
and `bind-alias.log`. Next: full regression and release-gate evaluation.


Checkpoint D source: `1f59507d42c33a9a2859ab2d9c25d1873d2144d1`.

## E — Regression, security and release decision

Required acceptance ran 24 suites and 229 cases. All 28 SHA-256 pins
matched before and after. The default pinned run improved from 218/229
to 227/229. The service preparation suite passed all 10 cases after
providing a private XDG runtime directory inside the same network-disabled
verifier. With that result the final tally is **228/229**. The only
remaining scenario is Permanent Permissions 17. Its locked positive
fixture puts `cfg`, `audit`, and `jobs` alongside all client workspaces.
No directory can contain that fixture's required state while excluding
those workspaces. Broad Gateway 14 independently verifies persistence
across restart for a compliant layout. All 14 broad-gateway cases, all
five mode cases and all 13 hook-enabled audit cases passed. The exact
pins, counts and return codes are in `target/gate3d/acceptance.tsv`.

Rust formatting, Clippy with warnings denied, locked offline debug and
release builds, 36 Rust tests, Git whitespace, cargo-audit, 37 harness
tests and six harness hardening checks passed. Cargo manifests are
unchanged. The release binary has no audit hook string. A clean offline
clone at the source checkpoint produced an identical binary.

The runtime regressions used actual authenticated jobs and synthetic
state. Standard and legacy scoped YOLO stayed offline, broad jobs
reached controlled TCP, UDP and HTTPS endpoints, and FULL ran only a
harmless unprivileged command. Broad direct operations and persistence
continued to pass after restart. Existing audit anchor and detached
job recovery tests passed. Broad job `880c54b8f44eb7e2bc85c35ddb738831`
was canceled. Job `36f9981e921aecfb06af0a5c806ab8ff` verified a
namespace-local ancestor rename. Job `3ca34d474bc235fa0edce3435df0bc5e`
verified mountpoint EBUSY, empty state tmpfs, NoNewPrivileges, zero
effective capabilities, and filesystem and abstract socket denial.
See `target/gate3d/binary-smoke.log`.

Ten compiled mutation scenarios ran in disposable sources. Eight
standalone mutants were detected: removing the state mask, masking
only a file, skipping link counts, blocking broad networking, enabling
scoped networking, bypassing file-tool policy, making legacy activation
broad and executing after a mandatory sandbox failure. Dropping the
explicit NoNewPrivileges setting and guard survived because Bubblewrap
still sets it. Dropping mount verification with a correctly assembled
plan also survived. A paired, real runtime overmount fault demonstrated
that the guard changes the result: it refused to run with exit 2,
whereas the same job returned exit 0 and observed the synthetic state
when that guard was simultaneously disabled. See `mutations.log`
and `mutant-*.log` in `target/gate3d/`.

| Mode | Idle RSS KiB, 3c → 3d | Five-job RSS KiB | Median job admission ms |
| --- | ---: | ---: | ---: |
| Standard | 4300 → 4360 | 4540 → 4628 | 4.481 → 10.326 |
| Legacy scoped YOLO | 4228 → 4448 | 4368 → 4588 | 11.992 → 10.749 |
| FULL | 4308 → 4448 | 4448 → 4592 | 3.643 → 3.730 |
| Broad YOLO | — → 4452 | — → 4612 | — → 6.584 |

All idle samples were zero ticks per five seconds. See
`target/gate3d/performance-final.log` for the single-run measurements.

The verified local build is `target/release/mcp-gateway`, 3,047,232
bytes, SHA-256 `a9d3f06cea85c16d953bd35d3d70642e99d54d9212f4db909945fa6d4aee9eb7`.
The complete beta archive and extraction smoke are gated on 229/229.
No services, production configuration, credentials, or external
repositories were changed.

Tracked sessions: baseline 50143 and final suite 97296 exited 1.
Build 55742, harness 22627, resumed mutation sweep 79454, paired
fault 49554, runtime 28406, binary smoke 88600, and performance 5970
exited 0. Supplemental service environment verification is in
`target/gate3d/service-env.log`. Exact token usage was unavailable.

Next: AGY independently corrects Permanent Permissions 17 to keep
config, audit and jobs beneath a mode-0700 state root disjoint from
workspaces. Rerun all 24 required suites with the audit hook build
and private service runtime, then package the beta and hand the
commit to AGY and BridgeDev for double verification.

---

# Gate 3c status

## Verified baseline

- Development branch `milestone3/broad-yolo` was at
  `5eb25fb17b4948f92e4ef81c4d966b697280fc0e` at startup.
- Committed the carried Gate 3b evidence as
  `05e0948c433cfce118ffd311344944d914a9977f`. The new `gate3b-partial`
  tag points to that documentation checkpoint.
- The trusted harness selected 24 of 28 pinned suites. All 28 SHA-256
  pins matched before and after the baseline. The required selection ran
  225 cases, and the four future suites account for 58 cases. Logs:
  `target/gate3c/baseline.log` and `target/gate3c/baseline/`.
- The initial sandbox result was 214/225 (exit 1). The correct audit
  hook build passed 13/13. The service preparation suite was 8/10 in
  the verifier sandbox and 10/10 in the original user systemd environment.
  Together, the baseline was 216/225. The nine implementation reds
  were mode 04, permanent-permissions 17, and broad-gateway 02–08.

## Independent acceptance issues

`acceptance_pass3_broad_gateway/locked_broad_gateway.py` cases 01 and 02
invoke identical broad activation for the same configuration shape with
opposite expected exit codes. The same conflict exists in
`acceptance_pass3_permanent_permissions/locked_permanent_permissions.py`
cases 16 and 17. All three positive suites currently place credentials,
audit and jobs alongside their workspaces. They do not provide a single
dedicated gateway state root. Broad-gateway 04 and 08 submit an echo job,
and 10 connects the test harness itself to the peer. These cases cannot
independently prove the named kernel or network behavior.

AGY follow-up: use an intentionally invalid layout or synthetic alias
for each negative activation case. Use a distinct valid dedicated state
directory for positive activation. The job probes should verify real exit
receipts and observe both an allowed workspace operation and the requested
containment property. The gateway binary and locked tests remain independent.

The dashboard suite starts a single MCP listener and targets administrative
routes on it. Its listener discovery needs a separate admin endpoint before
it can verify the required transport boundary. The service/network suite
case 05 also expects a dashboard response on the MCP listener.

## Verified state-layout diagnostic

`mcp-gateway state check --state-root PATH --config PATH` is read-only.
It checks private ownership, mode, required-entry containment and recursively
detects hardlinks, symlinks and nested mount crossings without printing
state contents. It reports broad activation unavailable even on a valid
layout. The command runs against a quiescent state tree and is a preflight
inspection rather than a runtime mount attestation.

Reproduce the local check with
`python3 -I -B target/gate3c/state-probe.py target/debug/mcp-gateway`.
The valid layout, no mutation, hardlink, symlink, permissions, split
state, malformed configuration and redaction cases passed. Formatting,
Clippy and all 36 Rust tests passed. Files: `src/main.rs`,
`src/state_cli.rs`, `README.md`, and `STATUS.md`.

For a future operator-driven migration, stop admissions and wait for
detached work to finish. Keep the old config and audit state together as
a rollback copy. Prepare a new dedicated mode-0700 directory, preserve
existing audit segments, metadata, job receipts and keys, and update
the copied config's audit and job paths. Run `state check` on the proposed
copy before starting it. No host migration was performed.

The accepted Model A covers sandbox jobs, direct file tools and pre-existing
visible aliases. Model B covers independently compromised same-UID host
processes outside the sandbox. The latter remains outside the broad-mode
threat model. Broad activation is still denied pending runtime mount and
protected-object parity tests. The next task is to implement a constrained
host mount graph, validate protected inode uniqueness before admission and
prove both access and containment in a gateway-launched job.

The state layout diagnostic was committed in
`16811129324a77e4d9aa6e5cae9cb285aa48d7fe`.

## Verified service file lifecycle and Serve planning

`service uninstall --confirm` removes only a private, singly linked file
matching the gateway-generated unit for the supplied configuration and
listener. It accepts the old generated unit shape and refuses changed
units. `--confirm --dry-run` previews removal. Both operations preserve
gateway data. The user unit now includes `ProtectSystem=full`.
A missing unit reports its status without querying a user manager.
`serve plan` validates an MCP loopback target and can read an optional
Serve snapshot while omitting upstream URL values. It reports route
collisions. It does not call Tailscale or apply a plan.

A disposable HOME probe passed unit installation, verification,
modified-unit refusal, removal, absence, and data retention. It also
confirmed snapshot preservation, loopback validation and redaction.
Files: `src/service_cli.rs`, `src/serve_plan.rs`, `src/main.rs`,
`README.md` and `STATUS.md`. See `target/gate3c/service-probe.log`.

The locked service/network suite passed 11/12, exit 1. Case 05 still
expects a dashboard response on the MCP listener. Service preparation
passed 9/10 in the trusted sandbox and 10/10 with the user systemd
environment. The sandbox regression is the test that needs an XDG user
runtime directory. Durable jobs passed 9/9. Session 43114 exited 1.
No production service or Tailscale setting was changed.

Service file lifecycle and Serve planning were committed as
`802055659b1f6b0850c6625e14342651a3c671eb`. The read-only parity
study was committed as `4d3473b6535975259880c0fee50f67fa2db7d55f`.

## Verified instruction packages

The Linux gateway reads bounded, descriptor-confined Markdown packages
from an absolute operator-owned directory. Metadata is validated before
discovery and reading. Existing tool authorization and separate named
grants gate visibility. The local CLI uses the durable policy
transaction and audit ledger for enable and disable. Local calls
proved revocation and restoration on a live authenticated session.
Malformed and symlink-aliased packages were rejected even with a named
grant. The `skills_run` declaration does not expose a callable tool.

The locked skills suite passed 15/15 (exit 0). The same seven-suite
run had 76/77 because mode case 04 remains blocked. Session 15383
exited 1. The supplemental live-session probe and Clippy passed.
See `target/gate3c/skills.log`, `skills-probe.log`, and
`docs/SKILLS.md`. The administration listener remains independently
blocked by the dashboard contract. Upstream provider lifecycle and
the separate monitor remain pending.

## Private GitHub publication

No Git remote existed at startup. The GitHub connector returned 404 for
`kmanisk/rust-mcp-gateway`. HTTPS connectivity to the GitHub API worked.
The configured `gh` account is `kmanisk`, but its Secret Service collection
is locked. Independent attempts to retrieve or validate authorization
hung. No repository creation or push was attempted. Initial redacted
Gitleaks scan found no leaks across the 17 commits in the initial push
set. Re-scan final candidate refs before publishing. There is no project
license file in the inspected refs.

## Final checks and partial release

The final source checkpoint is
`46a1099237105cf1399f017a071095305e604992`. The 28 pinned suites ran
283 cases. The trusted sandbox returned 242/283 overall and 215/225
for the required selection. It exited 1. The nine broad implementation
failures match the starting baseline. Service preparation's
`systemd-analyze --user` case requires a user runtime directory absent
from the trusted sandbox. The unchanged service suite passed 10/10
with the original user-manager environment. Combining those
environments gives 243/283 overall and 216/225 required. Audit passed
13/13 with the dedicated hook build. The dashboard is 0/15, service
network 11/12, skills 15/15, and upstream MCP 1/16. The lone upstream
pass checks the synthetic fixture source and does not validate isolation.

`target/gate3c/acceptance.tsv` records names, paths, exact counts,
exit codes and all 28 matching hashes. Raw output is in
`target/gate3c/final-skills.log` and per-suite files under
`target/gate3c/final-skills/`. The baseline raw output is
`target/gate3c/baseline.log`.

Formatting, Clippy, locked offline debug and release builds, the 36
Rust tests, whitespace, 37 harness tests, six hardening checks,
and project-local cargo-audit passed. Cargo dependency trees matched.
The normal release excludes the audit hook. A clean local clone at
the source checkpoint produced a byte-identical release binary.
The local state probe killed a mutant accepting hardlinks and locked
skills case 05 killed a mutant dropping client-specific read grants.
Unimplemented broad, dashboard and upstream paths have no runtime
mutation result. See `build-final.log`, `harness.log`, and
`mutations.log` in `target/gate3c/`.

The extracted partial archive passed its checksum manifest, private
state checks, disposable service lifecycle, skill authorization and
authenticated MCP smoke tests. Managed Standard and legacy YOLO
denied controlled loopback TCP. Confirmed FULL ran a harmless
unprivileged command through the supervisor.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `dist/gate3d-partial/mcp-gateway` | 2,857,984 | `6836e3ba85895cac52952d5c3ee2a046c3d2b0d064f08a25ad73c1ef7cde6f97` |
| `dist/mcp-gateway-gate3d-linux-x86_64-partial.tar.gz` | 1,116,460 | `87a64a0896d77456eee2302b3e5ea3a4065bae9eee0ac7164e7ec3187895e551` |

The package includes the binary, checksum manifest, configuration and
systemd unit examples, skill format, scope, and rollback documentation.
All distribution files are Git-ignored. See
`target/gate3c/archive-smoke.log`.

Matched release measurements, gate3-partial → current:

| Mode | Idle RSS KiB | Five-job RSS KiB | Startup ms | Shutdown ms | Median job admission ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Standard | 4096 → 4300 | 4368 → 4568 | 1.457 → 1.548 | 1.426 → 1.410 | 9.288 → 9.022 |
| Legacy scoped YOLO | 4164 → 4316 | 4316 → 4464 | 1.393 → 1.375 | 1.284 → 1.215 | 9.871 → 9.725 |
| FULL | 4196 → 4296 | 4328 → 4436 | 1.417 → 1.421 | 1.279 → 1.016 | 3.298 → 3.204 |

All idle samples had zero CPU ticks over five seconds. Single-run
measurements are in `target/gate3c/performance.log`. Broad-mode,
dashboard and upstream overhead are unavailable.

Tracked sessions: 69949 baseline and 9049 final suite matrix (both
exit 1); 94755 build, 54889 harness, 21692 mutations, 34860 archive
smoke, and 25871 benchmark (all exit 0). Exact token usage was not
available.

## Continuation

1. Have AGY distinguish the negative and positive broad fixtures
   and pin their updated versions. Keep the positive state tree
   disjoint from the workspaces. Preserve all independently scoped
   tests. Then validate a pinned host mount graph that avoids nested
   bind aliases, hides the complete state directory, and denies
   protected object identities in direct file tools. Verify it
   through a real supervised networked job before enabling broad.
2. Have AGY discover the separate authenticated admin listener in
   dashboard and service tests, then implement paired admin
   sessions and the live dashboard under that transport.
3. Implement bounded, authorized upstream MCP transport and tool
   namespacing, then add the separate monitor if resources permit.
4. When the existing GitHub credential store is unlocked, verify
   authenticated `gh` identity and destination ownership and
   visibility. Confirm the repository is private before any push.
   The full redacted history scan and tracked filename review
   found no secrets or generated artifacts. The local primary
   branch remains `main`, independent from the development branch.

No service activation, live network changes, production BridgeDev
changes, deployment, publication, or push occurred.

---

# Gate 3b status

Branch `milestone3/broad-yolo` starts at
`093c4a514a7c73264213a04e3926ff3e7023ed74`, tagged locally as `gate3-partial`.
The `milestone3/modes-service` worktree and `gate2-scoped` tag remain available
for rollback.

## Preflight

The trusted runner matched all 24 pins before and after running the 22
required suites. It executed 195 cases. 181 passed and 14 failed in the
sandbox. Twelve failures were expected: modes 04, Suite A 03–05, and
Suite F 01–07 and 11. The two additional failures were service preparation
07 (no systemd user runtime directory) and 09 (no user manager bus). The
unchanged service suite passed 10/10, exit 0, in the same host user-manager
environment used in AGY's raw report. The combined baseline is 183/195 with
that independently recorded environment distinction. No service was
installed, activated or modified.

The detailed baseline log and pin comparisons are under
`target/gate3b/baseline/`. The primary command was
`PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$PWD" python3 worktrees/m3-broad-yolo/target/gate3b/run.py baseline`
from the lab root. The driver invokes the existing trusted verifier per
suite and records each exit code. Session 71383 exited 1 with the expected
red cases and the two environment-dependent failures. The read-only
service rerun used `python3 -I -B ../../acceptance_pass3_service/locked_service_preparation.py`
from the worktree.

### Suite D boundary review

All eight cases ran in the verifier namespace. None invokes the gateway,
activates Broad or scoped YOLO, tests gateway admission or mounts a protected
directory. Their 8/8 result characterizes the synthetic fixtures and
demonstrates some failure modes. It provides no positive kernel-masking
acceptance.

| Case | Actual assertion and coverage |
| --- | --- |
| 01 | A hardlink in another directory resolves to the protected inode and reveals its synthetic data. No mask is installed. |
| 02 | An ordinary atomic rename replaces content in an unmounted directory. No file mask or namespace transition is tested. |
| 03 | An ordinary parent lookup exposes a replacement directory. No active mountpoint is replaced. |
| 04 | A swapped symlink resolves to the protected directory. No gateway or sandbox denial is attempted. |
| 05 | CLOEXEC is set on a test descriptor. The child cannot read a descriptor already closed by the fixture, so live gateway FD inheritance is untested. |
| 06 | A standalone Python child returns a nonempty procfs FD listing. It does not check which descriptors are exposed. |
| 07 | A test-side link count predicate rejects a doubly linked file. No gateway admission or runtime inventory is exercised. |
| 08 | A same-UID actor creates an alias after an initial link-count check. No gateway startup or post-check enforcement is exercised. |

## Checkpoint 1 — FULL direct file tools

The existing authenticated tool dispatcher now resolves FULL file targets
against a pinned host parent directory. The existing read, atomic
replacement, hash-guarded patch, staging and audit code is reused. A FULL
overwrite requires kernel write access to the original inode as well as
the parent directory. FULL supports absolute host paths with the existing
regular-file safety constraints. Symlinks, unsafe path components and
incompatible metadata remain rejected. Only the FULL branch can use a
host parent, and it rejects root execution.

Host-parent proof is optional in the ledger format, so older records remain
valid. Recovery uses the proven identity and the existing parent lock even
if the operator revoked the client since the write. FULL is intentionally
same-UID authority and can access state readable by the gateway owner.

Files changed: `src/http/mod.rs`, `src/security/audit.rs`,
`src/tools/filesystem.rs`, `src/tools/mutation.rs`, `src/tools/write.rs`,
`STATUS.md`. Checkpoint commit message:
`fix(files): honor confirmed full mode in direct file tools`.

Session 96084 exited 0. Suite A passed 8/8. File mutations, parent symlinks,
audit chain, scoped YOLO and migration passed 49/49. Logs and pins are
under `target/gate3b/full/`. The supplemental authenticated probe passed
invalid token, missing grant, symlink denial, live revocation, non-root
identity and FULL audit intent/outcome. Reproduce it with
`python3 -B target/gate3b/full-probe.py target/debug/mcp-gateway`.

Checkpoint 1 commit: `590fba650e6aa32660e01d28b0b010821e84975a`.

## Checkpoint 2 — Protected-path policy administration

The local CLI implements list, add, remove and validate, with Suite F's
`--mandatory`, `--optional` and `--readonly` selectors. Config, its
companions, the audit directory and job state are mandatory. The CLI
lists built-in default templates and manages custom entries. Optional
masks accept directories. Read-only rules accept directories or
singly-linked regular files. Descriptor-based validation rejects
symlink components and leaf mount crossings. Saved device and inode
identity detect replaced entries during follow-up validation. These
rules are staged for broad YOLO and have no effect on established
Standard, legacy YOLO or FULL authority.

Rules live in a versioned section of the private policy document. A
policy lock, durable transaction marker and hashed-path audit records
guard edits. Recovery requires repeating the exact local command.
File-only configurations can now reserve a private job-state path.
A directory path alone does not configure job profiles or grant jobs.
Older binaries reject the new rule field. A supported rollback must
restore the matching configuration or remove custom rules first.

Files changed: `src/main.rs`, `src/protected_cli.rs`,
`src/protected_paths.rs`, `src/http/admission.rs`, `src/http/operator.rs`,
`src/http/scope.rs`, `src/jobs/config.rs`, `src/security/audit.rs`,
`STATUS.md`. Checkpoint commit message:
`feat(cli): add durable protected-path management`.

Session 64288 exited 1 on the fixture's file-only state declaration.
The implementation now reserves that path while requiring actual
profiles for every job grant. Session 79112 exited 0 with 70/70,
including Suite F 15/15. Clippy passed. Logs and pin comparisons are
in `target/gate3b/protected-v2/`. Two supplemental local checks verified
audit intent/outcome, mandatory-path rejection, alias rejection, stale
identity, exact command recovery and unchanged policy on audit failure. The
Suite F remote check is a no-op and its audit assertion is tautological.
The local probes do not constitute independent acceptance.

Next: record the verified same-UID architecture blocker and finish
regressions of the independently shippable checkpoints.


Checkpoint 2 commit and current implementation HEAD:
`5eb25fb17b4948f92e4ef81c4d966b697280fc0e`.

## Checkpoint 3 — Broad YOLO remains fail-closed

The disposable directory-mask probe used a 0700 synthetic state directory,
a separate mount namespace, a host network namespace, Bubblewrap
`--new-session --cap-drop ALL --die-with-parent`, zero effective
capabilities and NoNewPrivs 1. Direct accesses and symlink aliases
returned ENOENT. Renaming the mounted directory returned EBUSY.
A same-UID process outside the sandbox then created a hardlink in an
exposed directory after the startup check. The sandbox read the original
protected inode through the alias. After an atomic host-side replacement,
a second alias exposed the new contents. The direct path stayed masked.
Reproduce using `/usr/bin/python3 -I -B target/gate3b/mask-probe.py`.
Evidence is in `target/gate3b/architecture/directory-mask.log`.

A preflight link count check cannot close this race. A 0700 directory
sharing the execution UID cannot exclude that UID under normal DAC.
Existing subordinate UID ranges are delegated to the same operator and
do not by themselves provide independent control-plane ownership from
host code running as that operator. FULL intentionally exposes same-UID
state. Broad activation, state migration, the `state check` command,
Git-hook protections, runtime mount enforcement for the new rules and
a gateway-launched broad socket probe remain pending. There was no
broad-mode fallback. No checkpoint 3 source changes were committed.

Next engineering task is to agree and verify a control-plane storage
boundary independently owned from the broad job UID. The operator
path and job launcher must authenticate the boundary. Protected links,
replace/rename, mounts, inherited descriptors and daemon-mediated
access need positive and negative runtime tests. Isolation of
localhost applications and abstract Unix sockets needs a separate
network policy if required. Host networking would keep both reachable
subject to application authentication and local policy.

AGY review request: add a positive-control fixture that proves the
gateway launched a genuinely broad job with off-root access and
controlled networking, then exercises protected directories, pre- and
post-admission aliases, atomic replacement, mount aliases, and direct
file-tool protections. Keep Suite D's synthetic evidence distinct.
Suite F 10 and 12 require genuine remote-denial and audit assertions
before they can independently establish those guarantees.

## Final verification of completed checkpoints

All 24 pins match before and after. The 22 selected suites contain
195 cases. Trusted sandbox: 192 passed, 3 failed, exit 1. Mode 04
stops at the explicit broad activation denial. Service Preparation 07
and 09 require the user systemd runtime and bus. They pass in AGY's
original environment, where the unchanged suite passed 10/10, exit 0.
The combined result is 194/195. Dashboard and service/network
integration are hash-checked only.

Suite A 8/8, Suite F 15/15, inherited Milestone 2 78/78, audit chain
13/13, scoped YOLO 11/11, migration 14/14, jobs cleanup 8/8, Suite D
8/8 synthetic, persistence 8/8, audit anchors 17/17. See
`target/gate3b/final/acceptance.tsv` for every suite and exact digest,
`acceptance.log` for process IDs and per-suite exits, and
`pins-before.tsv` and `pins-after.tsv` for the raw pin verification.

Formatting, Clippy with denied warnings, offline debug and release
builds, 36 Rust tests, Git whitespace, clean-clone release, 37 harness
tests, six hardening checks and project-local cargo-audit all exited 0.
The dependency trees matched and there were no dependency changes.
The normal release string scan returned no hook match, grep exit 1.
The supplementary crash probe used the separate audit hook binary
until SIGKILL at the ready marker. The release then recovered the
unpublished off-root FULL stage after revocation and verified its
cleanup events and audit chain. The release CLI probe verified reset,
FULL confirmation, broad rejection, rule persistence, bind-alias
denial, append-compatible anchors and a disposable systemd unit.
Whole-ledger rewriting remains possible for the audit owner or FULL.
Retain audit anchors beyond that UID's control to detect rewriting.

Four disposable mutations compiled and were detected. Suite A 03–05
detected FULL remaining scoped. Suite F 08 detected a false success
for mandatory removal. Migration 03 and 04 detected legacy enable
redirected to FULL, an expansion surrogate because broad is absent.
Modes 04 caught networking enabled in the shared offline launcher via
its legacy negative control. Modes 02 did not catch the latter under
the trusted runner's offline network namespace. The separate real
Standard job probe detected it with a controlled TCP peer. Broad
masking, NNP, networking, hardlink and direct file-policy mutations
could not reach an unimplemented mode. See `mutations.log` and
`mutant-*.log` under `target/gate3b/final/`.

Matched release measurements, baseline → current, with five confirmed
running synthetic jobs and one idle sample per mode:

| Mode | Idle RSS KiB | Five-job gateway RSS KiB | Startup ms | Shutdown ms | Median admission ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Standard | 4160 → 4204 | 4436 → 4476 | 1.109 → 1.217 | 0.933 → 1.251 | 9.142 → 3.424 |
| Legacy | 4184 → 4224 | 4328 → 4372 | 1.385 → 1.100 | 1.174 → 0.921 | 9.234 → 9.081 |
| FULL | 4204 → 4112 | 4336 → 4248 | 1.339 → 1.330 | 1.207 → 1.001 | 3.331 → 3.558 |

Idle CPU was zero ticks per five seconds throughout. Broad YOLO
latency is unavailable. The single-run differences do not establish
a performance improvement.

The runnable, partial Linux build is `target/release/mcp-gateway`
(2,746,240 bytes), SHA-256
`5451bdc6fcbe73de49b3ae6d6350695fa3874f928df63e6c9ad5a1d0bda35809`.
A clean local clone at the same HEAD produced a byte-identical binary.
The Gate 3b beta archive was gated on zero mandatory failures.
No installation, activation, deployment, merge or push occurred.

Tracked execution sessions, all finished: 71383 baseline (exit 1),
96084 FULL suites (0), 64288 first protected-path run (1), 79112 fixed
protected-path run (0), 97288 Rust verification followed by the
trusted acceptance matrix (combined exit 1), 11403 harness tests (0),
17326 hardening (0), 98923 clean clone (0), 68659 mutations (0), and
24405 performance (0). Exact Codex usage was unavailable. Only this
final STATUS update is pending in the worktree. Production changes are
committed through checkpoint 2.

---

# Gate 3 status

**Blocked at Checkpoint 1, acceptance compatibility.**
Branch `milestone3/modes-service` starts at Gate 2 commit
`7a666d3c42c17fc4a8e0506005b3ec9ac258c15c`, also tagged locally as
`gate2-scoped`. This is the last green implementation checkpoint.

## Preflight evidence

Ran `agent-context system`, reviewed the project instructions, Gate 2
handoff, current implementation, Git refs and worktrees, and the locked
assertions. The modes suite directory contains the suite file and has no
README. No separate execution-allowance readout was available.

The trusted `harness.acceptance.run_acceptance` built the exact Gate 2
source archive offline and ran the current pinned suites in an isolated
verifier. Only the audit suite used the separate `test-hooks` binary.

| Suite group | Passed | Failed | Exit |
| --- | ---: | ---: | ---: |
| Milestone 2 inherited, including jobs 9/9 and output caps 1/1 | 78 | 0 | 0 |
| Gate 1 audit chain | 13 | 0 | 0 |
| Gate 2 YOLO and CLI, including SEC-04 | 11 | 0 | 0 |
| Gate 3 execution modes | 2 | 3 | 1 |

The inherited suites ran as one group and exited zero. The baseline
total is 104/107. Mode cases 02 and 03 passed. Case 01 retained
`mode=disabled`, case 04 returned exit 101 for the job, and case 05
could not report `mode=full`. These results match the expected red/green
split. They do not resolve the fixture contract conflicts below.

All 16 pinned files matched before and after. Dashboard and service/network
were hash-checked only. Full pins, timings and exits are under
`/home/onyx/Projects/rust-mcp-gateway-lab/gate3-preflight-oSpfqO/` in
`verification.log`, `gate2-102.log`, and `gate3-modes.log`.
Execution session `85273` completed. The inherited and mode verifier
invocations returned 0 and 1 respectively.

## Acceptance compatibility

Paths below are relative to the acceptance root.

| Assertion | Classification | Proposed independent AGY action |
| --- | --- | --- |
| Authentication, grants, audit, job ownership and cleanup, output caps, and receipt recovery in the inherited suites | Still valid | Retain assertions. Keep cleanup checks tied to a live descendant with verified identity before cancellation and timeout. |
| `acceptance_pass3_yolo/locked_yolo_service.py` cases 03–06, 10 and 11 use the legacy enable command, scoped filesystem fixtures, runtime YOLO audit flags and a distinct mount namespace | Legacy scoped YOLO where the established scope or activation command is assumed. Audit and protected-state checks remain valid for sandboxed policies. | Preserve legacy behavior and add separate fixtures for explicit broad activation. The legacy suite makes no universal offline assertion about future modes. |
| `acceptance_m2_http/locked_http_acceptance.py` scoped path denials and `acceptance_pass3_modes/locked_mode_suites.py` case 02 | Valid for Standard | Retain the root and offline assertions. |
| `acceptance_pass2_jobs/locked_durable_jobs.py:35–60,242–253,319–327`. The unversioned Standard fixture launches a script outside its declared root and requires a PID file there, then uses that PID in the verifier's own process namespace. | Contradicts mandatory sandboxed, workspace-confined Standard. | Put the script and marker in the granted workspace and observe the live descendant from the verifier across namespaces using a unique test marker and process start identity. Retain both cancellation and timeout proofs. |
| `acceptance_pass3_modes/locked_mode_suites.py:218–229`. Case 01 tries a local Standard command and expects an enabled Standard client. | Still valid as an outcome. Command spelling needs independent review. | Exercise the specified `yolo reset` entry point and verify that revoked elevated or full authority cannot return. |
| `acceptance_pass3_modes/locked_mode_suites.py:332–357`. Case 03 uses legacy enable on a version-1 fixture and only asserts that protected files stay hidden. | Unclear for broad YOLO. Its green result demonstrates the existing scoped sandbox. | Explicitly opt in to broad YOLO, confirm the effective profile, and add an approved off-root positive control alongside the protected-path negative controls. |
| `acceptance_pass3_modes/locked_mode_suites.py:82,363–406`. Case 04 calls legacy enable on a version-1 fixture and requires an IPv4 UDP connect to a public address to return 0. The verifier creates an offline network namespace. | Contradicts legacy offline activation and lacks a controlled network endpoint. | Verify legacy denial first. Exercise `yolo set --mode yolo` explicitly and use a disposable loopback peer inside the verifier's network namespace. |
| `acceptance_pass3_modes/locked_mode_suites.py:435,448–457,468–469`. Case 05 writes `"mode":"full"` directly, then demands status and unsandboxed job success without an operator transition. | Contradicts mandatory `--confirm-full` and durable audit approval. | Require direct configuration and unconfirmed activation to fail. Enable FULL via the confirmed audited CLI and verify genuine unsandboxed execution only against synthetic files in a disposable environment. |

## Worktree and resumption

Created the requested branch, rollback tag, and this worktree. Added the
release-directory ignore rule. The pending worktree changes are
`.gitignore` and `STATUS.md`. No Rust source, Cargo manifests, locked
tests, runner, or harness changed. No checkpoint commit was made.

Next actionable task is an independent AGY compatibility review and
re-pinned acceptance fixtures. Once available, rerun the preflight before
starting migration and SEC-01. For an exact rerun, create a disposable Git
archive of `gate2-scoped`, import `harness.acceptance` from the lab, and call
`run_acceptance(snapshot, None, "true", suites, 100)` with the inherited
plus audit and YOLO suites as one group and the modes suite as a separate
group. Use `verify_locked_tests` against all registered pins before and
after. The historical manifests and logs identify the exact files.

Checkpoints 2–8 remain pending. Audit-head export, service generation,
release artifacts, new mutation checks, and Gate 3 measurements have
not been produced. Any additional security coverage needs independent
acceptance before a final Gate 3 claim. Existing same-UID whole-ledger
rewrite risk remains. No service installation, deployment, push, or
host configuration change occurred.

## Checkpoint 2 resumed, verified locally

The earlier stop decision above records the original preflight. Work
resumed on the same branch. `Mode::ScopedYolo` makes the legacy policy
explicit internally and retains the exact version-1 JSON and audit wire
label. Local reset and explicit Standard selection now recover Disabled
to Standard. They use the existing atomic policy and audit transaction.
Legacy enable still activates only the old scoped policy. The resume
handoff is in `AGY_GATE3_TEST_HANDOFF.md`.

Four local integration checks passed, covering credentials and grants,
the version-1 scoped approval and replay denial, pending-state recovery,
and malformed state. Clippy passed. The existing YOLO suite passed
11/11. The modes suite passed 3/5, including SEC-01. Cases 04 and 05
retain the independently disputed expectations. Sessions 25553, 51061
and 11058 completed. Logs are under `target/gate3/` and
`/tmp/mcp-gate3-checkpoint2-cargo.log`.

Next task is explicit confirmed mode approval and supervised FULL
execution. Broader YOLO remains unavailable until its required isolation
can be verified. Audit anchors and service preparation are separate
implementation checkpoints.

## Explicit FULL approval and supervised execution

Gate 3 stores confirmed FULL in policy schema 2. A mode-specific chain
approval is required at startup and refresh. Existing Gate 2 version-1
scoped YOLO approvals are recognized without rewriting configurations.
Missing confirmation, old schema, forged mode/approval combinations,
Disabled-to-FULL activation, and replay after reset are rejected. The
legacy enable command never selects FULL or broad networked YOLO.

FULL job admission uses the normal grants, audit, signing and supervisor.
It selects the existing host execution branch with inherited
NoNewPrivileges, scrubbed environment, owned process supervision and the
gateway UID. Direct file tools remain scoped. FULL jobs carry the host
UID's file and network permissions and may access or alter same-UID
control-plane state, including audit history. Keep FULL disabled for
clients that lack local-operator trust. Gate 2 refuses schema 2 during
rollback. Retain the older file separately and never use stale approvals
to recover an active policy.

Local tests passed 6/6 and Clippy passed. The synthetic FULL probe ran
`id -u` through authenticated MCP and returned UID 1000, a signed
unconfined receipt, and FULL runtime audit intent and outcome. It used
a throwaway HOME for the controller and ran only the harmless id command.
The pinned legacy YOLO suite passed 11/11. The pinned modes suite passed
3/5, with only the disputed cases 04 and 05 failing. Execution sessions
11724 and 68027 completed. Broad YOLO remains fail-closed.

## Audit anchors locally verified

`audit export-head --out PATH` and `audit verify --anchor FILE` are
implemented and locally tested. The first export assigns a private,
persistent random ledger ID. The verified export is published atomically
without replacement. Verification authenticates the requested prefix
against the whole verified chain, across appends and segment rotation.
Local tests cover wrong ledger, hash, sequence, format, archived tampering,
and existing output. The audit-chain suite passed 13/13 and Clippy passed.
Session 78620 completed. Local evidence is awaiting independent acceptance.
The retained anchor must be outside FULL's write authority for independent
whole-log rewrite detection. Next task is Linux service preparation.

## Linux service preparation locally verified

Unit generation and dry-run passed local checks, including escaped
systemd values, fixed loopback binding, and `systemd-analyze --user verify`
in a temporary directory. Dry-run wrote no unit. Confirmed installation
is file-only, atomic and non-replacing. It leaves activation to the
operator. This run did not execute installation or activation.

Unix SIGTERM and SIGINT stop accepting connections and drain in-flight
HTTP work within a bound. Detached jobs retain their runner leases.
The unit uses `KillMode=process` to preserve that behavior, and sets
restart, memory and task limits. The existing Tokio dependency enables
its signal feature, which adds locked signal-hook-registry 1.4.8
(MIT OR Apache-2.0). Local checks passed 25 unit and 11 integration
tests, Clippy, the supervised FULL probe and unit validation.
Sessions 13057 and 58092 completed. Service work awaits independent
acceptance.

## Partial release verification

The final Rust implementation checkpoint is `2ddd40c`, after scoped
compatibility and SEC-01 (`42315e6`), confirmed FULL (`cb17b8c`), and
audit anchors (`633f915`). `GATE3_BETA.md` gives mode semantics, operator
commands, service planning and rollback instructions.

All original 102 cases pass. The Gate 3 mode suite remains 3/5 with only
the disputed networking and raw FULL cases. The inherited jobs suite
passed 9/9 on its original unversioned compatibility profile. All 16
locked pins matched. The hardening script passed 6/6, and the harness
regression run passed 36/37. Its sole failure expects four Pass 3
registrations but the trusted manifest now contains five. The handoff
records this separate review item. No independent files were edited.

Formatting, Clippy, locked debug and release builds, all 36 Rust tests,
and RustSec audit of 50 crates passed. The release excluded both audit
crash-hook controls. Controlled loopback was denied in Standard and
scoped YOLO. FULL ran supervised as the gateway UID. Seven disposable
mutants compiled and were detected by local assertions. These covered
confirmation, reset, audit anchors, FULL confinement and audit mode, and
network isolation for Standard and scoped YOLO. These local oracles
await independent review.

Broad YOLO activation stays fail-closed. A synthetic writable-mount probe
demonstrated that masking a single path leaves an existing hardlink
visible and can lose the mask after atomic replacement. Mandatory
control-plane protection, persistence mounts, optional protection CLI,
direct file-tool parity, and broad socket probes are unfinished.
Next smallest implementation task is a protected-directory mount design
and local alias/replacement tests that prove the boundary before any
networked host-write profile is admitted.

Matched single-run release measurements, without the user systemd
manager, use the same disposable fixture. Idle samples measured zero CPU
ticks over five seconds for every tested policy.

| Policy | Gate 2 RSS KiB | Partial Gate 3 RSS KiB | Gate 2 admission ms | Partial Gate 3 admission ms |
| --- | ---: | ---: | ---: | ---: |
| Managed Standard | 3944 | 4068 | 10.282 | 10.457 |
| Legacy scoped YOLO | 4088 | 4168 | 11.038 | 12.502 |
| Confirmed FULL | — | 4068 | — | 3.139 |

Partial Gate 3 startup/shutdown samples were 2.272/0.882 ms for Standard,
2.479/1.089 ms for scoped YOLO and 3.272/0.412 ms for FULL. Gate 2
returned signal termination under the same shutdown probe. Five-job RSS
was not sampled. Broad YOLO was unavailable for measurement.

Receipts and reproducible local probes are in `target/gate3/`. Sessions
22086, 54244, 79044, 17318 and 33805 completed. Only source, tests and
documentation belong in the commits. Release artifacts belong in ignored
`dist/`. No persistent service or host changes were made.

## Packaged partial release

A clean local clone of `afa56e9c0c0d3b4b746b59ce004b1137884b1f9a`
built offline in debug and release. The archive uses that release
binary. The extraction smoke passed checksums, help and version, a
disposable generated systemd unit, authenticated managed Standard and
scoped YOLO network-denial probes, and supervised FULL running as UID
1000. All gateway probes exited zero after SIGTERM. A separate extracted
CLI smoke confirmed Disabled reset, FULL confirmation enforcement,
anchor export, verification after a later append, and a side-effect-free
service dry-run. The example configuration uses placeholders and is
deliberately disabled with an expired credential until locally edited.

- Binary `dist/gate3-beta/mcp-gateway` SHA-256
  `189df235d6d6a7eb3c1b5924641bed9bc05decc6532ae062c6cdb38461d8227f`.
- Archive `dist/mcp-gateway-gate3-linux-x86_64.tar.gz` SHA-256
  `077a2dc0b5ec93aabb815f3303b2a589ab6917b1ecc0a2508ed0231ff96597e0`.
- Release session 51379 completed with exit 0. See
  `target/gate3/release.log` and `target/gate3/release-cli.log`.
- Final independent pin check matched all 16 files. Packaging created
  only ignored artifacts. This receipt is documentation-only.

## Local dashboard, skills and upstream MCP

The execution-mode baseline is `9d792001d82959ae33ef216358507fb20b473d56`.
AGY independently accepted its 229 required cases. The separately preserved
Linux x86_64 beta in `dist/gate3d-beta/` is built from that baseline.
The complete archive is `dist/mcp-gateway-gate3d-linux-x86_64.tar.gz`
(1,171,899 bytes), SHA-256
`c7e0a7052a43187b2af20193e925d8fef936e8ddde62785ad6914e1f0ae80feb`.
The packaged executable SHA-256 is
`a9d3f06cea85c16d953bd35d3d70642e99d54d9212f4db909945fa6d4aee9eb7`.
Extraction, the included checksum manifest and four runtime smoke probes
passed. The product candidate uses the regular build output and has no
release archive.

The candidate enables a separate loopback admin listener, authenticated
browser sessions, job views and cancellation, audited skill import and
grants, and upstream registration, discovery and forwarding. Stdio
upstreams use a fresh Bubblewrap sandbox. Streamable HTTP supports JSON
and SSE. TLS verifies the registered hostname and supports a dedicated
owner-only credential and trust bundle. See the three operator guides
in `docs/` for configuration and rollback.

Verification on the local candidate:

| Check | Result |
| --- | --- |
| Gate 3d inherited | 229/229 |
| Dashboard with isolated Brave | 15/15 |
| Skills | 15/15 |
| External MCP | 16/16 |
| Service and networking | 12/12 |
| Total registered | 287/287 across 28 suites |
| Additional product probes | 5/5 |
| Rust tests | 36 passed |
| Harness regression and hardening | 37/37 and 6/6 |

All 28 pins match before and after. The browser suite was run with only
the installed Brave runtime and a synthetic launcher added read-only to
the offline verifier environment. The unaugmented runner cannot find
Brave. The audit suite used the separate hook-enabled build. Normal
release hook exclusion, formatter, Clippy, offline builds, whitespace
checks and project-local cargo-audit passed. An offline release built from a fresh clone. A separate readable-browser
probe confirmed the real cookie attributes, protected content and desktop
and mobile layout. A paired session listed, inspected and canceled a real
durable job and received a denial for the wrong job owner. Three disposable source mutations were detected:
reused pairing token, skipped CSRF validation and skipped per-tool grants.

The actual Codex app-server negotiated with Veyl, discovered a namespaced
tool and forwarded a call through the disposable provider. Antigravity
registered Veyl and reached authenticated discovery in an isolated
profile. Its model session asked for account authentication, so a
Gemini-driven tool call remains unverified.

Local verification is separate from independent acceptance of the new
management, HTTPS and credential paths. AGY's expanded security acceptance
and BridgeDev's package review are pending. GitHub metadata inspection
as the authenticated owner could not resolve `kmanisk/veyl`. Publication
is pending independent review. The older execution-mode beta and its
checksums stay separate from the product candidate.

Verification entry points and saved logs:

- `cargo fmt --all --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`,
  `cargo test --offline --locked`, `cargo build --release --offline --locked` and
  `python3 -B tests/product_features.py`.
- `target/gate3d/product-delivery.log`, `target/gate3d/product-delivery/pins-before.tsv`
  and `target/gate3d/product-delivery/pins-after.tsv` contain full suite receipts.
- `target/gate3d/product-delivery-toolchain.log`, `product-cargo-audit.log`,
  `product-cargo-tree.diff`, `product-browser-probe.log`,
  `product-codex-client.log`, `product-agy-client.log` and
  `product-mutations.log` are local evidence under `target/gate3d/`.

Next independent task: review the exact source commit and separately
validate the preserved Gate 3d archive. Exercise authenticated Gemini
forwarding in an approved account before approving a full product release.

## Linux release candidate

This checkpoint extends the independently accepted Gate 3e product
commit `a9317036a359367ed602be1c241ef64888d37659`. The AGY acceptance
section in `HANDOFF.md` is preserved verbatim. The reported Gate 3e
archive was absent from the checked locations. The matching accepted
gateway executable was preserved at
`dist/gate3e-checkpoint/mcp-gateway` with SHA-256
`f117ac52c234203cff569895a7ab6f16d9492fcd80c778b1fda27e747045fe71`.
The independent Gate 3d rollback archive was also preserved.

This candidate adds conditional private Serve management, user-service
lifecycle and diagnostics, the authenticated on-demand monitor, and
scoped search, Git, system and service inspection. It retains the four
execution modes, dashboard, skills and upstream MCP. The resource and
authorization boundaries are documented in `docs/PARITY.md`,
`docs/LINUX.md` and `docs/TAILSCALE.md`.

| Verification | Result |
| --- | --- |
| Locked acceptance | 287/287 across 28 suites, all pins unchanged |
| Rust tests | 37 passed |
| Product probes | 5 passed |
| New Linux integration probes | 7 passed |
| Harness regression and hardening | 37/37 and 6/6 |
| Systemd private user manager | Install, enable, start, restart, stop, disable and uninstall. The process ID changed and the original job could still be canceled. |
| Serve workflow | Disposable LocalAPI lifecycle, conditional update race, rollback, and authenticated HTTPS reverse proxy |
| Live Tailscale | Read-only planning and validation on the existing node. Serve snapshots matched byte-for-byte. |
| Codex | Actual authenticated discovery and a forwarded tool call |
| Antigravity | Actual authenticated discovery. A model session requires independent Google sign-in. |

Offline debug and release builds, formatter, Clippy, whitespace checks,
and cargo-audit passed. The release excludes audit test hooks.
No dependency was added for the terminal monitor. On this workstation
the candidate used 4,952 KiB RSS idle versus 4,764 KiB for Gate 3e.
The interactive monitor used 3,228 KiB. Each recorded zero CPU ticks
over a two-second idle window. In this sample the median 24-request
authenticated dashboard status latency was 1.89 ms versus 0.67 ms.
These are local samples under current workstation load.

Evidence is under `target/linux-final/`. The consolidated result is
`acceptance.log`; per-suite outputs and before/after pins are under
`target/gate3d/linux-final/`. Additional receipts are
`systemd-lifecycle.log`, `tailnet-live-readonly.log`, `harness.log`,
`toolchain-and-product.log`, `performance.log`, and `agy-client.log`.
The disposable unit runner can be repeated with
`bash tests/systemd_lifecycle.sh target/release/mcp-gateway`.

The new archive is `dist/veyl-linux-x86_64.tar.gz` with an adjacent
`.sha256` file. Its internal `RELEASE.md` identifies the exact source
commit. The release build and extraction receipt is recorded under
`target/linux-final/package.log`. Compiled files, credentials and logs
are outside Git tracking.

Next, AGY independently exercises the exact Linux commit. BridgeDev
then checks the same commit and archive. Live Serve activation and
production service activation require separate approval. GitHub
authenticated the account as `kmanisk`, and the destination repository
lookup did not resolve. Creation and private publication remain gated on
both independent approvals.

## Veyl v0.1.1-beta production candidate

Base `fa13ec6e43e88a1eb56e0aa0b2166c1d4890e13b`, the published
`v0.1.0-beta`. The existing production service uses the private MCP
and dashboard routes on 8443 and 9443. Only BridgeDev on 443 is public
at preflight.

- Broad YOLO handles desktop symlinks as leaf objects and permits
  sockets inside masked desktop directories. Descriptor-based inventory
  still rejects state symlinks, executable state files, nested mounts and
  accessible hardlink or bind aliases. The operator moves executable
  header helpers outside the private state as part of deployment.
- Opt-in public MCP uses a separate verifier, dedicated Broad YOLO
  identity, per-request credential revalidation, bounded admission
  and private audit events. Private sessions remain separate. The
  dashboard still rejects Funnel.
- `veyl serve funnel-plan`, `funnel-apply` and `funnel-rollback` manage
  the public flag on the existing owned MCP port using conditional
  Tailscale LocalAPI updates. The private route pair is preserved.

The consolidated verifier passed 287/287 cases with all 28 pins
unchanged. Cargo formatting, Clippy, 37 Rust tests, the release build,
5 product probes, 11 Linux probes and a disposable systemd lifecycle
passed. The actual-HOME candidate probe used separate disposable state,
verified direct reads and writes, a supervised TCP connection, and
protected state denial. Job `9a2194f0cd91ea7bbcf59c8fed778e72` exited 0.
Logs are under `target/v0.1.1-beta/`. Locked suite details and hashes
before and after are under `target/gate3d/v0.1.1-beta-funnel/`.

Run the independent review before promotion. After both approvals,
back up the original binaries and both configurations, move the Codex
helper to `~/.codex/veyl-helpers/`, apply the dedicated Funnel verifier,
restart only Veyl and test the public route from outside the tailnet.
The [ChatGPT guide](docs/CHATGPT.md) covers connector setup and revocation.

## Veyl v0.1.2-beta public MCP CORS candidate

Base `13351c676c7ce91a2f8f1085d69dbaa5191531e5`. Brave reproduced
the cross-origin failure against the existing production Funnel.
The candidate adds exact ChatGPT Origins and bounded, bodyless POST
preflight on the configured public MCP route. OPTIONS shares the public
rate limit and never authenticates or creates a session. Actual requests
retain credential and session checks. Private listeners retain their
existing policies.

The consolidated verifier passed 287 cases with all 28 pins unchanged.
The 37 Rust tests, 5 product probes, 12 Linux probes, Clippy and the
release build passed. See `target/v0.1.2-beta/` and
`target/gate3d/v0.1.2-beta/` for test evidence. Use the public HTTPS
browser probe after the independent review and rollout. ChatGPT account
discovery requires a separate observation. Current documentation does
not establish a browser-only connector transport or a restriction on
port 8443.

## Veyl v0.1.3-beta native shared Funnel

The state-layout failure came from the adapter-era Serve backup with an
unsafe directory mode inside the private state tree. The operator
relocated it to a protected rollback directory. The production public
client then read an absolute project path outside its workspace. Its
attempt to read the policy file remained denied.

The `tailscale_serve.shared_funnel` option adds an owned `/veyl/`
handler to an existing public HTTPS authority on 443. Existing private
Serve ports and the public root handler are preserved. The CLI validates
the path namespace, uses conditional LocalAPI requests, and can adopt or
restore the exact temporary adapter. Retiring the dedicated public flag
is an explicit operation after verification.

The dashboard shows redacted configuration, route status, and Broad
YOLO protection rules and state-layout validation. Late job-log
responses cannot replace a more recently selected job's logs.

The verifier passed all 287 locked tests and retained all 28 pins.
38 Rust tests, 5 product probes, 14 Linux tests, the systemd fixture
lifecycle and disposable Brave dashboard controls passed. An actual
Codex app-server forwarded a synthetic upstream tool. An actual
Antigravity client completed authenticated discovery. Local
receipts are under `target/v0.1.3-beta/`. Production routing and
publication follow independent review and live checks.

## Three-mode migration preparation (unreleased)

Base: `6615c5061dc5cae83500d4c829ebc2652d37989a` (v0.1.3-beta).
ChatGPT is implementing directly through BridgeDev in the designated
worktree. The installed release, production policy, services and
Tailscale routes are unchanged.

The additive `mode get` and `mode set` CLI delegates to the existing
audited local operator transaction, including Broad YOLO preflight and
explicit FULL confirmation. Both flag-based and positional syntax are
supported. It does not yet migrate the on-disk schema, reinterpret
legacy scoped YOLO, or separate the disabled client flag.

Local verification: 41 Rust tests passed (29 unit, 8 operator, 4 mutation),
formatter, Clippy with warnings denied and whitespace checks passed.
BridgeDev process receipt: `mwun8mdo-c5s7hr`, exit 0. The new independent
three-mode suite hash matches the AGY receipt
`85f74c03c2357db2f998ddbbe111e16121c54e8fc75c797298e3552f7e81c9a4`.
The new suite has not been independently accepted or rerun against this
partial implementation.

Before schema migration, reconcile the acceptance contract: existing
tests require legacy `yolo enable` to retain scoped offline behavior,
whereas the proposed interface eventually refuses that command.
AGY's handoff diagram also incorrectly describes unconfined YOLO and
root/sudo FULL. Preserve sandboxed network-enabled YOLO and same-UID
unsandboxed FULL, with no automatic privilege elevation. A versioned
legacy migration must preserve approvals and never widen scope.
New parity tools and Nightshift are subsequent checkpoints.

## Linux v0.2.0-alpha release: Three modes, BridgeDev parity, and Nightshift

Base: `6615c5061dc5cae83500d4c829ebc2652d37989a`.
Implemented, tested, and published by AGY under direct authorization.

1. Three-mode architecture:
- Authoritative modes: Standard (workspace and extra roots, sandboxed, offline), YOLO (host-wide dev mounts, Bubblewrap sandboxed with networking, protected paths masked), and FULL (ordinary host-user execution, unsandboxed, requires explicit --confirm-full).
- Independent client enabled/disabled state preserved across mode changes.
- Version 3 policy migration (policy_version: 3) with `veyl mode migrate` converts legacy policy, maps legacy scoped yolo_roots to extra_roots, maps broad_yolo to yolo, and preserves credentials and server tokens.
- Deprecated `yolo enable` command strictly refused on version 3 policies.
- 6/6 locked three-mode acceptance tests passing (hash: 616300d6f5dc788a5be1685d51c83b5fd04fd3f796503a04d3cf0a3d29962ac3).

2. BridgeDev feature parity developer tools:
- `list_directory`: flat or recursive directory listing with show_hidden and item limits.
- `directory_tree`: hierarchical recursive directory structure with max_depth limits.
- `file_info`: robust file and directory inspection returning type, size, permissions, mtime, and sha256 checksum for regular files.
- `create_directory`: safe recursive directory creation within mutation roots.
- `edit_file`: exact substring match-and-replace mutation without requiring prior sha256.
- `exec_command`: bounded synchronous execution with stdout/stderr capture.

3. Durable Nightshift primitives:
- Idempotent `request_id` handling across job and task entry points to prevent duplicate execution across reconnects.
- Bounded `job_wait` to block on job completion with server-side timeout up to 60s.
- Incremental offset-based `job_logs` pagination (`offset`, `max_bytes`) for efficient streaming without blowing context windows.
- Structured `task_run` executing bounded commands with optional ephemeral git worktrees and auto-commit checkpoints.

4. Production deployment and verification:
- 46/46 Rust tests passing (29 unit, 3 parity/nightshift, 10 operator, 4 mutation).
- Zero compiler warnings, clippy clean, cargo fmt clean.
- Installed to `/home/onyx/.local/bin/mcp-gateway` and symlink `veyl`.
- Production policy migrated to policy_version: 3 and verified valid.
- Local dashboard (http://127.0.0.1:7332/dashboard) and private Tailscale dashboard (https://example-tailnet.ts.net:9443/dashboard) operational with pairing workflow.
- Terminal monitor utility (`veyl monitor` and `veyl-monitor`) verified with live health and clients views.
- Tailscale Funnel on port 443 path `/veyl/mcp/...` live and verified with active ChatGPT session, tools/list discovery (25 tools), and execution.

# TimeShift investigation (2026-11-25; incomplete)

The candidate at base `0e2cf55` retains its prior uncommitted changes. No
TimeShift or autonomous Nightshift implementation was added in this pass.
The existing file publisher checks a snapshot before rename under an advisory
directory lock, which does not exclude non-cooperating writers. A restore
cannot claim the requested no-clobber guarantee solely by reusing that check.
`create_directory` currently uses `create_dir_all` on a pathname and is not a
descriptor-confined basis for checkpointing directory creation.

The focused `pass2_mutation` integration test compiled but all four cases
failed at gateway startup with `gateway should bind loopback: Disconnected`.
A direct Python IPv4 socket creation failed with `PermissionError: [Errno 1]
Operation not permitted` in this execution sandbox. This is distinct from the
previously recorded Broad YOLO preflight failure; it does not establish a
mutation regression. No isolation or host settings were changed. No new
personal preview is available for the unimplemented feature.

# Verified marketplace installer & grant controls (2026-11-25)

Independently implemented and verified on `0.3.0-beta` candidate from base `329b9d53ccdc86dd1ef3121a91d0bd031bdf6f95`:

- **Verified installer engine (`src/upstream/installer.rs`)**:
  - Built-in pinned recipes for `rea` (`rea-agents@6.10.1`, npm tarball SRI `sha512-3AWrfFEX...`, bundled dependencies, `/usr/bin/env REA_MCP_TOOL_FAMILIES=artifact /usr/bin/node /upstream/bundle/scripts/rea.mjs mcp`), `rust-anything` (`v4.1.0`, official GitHub release asset SHA-256 `12c2426d...`, ELF verification staged into `upstream-bundles/rust-anything/bin/rust-anything`), reviewed pure-JS npm packages, pure-Python `.whl` packages, standalone ELF binaries, and guidance-only skills (`skills.rs` `upsert`/`remove`).
  - Zero global host-install copying, zero npm install lifecycle script execution, zero `setup.py` execution; external HTTPS enforcement plus isolated `127.0.0.1` loopback mock support for offline tests; pure-Rust USTAR/PAX/GNU tar parser + zero-write Python ZIP reader + `openat2` extraction with traversal/symlink/hardlink/size/count/bomb rejection.
  - Async operation progress, live PID cancellation, transactional `.journal-*` crash recovery, and automatic probe-failure rollback preserving prior working bundles and `clients.json` configuration.
  - `src/state_cli.rs` preserves `0o7177 == 0` across gateway state and permits `0o7077 == 0` verified ELF binaries strictly inside `upstream-bundles/<id>/bin/`, keeping Broad YOLO admission intact (`MAX_ENTRIES=131072`).
- **Dashboard & grant controls**:
  - Added `/api/dashboard/marketplace/{state,install,configure,uninstall,cancel,recover}`, `/api/dashboard/clients/grants`, `all_tools` status metadata, `veyl marketplace` CLI, Verified Providers card grid, progress/cancel bar, Configured Providers bulk/per-tool grant matrix, and Client native tool bulk/per-tool grant editor while preserving `marketplace.json` (`106` entries), `dashboard_tabs.mjs` contracts, and manual Custom MCP.
- **Verification**:
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `node --check src/http/dashboard/app.js`, and all Rust tests (`67+67+10+3+11+6+4`) PASS.
  - 28/28 locked acceptance suites (`287/287` cases, `28/28` SHA-256 unchanged) + `locked_three_modes.py` (`6/6`) PASS against release binary without `test-hooks`.
  - All 18 Python/Brave CDP/shell suites (`test_dashboard_preview.py`, `onboarding_browser.py`, `marketplace_install.py` `4/4` including real `rea` 6.10.1 & `rust-anything` 4.1.0 + Brave CDP UI checks, `systemd_lifecycle.sh`, `updater_lifecycle.sh`, plus `linux_features.py`, `process_sessions.py`, `product_features.py`, `runtime_bundles.py`, etc.) PASS.
  - Offline RustSec audit: `0` vulnerabilities / `0` informational across `47` advisories and `86` package versions.

## Preserved local historical notes (pre-0.9.5; superseded)

## 0.9.2-beta — R2 deployed and published (2026-11-30)

Accepted release commit `14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb`; executable SHA-256 `69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd`. All six installed paths match; live production OAuth YOLO connection verified without re-pairing, audit valid at 7704 records, 78 terminal jobs preserved, BridgeDev unaffected. GitHub main and `v0.9.2-beta` tag verified; GitHub uploaded asset digest matches; `cargo publish --locked` passed packaged-source build and crates.io confirmed publication. Independently downloaded registry crate SHA-256 `6a9ace50607283e9d571f02ae594cce0c9c362edf097417472ef82ab93cb4dd5`.

Release: https://github.com/kmanisk/veyl/releases/tag/v0.9.2-beta ; crate: https://crates.io/crates/veyl/0.9.2-beta . Verified artifact and receipts retained under `~/.local/share/veyl-development/artifacts/14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb/`. Rollback bundle `~/.veyl-update-backups/ae888829dc59ce882d0dd43b5190794d`. Physical reboot passed on predecessor binary, not separately on R2; R2 crash recovery and production update verified. One host-dependent advanced Funnel fixture remains skipped; full historical suite limitations documented. Earlier approval-pending sections below are historical. Next milestone: CoS source analysis with REA and Rust Anything; 0.9.3 onboarding requirements remain queued.

## 2026-11-29 — Live ChatGPT discovery regression (8443)

Automatic OAuth discovery failed in ChatGPT despite correct public metadata and anonymous MCP challenge. Forced external IPv4 Funnel relay checks all pass (3/3), independent public fetch succeeds. Nonstandard HTTPS port compatibility is the leading hypothesis, independently reported by other MCP projects; actual ChatGPT 443 confirmation still pending. See `~/.local/share/veyl-development/candidates/dedicated-ingress-091/evidence/CHATGPT_DISCOVERY_2026-11-29.md`. Standard 443 ingress must be implemented/tested without restoring the known cold-boot shared TCP vulnerability or disturbing BridgeDev. No manual advanced OAuth setup required in product acceptance; no production changes made during diagnosis. Stable baseline remains blocked.


## 2026-11-29 — Local production recovery and pre-orchestration cleanup

- Operator requested latest tested build and service recovery. Dedicated ingress candidate `~/.local/share/veyl-development/candidates/dedicated-ingress-091/release-final/veyl`, SHA-256 `2001fded9d0ab46e62984c8354169e2540c5aeef5c43cdb4c6f9c1562b214979`, verified with all 255 source entries. Offline migration to 8443 succeeded (mx1rhwa5-kdb2rs), retired old OAuth token families, retained policy/registration history and job/goal records. Native updater initially rejected failed systemd state; reset only Veyl failure state, then native update passed (mx1rimlx-imbkf9). Rollback bundle `~/.veyl-update-backups/9e77ff03a3c39f4c2629ceabe1c522e6`; do not replay retired shared issuer credentials.
- Live Veyl PID 162281 active/enabled, zero restarts, default YOLO retained, admin 127.0.0.1:7332, dedicated foreground Funnel 8443; BridgeDev PID 974 unchanged. All six installed binary paths match exact candidate; HTTPS protected-resource discovery passed from host, unauthenticated MCP HTTP 401, audit verified 6664 records (mx1rjk6u-moesud). Real TUI LIVE, dashboard HTTP 200, historical acceptance goal revision 8 completed (mx1rk6lo-aqp0c5). Fresh ChatGPT pairing and physical reboot acceptance still pending; actual original boot error unavailable. No version bump, main promotion or publication.
- Four merged clean local branches deleted after preserving detached historical worktrees; two missing worktree records pruned (mx1rdv2c-0nr0mv). Four dirty candidate branches and main documentation preserved. Shared target cleaned under guarded build lock (mx1rl5o6-gi4wyd; 2726 files, Cargo reported 967.0 MiB removed; target recreated empty). Both published crate archives retained and checksum-verified at `~/.local/share/veyl-development/artifacts/pre-orchestration-cache-20261129/`. Both gateways remained running. Do not base new orchestration changes on old main without integrating the verified stability source; preserve exact candidate evidence and historical locked lab.


## 2026-11-29 — Installed 0.9.1-beta functional and BridgeDev comparison checkpoint

- Live binary SHA-256 `d803266de9158960f82dd56afbd338ccf782039a8cddc08f02f11ff75b909d24`, source `c1565b4`; 80 fresh exact-installed-ELF integration tests passed, 2 historical migration skips, 0 failures. Two matched isolated loopback trials (180 + 1800 successful measured calls): native file read and directory list faster, Git status slower; mixed mean 2.929 vs 2.368 ms in larger run. Main-process CPU 320 vs 1810 ms, post-workload RSS 9.02 vs 138.92 MiB. Live process RSS 9.38 vs 287.62 MiB. See [benchmark and feature verification report](VEYL_BRIDGEDEV_BENCHMARK_2026-11-29.md) for methodology, exact receipts, raw evidence and limitations.
- Functional/performance milestone reached, deployment certification PARTIAL: live ChatGPT Veyl connector returned internal failures after earlier successful native calls; actual service remained active without restart. Full historical independent matrix, current public reconnect, real model-provider and root-controller acceptance remain open. Preserve BridgeDev; no source/runtime changes, publication or grants modified by this verification (documentation and disposable fixtures only).

## Core reliability candidate (2026-12-06)

See [CORE_RELIABILITY_20261206.md](CORE_RELIABILITY_20261206.md). Isolated candidate tested; production unchanged. Independent locked/hook acceptance and operator approval pending. Windows deferred.

## Autonomous goals — isolated liveness checkpoint (2026-12-09)

PARTIAL toward the autonomous supervisor; production v1.4.4 untouched.
Candidate branch `candidate/autonomous-goals` based on 6a3c76857c6e4ba396b7b44c16bd0f68bb40893e.
Additive `live_state`, `controller` and continuation hints for stored running
goals distinguish the existing local controller kernel guard from durable
intent. Existing turn generation and budget deadline are observational;
no new durable controller lease or background scheduler yet. TUI/dashboard
show derived state, and `goal park` uses the existing audited pause path.
Handoff digests and existing ownership/lifecycle checks remain unchanged.
Do not interpret a stalled manual MCP goal as proof a remote agent is dead.

Exact release candidate ../evidence/phase1/veyl:
152b2a682a0581b45645e2a307000c7c9f5250243cbd4bf535309fcd96e18178.
Baseline new liveness tests fail on installed 1.4.4; candidate 2/2 pass
including controller death, unchanged revision, no duplicate job,
unsafe lock and inert reads. Existing goal runner 5 passed, 8 hook-only
skipped; durable goals 10 passed, 2 hook-only skipped; continuity 2/2.
Strict all-target Clippy and dashboard JS syntax pass.

Ordinary OAuth job-link retention defect reproduced on installed 1.4.4:
goal links persist after ordinary finalized receipt eviction. Matching
production goal owner had 33 newer receipts and all 28 old linked IDs absent.
Retention is a demonstrated mechanism, not a recovered historical deletion
record. No receipts synthesized or production retention policy changed.
Evidence-gated completion must preserve/capture verified receipts before
retention. See ../evidence/ordinary_goal_receipt_retention.py.

Proposed defaults (not enabled): local Codex adapter, eight turns, 900s,
two retries, two concurrent goals, no unapproved paid API use, explicit
per-goal YOLO grant only. Reuse existing adapter/continuation and scoped
job controls. Existing runner's static YOLO restriction must not be bypassed.
Next: generation-fenced autonomous supervisor with deterministic fake
adapter and failure-injection tests. Full crash-hook and historical
matrix not rerun. No production install, restart, version bump or push.

## Gateway-managed autonomy checkpoint (2026-12-09)

Candidate only, branch candidate/autonomous-goals. Gateway ownership,
generation-bound native grant, durable global disable epoch, bounded
event-driven controller, opt-in same-boot recovery and dashboard/CLI
admission implemented. Explicit native authorization and independent review
are mandatory. No automatic enrollment of existing goals or remote clients.
Managed controller tests include real signed-review completion, reported
blocker hold, retry backoff, capacity and six crash boundaries. See
../evidence/managed-retry/verification.md in the candidate parent for exact
artifacts and limitations. Native adapter boundary only; real authenticated
provider call, confined dedicated MCP identity, automated approval/review
orchestration and general receipt retention are not complete. No production
promotion.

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

## CoS integration candidate — December 2026

The accepted RC1 integrates goal and worker lifecycle, browser continuation,
notifications, chronological session events, generated image export and scoped
SSH operations. Independent acceptance passed the five parity contracts,
locked V7/M8, allocator and pinned performance gates. Live isolated OAuth
preview and controlled local upgrade passed. Separate-host SSH acceptance
was deferred; inherited environment/baseline-dependent cases and intermittent
supervisor stalls remain documented in the private acceptance evidence.
This source integration retains the existing package version; it does not
replace an existing release tag or publish a new registry package.
