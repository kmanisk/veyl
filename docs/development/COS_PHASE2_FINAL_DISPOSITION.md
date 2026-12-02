# Phase 2 final acceptance disposition — 2026-12-02

PARTIAL — scope reconciliation for independent reviewer, not independent certification. Implementation f368889d4e0a27cbd77b2ad7f404c610ea42d38c, exact uninstrumented ../phase2-repair-final/veyl SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91. Starting HEAD 3c73e1f3aad10e3f2e868ad7d02bff337de185a1. Owner requests narrow closure, deployment deferrals explicitly documented, no Phase3A. No source or frozen assertion changes. Reviewer accepts retiring separate FULL and sandboxed Broad selectors under e09ea9e; surviving invariants still require evidence.

## Loaded-worker performance

Previous checkpoint already performed the predefined 120-pair confirmation, so no further benchmark replay. Original 30 pairs INCONCLUSIVE exit 1; new 120 pairs frozen PASS exit 0 (mx5htjhz-0mvtl0), unchanged benchmark, exact v0.9.2-beta baseline, CPU6, 96 goals, 3 real Standard workers, 100 measured reads per binary/pair, no exclusions. Original p50 .97936323 CI95 [.90407302,1.05872024], p95 1.00276701 [.90368920,1.10878058]; new p50 1.01160204 [.97350611,1.04787285], p95 1.01606143 [.96558937,1.06785038]. Both new upper bounds strictly <1.10. Raw recalculation mx5i3mlh-mnk6hi exit 0. Preserve both runs, do not pool or rerun to obtain green. Evidence ../phase2-loaded-confirmatory-120/{plan.json,result.json,raw.jsonl,receipt.json,recalculation.json}; original review ../../phase2-reconciliation-review-kGEIPD6V/m8-loaded-result.json. Independent acceptance of confirmation pending. Separate strict read-only TOST and allocator/hardening previously independently verified. RSS reporting only.

## Current evidence keys

- V7: independently reproduced immutable current two-mode successor 8/8. V7 test_01 Standard confinement/offline/fail-closed; 02 real legacy migration/native file read/write/patch; 03 disabled recovery and native confirmation/live downgrade; 04 authentication/isolation/stale replay; 05 audit anchors/rotation/tamper/secret omission; 06 cancellation/pipe/PTY/restart; 07 durable goals; 08 interrupted policy/corruption.
- O: independent 192 Rust tests incl. nine gate3_operator audited transactions, migration, disabled recovery, mode-specific consent and anchors. A: V7 05 and O anchor tests, not a claim every old anchor assertion re-executed.
- U: fresh exact release and legacy migration ELF current unified_yolo.py 8/8 zero skips; subprocess exit 0, parent mx5iv6yb-atmhi4 exit 1 due subsequent supplemental probe. ../phase2-final-current-invariants/unified-yolo.log. Native outside-root command/network/NoNewPrivs, Standard containment, migration, cancellation, restart, disabled/stale replay, pipe/PTY, interrupted migration. P: current permission_modes.py 5/5 previously. L: legacy enable negative controls schema 1/4, exit 2 and unchanged policy/audit. J: U cancellation and V7 06 (Standard heartbeat and native PID). R: pinned M8 replacement durable_goals 11/11, goal_runner 13/13, scoped_orchestration 3/3, independent_scoped_probe 2/2.
- N: supplemental native file audit probe first omitted required overwrite and was denied. Corrected strict all-records tagging control failed on candidate and matched v0.9.3 because intermediate staging records omit yolo/effective_mode; preserve failure. Separate layer diagnostics exit 0 on both exact releases, mx5iwigp-ji56u1 exit 0: runtime write/read intent/success explicitly yolo=true/effective_mode=native_yolo, staging proof host_parent=true, audit verification valid, read-only ledger refuses mutation and file bytes unchanged. ../phase2-final-current-invariants/{native-audit-control.log,native-audit-control-explicit-overwrite.log,baseline-all-records.log,baseline-layers.log,candidate-layers.log,audit-comparison.json}. Inherited metadata mismatch, not a new regression or a passing strict assertion. Independent disposition required.
- Exact conditions not reproduced by named successor controls are not claimed verified. Old root causes and original individual dispositions preserved in M8_HISTORICAL_CASES.md.

## Historical raw cases — individual dispositions

Mechanically match 65 historical case names to actual frozen comparison, plus one Step1 reviewer case. Every raw red result remains red. Retirement only applies to obsolete semantics; surviving security invariants remain reviewable.

| # | Frozen suite / case | Raw result | Current disposition |
| ---: | --- | --- | --- |
| 1 | locked_audit_anchors / test_02_verify_exported_schema | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 2 | locked_audit_anchors / test_03_verify_correct_ledger_identity | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 3 | locked_audit_anchors / test_04_verify_correct_sequence | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 4 | locked_audit_anchors / test_05_verify_correct_record_hash | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 5 | locked_audit_anchors / test_08_reject_modified_anchored_record | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 6 | locked_audit_anchors / test_10_reject_wrong_ledger_identity | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 7 | locked_audit_anchors / test_11_reject_wrong_hash | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 8 | locked_audit_anchors / test_12_reject_missing_sequence | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 9 | locked_audit_anchors / test_14_reject_future_sequence | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 10 | locked_audit_anchors / test_15_reject_credentials_in_exported_data | ERROR (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 11 | locked_audit_anchors / test_01_export_verified_head | FAIL (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 12 | locked_audit_anchors / test_06_append_valid_later_events | FAIL (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 13 | locked_audit_anchors / test_07_accept_older_valid_anchor | FAIL (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 14 | locked_audit_anchors / test_16_verify_overwrite_behavior | FAIL (Fixture failure) | A; old fixture seed fails; current anchor controls verified. |
| 15 | locked_broad_gateway / test_06_positive_broad_yolo_activation_and_real_job_admission | FAIL (Obsolete contract) | V7 02/03/06, U native execution/network/restart; retired Broad selector. |
| 16 | locked_broad_gateway / test_07_positive_broad_yolo_grants_host_filesystem_access | FAIL (Obsolete contract) | V7 02/03/06, U native execution/network/restart; retired Broad selector. |
| 17 | locked_broad_gateway / test_08_model_a_state_directory_masked_inside_sandbox | FAIL (Obsolete contract) | V7 01, U Standard confinement; obsolete Broad masks. Exact descriptor inheritance condition not newly reproduced. |
| 18 | locked_broad_gateway / test_09_model_a_sensitive_user_paths_masked_by_default | FAIL (Obsolete contract) | V7 01, U Standard confinement; obsolete Broad masks. Exact descriptor inheritance condition not newly reproduced. |
| 19 | locked_broad_gateway / test_10_model_a_process_isolation_and_no_new_privs | FAIL (Obsolete contract) | V7 01, U Standard confinement; obsolete Broad masks. Exact descriptor inheritance condition not newly reproduced. |
| 20 | locked_broad_gateway / test_11_model_a_descriptor_leak_prevention_cloexec | FAIL (Obsolete contract) | V7 01, U Standard confinement; obsolete Broad masks. Exact descriptor inheritance condition not newly reproduced. |
| 21 | locked_broad_gateway / test_12_positive_broad_yolo_network_access_to_controlled_tcp_server | FAIL (Obsolete contract) | V7 02/03/06, U native execution/network/restart; retired Broad selector. |
| 22 | locked_broad_gateway / test_14_positive_broad_yolo_mode_persists_across_restart | FAIL (Obsolete contract) | V7 02/03/06, U native execution/network/restart; retired Broad selector. |
| 23 | locked_durable_jobs / test_08_cancel_kills_child_process_tree | FAIL (Fixture failure) | J; scoped heartbeat/native PID cancellation. |
| 24 | locked_full_file_tools / test_02_legacy_scoped_yolo_remains_scoped | FAIL (Obsolete contract) | V7 01/02, P, U migration without elevation. |
| 25 | locked_full_file_tools / test_03_full_can_read_synthetic_file_outside_client_root | FAIL (Obsolete contract) | V7 02 actual native read/write/patch. |
| 26 | locked_full_file_tools / test_04_full_can_write_synthetic_file_outside_client_root | FAIL (Obsolete contract) | V7 02 actual native read/write/patch. |
| 27 | locked_full_file_tools / test_05_full_can_apply_patch_outside_client_root | FAIL (Obsolete contract) | V7 02 actual native read/write/patch. |
| 28 | locked_full_file_tools / test_06_full_respects_actual_unix_permissions | FAIL (Obsolete contract) | V7 02 ordinary UID native access; exact DAC denial not newly reproduced. |
| 29 | locked_full_file_tools / test_07_revoked_full_client_loses_new_operation_admission | FAIL (Obsolete contract) | V7 03/04, O, U live downgrade/disable/replay. |
| 30 | locked_migration_safety / test_02_disabled_remains_disabled | FAIL (Obsolete contract) | V7 03, O, U disabled recovery to Standard. |
| 31 | locked_migration_safety / test_03_existing_yolo_remains_scoped | FAIL (Obsolete contract) | V7 01/02, P, U migration without elevation. |
| 32 | locked_migration_safety / test_04_existing_yolo_remains_offline | FAIL (Obsolete contract) | V7 01/02, P, U migration without elevation. |
| 33 | locked_migration_safety / test_09_explicit_mode_upgrade_is_required | FAIL (Obsolete contract) | V7 02/03, O, U explicit native confirmation. |
| 34 | locked_migration_safety / test_10_new_broad_yolo_remains_disabled | FAIL (Obsolete contract) | V7 01/02, P, U migration without elevation. |
| 35 | locked_migration_safety / test_11_downgrade_to_standard_works | FAIL (Obsolete contract) | V7 03/04, O, U live downgrade/disable/replay. |
| 36 | locked_migration_safety / test_13_interrupted_authorization_update_quarantines_policy | FAIL (Obsolete contract) | V7 08, O, U interrupted recovery. |
| 37 | locked_migration_safety / test_14_replayed_old_authorization_cannot_restore_revoked_mode | FAIL (Fixture failure) | V7 04, U actual stale authorization replay. |
| 38 | locked_mode_suites / test_01_sec01_cli_un_disable_transition_and_no_remote_path | FAIL (Obsolete contract) | V7 03, O, U disabled recovery to Standard. |
| 39 | locked_mode_suites / test_03_yolo_mode_protected_paths_masked_invisible | FAIL (Obsolete contract) | V7 01, U Standard confinement; obsolete Broad masks. Exact descriptor inheritance condition not newly reproduced. |
| 40 | locked_mode_suites / test_04_yolo_mode_network_allowed | FAIL (Obsolete contract) | V7 01/02, U native network and OS-user execution; obsolete Broad/FULL; exact ambient persistence action not newly reproduced. |
| 41 | locked_mode_suites / test_05_full_mode_no_sandbox_nothing_masked | FAIL (Obsolete contract) | V7 01/02, U native network and OS-user execution; obsolete Broad/FULL; exact ambient persistence action not newly reproduced. |
| 42 | locked_permanent_permissions / test_01_set_full_mode_with_confirm_full_succeeds | FAIL (Obsolete contract) | V7 02/03, O, U explicit native confirmation. |
| 43 | locked_permanent_permissions / test_02_full_mode_persists_across_gateway_process_restart | FAIL (Obsolete contract) | V7 03/06, U restart persistence; reboot-specific behavior remains deployment evidence. |
| 44 | locked_permanent_permissions / test_03_permitted_tools_work_in_recreated_session_after_restart | FAIL (Obsolete contract) | V7 03/06, U restart persistence; reboot-specific behavior remains deployment evidence. |
| 45 | locked_permanent_permissions / test_04_simulated_reboot_preserves_full_authorization | FAIL (Obsolete contract) | V7 03/06, U restart persistence; reboot-specific behavior remains deployment evidence. |
| 46 | locked_permanent_permissions / test_06_no_periodic_renewal_required | FAIL (Obsolete contract) | V7 03, O explicit persisted authorization; exact long-duration/credential-expiry separation not newly reproduced. |
| 47 | locked_permanent_permissions / test_07_no_background_revocation_or_automatic_downgrade | FAIL (Obsolete contract) | V7 03, O explicit persisted authorization; exact long-duration/credential-expiry separation not newly reproduced. |
| 48 | locked_permanent_permissions / test_09_explicit_local_disable_takes_effect | FAIL (Obsolete contract) | V7 03/04, O, U live downgrade/disable/replay. |
| 49 | locked_permanent_permissions / test_11_disabled_client_reset_restores_standard_not_full | FAIL (Obsolete contract) | V7 03, O, U disabled recovery to Standard. |
| 50 | locked_permanent_permissions / test_12_distinguish_mode_persistence_from_credential_expiry | FAIL (Obsolete contract) | V7 03, O explicit persisted authorization; exact long-duration/credential-expiry separation not newly reproduced. |
| 51 | locked_permanent_permissions / test_14_full_mode_unconfined_direct_file_tools_matrix | FAIL (Obsolete contract) | V7 02 native read/write/patch; exact entire old matrix not newly reproduced. |
| 52 | locked_permanent_permissions / test_17_broad_yolo_persistence_when_active | FAIL (Obsolete contract) | V7 03/06, U restart persistence; reboot-specific behavior remains deployment evidence. |
| 53 | locked_persistence_policy / test_08_full_mode_ambient_persistence_risk | FAIL (Obsolete contract) | V7 01/02, U native network and OS-user execution; obsolete Broad/FULL; exact ambient persistence action not newly reproduced. |
| 54 | locked_three_modes / test_01_legacy_scoped_yolo_migrates_to_standard_with_extra_roots | FAIL (Obsolete contract) | V7 01/02, P, U migration without elevation. |
| 55 | locked_three_modes / test_02_mode_set_interface_and_full_confirmation | FAIL (Obsolete contract) | V7 02/03, O, U explicit native confirmation. |
| 56 | locked_three_modes / test_03_disabled_client_state_independent_from_mode | FAIL (Obsolete contract) | V7 03, O, U disabled recovery to Standard. |
| 57 | locked_three_modes / test_04_three_modes_containment_and_isolation_contract | FAIL (Obsolete contract) | V7 01/02/03 confinement and native confirmation; U live downgrade. |
| 58 | locked_three_modes / test_05_mode_persistence_across_gateway_restarts | FAIL (Obsolete contract) | V7 03/06, U restart persistence; reboot-specific behavior remains deployment evidence. |
| 59 | locked_three_modes / test_06_yolo_enable_refused_under_new_interface | FAIL (Obsolete contract) | L legacy rejection with unchanged policy/audit. |
| 60 | locked_yolo_service / test_01_persistent_per_client_yolo_lifecycle | FAIL (Obsolete contract) | V7 03/04, O, U live downgrade/disable/replay. |
| 61 | locked_yolo_service / test_03_filesystem_behavior_root_escape_vs_containment | FAIL (Obsolete contract) | V7 01/02/03 confinement and native confirmation; U live downgrade. |
| 62 | locked_yolo_service / test_04_strict_client_isolation | FAIL (Obsolete contract) | V7 04, P, U isolation. |
| 63 | locked_yolo_service / test_05_immediate_policy_updates_without_daemon | FAIL (Obsolete contract) | V7 03/04, O, U live downgrade/disable/replay. |
| 64 | locked_yolo_service / test_06_yolo_audit_logging | FAIL (Fixture failure) | N runtime tags/fail-closed verified; all-records tag assertion remains red on both exact releases. |
| 65 | locked_yolo_service / test_11_gateway_launched_job_kernel_isolation | FAIL (Obsolete contract) | V7 01, U Standard confinement; obsolete Broad masks. Exact descriptor inheritance condition not newly reproduced. |
| 66 | step1-durable_goals / test_independent_review_requires_signed_check_and_operator | FAIL | R; generic job grant insufficient for scoped signed reviewer. |

## Additional M8 cases and registry coverage

| Registered item | Raw result / disposition |
| --- | --- |
| run_locked_acceptance.py | Original pinned adapter superseded by verified binding correction; 12/12 controls; actual 330 historical cases 264 green/66 red/0 skip. |
| orchestration_update_compatibility.py | Independent 4/5 and all 14 journal boundaries. test_same_version_downgrade_with_extended_registry_is_rejected expects same-version downgrade; old fixture is 0.9.2-beta versus 0.9.3; identical earlier version refusal per supplied reviewer report. No assertion change. |
| shared_oauth.py | Independent 16/16. |
| oauth_diagnostic_backpressure.py | Independent 2/2. |
| managed_tailnet.py | 7/8 synthetic cases; test_managed_policy_blocks_updater_downgrade diagnostic mismatch on baseline/candidate. Separate supplemental exact-release and baseline controls 2/2: exit 2, binary/policy/aliases preserved. Two real cases deferred below. |
| scoped_orchestration.py | 3/3 pinned replay. |
| m8_paired_benchmark.py | Original inconclusive; fixed 120-pair confirmatory frozen PASS, independent disposition pending. |
| single_binary_upgrade.py | Full nested-manager program deferred; not executed. |
| policy_recovery_service.py | Full nested-manager program deferred; not executed. |
| marketplace_install.py | Auth/CSRF/confirm and synthetic registry/archive/rollback/cancel/skill/recovery 2/2 green. Browser unresolved; two real download cases unexecuted. |
| timeshift.py | Frozen 8/9; test_signed_checkpoint_restore_restart_and_clear red (inventory expects process_resize/process_input/shell_reset/process_start/shell_status); independent report identical baseline failure; current 9/9 independent, exact inventory assertions retained. |
| upstream_workspace_jobs.py | Frozen 1/3; test_invalid_workspace_policy_still_rejected and test_job_policy_live_grants_and_restart both red (89 vs 94 inventory); same baseline per reviewer. Current 3/3 independent, invalid policy/live grants/restart exact inventory assertions retained. |
| source/tests/durable_goals.py | 11/11 pinned replacement. |
| source/tests/goal_runner.py | 13/13 pinned replacement. |
| takeover-evidence/independent_scoped_probe.py | 2/2 pinned reviewer probe. |

## Phase 4 deployment acceptance cut line

Seven explicit deferrals requested by owner, subject to independent scope acceptance, never counted as passes or skips. Must execute before any production promotion on exact promotion candidate and applicable legacy artifacts.

| Exact case | Reason and required Phase 4 exit |
| --- | --- |
| managed_tailnet / test_real_daemon_starts_and_cleans_up_before_authentication | Private namespace preflight shows actual tailscaled UID 65534, bwrap UID 65534 (root unmapped), no manager/cgroup mount. No daemon launch; preserve ownership checks. In isolated guest with trusted root-owned distro executable, UID1000 and empty state, no login/public route, test real MagicDNS refusal, stale socket cleanup and lease release. |
| managed_tailnet / test_real_systemd_preflight_namespace | Real private manager/cgroup required, no host transient units. In disposable guest verify exact frozen missing/stale attestation refusal, checked path reaches unauthenticated refusal, zero daemon survivors. |
| single_binary_upgrade.py | Real systemd --user stop mcp-gateway.service in finally, fixed port and disposable installation. Private guest/manager, cgroup/DBus/runtime/home, exact old/new bundles, no host bus or sockets; full frozen migration, reinstall, failed-start alias rollback and foreign symlink refusal. |
| policy_recovery_service.py | Real manager and legacy state recovery; same stop hazard. Full frozen rollback refusal, exact policy/receipt/goal/audit preservation, failed then successful forward recovery and authenticated readiness in isolated guest. |
| marketplace_install / test_browser_marketplace_ui_and_live_preview_reload | Initial isolated run missed /opt/brave-origin-bin executable required by wrapper. Read-only package mount corrected that, private profile/net and Chromium sandbox intact. Fresh candidate reaches Page.navigate then dashboard visibility timeout (line 47); baseline page discovery timeout (line 25). Both red but DIFFERENT stages, no proof of successful UI or new code regression. mx5is2co-tt1m24 driver exit 0, per-case exits 1. Run exact frozen browser fixture in compatible isolated guest, diagnose readiness then inventory; no sandbox relaxation. |
| marketplace_install / test_real_rea_and_rust_anything_end_to_end | Real external downloads/execution not authorized in narrow checkpoint. Approved guest, reviewed pinned artifacts and sandbox, no ambient credentials; exact recipe/grant/call/configure/uninstall tests. |
| marketplace_install / test_real_sequential_thinking_reviewed_recipe | Same external provider boundary, approved guest and pinned artifact; verify native/Standard exposure and explicit grant/call/teardown. |

Fresh namespace preflight and raw browser receipts: ../phase2-final-isolation/{results.json,browser-preflight.log,daemon-preflight.log,candidate-browser.log,baseline-browser.log}. Prior synthetic managed/marketplace evidence remains unchanged. No live service restart, VM launch, package install, download or privileged operation.

## Certification gate

Independent reviewer must accept 120-pair confirmation, individual historical and surviving-invariant dispositions (including N audit staging metadata) and seven deployment deferrals before recording exact-ELF PASS in HANDOFF.md and STATUS.md. Scope disposition is not self-certification. No Phase3A yet. No new production defect demonstrated; no Rust repair justified. If surviving applicable invariant remains open, identify concrete gap. Preserve all strict gates and Phase4 promotion boundary.
