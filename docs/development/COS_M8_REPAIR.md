# M8 audit remediation

Branch candidate/cos-orchestration-m8-repair, from 212a406676262f6e4eba2ff682020ad9e514cd5c. Preserve the exact audited M8 candidate and rejected historical ELF 5ca278348730b291022b45fa924ac832adaa698310bdb66e6e622e522f2c9413. Published 0.9.2-beta 14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb is an ancestor; compared src/tailnet/managed.rs, src/tailnet.rs, src/tailnet/oauth_provider/shared.rs and original updater with that baseline (no differences before this repair). Historical missing source cannot be reconstructed by inventing files. Do not promote that artifact.

## Persistent reader floor

The strict older reader rejects new goal/review/continuation and receipt fields even if package versions are equal. New executable advertises veyl-linux-state-5. Updater recognizes existing state-4 marker and conservatively requires state-5 reader when an existing goal registry or non-dot job store entry is present, or when state-5 marker has been persisted. Applies to normal replacement, automatic/manual rollback checks, and forward recovery. All staged executable families are checked. Successful state-5 installation writes monotonic marker; no goal/job bytes are rewritten or discarded. Safe refusal intentionally includes older-format data that may still happen to be readable; no lossy automatic downgrade. Upgrade from state-4 must use the verified new candidate's local bundle updater, not an old executable that cannot negotiate format-5. Never invoke an archived updater to override this gate. After the format-5 floor, rollback means compatible forward recovery or operator-reviewed, quiesced full backup restoration, not replacing the ELF alone. Existing policy/job quiescence and journal contract remain.

The new test tests/orchestration_update_compatibility.py reproduces the same-version downgrade in a disposable HOME with private network/PID namespace, no real manager socket and no real listener. Original exact M8 ELF negative control mx2g0tc0-qaob9m exit 1: reported installation success, failing intended refusal assertion. First repaired ELF 448db2e2e035956b7d57736b2e5a1ad12158ce59bc5a09f0eef8cf1313f3b38f mx2g2e67-3trno8 exit 0: rejection, unchanged executable and both goal records, successful compatible reinstall, repeat rejection; 3-worker restart, 9 ordinary durable-goal and 5 ordinary controller tests pass. Old fake-reader tests that deliberately hardcode format-4 need independent review against the new format contract; do not change locked tests or pretend their previous expectation certifies format-5.

## Scoped snapshot admission and crash recovery

The signed Starting receipt names the snapshot path before any scoped export. The short admission transaction hands the existing leased runner the source identity, pinned commit/tree and profile; the runner verifies the signed receipt and required scope, prepares the snapshot outside both goal and global job locks, then rechecks receipt and cancellation before workload spawn. This also charges snapshot construction to its own transient scope resource limits. A crash after mkdir has a recoverable signed record; the existing idle-lease recovery marks interrupted and removes the partial snapshot. Never replay. Hook-only crash and hold probes cover recovery, repeated dispatch, unrelated reads and job cancellation during preparation. Ordinary legacy worktree creation remains unchanged in its locking model. Already admitted workers retain existing job cancellation semantics; goal pause fences new admission/ACK and does not promise instant termination.

## Opt-in diagnostics

Bounded best-effort queue (512 entries), one writer thread only when tracing explicitly enabled. Request path enqueues without waiting on stderr; when saturated or writer unavailable, diagnostics are discarded. No tracing thread by default and no credential content in labels. The legacy shared-route guardian intentionally retains a socket until LocalAPI confirms that forwarding is disabled; arbitrary timeout release could permit stale public forwarding to a replacement listener. Keep managed ingress preferred. A safe bounded retirement protocol requires independent route-ownership design, not loosening this security invariant.

## Acceptance

External historical locked matrix and wrapper belong to independent acceptance owner; do not alter or repin them. Its 65 historical failed/error results must not be hidden by a zero wrapper status. New repair tests must be independently locked, including format compatibility, pre-export crash and cancellation, real managed sandbox readiness, OAuth trace backpressure, active footprint, and fresh pinned performance. Full locked matrix, authenticated cold boot, external ChatGPT refresh and exact operator promotion approval remain required. No production change or version bump.

## Final exact-binary local verification

- Optimized `../preview-final/veyl`: `24f54dec27f5f99dfa02ca7aa6f18250e0f88da80a612e628052e91971cec906`; hook ELF `../preview-final-hooks/veyl`: `76139fc0f19de7a39f737ca408b38505c248ae46a01b0cb252c3d7e07a6afc1c`. Fresh artifact manifests: `../final-release-cargo.jsonl`, `../final-hooks-cargo.jsonl`.
- BridgeDev job `mx2gbxab-0eocas` exit 0: 27/27 hook orchestration, 16/16 applicable optimized integration (12 intentional hook-only skips), 163/163 Rust, all-target normal Clippy warning-denied, original 28 locked SHA pins. Release hook-marker absence verified. Hook Clippy/build completed in `mx2g9ebx-l2vduc`; initial cancellation assertion used the wrong spelling of the wire state, then corrected to `canceled` with `exit_reason=cancelled` before the successful rerun.
- `mx2gc5tl-efnc6x` exit 0: 4/4 OAuth discovery and diagnostics checks, 4/4 simulated managed-tailnet checks. Real authenticated managed boot and blocked-stderr stress not tested.
- `mx2ghghg-j8n7nu` exit 0: 10 supplemental pins verified; production Veyl PID 46817, BridgeDev PID 1020, both active, restart counts zero.
- Local PASS for the focused repairs; independent matrix and promotion remain blocked as above. No modification to the 28 original or 10 supplemental independent locked tests.

## Shared route outage quarantine

The fallback guardian acknowledges the inherited listener before route activation. On gateway loss or an unconfirmed shutdown, it owns the existing listener and returns a fixed 503 with no store, credentials, or upstream handler. At most eight short-lived HTTP responders are admitted. The guardian backs off from 100 ms to 5 s between cleanup attempts and writes entry and verified-retirement events to the private audit ledger. LocalAPI request timeout also cancels its connection driver. Normal managed dedicated ingress does not create this guardian.

Release of the listener requires a current Serve snapshot that confirms no forwarding reference to its port. Cleanup changes only the exact owned routes under CAS. A foreign handler referring to the same port keeps it pinned without changing the foreign route. The guard stays dormant while the gateway owns its active ingress lease. It cannot pin a port across host reboot or a simultaneous kill of the owner and witness. Existing receipt-based recovery and operator review remain required for those events.

The guarded ordinary build and all 16 shared OAuth cases passed. The expanded outage case observed repeated exact 503 replies, pinned port, restart refusal, no route writes during unavailable/flapping LocalAPI, unchanged foreign and root handlers, delayed release while the foreign route still pointed to the backend, and both audit phases. Raw output is retained in `../remediation-evidence/guardian-outage-final.log`.

## State-5 journal recovery drill

The disposable updater integration injects SIGKILL at 14 named points across staging, replacement of the primary and both aliases, automatic and manual rollback, compatible forward recovery and final cleanup. Each retry verifies the installed hash, alias targets, unchanged policy and goal bytes and removal of the active journal. Real released 0.9.2-beta state was used to verify forward upgrade with an ordinary goal. An injected replacement error restored the released ELF before the format floor was raised. After raising the floor, manual rollback to the released backup and forward recovery with the old release were refused before changing the fixture fingerprint. A compatible state-5 executable then recovered successfully. The first refusal test expected the general policy-change message and received the more specific reader rejection. The corrected exact diagnostic assertion passed.

Recovery procedure tested in disposable state:

1. Stop the affected service through its owned lifecycle and wait for active or uncertain jobs to resolve. Preserve the whole quiesced state and private updater backups, including the journal and format marker.
2. Verify the bundle and exact compatible state-5 ELF. Use that executable for `veyl update --recover-forward /absolute/verified-bundle` on a replacement journal. For a staging-only journal, `veyl update --recover` clears the abandoned staging without replacing a binary. An older compatible backup may be restored only if the current updater approves its state reader.
3. Verify that the journal has cleared and that policy, OAuth, goal, job and receipt state remain readable before accepting traffic. An incompatible older reader requires a complete operator-reviewed pre-upgrade restore at matching paths and quiescence. The destructive full restore was not exercised. Keep all new state backed up and never remove the state-5 marker to force a downgrade.

Raw logs are `../remediation-evidence/update-journal.log` and `update-floor-rerun.log`. The packet and managed restart checks are separate from updater fault injection.

## Diagnostic backpressure stress

The opt-in writer queue now holds 64 records. Enqueue failure and writer failure increment a drop counter exposed to a paired local dashboard operator. Default tracing creates no writer or counter. Request concurrency, public admission and the independent trace-event caps stay unchanged.

With an undrained 4 KiB stderr pipe, six waves of 32 concurrent clients saturated the queue. The test observed 266 drops, successful processing during saturation and a fresh 200 after the normal admission window reset. Successful metadata p95 measured 12.52 ms without tracing and 23.77 ms with the undrained pipe. RSS went from 17,716 to 18,860 KiB during the traced burst. HTTP 429 responses beyond the normal global capacity are validated separately. A broken writer exited and its drops were visible while requests continued. The two tests passed on the guarded build. Raw samples are in `../remediation-evidence/diag-final.log`.

## Managed restart and release-state upgrade

Real distribution tailscaled started and cleaned up with disposable unauthenticated state. The transient user-systemd namespace and provenance gate passed. The managed LocalAPI fixture retained the stale foreground record across SIGKILL, then the repaired gateway retired only the owned record, recreated the listener, rotated persisted OAuth credentials and served an authenticated file read. Replay of the old refresh credential revoked the new access token as expected. The separate migration and return test also passed.

An actual released 0.9.2-beta ELF created a persisted client grant, goal and signed job receipt. A candidate-bundle update retained byte-identical policy, OAuth store, goals and receipt during replacement. The new gateway used the persisted refresh grant, retrieved the original goal and job under the existing owner and rejected replay. These tests use a disposable LocalAPI and no production identity. Real authenticated cold boot and external ChatGPT refresh remain unverified. The current proof is in `../remediation-evidence/managed-refresh-verified.log` and `managed-upgrade-verified.log`.
