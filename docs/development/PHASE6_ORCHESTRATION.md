# Phase 6 — autonomous orchestration and remaining CoS parity

## Linux 1.0.0 scope decision — 2026-12-04

Remote browser control and Wayland ScreenCast/RemoteDesktop portal control
are deliberately deferred indefinitely by the operator. Optional local
observation and explicitly confirmed capture remain; neither is equivalent
to remote desktop automation. No browser-control or Wayland-specific
runtime dependency is required by the new capabilities.
Recurring scheduling, scoped host-resident project access through MCP,
provider-bound image retrieval and config-free private provider homes have
independent acceptance evidence. An external-host project backend remains
unimplemented; do not count it as full CoS or BridgeDev parity.
The corrected integration matrix passed 97/97 suites. Exact release build reconciliation and local promotion/live connector acceptance remain separate gates.

Status: **6C.2 exact release targeted PASS; Phase 6 OPEN (2026-12-03).** Phase 5
remains COMPLETE — LOCKED for release 0.9.6. No changes to the released
gateway, grants, services, or Phase 5 seals.

## Ordered checkpoints

| Checkpoint | Scope | Status |
| --- | --- | --- |
| 6A | Native, explicitly provisioned real Codex adapter; supervised turns and safe stopping | Implemented, fixture verification passed; authenticated real-model acceptance pending |
| 6B | Provider session binding and continuation; owner-scoped worker dispatch, independent completion and pause/revoke/restart behavior | 6B.3 recovery qualified; authenticated real-provider binding pending |
| 6C | Scoped project and turn checkpoint completeness: created/deleted files, bounded restore and evidence | 6C.2 bounded absence evidence release tests PASS; final rebuild, recovery/performance gates and deleted-parent restore pending |
| 6D | Authorized image viewing/export, supported browser and desktop observation/action adapters | Partial; separate permission and native/runtime gates |
| 6E | Scheduled autonomous work, missed-run and duplicate handling | Pending; opt-in/on-demand only |
| 6F | Final independent parity, performance, deployment and operator review | Pending |

These are proposed development checkpoints, not a new independent acceptance
contract. Full CoS UI equivalence and unsupported hidden provider APIs are
not goals. Preserve existing safety and approval boundaries.

## 6A implementation

Base documentation commit edd8167639ae78281514485169fcded9e1a5d81b;
production executable remains exact 0.9.6.
New optional Rust executable: examples/codex_goal_adapter.rs.
Build with the existing guarded Cargo wrapper. It uses existing dependencies
only and does not modify the gateway, job receipt format or native tool
catalog. A separately provisioned operator-owned wrapper selects a canonical
Codex executable, SHA-256, private CODEX_HOME, and per-turn timeout. Veyl
continues to own signed jobs, execution budgets, durable state and cancellation.
Use --retries 0 and inspect uncertain effects before explicitly retrying.

The adapter clears ambient environment, selects workspace-write, no shared
daemon, no automatic approval escalation, ephemeral execution and ignored
user configuration. It uses a private output directory and bounded UTF-8
JSON, omits raw provider stdout/stderr, and emits a blocker on failed
admission, timeout, provider failure or unusable output. The existing
controller validates final response and review requirements. It is a local
trusted ordinary-UID program, not a new security sandbox; the Codex CLI
sandbox and Veyl job supervisor provide their own established boundaries.
No promise of exactly-once provider side effects, generic provider/session
binding, protected same-UID state, or authenticated real-model success.
Do not run against production workspace or enroll credentials automatically.

## Evidence

- Baseline feature-absence RED: published Veyl does not implement the adapter
  invocation; process mx7o36oi-gezsg5, exit 1 in test harness (gateway exit 2).
- Guarded release example build mx7o4puz-tqghrm, exit 0. Exact artifact:
  ../preview/codex_goal_adapter (relative to source directory),
  SHA-256 8bd9d0552219ab7aa90d2113d688cc1da3810fc3e3f803ad5240c1275970c142,
  686264 bytes.
- Guarded example Clippy -D warnings mx7o61eu-3xfwhj, exit 0.
- Actual Codex CLI 0.173.0 flags parsed in a private empty home with --help,
  no model invocation; mx7o73v7-fybm7w, exit 0. Canonical provider SHA-256
  fd23df981d9e8453e0ce40dd40017ea0d171bc46d78e47dde3ce793ee31d9d63.
- Adapter integration final 5/5, zero skips. Includes an actual two-turn
  signed Veyl controller with a deterministic Codex CLI fixture, failure
  blocker, timeout, invalid admission, missing/oversized/symlink/malformed
  output and synthetic ambient credential isolation.
- Exact published gateway goal-runner regression 5/5 executed, eight
  intentional test-hooks-only skips. All 38 locked acceptance pins checked.
  Combined process mx7o83mq-x9fmla exit 0. Raw logs and targeted-receipt.json
  retained in the candidate parent. No full core matrix rerun because core
  unchanged. No AGY independent review or authenticated model call yet.
- Live 0.9.6 PID 85601 active, zero restarts; BridgeDev retained.

## 6B.1 — durable context continuity (targeted PASS)

The previous context builder omitted durable decisions, findings and general
evidence. The two new black-box tests failed against exact published 0.9.6
(process mx7okfnw-1zi1bg). A second turn lacked prior decisions, and large
stored findings did not count toward its handoff size.

The runner now supplies those fields plus blockers and require_review as
additive v1 fields. The existing 8 KB encoded size limit remains. If the
complete handoff exceeds the limit, the goal pauses durably before iteration
intent/job dispatch, preserving its stored context. No change to receipt
identity, authority, persistence schema, or provider proof verification.
Strict third-party v1 parsers may need to accept the additional fields.
This is not full provider-session continuity, and evidence remains reported
context, not independent proof.

- Guarded release build mx7ol90y-o9frth exit 0. Candidate preview/veyl
  SHA-256 91f09bef8257c994263192a395ff7cee3c75db6c8a5df599d72fb0dc3807003a.
- Exact candidate: new continuity tests 2/2; Codex adapter 5/5;
  existing goal runner 5/5 (8 test-hooks-only skips). All 38 pinned hashes
  verified. Process mx7op4e5-bci80m exit 0, continuity-receipt.json and
  raw baseline/green/regression logs retained.
- Guarded release bin/example Clippy -D warnings mx7opdcm-sn40kb exit 0.
- Skills: rust-engineering, domain-routing, rust-testing, state-machines.
  No full new Rust/locked acceptance matrix or independent AGY run yet.

## 6B.2 — operator-scoped signed-session revocation (targeted PASS)

Separate worktree phase6b2-provider-revocation/source created from verified
6B.1 manifest (374 entries, SHA-256
935b13bc3cc3b3af198e3985b234a5ab520196387fc506dae3ae6c32d9aa998d).
The original candidate is retained byte-for-byte.

Added Linux local-only provider-sessions list/revoke CLI. Explicit client
digest, session identity, current generation and --confirm are required.
Under the existing policy/registry locks, audit intent precedes durable
revocation publication, and outcome follows. The revoked session retains
its identity and all retired transports/conversations; pending compact
handoff is cleared. Signed requests, resume/recovery and local resolution
of its inert human requests are refused. No new remote tool or permission.
Already-admitted work is not cancelled; ordinary unsigned tools and other
authorized conversations are unchanged. A compromised provider key or
bearer requires the existing broader revocation workflow.

Evidence:
- Feature-absence RED against exact 6B.1: provider-sessions command missing,
  one test failed. Process mx7p9oyp-mj5yjz exit 1; its outer assertion
  also failed because the old CLI emits a generic invalid-command message
  rather than the command name. Raw RED retained; not a product defect
  beyond feature absence.
- Guarded release build mx7pc0nv-awa8ps exit 0. Exact staged preview/veyl
  SHA-256 1850b80438dfb7095c6341ce06eb0a55e67e19d2a5f8773d549d74a2c2db3186.
- Initial new test 1/1, signed-provider suite 8/8, goal continuity 2/2 and
  adapter 5/5; mx7pfb3t-36ylri exit 0.
- Expanded revocation tests 3/3, zero skips, including actual rebind
  generation fencing, registry lock contention, rejected cursor replay,
  restart persistence and prior-binary strict-parser refusal. Guarded
  release Clippy -D warnings passed. mx7pgbxj-5egp1g exit 0.
- The optional revoked_at field is backward-readable only before first
  revocation. Prior binary denied signed access to the changed registry
  (PROVIDER_SESSION_STORAGE_UNAVAILABLE); this is fail closed, not a
  backward-compatible rollback. A persistent-state migration/downgrade
  gate is mandatory before production use. No tombstone deletion.
- Full Rust/test-hooks matrix and independent security acceptance pending.
  No real model invocation, provider key enrollment or production change.

Next: resolve revocation-state compatibility and crash/uncertain-outcome
qualification, then real provider/session binding and 6C checkpoint work.
Phase 5 remains locked. Production 0.9.6 and BridgeDev remain unchanged.

## 6B.3 — persistent reader compatibility and crash recovery

The retained 6B.2 source and ELF were verified against the original
375-entry manifest and receipt. On that ELF, a revocation succeeded
while the native updater lock was held. Both the candidate and published
0.9.6 updaters accepted the same-version downgrade after revocation.
The old gateway then denied signed requests because it could not read
the revoked-session registry. The two admitted downgrade paths and lock
failure are retained in `../revocation-updater-red-admitted.log`.

The local revoke command now acquires the native per-home update lock
before the policy and registry locks. A pending update journal blocks
revocation. The command records audit intent, durably raises the
persistent format marker, and only then publishes the signed tombstone.
The marker is monotonic. Native install, rollback and forward recovery
require the matching reader when the marker is set. Existing base
state-5, OAuth and tailnet capability probes retain their contracts.
The updater retains compatible recovery even when both binaries report
the same package version. The previous executable refuses the new
marker, and the previous gateway continues to fail closed on the
tombstone if started outside the managed updater.

A killed writer can leave a conservative reader fence with the old
registry, or a durable tombstone with only an audit intent. Test hooks
exercise both outcomes. A retry syncs a visible marker again and does
not invent a success audit record for a previously published
revocation. The fence applies to the managed home. A manually restored
preview from 6B.2 should explicitly reaffirm any existing tombstone
before using the native updater. No change to grants, credentials,
catalog entries, dependencies, build flags or published artifacts.

Rust engineering and domain-routing guidance was applied with
rust-testing, state-machine, hardening and measured performance rules.
Focus remained on compatibility and crash consistency.

### 6B.3 qualification and owner disposition — 2026-12-03

Retained Codex evidence: 204/204 Rust tests each in release and test-hooks;
dev, release and hooks warning-denied Clippy; integration matrices
195 release, 273 hooks and 33 supplemental passes (five intentional skips);
locked V7 8/8 and M8 29/29; six revocation/update hook cases; 14 existing
updater SIGKILL boundaries. Allocator ceilings and all three paired
read-equivalence comparisons pass. BridgeDev independently verified the
exact staged ELF identities, 38 legacy/Step 1 pins and prior 375-entry
6B.2 manifest; reran 18 cases (four hook-only release skips).
Review receipt: ../bridgedev-6b3-review-b2fiwu6t/receipt.json.
The initial independent replay used 6B.2 as the strict old-reader baseline;
it correctly returned SESSION_REVOKED instead of storage unavailable.
Corrected to the published 0.9.6 ELF, rerun passed, failure retained.

Matched 30-pair disabled-feature RSS versus 6B.2: medians 9,444/11,952 KiB,
paired delta +2,378 KiB (95% CI +2,256 to +2,532); peak 12,244 KiB.
PSS paired +2,376 KiB. Executable clean resident mappings +2,324 KiB,
heap 100/100 KiB, private dirty paired delta 0. Total ELF file size fell
64,072 bytes; the precise residency mechanism is not established.
Versus published 0.9.6 paired RSS +1,902 KiB; versus retained 0.9.3
+978 KiB. All raw samples retained. Owner explicitly accepted increases
of about 2–3 MiB during Phase 6 and deferred optimization. The former
1.5 MiB review hold is resolved for this checkpoint; Phase 6 review
threshold is 3 MiB, with the existing absolute 25 MiB threshold and all
security, correctness, allocator and read-equivalence gates retained.
See COS_RSS_BUDGET.md.

6B.3 is qualified for isolated feature-work continuation, not production
promotion. Authenticated model/provider binding, independent security
acceptance of broader Phase 6, physical power-loss testing and owner
approval of a final release are outstanding. Next: 6C audit of scoped
checkpoint restore completeness; retain the real-provider acceptance gate.
Production and Phase 5 remain unchanged.

## 6C.1 — opaque subtree restoration safety (targeted PASS)

The 6B.3 source manifest (376 entries, SHA-256
9e2834346f169bf123ca1fbd700046361675d2409b5277909a7b25555150ba5b)
and exact release ELF were verified before creating this isolated worktree.
A real baseline restore in a disposable Git workspace misclassified an
existing file under a formerly ignored directory as created, and removed
it from its original path. The negative test and actual mutation witness
are retained in ../opaque-restore-red.log and
../opaque-baseline-mutation-witness.json.

The batch comparison now uses the signed checkpoint's existing opaque
directory inventory. An uncaptured path at or beneath an opaque root is
unsupported_or_changed and cannot receive a deletion guard. A captured
tracked file under the same directory remains restorable; a sibling with
a similar name is not opaque. Existing undo, audit, revision and directory
pruning mechanisms remain unchanged. No persisted format or dependency
change. This does not prove historical absence for individually ignored
files or older records lacking an opaque inventory. Deleted/replaced parent
directories remain guarded and require a separate restore design.

Evidence:
- Guarded release build mx7qtteb-ihmefm exit 0, release/veyl SHA-256
  41f0eb862e29f63db8ea3d523107d0c1c05639a82e0b29c2eaba2e26b88efae8;
  guarded source fingerprint
  a51d6b63d334b54aeb41b9db5de6aea1907e9cba9117282b210db2df3979462e.
- New opaque restore regression 1/1, checkpoint release suite 26/26,
  signed-provider suite 8/8, no skips, mx7qwv0b-zxe9x6 exit 0.
  Actual byte/inode preservation, captured tracked restore, new ordinary
  file removal, prefix sibling removal, Git index/HEAD preservation and
  restart-stable receipt verified.
- Guarded release bin/example Clippy -D warnings mx7qxaje-nrj5co exit 0.
- Matched CPU6 30-pair benchmark mx7qxz61-zudng9 exit 0:
  RSS medians 12,870/10,240 KiB, paired delta -2,584 KiB, CI95
  [-2694,-2382]; PSS medians 10,778/8,142 KiB; Private_Clean
  10,298/7,666 KiB; peak candidate 10,496 KiB. Read-equivalence ratio
  0.9892862174, CI90 [0.9606137573,1.0188144949], PASS.
  Raw footprint-6b3.jsonl SHA-256
  c0f8d547af09f94f2d6f38d29ac2e35cba1548056a4ea9a09cee8390fe87ffe3.
  No causal optimization claim; earlier 6B.3 measurement is retained.
- Full new hooks/allocator qualification and independent review pending.

## 6C.2 — bounded absence evidence (release regressions PASS; exact final build pending)

The prior 6C.1 checkpoint is preserved (377 source entries). Two new
negative controls failed on its exact ELF: individual ignored file names
were classified as created, even after replacement; legacy snapshots also
could not prove absence. The new signed inventory records omitted entry
names without reading their content. Its explicit coverage marker enables
deletion only for paths whose absence was established. Legacy records
remain readable and can restore known files, but unknown paths are skipped.
Existing opaque subtree guards remain. The existing bounded inventory,
scope checks, two-scan validation, explicit confirmation and undo remain.
This is not an atomic snapshot against arbitrary outside concurrent changes.

The checkpoint reader compatibility floor is persisted before a new record
can be published under the existing nonblocking updater lock. It is monotonic
and also requires the earlier provider revocation reader. Older updaters
refuse the new format; compatible forward recovery remains available.
A refused capture can leave a conservative format floor. No new grants.

Evidence:
- Baseline RED: mx7rebuz-syqw9t, two expected failing assertions.
- First build failed on CStr::to_str Result API; corrected release build
  mx7rkyad-x3q6lo exit 0. Exact tested ELF release/veyl SHA-256
  b6a54aeb8f8c844477d4344d57faf4c046efdfc079170ebbc436cf12da7bcfcb;
  build-time fingerprint
  e8a27115d89f6df6604276881842aa6b0018aaffde64125180436ee9c79bb3c1.
- Release replay mx7rp61q-7cq4su exit 0: absence 2, opaque 1,
  supplemental coverage/fence 3, project checkpoints 26, signed provider 8,
  revocation/update 2. 42 distinct executed passes. Supplemental discovery
  also repeated two updater cases and four hook-only skips; total 44
  executed passes and eight skips including duplicates. All raw logs and
  targeted-results.json retained. Supplemental script in candidate parent.
- First Clippy identified byte_char_slices style warning. Equivalent
  array spelling changed from [b'/'] to *b"/"; guarded Clippy on revised
  source mx7rqode-wv3l38 exit 0. Tested ELF predates this lint-only edit.
  Exact final release rebuild and replay, hooks, allocation/performance
  qualification and independent acceptance remain pending.
- Exact lint-corrected release rebuild mx7ryzla-bvd3ae exit 0.
  Fingerprint 61016422e49de0cd36e5fddb3795570f9da69f47527024a64dc3f75a3027633c;
  release-final/veyl SHA-256 e203ed014c4711025015caf0aa5c31301f8df623dcb80464c3778333332b91f0.
  Final replay mx7s3pgp-cd3soz exit 0: 42 distinct passes, four intentional
  hook-only skips, no duplicate discovery. final-targeted-results.json
  and final-*.log retained. Clippy on identical code passed previously.
  Full new hooks, allocator and independent review remain pending.
- Next: 6C.3 directory type conflicts and deleted-parent restoration.
  No production promotion or credential enrollment.

## 6C.3a — directory conflict handling (targeted PASS)

The preserved 6C.2 manifest (378 entries, f21e005a826b6f15a8cf6048c804a8e1b3cef5485b651f4e951fa453c76fd2ce)
and final ELF were verified before branching. Baseline RED mx7s68m0-3llo8e
confirmed one directory-to-file collision classified as created and two
missing diagnostic cases. The revised absence proof excludes recorded
directory names. Missing, conflicting and inaccessible original directories
are reported as observational unavailable_directories in preview and restore
responses. No new directory publication authority, persisted fields or
parent-identity relaxation. These observations are not a durable batch
receipt or a reconstruction revision. Existing directories with replaced
identity still require normal parent checks.

- Guarded Clippy mx7s7yuy-ra8odo exit 0; release mx7s8vuq-kceldt exit 0.
  ELF 3a726e525bfad9eec51196bc6aaeded56680fd344f91f33944d74d367d78b5f5,
  fingerprint f86649eb6a0c1e22afa409370aec8f5365aa88d54b3534f5ce81eb64e7474733.
- Exact release replay mx7sh886-kvk6cs exit 0: 3 directory, 2 absence,
  1 opaque, 26 checkpoint, 8 provider cases (40 passes, no skips).
  38 locked pins intact; targeted-results.json and raw logs retained.
- Full hooks, allocator, performance and independent security review remain
  pending. No production change.

## 6C.3b — authenticated directory metadata (targeted PASS)

The signed inventory now records supported directory identity, parent,
mode, uid/gid and times. Unsupported metadata remains non-reconstructable.
Read-only candidates reject legacy metadata, opaque contents and changed
anchors. A monotonic checkpoint-metadata reader floor precedes capture.
No directory creation or mutation authority is introduced.

- Guarded Clippy mx7so3ea-yq4oo1 exit 0; release build succeeded in
  mx7sp1ic-tesg3s. ELF d12b282fbc75fede908d20d083d864f2a3d9858b9567eb53a343bc38c2715d80,
  fingerprint af90a2aeec1b295bf559765e46b41a65f8b58e93d1bf46ca7e53bbfe0483d515.
- The combined test wrapper initially exited 1: absence test incorrectly
  selected 6C.3a (already has coverage). Corrected replay used exact 6C.1
  for legacy absence and 6C.3a for metadata downgrade. mx7su1mb-padlny
  exit 0. 46 distinct cases passed: 3 metadata, 3 conflict, 2 absence,
  1 opaque, 26 checkpoints, 8 providers, 3 metadata-format fences.
- Baseline RED had two missing-candidate errors and one HTTP 408, not
  three expected missing-candidate errors. Raw logs preserved.
- 38 pins intact. Full hooks, allocator, independent acceptance pending.

Next: revision-bound reconstruction plan, validating complete parent
relationships and scope, before atomic publication/undo/recovery.
Production unchanged.

## 6C.3c — revision-bound reconstruction planning (targeted PASS, sealed)

Preserved checkpoint at `../phase6c3c-reconstruction-plan/`.
- Baseline RED on 6C.3b (`reconstruction-plan-red.log`): 2 failures, 1 error.
- Verification against release `9ec6526179d4137334f382c9abad4f16c9ff30fd487a4bbfc2ba004d8a76d646`:
  warning-denied release Clippy exit 0; 49 targeted release passes (`checkpoint_reconstruction_plan` 3/3, `checkpoint_directory_metadata` 3/3, `checkpoint_directory_conflicts` 3/3, `checkpoint_absence_evidence` 2/2, `checkpoint_opaque_restore` 1/1, `project_checkpoints` 26/26, `provider_turns` 8/8, `plan-format-extra.log` `6C3C_COMPAT_PARENT_DIGEST_DOWNGRADE_VERIFIED_OK` 3/3 including `--checkpoint-plan-format` = `veyl-linux-state-5-checkpoint-plan-1` and legacy refusal).
- Sealed manifest `PHASE6C3C-SOURCE-SHA256SUMS` (`382` files, `manifest_sha256=82082d06477c46fde113624805348b740a962f2935d77747c7f8a9311381e608`, `source_fingerprint=f0c969284cef211fb9a9adae65fb927088fa4fd6f6e23e0706a6d12c1c1cc2cf`) and `phase6c3c-receipt.json`.

## 6C.3d — atomic subtree reconstruction (targeted PASS, sealed)

Attribution note: Codex CLI (`0.173.0`) exited 1 with an OpenAI usage-limit error (`try again at 11:57 PM`) during task delegation (`task-722`). Per autonomous continuation rules, AGY authored 6C.3d and 6C.3e directly; independent BridgeDev / post-reset Codex review and acceptance remain required prior to any promotion.

Preserved checkpoint at `../phase6c3d-subtree-reconstruction/`.
- Implementation (`src/tools/project_checkpoint_reconstruct.rs`, shared `evaluate_candidate` / `validate_reconstruction_plan` in `project_checkpoint_batch_dirs.rs`, wiring across `project_checkpoint.rs`, `project_checkpoint_batch.rs`, `mutation.rs`, `tool_schemas.rs`, `http/mod.rs`, `http/provider_turn.rs`, `update_cli.rs` `veyl-linux-state-5-checkpoint-reconstruction-1`, and `platform/linux/cli.rs` `--checkpoint-reconstruction-format`): descriptor-relative staging and directory/file metadata publication, `RENAME_NOREPLACE` atomic publication, strict anchor/destination/symlink/opaque/protected/legacy/stale-revision/auth denials, and fix for `open_rel_dir` `private_dir` so supported non-`0o700` user modes (`0o755`, `0o555`) validate safely.
- Baseline RED on 6C.3c (`subtree-reconstruction-red.log`): 2 failures, 2 ok.
- Release Clippy `-D warnings` exit 0; release `6a9930572fdf71f51c5a36bf6dc55c2083e971d98382529b9bceb159030c78a7`; `50/50` targeted release cases (`checkpoint_subtree_reconstruction` 4/4, 46 prior 6C cases, plus `6C3D_RECONSTRUCTION_FORMAT_FENCE_OK`).
- Sealed manifest `PHASE6C3D-SOURCE-SHA256SUMS` (`384` files, `manifest_sha256=b35802b09f188de3e441ba65ffa87c4e8f5179aa530acfe1a81b3b05a08fb269`, `source_fingerprint=73c9d44284d14762f20fbdaabcf1ea69ede3efc9f3d97fc44efecfc2bb231c99`) and `phase6c3d-receipt.json`.

## 6C.3e — guarded undo, explicit crash recovery, and final qualification (PASS under AGY qualification)

Active qualified candidate at `../phase6c3e-undo-recovery/`.
- Implementation and discovered defect fixes:
  1. Guarded undo (`reconstruct_status` + `undo_reconstruction`), quarantine reversal (`recover_reconstruction`), quarantine/receipt cleanup (`clear` / `resume_clear` with locked anchor propagation via `resume_clear_locked`), and historical source checkpoint retention (`reject_active_source_clear`).
  2. Switched `remove_owned_tree` from `reopen_regular` with `OFlags::PATH | OFlags::NOFOLLOW` to `fs::openat2` directly to avoid `/proc/self/fd` `ELOOP`.
  3. Switched undo receipts to append-only `undo-{seq}-{plan,intent,outcome,recovery}` (`MAX_UNDO_SEQ = 16`) and added `UndoPhaseState::effective` (`recovery.or(outcome)`) so `recover_reconstruction` after completed `undo_reconstruction` never collides on `publish_new` (`EEXIST`).
  4. Exempted project `"reconstructions"` alongside `"batches"` in `src/tools/timeshift.rs::ids()` after validating `private_dir(&fd)`, eliminating a `TimeShift storage unavailable or corrupt` error in `list`/`capture` once `"reconstructions"` exists.
  5. Added `PersistentStateFence::into_lock(self) -> OwnedFd` in `src/update_cli.rs` and released `home: PathBuf` before `store.publish_v3_deadline(...)` in `src/tools/project_checkpoint_tree.rs` after the first allocator run caught a `+26`-byte `auto_capture` ceiling regression (`3334` B > `3308` B; preserved in `allocator-summary-fail1.json`).
- Baseline RED on 6C.3d (`reconstruction-recovery-red.log`): 2 errors.
- Preserved intermediate/wrapper failure logs in `../phase6c3e-undo-recovery/`: `allocator-summary-fail1.json`, `allocator-auto-candidate-fail1.log`, `allocator-matrix-fail1.log`, `matrix-release-wrapper-env.log`, `matrix-hooks-wrapper-env.log`.
- Exact final artifact hashes:
  - `release/veyl`: `d8077af2675625402b25a4f997ea8f79fc3f4cbbfa94f952d08cdee324e8c26f`
  - `hooks/veyl`: `1b8f2bde0a2743771923e97a520cab865f72b066a4e6aa88d4b22948140e1a00`
  - `release/codex_goal_adapter`: `8bd9d0552219ab7aa90d2113d688cc1da3810fc3e3f803ad5240c1275970c142`
- Verification results against the exact final binaries:
  - Clippy (`--all-targets -- -D warnings`): `dev`, `--features test-hooks`, and `--release` all exit `0`.
  - Cargo Rust tests: `--release` `204/204` passed (`0` failed, `0` ignored); `--features test-hooks` `204/204` passed (`0` failed, `0` ignored).
  - Provenance and pins: `38` locked pins, `15` M8 pins, `2` V7 pins, `3` registry files verified; `Cargo.toml` and `Cargo.lock` identical to `HEAD`; `#![forbid(unsafe_code)]` in `src/main.rs` and `src/lib.rs`; `git diff --check` clean; `VEYL_ALLOC_V2 ` absent from both ELFs; `readelf`/`nm` confirms PIE, NX, Full RELRO + `BIND_NOW`, `__stack_chk_fail`, and zero `RPATH`/`RUNPATH`.
  - Locked V7 replay: `8/8` passed, `0` skips (`v7/report.json`).
  - Locked M8 closure replay: `29/29` passed, `0` skips (`closure-m8/results.json`).
  - Full matrices: release `46/46` suites (`225` passed, `5` intentional skips, `0` failures); twice-run crash hooks `34/34` suites (`296` passed, `0` skips, `0` failures); supplemental `6/6` suites (`33` passed, `4` intentional release-mode skips, `0` failures).
  - Allocator ceilings (`alloc-reference` `7ad9db1e...` vs `alloc-candidate` `279600a9...`, matched `111`-byte paths, 4-file instrumentation diff only):
    - `capture` (`42` pairs): ref max `2112` B, cand median `2103.0` B, cand max `2112` B (`<= 2112` B) -> PASS
    - `restore` (`42` pairs): ref max `5675` B, cand median `5675.0` B, cand max `5675` B (`<= 5675` B) -> PASS
    - `batch` (`18` pairs): ref max `10815` B, cand median `10815.0` B, cand max `10815` B (`<= 10815` B) -> PASS
    - `auto` (`18` pairs): ref max `3308` B, cand median `3308.0` B, cand max `3308` B (`<= 3308` B) -> PASS
  - Matched CPU6 30-pair footprint and strict read-latency TOST (`[0.90, 1.10]`):
    - vs published `0.9.6` (`65d602...`, `footprint-published.jsonl`): idle RSS median `11572.0` -> `12772.0` KiB (paired diff `+1238.0` KiB, CI95 `[1098.0, 1290.0]` KiB — within Phase 6 ~2-3 MiB budget; optimization deferred); PSS `5225.5` -> `10686.5` KiB; `Private_Clean` `492.0` -> `10202.0` KiB; `Private_Dirty` `468.0` -> `464.0` KiB (`-4.0` KiB); startup `1.012` -> `0.945` ms (`-0.037` ms); read TOST geometric ratio `0.9873`, CI90 `[0.9540, 1.0217]` -> PASS.
    - vs `6B.3` (`57c354...`, `footprint-6b3.jsonl`): idle RSS median `11960.0` -> `12798.0` KiB (paired diff `+874.0` KiB, CI95 `[686.0, 982.0]` KiB); PSS `9877.5` -> `10718.0` KiB; `Private_Clean` `9386.0` -> `10230.0` KiB; `Private_Dirty` `468.0` -> `464.0` KiB; startup `0.944` -> `0.923` ms; read TOST geometric ratio `1.0167`, CI90 `[0.9776, 1.0574]` -> PASS.

## Phase 6C closure and Phase 6D readiness

- Phase 6C verdict (AGY): **PASS** on all local functional, crash-recovery, security-boundary, provenance, allocation, and read-TOST gates; **BLOCKED** for production promotion pending (1) independent BridgeDev / post-reset Codex review of AGY-authored 6C.3d/6C.3e code, (2) live authenticated Codex/ChatGPT Web provider turns, and (3) owner acceptance and explicit deployment authorization.
- Phase 6D source and capability readiness audit:
  1. **Image I/O (`src/tools/image_view.rs`, `src/tools/image_export.rs`, `docs/development/COS_IMAGE_IO.md`):** `view_image` (`PNG`/`JPEG`/`GIF`/`WebP`, bounded normalized or validated `original` pass-through in `setrlimit`-bounded worker) and `save_image` (strict 8-bit RGB/RGBA static PNG inline base64 or workspace `source_path` with complete zlib+Adler32 validation) are operational (`view_image` 4/4, `oauth_view_image` 2/2, `cos_image_export` 6/6 release / 10/10 hooks). Remaining Phase 6D scope: decide whether indexed/grayscale PNG or additional read-validated formats belong in `save_image` and define ref handoff from desktop/browser observations without accepting arbitrary external URLs/clipboard blindly.
  2. **Browser automation (`docs/development/COS_CAPABILITY_MATRIX.md` B1-B3):** zero browser adapter or MCP browser tools currently exist in `src/`. Required ordered sequence: define explicitly approved companion/CDP adapter boundary outside gateway core -> B1 read-only tab list/snapshot/screenshot with per-tab/navigation-invalidated refs and secret redaction -> B2 bounded click/type/navigate actions requiring live scoped grants -> B3 bounded console/network diagnostics with optional high-risk opt-in evaluation only if explicitly granted; never harvest cookies/tokens/ambient provider sessions.
  3. **Linux/Wayland desktop (`src/platform/linux/desktop.rs`, `src/inspection/live.rs`, `COS_PHASE3_DESIGN.md` 3D / `COS_CAPABILITY_MATRIX.md` D1-D2):** current code provides only read-only Sway IPC workspace/output inspection (`swaymsg -r`) and local operator prerequisite checks (`sway`, `session_bus`, `graphical_handoff`, `authority = local_operator_only`). No Wayland screencast portal capture (`org.freedesktop.portal.ScreenCast`) or portal/AT-SPI window input (`D2`) is implemented. Required ordered sequence: D1 read-only portal screenshot/window metadata behind explicit Wayland portal user consent and separate read grant with per-observation refs -> D2 opt-in scoped window action only behind separate control grant, target window ref validation, headless/spoofed-socket fail-closed denial, and zero X11 fallback or input injection bypass. Production host remains untouched (`veyl 0.9.6` running unchanged).
