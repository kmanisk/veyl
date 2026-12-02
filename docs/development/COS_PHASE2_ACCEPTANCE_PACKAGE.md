# Phase 2 independent acceptance package

## SEC-04 audit attribution correction — 2026-12-02

Preserved independent final verdict as docs-only e1c81d4de708d96b51417b7caf07d4583b0fcc82: loaded-worker performance and seven Phase 4 deployment deferrals accepted; all historical red assertions retained; concrete remaining SEC-04 all-records audit mode invariant. No Phase3A, no production promotion. Original old ELF remains immutable, SHA 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91.

Narrow correction: MutationJournal carries admitted ExecutionMode rather than legacy bool; audit sink derives canonical mode using existing audit_mode mapping (Standard standard/false; native Yolo native_yolo/true; legacy persistent legacy_scoped_yolo/true; Broad broad_yolo/true). Disabled/requested are rejected. All live mutation intent/outcome records, including durable stage records and Standard-only project checkpoint/CoS patch/image journals, receive explicit fields before sealing. No permission/admission changes, StageProof/schema/version changes or old ledger rewriting. Separate stage_cleanup recovery event remains based on original verified proof, not inferred mode after revocation; legacy record APIs unchanged. No new dependencies or unsafe. Files: src/tools/mutation.rs, src/security/audit.rs, src/security/audit/ledger.rs and tests/mutation_audit_modes.py only, plus docs.

RED: two new direct native/Standard write/patch attribution cases failed on exact old release (mx5km3uo-ms1yw9 exit 1, red.log), missing yolo field on verified stage. First corrected candidate 7ae5585815e858bf87064ed41a3c18e7ead0bc3e43061601a4b4420bde92effd and hook 1864c6bc2bf90aef3b3ef5da7db012a4db9c5aa9988e382ba514a4b9e18a17ac passed affected matrix mx5koh6t-h47oao exit 0 and legacy/V7 tests, but first matched allocator gate mx5kxts0-lwum1a exit 1: capture 2112, restore 5701 (+26), batch10815, auto3308. Preserve entire first run at ../phase2-audit-attribution-first/ (artifact paths relocated from original directory; first probe a5351850e5fc8ce1c25783d14b087986a0c316f504d6a7454a953e59295ca0b4 remains separate). No threshold change. Repaired directly attributable allocation increase by borrowing mode metadata until verified ledger snapshot acquired, then materializing both fields before existing hash seal/append; no change to canonical persisted encoding or fsync/recovery. Revised exact instrumented probe 9be6c5ac5aac1a92acbc77d0cf125a3baea3c2e4a76a86d10fedab04d4c60665 at ../allocator-phase2-audyy-preview/veyl, matched length and same old 2A probe, exact four-file instrumentation diff. Revised 42 paired capture/restore +18 each batch/auto, mx5l37nl-jcsdec exit 1 solely because one old baseline capture sample measured 2103 while candidate 2112; all candidate captures 2112, all revised restores 5675, batch10815, auto3308; restore/batch/auto zero positive paired delta, all four maxima equal ceilings. Original 42-pair retained baseline values all2112. One fixed 42-pair diagnostic replay with unchanged script and binaries, no exclusions/threshold change, preserves prior reference observation: capture all2112 both, restore max5675 both (candidate min5291), zero positive per-pair regression; diagnostic strict pass. Full raw second report remains red under pairwise comparison, not erased; no demonstrated new capture-code regression (capture code unchanged), reviewer must dispose baseline variation. No repeat of accepted loaded-worker/read-only benchmark; older accepted results refer to prior exact ELF, no claim remeasured on new one.

Rebuilt final correction release 9a5d7eeec6b1c744d247766787211a591ed19d0fc42c5f8180f14ce5acc96fda at ../phase2-audit-attribution/release/veyl (unmodified guarded release profile, no test-hooks or allocator instrumentation); hook ELF dc80255e2e3184ca7c8a730697360450f4c1605da0e8521093b1d66354c8a384 at ../phase2-audit-attribution/hooks/veyl. Guarded build fingerprint ca34ee7ff116f2552cc1f0e653fa02be6920fe69ccc73582318f80e03d45e4ba. Fresh verification mx5l88sc-oi7ekl: new release 4/4 (native/Standard write and patch, read runtime tags, audit-unavailable denial unchanged target/ledger, no stages); hook build 8/8 incl actual SIGKILL before rename in four native/Standard write/patch combinations, exact pending intent mode, restart cleanup after native revoke, unchanged original target/ledger prefix and verified chain; Rust release 23 focused cases (5 journal, 13 mutation/operator, 3 ledger/chain, 2 legacy stage recovery) all zero ignored; affected release 65/65 (checkpoint26, TimeShift9, CoS patch10, provider8, CodeMode6, image6); affected hook 78/78 (39/11/9/9/10); normal/release warning-denied Clippy exit0, unchanged frozen V7 8/8 bound to new ELF; fresh REA PIE/NX/full RELRO/stack-protector/no RPATH/RUNPATH, FORTIFY unknown/CET disabled. Existing frozen identities 56/56. New unit test checks old ledger prefix, exact mapping of all four modes, deny disabled/requested without append. Evidence ../phase2-audit-attribution/{stages.json,extra-stages.json,mode-release.log,mode-hooks.log,allocator-summary.json,allocator-text-diagnostic-summary.json,allocator-text-diagnostic-plan.json,allocator-text-diagnostic.log,build-fingerprint.txt,release.cargo.jsonl,hooks.cargo.jsonl,current-mode-v7/report.json,rea-*.log}. All targeted commands in retained run.py/extra-run.py. Not a fresh entire Phase2 matrix; reviewer requested affected-invariant delta. Do not mark original frozen legacy selector-based assertions as passed. Independent reviewer to reproduce new SEC-04 controls, check exact new source/ELF and ledger compatibility, accept diagnostic allocation evidence, then record final independent verdict. Accepted loaded performance and seven deployment deferrals remain recorded; Phase3A blocked pending independent PASS, no production changes.

## Final narrow Phase 2 scope checkpoint — 2026-12-02

See [COS_PHASE2_FINAL_DISPOSITION.md](COS_PHASE2_FINAL_DISPOSITION.md): all 66 historical raw failures individually matched to prior dispositions/current coverage, all 15 M8 registry roles, seven explicit proposed Phase 4 deployment deferrals. Previous predefined 120-pair loaded benchmark frozen PASS (p50 upper 1.04787285, p95 upper 1.06785038); original inconclusive retained, no further replay. Fresh read-only browser package mount corrected missing executable but candidate and baseline remain red at DIFFERENT readiness stages (dashboard visibility/page discovery). Private daemon preflight confirms UID65534 root mapping and no real manager/cgroup. Real deployment tests deferred, not passed. Current unified_yolo 8/8; supplemental strict native audit all-record tagging assertion fails identically on both exact releases (staging metadata lacks mode). Separate runtime mode tags, chain verify and audit-unavailable mutation denial controls succeeded on both. Initial missing-overwrite probe failure retained. No production source/test/pin change. Independent certification PARTIAL pending reviewer acceptance of historical/surviving-invariant dispositions, fixed 120-pair confirmation and deployment scope. No Phase3A implementation or promotion.

Prepared 2026-12-02. **UNVERIFIED BY AN INDEPENDENT PARTY.** This is a reproducible handoff, not an independent acceptance result. No Phase 3 implementation before a separate ChatGPT reviewer records an explicit Phase 2 PASS in HANDOFF.md. Prior local same-agent evidence is useful but cannot self-certify. Owner's RSS decision is [COS_RSS_BUDGET.md](COS_RSS_BUDGET.md); the measured regression remains in the record.

## Immutable subject and local evidence

- Implementation commit: f368889d4e0a27cbd77b2ad7f404c610ea42d38c (tree d8a30ddaf316696a1c3507925b697dfd8a057aab); baseline v0.9.3 9c1c030b03c917e8d2bdf0373dfbf479ef793cc7. Documentation commits beginning with d61ea5b5b9886857c6c4d2e20f8fb39202c9d7d8 do not change build inputs. Verify the diff rather than assuming it.
- Candidate root on the development host: $HOME/.local/share/veyl-development/candidates/cos-project-checkpoints, source subdirectory source. Exact uninstrumented release phase2d-clean/veyl (identical to phase2d-strict/veyl): 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91. Hook-only phase2d-clean-hooks/veyl: 1d262ee9965fb7109e5fbf12e7845bdea3a69b7a929abdb8ccf55eb6bc535a75. No production installation.
- Build-time complete tracked source manifest phase2-clean-verification/SOURCE_SHA256SUMS: b7ca75254ed73ff89ac61a2048e5c366e61063f50604fc776c1cbf03cbcbe432. Guarded compilation-input fingerprint df9f860f642eda664d7e4128f0ce8ed41b521e35840f931a0cb6cf1ae2431c99. build-context.json records the cache-validated release artifact and the freshly compiled hook artifact, clean before/after.
- Matched rebuilt v0.9.3 phase2-matched-baseline/veyl: b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5. Rust/Cargo 1.100.1, Cargo config SHA-256 2331387b98cea4e6b84551d8f0ce7402e913d24fefbe1bd40b57f505d94d65e2, no flag environment overrides. Never change build flags/profile to meet a metric.
- Development-only allocator reference allocator-phase2-sessx-preview/veyl (2A instrumented): 7ad9db1e135091da0e99cbd005332ca2cc9e7e61ca6956b640f2efafe5fbcd4c; candidate allocator-phase2-imgxx-preview/veyl: ba43e5a7ea414a189dcb46c04bb708346d09f8ba80008cf71d64f179f8cc79ba. Never substitute either probe for release. Probe copy differs from production in exactly src/main.rs, src/checkpoint_allocator_probe.rs, src/tools/project_checkpoint.rs and src/tools/project_checkpoint_batch.rs.
- Evidence: phase2-clean-verification/{build-context.json,recovered-rust-clippy.json,stages.json,matrix-comparison.json,allocator-summary.json,footprint.log,footprint-summary.json,rss-attribution.jsonl,rss-attribution-summary.json,final-post-edit.json}, Cargo JSONL receipts, REA logs, and phase2-clean-matrix/results.json plus all suite logs. Earlier failed fixture/runner and permissive decoder receipts remain retained. Local matrix wrapper mx4s2cmo-qxe8vb exit 0, Rust/Clippy mx4r80sa-am2w4v exit 0, post-edit mx4sl18z-gtd5gv exit 0. These are not independent verifier jobs.

| Required check | Prior local evidence | Independent status |
|---|---|---|
| Source, binary identity, pinned harness and fixtures | Clean commit, exact ELF hashes, manifests | Unverified by an independent party |
| Rust release and normal/release Clippy | 192 passed, 0 failed/ignored; Clippy 0/0 | Unverified by an independent party |
| Release Python and dashboard | 120 + 6, one crash-only command case exercised below | Unverified by an independent party |
| Checkpoint/provider-turn/patch/command/session hooks, twice | 39/9/11/11/7 each round | Unverified by an independent party |
| 2B structured Code Mode | 2 Rust, 6 release, 9 hooks each round | Unverified by an independent party |
| 2C human request/status | 2 Rust, 5 release, 9 hooks each round | Unverified by an independent party |
| 2D PNG export | 3 Rust, 6 release, 10 hooks each round | Unverified by an independent party |
| All crash hooks and scoped receipts | 105 + 105, scoped 2, no skips | Unverified by an independent party |
| Locked acceptance, applicable supplemental reviewer contracts | Pins checked only in this packaging step; no new locked execution | Unverified by an independent party |
| Allocator | 2112/5675/10815/3308 B, zero regression | Unverified by an independent party |
| ELF hardening / source audit / no strays | Required flags intact; no new unsafe, manifests unchanged | Unverified by an independent party |
| File-read TOST +/-10% | 0.9691004, 90% CI [0.9010993,1.0422333] | Unverified by an independent party |
| Footprint reporting | RSS 11150/12170 KiB; startup median 0.992/1.114 ms; 12-pair smaps attribution | Unverified by an independent party |

2A direct counts in the final matrix: read/find 9, patch 10, command 10, session 5 = 34 release; 29 hooks per round (patch 11, command 11, session 7). 2B/2C/2D are included in the totals, not additional. Rust 53 library +117 binary +3 parity/NightShift +9 operator +6 onboarding +4 mutation; zero ignored. Release matrix all suites: cos_commands 10 executed/1 explicitly crash-only skip; provider_turns 8; prior OAuth replay 1; project_checkpoints 26; timeshift 9; product_features 9; view_image 4; oauth_view_image 2; workspace_dashboard 2; oauth_scope_reauthorize 1; oauth_upstreams 3; upstream_oauth_scopes 1; cos_read_find 9; upstream_workspace_jobs 3; cos_apply_patch 10; cos_sessions 5; cos_code_mode 6; cos_human_requests 5; cos_image_export 6; dashboard Python 1 and Node 5 separate. This is the established scoped release matrix, not every Python file in the repository.

## Independent reviewer procedure (not executed by this packaging step)

Use a new ChatGPT review context/role with BridgeDev; inspect implementation diff and receipts rather than trusting this document. Run all host commands through the unprivileged BridgeDev path, beginning every invocation with the UID-1000 guard. Read live AGENTS.md, AGENT_RULES.md, SPEC.md, system/project context and the independent laboratory rules. Do not change locked files, pins, historical fixtures, active services, permissions, dependencies, build flags, version, or main. No sudo/root controller or ownership bypass. No production credentials, networking beyond authorized disposable loopback fixture peers, real systemd/service operations, destructive host tests or publishing. If a required locked test cannot be safely run, record the exact blocker and keep acceptance incomplete. Use the guarded Cargo wrapper, serial builds and sufficient disk space. Retain raw logs and actual exits; do not hide skips, vacuous assertions, timeout or fixture failures. Do not certify based on matching hashes alone.

### 1. Fresh isolated checkout, provenance and build

Run in one UID-guarded shell or carry the printed absolute RUN path across guarded invocations. The reviewer owns the scratch directory, never overwrites the historical evidence. These commands are the prescribed replay, not an assertion they were executed.

~~~sh
test "$(id -u)" = 1000 || exit 77
set -euo pipefail
umask 077
ROOT="$HOME/.local/share/veyl-development/candidates/cos-project-checkpoints"
IMPL=f368889d4e0a27cbd77b2ad7f404c610ea42d38c
BASE=9c1c030b03c917e8d2bdf0373dfbf479ef793cc7
RELEASE_SHA=10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91
HOOK_SHA=1d262ee9965fb7109e5fbf12e7845bdea3a69b7a929abdb8ccf55eb6bc535a75
agent-context system >/dev/null
RUN="$(mktemp -d "$HOME/.local/share/veyl-development/candidates/phase2-independent-XXXXXXXX")"
printf 'Review root: %s\n' "$RUN"
git -C "$ROOT/source" worktree add --detach "$RUN/source" "$IMPL"
cd "$RUN/source"
test "$(git rev-parse HEAD)" = "$IMPL"
test -z "$(git status --porcelain)"
git diff --check "$BASE" HEAD
git diff --exit-code "$BASE" -- Cargo.toml Cargo.lock
sha256sum -c "$ROOT/phase2-clean-verification/SOURCE_SHA256SUMS"
printf '%s  %s\n' "$RELEASE_SHA" "$ROOT/phase2d-clean/veyl" \
  "$HOOK_SHA" "$ROOT/phase2d-clean-hooks/veyl" | sha256sum -c -
rustc -vV
cargo -V
sha256sum "$HOME/.cargo/config.toml"
python3 -B tests/guarded_cargo.py test --release 2>&1 | tee "$RUN/rust-release.log"
python3 -B tests/guarded_cargo.py clippy --all-targets -- -D warnings 2>&1 | tee "$RUN/clippy.log"
python3 -B tests/guarded_cargo.py clippy --release --all-targets -- -D warnings 2>&1 | tee "$RUN/clippy-release.log"
~~~

Check 192 Rust cases and zero ignored, all exits. Run independent release and hook builds with guarded Cargo, capture --message-format=json-render-diagnostics to new receipts, copy ONLY the unique compiler-artifact executable whose manifest path is that checkout's Cargo.toml, target name veyl and kind bin, and inspect its exact features. Example function (called from source root):

~~~sh
build_exact() {
  dest="$1"; shift
  mkdir -p "$(dirname "$dest")"
  test ! -e "$dest"
  python3 -B tests/guarded_cargo.py build --release --bin veyl "$@" \
    --message-format=json-render-diagnostics > "$dest.cargo.jsonl" 2> "$dest.build.log"
  python3 -B - "$dest" "$@" <<'PY'
import json,sys,shutil,hashlib
from pathlib import Path
dst=Path(sys.argv[1])
rows=[json.loads(x) for x in Path(str(dst)+".cargo.jsonl").read_text().splitlines()]
assert any(r.get("reason")=="build-finished" and r["success"] for r in rows)
hits=[r for r in rows if r.get("reason")=="compiler-artifact"
      and r.get("target",{}).get("name")=="veyl" and "bin" in r["target"]["kind"]
      and r.get("executable") and Path(r["manifest_path"]).resolve()==Path("Cargo.toml").resolve()]
assert len(hits)==1
r=hits[0]
assert ("test-hooks" in r["features"])==("test-hooks" in sys.argv[2:])
shutil.copy2(r["executable"],dst)
print(dst,hashlib.sha256(dst.read_bytes()).hexdigest(),"fresh",r["fresh"])
PY
}
build_exact "$RUN/rebuilt/veyl"
build_exact "$RUN/rebuilt-hooks/veyl" --features test-hooks
sha256sum "$RUN/rebuilt/veyl" "$RUN/rebuilt-hooks/veyl"
~~~

If a rebuild differs, investigate compile-path/toolchain/config differences, preserve both identities, and do not substitute an unverified ELF or assert byte reproducibility. The pinned exact candidate remains the required release test subject. Use the fresh independent source's tests with exact retained ELF copies; separately record any rebuild mismatch as an unresolved provenance issue until explained and verified. Check unchanged source manifest before/after; check both production crate roots and monitor forbid unsafe code, no new unsafe or probe in release.

### 2. Complete release and hook matrix, twice for crash suites

Copy and verify the pinned external replay inputs listed below into the new scratch root, retaining their relative paths; never change the locked originals. The pinned matrix runner selects phase2d-clean/veyl and phase2d-clean-hooks/veyl relative to its own directory and refuses an existing output directory. Run from the fresh source checkout.

~~~sh
mkdir -p "$RUN/phase2d-clean" "$RUN/phase2d-clean-hooks" \
  "$RUN/allocator-phase1-reaudit-source/tests" "$RUN/batch-prune-source/tests"
cp -p "$ROOT/phase2d-clean/veyl" "$RUN/phase2d-clean/veyl"
cp -p "$ROOT/phase2d-clean-hooks/veyl" "$RUN/phase2d-clean-hooks/veyl"
cp -p "$ROOT/phase2_clean_matrix.py" "$RUN/"
cp -p "$ROOT/allocator-phase1-reaudit-source/tests/upstream_oauth_scopes.py" \
  "$ROOT/allocator-phase1-reaudit-source/tests/product_features.py" \
  "$RUN/allocator-phase1-reaudit-source/tests/"
cp -p "$ROOT/batch-prune-source/tests/product_features.py" "$RUN/batch-prune-source/tests/"
printf '%s  %s\n' "$RELEASE_SHA" "$RUN/phase2d-clean/veyl" \
  "$HOOK_SHA" "$RUN/phase2d-clean-hooks/veyl" | sha256sum -c -
# Check copied script and fixture hashes against the pinned inputs below before execution.
python3 -B "$RUN/phase2_clean_matrix.py" | tee "$RUN/matrix.log"
python3 -B - "$ROOT/phase2-clean-matrix/results.json" "$RUN/phase2-clean-matrix/results.json" <<'PY'
import json,sys
a,b=(json.load(open(p)) for p in sys.argv[1:])
def index(rows):
    return {r["suite"]:(r["exit"],r["ran"],r["skipped"],r.get("count_ok",True)) for r in rows}
assert len(a)==len(b)==38 and index(a)==index(b)
assert all(r["exit"]==0 and r.get("count_ok",True) for r in b)
assert sum(r["ran"] for r in b if r["suite"].startswith("hook_"))==210
assert sum(r["ran"]-r["skipped"] for r in b if not r["suite"].startswith(("hook_","dashboard_")) and r["suite"]!="scoped_receipts")==120
print("38 suite receipts match")
PY
~~~

The runner explicitly invokes tests/project_checkpoints.py with VEYL_PROJECT_CHECKPOINT_TEST_HOOK=1 (39), provider_turns.py with VEYL_PROVIDER_TURN_TEST_HOOK=1 (9), cos_apply_patch.py with VEYL_COS_PATCH_TEST_HOOK=1 (11), cos_commands.py with VEYL_COS_COMMAND_TEST_HOOK=1 (11), cos_sessions.py with VEYL_COS_SESSION_TEST_HOOK=1 (7), cos_code_mode.py with VEYL_CODE_MODE_TEST_HOOK=1 (9), cos_human_requests.py with VEYL_HUMAN_REQUEST_TEST_HOOK=1 (9), cos_image_export.py with VEYL_IMAGE_EXPORT_TEST_HOOK=1 (10), twice, using the exact hook ELF via MCP_GATEWAY_BIN. It runs scoped_pin_recovery.py with VEYL_CONTINUATION_CRASH_TEST=1 once (2), and dashboard Python once and node --test --test-reporter=tap tests/dashboard_goal_orchestration.mjs once (5). Inspect logs and assertions; do not treat count matching as sufficient. Explicitly review negative controls and real SIGKILL boundaries for each milestone, cross-client/session identity, unverified provider turns, child cleanup, usage isolation and terminal state. Verify strict PNG repaired-truncation/CRC/Adler and oversized-input tests; first permissive JPEG/WebP/PNG ELF was rejected. Do not silently accept broader formats. Review known CoS deviations in the audit doc and 2B/2C/2D limitations.

### 3. Independent locked suites

The historical trusted harness is bound to a specific Git directory (inspect live harness/acceptance.py and lab AGENTS.md). Do not point it at canonical main or change its authority pins to force acceptance. The existing receipt-bound adapter documented in M8_LOCKED_HARNESS.md prepares fresh artifacts and compiles pinned Rust test sources; the reviewer must inspect the adapter and independently verify its binding before use. This adapter is not itself independent certification. The 28 legacy + 10 Step 1 + three-mode pins below are actual checked hashes. The M8 pending registry is separate; its 15 entries are pinned, not approved/executed by this packaging turn. The historical Step 1 driver is a pin and checkpoint-specific; never replace its hardcoded subject or pretend its execution certifies this release.

~~~sh
python3 -B -c 'import sys; sys.path.insert(0,"tests"); import run_locked_acceptance as a; print(tuple(map(len,a.verify_pins())))'
python3 -B tests/prepare_locked_artifacts.py "$RUN/locked-prepared"
python3 -B tests/run_locked_acceptance.py "$RUN/locked-prepared" "$RUN/locked-receipts" \
  --release "$RUN/phase2d-clean/veyl" --release-sha256 "$RELEASE_SHA"
~~~

Verify the full receipt, no skips/ignored, per-suite nonzero case counts, raw child exit, artifacts/pins/source unchanged. Locked Rust and audit-chain fixtures use the receipt-bound debug/hook artifacts by design, legacy Python uses exact release. Separate reviewer must inspect the M8 registry and reviewer-specific pending/replacement contracts; run applicable independently pinned fixtures against the exact candidate with correct isolation and recorded arguments, or explicitly report any unsafe/unavailable/superseded contract and hold acceptance until resolved by owner. Do not silently promote pending registry to accepted or omit a required gate. In particular historical frozen inventory assertions may conflict with new opt-ins; preserve locked assertions, report actual mismatch rather than editing them. No locked execution was performed during package creation.

### 4. Allocator and REA

Copy pinned preparation/probe/benchmark scripts to the scratch root. Verify hashes below. Prepare the allocator copy from the exact source; only its isolated src/main.rs changes forbid to deny with a narrowly allowed instrumentation module. Never do this in the candidate source. Rebuild with the same guarded release invocation, record its own artifact receipt/hash. The two allocator executable paths have equal byte lengths. Reference measurement is the retained 2A instrumented ELF, not v0.9.3, matching the established allocation ceilings. Check reference hash and byte-level four-file isolation, unchanged manifests, instrument marker absent from exact release.

~~~sh
cp -p "$ROOT/prepare_phase2_final_allocator.py" "$ROOT/checkpoint_allocator_probe_v2.rs" \
  "$ROOT/binary_gated_text_allocator_benchmark.py" "$ROOT/batch_prune_benchmark.py" \
  "$ROOT/auto_capture_allocator_benchmark.py" "$RUN/"
python3 -B "$RUN/prepare_phase2_final_allocator.py"
mkdir -p "$RUN/allocator-phase2-sessx-preview"
cp -p "$ROOT/allocator-phase2-sessx-preview/veyl" "$RUN/allocator-phase2-sessx-preview/veyl"
cd "$RUN/allocator-phase2-imgxx-source"
build_exact "$RUN/allocator-phase2-imgxx-preview/veyl"
cd "$RUN/source"
A="$RUN/allocator-phase2-sessx-preview/veyl"
B="$RUN/allocator-phase2-imgxx-preview/veyl"
printf '%s  %s\n' 7ad9db1e135091da0e99cbd005332ca2cc9e7e61ca6956b640f2efafe5fbcd4c "$A" | sha256sum -c -
python3 -B -c 'import os,sys; assert len(os.fsencode(sys.argv[1]))==len(os.fsencode(sys.argv[2]))' "$A" "$B"
python3 -B "$RUN/binary_gated_text_allocator_benchmark.py" "$A" "$B" > "$RUN/allocator-text.jsonl"
python3 -B "$RUN/batch_prune_benchmark.py" "$A" --allocator > "$RUN/allocator-batch-baseline.jsonl"
python3 -B "$RUN/batch_prune_benchmark.py" "$B" --allocator > "$RUN/allocator-batch-candidate.jsonl"
python3 -B "$RUN/auto_capture_allocator_benchmark.py" "$A" > "$RUN/allocator-auto-baseline.jsonl"
python3 -B "$RUN/auto_capture_allocator_benchmark.py" "$B" > "$RUN/allocator-auto-candidate.jsonl"
python3 -B - "$RUN" <<'PY'
import json,sys
from pathlib import Path
root=Path(sys.argv[1])
def rows(name,key):
    return [r for l in (root/(name+".jsonl")).read_text().splitlines() if l.startswith("{") and key in (r:=json.loads(l))]
t=rows("allocator-text","size");assert len(t)==42
for s,cap in [("capture",2112),("restore",5675)]:
    a=[r["baseline"][s]["call_local_delta"] for r in t]
    b=[r["candidate"][s]["call_local_delta"] for r in t]
    assert max(b)<=cap and max(y-x for x,y in zip(a,b,strict=True))<=0
    print(s,max(a),max(b),cap)
for s,cap in [("batch",10815),("auto",3308)]:
    a=rows("allocator-"+s+"-baseline","file_bytes")
    b=rows("allocator-"+s+"-candidate","file_bytes")
    assert len(a)==len(b)==18 and [r["file_bytes"] for r in a]==[r["file_bytes"] for r in b]
    a=[r["call_local_delta"] for r in a];b=[r["call_local_delta"] for r in b]
    assert max(b)<=cap and max(y-x for x,y in zip(a,b,strict=True))<=0
    if s=="auto":assert len(set(b))==1
    print(s,max(a),max(b),cap)
PY
rea inspect-binary-hardening "$RUN/phase2d-clean/veyl" --json --full-output --no-retain > "$RUN/hardening.json"
rea inspect-elf-dependencies "$RUN/phase2d-clean/veyl" --json --full-output --no-retain > "$RUN/elf-dependencies.json"
rea inspect-rust-binary "$RUN/phase2d-clean/veyl" --json --full-output --no-retain > "$RUN/rust-binary.json"
~~~

Review actual hardening fields and exact subject hash: PIE, NX, full RELRO, stack-protector evidence, RPATH/RUNPATH absent. Prior FORTIFY unknown and CET disabled are reported, not new accepted requirements. Confirm no allocator marker in release ELF and no instrumentation source in candidate; check guard/source manifest again.

### 5. Matched footprint and strict read equivalence

Rebuild baseline from exact base archive with identical toolchain/profile/flags and guard, compare hash with original matched baseline. Run serially on CPU 6 with synthetic read-only fixture. Historical footprint script collects 30 balanced AB/BA startup pairs with seed 21757, actual readiness pipes, 500 ms after handshake, 210 groups x40 reads per binary; paired process-cluster log-ratio TOST at alpha .05 with 90% interval inside [0.90,1.10]. Retain all samples, investigate startup spikes, no cherry-picking. Supplement the pinned historical runner with reviewer-owned same-snapshot smaps_rollup reporting (RSS/PSS/Private_Clean for all 30 starts) as described in COS_RSS_BUDGET.md; original smaps attribution has only 12 pairs and is not the new per-milestone 30-pair policy. Freeze and record any supplemental runner hash separately; do not alter pinned scripts or their assertions.

~~~sh
mkdir "$RUN/phase2-matched-baseline-source"
git archive "$BASE" | tar -x -C "$RUN/phase2-matched-baseline-source"
cd "$RUN/phase2-matched-baseline-source"
build_exact "$RUN/phase2-matched-baseline/veyl"
cd "$RUN/source"
sha256sum "$RUN/phase2-matched-baseline/veyl"
cp -p "$ROOT/phase2_clean_footprint.py" "$ROOT/phase2_rss_attribution.py" "$RUN/"
# Verify script hashes, baseline archive identity and build settings before measurement.
python3 -B "$RUN/phase2_clean_footprint.py" > "$RUN/footprint.jsonl"
python3 -B "$RUN/phase2_rss_attribution.py" > "$RUN/rss-attribution.jsonl"
python3 -B - "$RUN/footprint.jsonl" <<'PY'
import json,sys
from pathlib import Path
j=json.loads(Path(sys.argv[1]).read_text().splitlines()[-1])
assert j["pairs"]>=30 and j["cpu"]==6
e=j["summary"]["read_equivalence"]
assert e["samples_each"]>=200 and e["equivalent"] and e["ratio_ci90"][0]>.9 and e["ratio_ci90"][1]<1.1
print(json.dumps(j["summary"],indent=2))
PY
git diff --check "$BASE" HEAD
git diff --exit-code "$BASE" -- Cargo.toml Cargo.lock
test -z "$(git status --porcelain)"
sha256sum -c "$ROOT/phase2-clean-verification/SOURCE_SHA256SUMS"
~~~

The RSS nonincrease boolean in the historical summary is superseded only as an acceptance gate, not deleted or changed. Report absolute and relative RSS, tripwire, PSS, Private_Clean, raw startup distribution and equivalence outcome. Baseline SHA mismatch prevents the historical attribution runner from running; investigate rather than edit expected hashes. No change to governor, caches, services or build profile. Check all owned temporary processes are gone, no stray Cargo/rustc/candidate child; do not kill pre-existing services. Report actual exits and retain final manifest.

## Reviewer deliverable and gate

Record exact independent subject, reviewer identity/context, all raw receipt paths, hashes and negative-control findings, verified applicable locked pins and test counts, independent replay results (including failures and skips), artifact SHA and source manifest, footprint plus strict read equivalence. Check for regressions, tests with vacuous success, stale binaries, accidental permission widening and corrupt/uncertain recovery. If a required suite fails, preserve output, resolve in a separate authorized implementation checkpoint, rerun failed suite and full matrix once; do not edit locked tests. An actual independent PASS must be explicitly recorded in HANDOFF.md for the exact implementation commit before 3A begins. No production approval is implied. If any result remains inconclusive, report incomplete and do not start implementation.

## Frozen external pins and replay inputs

The following list is generated from the live registries and checked against the external files during packaging. It records identity only; no new locked test execution or independent verification of behavior. Legacy and Step 1 + three-mode counts: 39. Separate M8 pending/reviewer-contract pins: 15. Preserve exact registries and their historical role; no self-authored pin replacement. All paths in the locked blocks are relative to the external lab root.

### Legacy, Step 1 and three-mode (39)

~~~text
0b9a680e155b156f65cbbb766dc7e9444bf494aeb45bfb4c43c596a55cdadc9f  acceptance_m1/locked_stdio_acceptance.py
5379e25caf867bd6db739a36fc21bc5c80ac4607b77ed7ebdd488d5122f76dde  acceptance_m1_edge/locked_stdio_edge_acceptance.py
76edbb613950fc66a0fbe9c68bed7d66a19c30a48f2af3d8de4cf1d9378f262b  acceptance_m2_policy/locked_standard_policy.rs
3d5f29e088275ab05ec3f8695e036a7cc5a78dde34a54049a09fb025cc07bcbd  acceptance_m2_http/locked_http_acceptance.py
f6331f44e1b4f08f75f841a04f40430014d0e30494b8b60bcf15f5e7c72a8fbd  acceptance_m2_http_edge/locked_http_security_edge.py
88f268f3cb60c684c037381a4a729a5b995944db15bf252a43b81fe90f8801c2  acceptance_pass2_audit/locked_audit_contract.rs
8b26c330e203b5417357dd72ee90badfb8dceb4c13c90ef70c24550a9ce6ca2e  acceptance_pass2_files/locked_file_mutation.py
de520c15c57cb7a76326a0d4497c85cbe448445f8eece85d70bfe879781b3c20  acceptance_pass2_failclosed/locked_http_audit_failclosed.py
ac5683be0d218381af585332d1a7a62e607deff17ca9d6e1f760f09b647736ba  acceptance_pass2_containment/locked_parent_symlink.py
ec71c4966f2639e34c6bbe7357d78a4b7adca8f38f84dd08ce43ae59dc04ee55  acceptance_pass2_jobs/locked_durable_jobs.py
597bb1e3c5b936941dfee5d1b31271b9607e52c1f29594d561feca1abbe1be70  acceptance_pass2_jobs_limits/locked_output_caps.py
f66070917896e2ef0142b572b061b679ebb0c9b44817404dfba16fa971688dd8  acceptance_pass3_full/locked_full_file_tools.py
1ddbdd458ee67fad49001c31fcba6fd901268a1e5c5448ef14d03c485c11fb52  acceptance_pass3_migration/locked_migration_safety.py
50a2ab4ee8dba45f57229fbd3e6eec60093e604c0498f277f2a554af0026e20b  acceptance_pass3_managed_jobs/locked_managed_job_cleanup.py
521a055916cc36bf70a01ffa1d2d38257293a37cfbd73d1fd6e2d241328cd8ec  acceptance_pass3_broad_yolo/locked_protected_path_blockers.py
c71bfef8ec3c91df8dad055c59603765460ed3abcd9a4d59c28772a40b9518e8  acceptance_pass3_persistence/locked_persistence_policy.py
0207dbe82103e6f403c997bd157d7e73ec3168482eed0d4618d1cc1ed588ff22  acceptance_pass3_protected_cli/locked_protected_cli.py
774c72ea0dbeac705ca7e88d870155e0d38dc30a1a8e3d31c72d28e6f0bb663c  acceptance_pass3_anchors/locked_audit_anchors.py
fd53756484d5bbd3d07e94c628d92677e15226f793fe2c493105160d4e17d959  acceptance_pass3_service/locked_service_preparation.py
35b35b2cbe239d030b0a060c032b1731b0971673ae5dc4ab9a44f89d353c9766  acceptance_pass3_permanent_permissions/locked_permanent_permissions.py
351ba78b270da26d0a36b69fdcf5dc46e0fb5f8b5155d016e738c6c276797b67  acceptance_pass3_broad_gateway/locked_broad_gateway.py
b889a149ebbcda5d0dacb626118e4e5324630928410c336571f33522f48b87d3  acceptance_pass3_skills/locked_skills_acceptance.py
e1293af370f26977d0d61f8b8b25534fd1ea4602fc3994dc77af323c6a24d9da  acceptance_pass3_external_mcp/locked_external_mcp.py
8172a3cfef07b4b71099f48807fbb1b69325eee5d8d9afc7e723b0e90940d258  acceptance_pass3_auditchain/locked_audit_chain.py
f45bdfd48c386a7d07e3ac9fe15d1884de6e4cdbb1f61bd3900f63e093f482d6  acceptance_pass3_yolo/locked_yolo_service.py
888140f2e73c1f861cf5e6f93e63d7c98ae6077861ef9bdb540672658c8935ce  acceptance_pass3_modes/locked_mode_suites.py
0e7ac6f0e3acf78cab79f8f2d9265b9ca7e4b655edbd7060f6b86293574bad59  acceptance_pass3_dashboard/locked_dashboard_acceptance.py
5780c7f9b32a67234b915fbfc0e70c3b8a1d2db2c389be48c4bfe83d5e8f5f20  acceptance_pass3_service_network/locked_service_network.py
2320192116e6990cb87e551d04c21add82fadc26cfb3add927a6b647291a69bc  acceptance_cos_step1/evidence/receipt_binding_probe.py
4eeb812dcf5160f74561bc58ab810c48b994b5d3debc72ada67e15e848ad069a  acceptance_cos_step1/evidence/pinned_read_benchmark.py
8d727aac60ef89cbf23e0decd0f7e101d614a0bc040b16d4a255fa2b7806e18a  acceptance_cos_step1/evidence/run_step1_audit.py
dd50bbeaba9ba6d25c792e59d8ac5fe2dcd7d7c5084f35c3316882e3095cc6e4  acceptance_cos_step1/evidence/combined_runtime_probe.py
2ffdfece0f29f4c3f4f9c5bfe7d8305cde8c87d8ff9da8c709b7b079b179ede2  acceptance_cos_step1/source/tests/product_features.py
e2ee2dbca874214eef0cea71a14d2368530d9a473cfc36545f88df64fcc19788  acceptance_cos_step1/source/tests/durable_goals.py
8fadcc274a5fd5537cb47cc9808690bf12ed1821cde589fc4c1082eaa7368843  acceptance_cos_step1/source/tests/goal_runner.py
dedea9eac6d8610a18500211a303e318ade9ed0a4a3607ee90b97b18edde66f7  acceptance_cos_step1/source/tests/guarded_cargo.py
c56bcc94ac66cf853c791cc8a43481f6d927b008f502391c09eb653bc5c608f5  acceptance_cos_step1/source/tests/test_guarded_cargo.py
83d0c9f5641331a670ae4dda70d450dadfceb42be61b40ad050f563c8de7e63e  acceptance_cos_step1/source/tests/prepare_locked_artifacts.py
616300d6f5dc788a5be1685d51c83b5fd04fd3f796503a04d3cf0a3d29962ac3  acceptance_pass4_three_modes/locked_three_modes.py
~~~

### M8 pending/reviewer-contract registry (15)

~~~text
a5f7c522f215cd6f9f1cc73ea8bdbe96b80059dd00afd64a9ca4c9dacb523822  acceptance_cos_m8/tests/run_locked_acceptance.py
fcbce5d5b5fd85472cafe566b0ebf07e2bd6144e28c1554b787f1798283edf08  acceptance_cos_m8/tests/orchestration_update_compatibility.py
f2199d4d87ee4b6ed726f4198a7f172420bcef1ce86d4d1131bc046cc1255981  acceptance_cos_m8/tests/shared_oauth.py
b69753035b4905d36ee8023b259d031355a50a4a99893fcbb7f6121d166b30f0  acceptance_cos_m8/tests/oauth_diagnostic_backpressure.py
1d1b8b142fcda6f4f545e79027d3b5341f287897ee6823e5a8c33f14a1de3f98  acceptance_cos_m8/tests/managed_tailnet.py
695ad55af8f58620d712209d546d3ec269e991a619589daeb4b21e043ea6e23e  acceptance_cos_m8/tests/scoped_orchestration.py
3d0d9de568c3f30f93f3c2eb105532d490cb0099521fa238799e92a13f1be072  acceptance_cos_m8/tests/m8_paired_benchmark.py
27c978b0fac694a7be0ce0c370bcf0909e54ff8c991c01f68f64d2f03e26b7fb  acceptance_cos_m8/tests/single_binary_upgrade.py
e04d3c8fc5c311d6ec86abb32d2b0acb14c5d846dc9713b234c5f7641cb1d9bf  acceptance_cos_m8/tests/policy_recovery_service.py
f9e3957f51c083f5cf7cf2dda83fbc7dd6d0654d38d8b3f12e20b3af4652ff1c  acceptance_cos_m8/tests/marketplace_install.py
0ca63faf49e01ddc6fc8e3641fe6235a19290f08272c444f92aa49552ea026e4  acceptance_cos_m8/tests/timeshift.py
d6f1271ef890fa08577acfae93f353a76c43d9baf703f340218d76d149263695  acceptance_cos_m8/tests/upstream_workspace_jobs.py
7c97899f531a7a79967a379751f06e316c88f3d742950e0269db8deab916137c  acceptance_cos_m8/source/tests/durable_goals.py
14d011a9a3f6722a8e8bf17186f3df2a2eeaa46364c8560c6f0927adb705efd2  acceptance_cos_m8/source/tests/goal_runner.py
a6db0e0ab20cee1b54e565103f47e1622ec0926f55b9d7e1b377c9a89133d21d  acceptance_cos_m8/takeover-evidence/independent_scoped_probe.py
~~~

### Registry file identities (observed SHA-256; not self-authorizing)

~~~text
c37c5025728cb48751ba2e478d6b1355dd0ac2bde4adc6afd4c63aba6e0009de  harness/acceptance.py
d057fbd50a405af616c6298a78f0ab7ddc2162af1d020050aecb6833a70737d4  harness/supplemental_cos_step1.py
3e1c2872827d649022f7b26f73f6c279b862ed3d18e3e5b9e99e0707ccdbdb4e  harness/supplemental_cos_m8.py
~~~

### External replay inputs (relative to candidate root, not independently locked)

~~~text
7d5443cbead59fec469acf9f6c7ad48dcddbda11c787099c11fc4a86a0402401  phase2_clean_matrix.py
5f4d965480704d0d279e15eb47d157cb80a1b45778c9db6cf52627dcbaaacb25  phase2_clean_footprint.py
89655f15f82ba48eca51feab3581a3bc44f14b1a206ea66e40de9ea13e0c9d70  phase2_rss_attribution.py
4ae05a7ec40c325d23c84eff94992e6b050a3279d4e85247da70c487f408d8ba  prepare_phase2_final_allocator.py
2f18efad6a320369b163eaa8e00facbfec6914caf9ae1637798f0add510d27cf  checkpoint_allocator_probe_v2.rs
e2e0830ac76769e50ea378d5cde49e7a471dce07cd53e742edebf87ed2d3e4ed  binary_gated_text_allocator_benchmark.py
e3b1ed32b70e6b189bb1e3450a95cd3567f89a68b005448b5170497fccd99e41  batch_prune_benchmark.py
f10b3952c01ea9612cee6793e044018c8efda53ece89127d255acfa8133c3b1e  auto_capture_allocator_benchmark.py
2d47204215df44307c5b76199a66de103c10e4ee4449ed99e7847786e9205a19  allocator-phase1-reaudit-source/tests/upstream_oauth_scopes.py
2ffdfece0f29f4c3f4f9c5bfe7d8305cde8c87d8ff9da8c709b7b079b179ede2  allocator-phase1-reaudit-source/tests/product_features.py
2ffdfece0f29f4c3f4f9c5bfe7d8305cde8c87d8ff9da8c709b7b079b179ede2  batch-prune-source/tests/product_features.py
2f5bb2da28bebbc28b4efcdc165764787d9957177e448268a85f655dd497db69  phase2_clean_verification.py
389e867157e8a7a9cbaddb6e16089e3bb3b1fd49e75f73c5d1ba26c320376ce5  phase2-clean-matrix/results.json
~~~

### Candidate-side adapter identities (relative to source root)

~~~text
83d0c9f5641331a670ae4dda70d450dadfceb42be61b40ad050f563c8de7e63e  tests/prepare_locked_artifacts.py
a5f7c522f215cd6f9f1cc73ea8bdbe96b80059dd00afd64a9ca4c9dacb523822  tests/run_locked_acceptance.py
dedea9eac6d8610a18500211a303e318ade9ed0a4a3607ee90b97b18edde66f7  tests/guarded_cargo.py
~~~

## Active replay correction (2026-12-02)

The frozen adapter identity in the preceding historical package is retained as evidence of the original implementation, not permission to execute a known-wrong runner. See the new acceptance adapter correction in HANDOFF.md. Use the corrected candidate checkout for tests/prepare_locked_artifacts.py and tests/run_locked_acceptance.py together: their source identity must match the fresh prepared receipt. Verify the adapter SHA-256 b3886787cc81f368be67d0946018e9e66dc41b20a05eaf1e067f888e1f100ca6 and tests/test_locked_acceptance_binding.py SHA-256 363cf7a26fe90b49ea98daf06359923d88912428d4f14c399d0d07ff87e12301; run its 6 controls first. The implementation f368889 manifest still describes the exact original Rust subject; do not replace it with the corrected checkout's manifest. Review the test/docs-only diff, retain a separate corrected checkout manifest and rebuild with the guarded wrapper (test files are included in its fingerprint); compare uninstrumented ELF identity and record any mismatch. Do not overwrite or mutate the active independent review worktree. The corrected runner explicitly binds VEYL_BIN for the three-mode suite and verifies its selected executable before and after. Actual comparison produced six identical failed assertions on both v0.9.3 and Phase 2, so independent locked acceptance is not established. Preserve both failures; the frozen contract requires reviewer/owner disposition before Phase 3 implementation. Do not change the independent pin or silently omit it.

## Recovered independently authored current-policy successor (2026-12-02)

Do not create a new replacement for the old three-mode assertions. V7 and its fixture are already independently authored and registered. Preserve both the historical failures and successor results. New candidate-side replay adapter is not a locked test and cannot self-certify. From corrected candidate source, in the ordinary UID-1000 BridgeDev process path, run:

~~~sh
test "$(id -u)" = 1000 || exit 77
set -euo pipefail
CANDIDATES="$HOME/.local/share/veyl-development/candidates"
V7="$CANDIDATES/unified-yolo.oBzNBOeR"
python3 -B tests/test_two_mode_v7_replay.py
python3 -B tests/test_locked_acceptance_binding.py
python3 -B tests/replay_two_mode_v7.py \
  --fixture "$V7/agy-two-mode.BkjEbfWl" \
  --registry "$V7/agy-audit-logs/AGY_TWO_MODE_SHA256SUMS" \
  --migration-baseline "$CANDIDATES/single-binary.WbADoDZC/release-0.6.1-beta/veyl" \
  --release "$CANDIDATES/cos-project-checkpoints/phase2d-clean/veyl" \
  --release-sha256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91 \
  "$RUN/current-mode-v7"
~~~

RUN is the separately allocated review root from the previous steps. Actual candidate-side results 8/8 V7 twice, 5/5 permission-mode integration, 11/11 adapter controls; source hashes and original registry intact. See HANDOFF.md for evidence. The earlier three-mode test stays immutable and its six failures remain visible. Independent reviewer/owner disposition of applicable historical and pending M8 contracts remains necessary. The exact prior independent worktree f368889 passed Rust and both Clippy profiles; do not mistake that for independent locked acceptance. New candidate-side adapters change the guarded fingerprint; fresh build/receipt on the corrected source is required.

## Completed corrected replay and historical disposition evidence (2026-12-02)

Use the most recent HANDOFF.md entry and ../phase2-repair-verification/ evidence rather than the earlier pending statuses. Exact c813f59 guarded rebuild matched the original release; full corrected 34-suite historical report retained 330 cases/264 pass/66 failures/0 skips and matches historical M8 failure identities with zero new cases. V7 8/8 and registered M8 reviewer successors 29/29, current permission modes 5/5; independent original Phase 2 matrix/Rust/Clippy finished, fresh allocator and both read TOST reproduced. The old historical runner is still red; separate reviewer must explicitly resolve historical assertions against surviving current-policy requirements and pending M8 roles. Do not silently filter out the old tests or treat any unexecuted pending suite as passed. All detailed logs, per-case comparison and new same-snapshot 30-pair footprint reporting are retained. Phase3 implementation gate is not open until independently recorded acceptance.

## Follow-up loaded-worker and isolated fixture receipts

See the newest HANDOFF.md entry for original independent report, fixed-size 120-pair confirmatory PASS, raw recomputation, isolated managed-tailnet and marketplace results, and precise outstanding environment requirements. This documentation-only update does not certify Phase2 or waive any frozen test. Preserve both loaded runs and all historical failures. No production-source change.
