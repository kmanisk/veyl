# M8 remediation handoff — promotion blocked

The exact executable source commit is `2a1372eae5694c2d7f75d0cdf7cb6a509477d5aa`. The release version remains 0.9.2-beta. This build advertises the persistent reader format `veyl-linux-state-5`. An isolated evidence directory beside the worktree retains the candidate and raw receipts.

| Artifact | SHA-256 |
| --- | --- |
| `remediation-evidence/exact/release/veyl` | `4d173806aa20dce7e4590a58bad326f4c3bd7a74d05dab73bc32299c249aefc0` |
| `remediation-evidence/exact/hooks/veyl` | `1790a15feba09af931435f4f0ad78edbca18af23c2978c862fea123381977191` |
| 294-entry `exact/SOURCE_SHA256SUMS` | `2a4b25990b1ba859fde83b1136544bcbdd082243cf5042369d93b8f445a96b5a` |
| Published baseline `14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb` | `69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd` |

`exact/source.json`, `compiler.txt`, `release.cargo.jsonl` and `hooks.cargo.jsonl` bind the source and build commands. All 294 source entries and both ELFs were rechecked. The later handoff commit adds verification documentation only. The previous 0.9.1 and M8 audited ELF hashes still match their receipts.

## Verification

| Gate | Exact result | Raw receipt below the evidence directory |
| --- | --- | --- |
| Guarded Rust | 163 pass, 0 fail, 0 ignored | `exact-rust.log` |
| All-target all-feature Clippy with warnings denied | Exit 0 | `exact-clippy.log` |
| Release integration | 260 pass, 13 recorded skips, 0 failures. Six standalone service, updater and browser probes pass. | `exact-matrix/report.json`, `exact-counts.json` |
| Immutable 28 historical pins plus three-mode supplement | 228 pass, 65 fail/error, 0 skips. Failure names unchanged. Strict wrapper exits 1. | `exact-locked/report.json`, `exact-locked/*.log` |
| Independently registered Step 1 supplement | 10 pins verified. 36 runtime cases pass and 1 fails. The older exact-snapshot audit driver is verified as a pin and retains its own artifact identity. | `exact-locked/step1-*.log` |
| Exact hook suites | 69 pass, 0 fail, 0 skips. Includes 14 observed updater interruption points, three scoped-worker cases and 35 authorization cases. | `exact-{scoped,journal,managed-hook,goals-hook,controller-hook,auth-hook}.log` |
| Two-mode V7 | 8 pass, 0 fail | `final-two-mode.log` |
| Installed REA and Rust Anything MCP | 1 full workflow passes. REA and Rust Anything discovery, positive and denial calls, archive inspection, profile cancellation, 14 diff matches, report and OAuth exact grant filtering. | `exact-upstreams-short-tmp.log` |
| Native audited file read and write | Both succeed and record `native_yolo` success | `final-native-read-audit.log` |
| Exact REA and CLI replay | Connected REA confirms final ELF identity and hardening. Rust Anything CLI replay 5/5. | `exact-rea-*.json`, `exact-rust-anything/replay.json` |

The initial release-matrix attempts exposed outdated test inventories, an incomplete bundle fixture and mock state-4 readers being used where a state-5 reader was required. The final tests compare exact tool sets, explicitly deny orchestration tools in the safe bulk grant, and test replacement with compatible fake readers that deliberately fail only at startup. Stronger checks and the initial failures remain in the evidence. The first installed-provider fixture could not bind a Unix control socket under Cargo's long scratch pathname. The corrected rerun retained the guard and used the short disposable fixture path.

The frozen Step 1 failure is `DurableGoals.test_independent_review_requires_signed_check_and_operator`. Its old reviewer fixture grants generic job access and expects the ordinary job-dispatch path to supply evidence. Commit `212a406676262f6e4eba2ff682020ad9e514cd5c` made review dispatch a scoped Standard capability with a pinned snapshot and signed operation receipt. The new grant contract rejects the old fixture. The current named independent-review integration passes with a dedicated `review_run` grant and checks the failure and success paths. The independent owner must review the old contract and register a replacement. The test and its hash were preserved.

## Benchmarks

The benchmark used 30 randomized balanced AB/BA pairs on logical CPU 6. Each trial validates all 96 persisted goals, starts three matched real Standard jobs under separate principals and verifies that all three are still running at the end of 100 measured 4 KiB reads. The released baseline cannot run M8's worker inbox protocol. The scoped-worker integration separately executes three actual M8 workers and exercises restart. The benchmark reports gateway process RSS/PSS and paired bootstrap 95% confidence intervals. Startup is sampled at the common fixture's readiness-poll resolution.

| Metric | Published median | Candidate median | Candidate change, paired 95% CI |
| --- | ---: | ---: | ---: |
| File read p50, ms | 0.2583 | 0.2560 | -4.24% to +3.85% |
| File read p95, ms | 0.3895 | 0.3703 | -11.76% to +13.71% |
| Startup, ms | 78.06 | 77.44 | -15.43% to +1.69% |
| Idle RSS, KiB | 10,318 | 11,672 | +11.62% to +14.95% |
| Idle PSS, KiB | 8,208 | 9,562 | +14.57% to +18.81% |
| Active RSS, KiB | 10,662 | 11,926 | +10.97% to +13.95% |
| Active PSS, KiB | 5,049.5 | 4,450 | -11.66% to -6.64% |

**Performance gate INCONCLUSIVE.** The p95 upper bound exceeds +10%. Read the raw 30 rows in `benchmark-raw.jsonl` and confidence report in `benchmark-final.json`. The process exited 1. The frozen Step 1 microbenchmark also ran 48 pairs and printed INCONCLUSIVE with a +12.48% upper bound. Its script exit was 0, so use the verdict field in `pinned-step1-read.json`. The pinned microbenchmark is a separate workload. Tracing stress is separate and used an undrained 4 KiB pipe, a 32-client burst, a tracing-disabled control, and a writer-failure test. See `exact-matrix/diagnostic-backpressure.log`.

## Exclusions and promotion blockers

- `tests/durable_identity_loopback.py` was excluded because host loop mounts, Btrfs subvolume creation and snapshots, ext4 substitution and the dedicated volatile tmpfs require privileged host setup. The excluded probes are Btrfs device renumber, Btrfs snapshot rejection, ext4 device renumber, ext4 substitution rejection and strict volatile tmpfs device identity. No privileged test was run.
- `Funnel.test_funnel_advanced_exact_consent_and_family_boundary` explicitly skipped its positive path without a pre-provisioned bounded tmpfs. The initial negative controls and other Funnel cases ran.
- The optimized matrix excludes two hook-only goal changes (HTTP pause fence and handoff import crash), eight hook-only controller cases (listed individually in `exact-matrix/goal_runner.log)), and two hook-only scoped-worker cases (snapshot crash and snapshot contention/cancellation). They are covered by the hook runs. Updater fault points are also exercised only on the hook ELF.
- The eight controller cases are `test_continuation_crash_after_confirm_keeps_history_and_releases_pin`, `test_continuation_crash_after_launch_before_attach`, `test_continuation_crash_before_confirm`, `test_continuation_crash_before_dispatch_and_uncertain_hold`, `test_continuation_receipt_survives_retention`, `test_dispatch_fence_excludes_lifecycle_mutation_until_receipt`, `test_pause_and_cancel_win_before_dispatch`, and `test_signed_stdout_substitution_holds_without_replay`. The other four hook-only cases are `test_http_pause_fences_local_runner_dispatch`, `test_handoff_import_crash_atomicity`, `test_snapshot_export_crash_has_signed_receipt_and_cleanup`, and `test_snapshot_preparation_does_not_hold_admission_and_cancel_wins`.
- Managed disposable restart covers persisted OAuth and foreground recovery. A newly authenticated real cold boot and external ChatGPT refresh were outside this run. Both remain operator gates.
- Independent review of the 65-case disposition, obsolete Step 1 reviewer fixture, supplemental registration and performance uncertainty remain blockers. See [historical disposition](M8_HISTORICAL_CASES.md), [wrapper and owner patch](M8_LOCKED_HARNESS.md) and [analyzer disposition](M8_ANALYZER_DISPOSITION.md).

`SUPPLEMENTAL_PENDING_SHA256SUMS` proposes new test pins. It has no independent standing. The original and supplemental pin sources were unchanged. Production Veyl and BridgeDev remained active at their original PIDs with zero restarts. There was no deployment, publication, merge, push or version change.
