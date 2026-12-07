# Universal Extension Manager — approved design and Milestone A

Baseline: Linux v1.2.0, dcde32c2c1f9164c32099134abdd7be7b656aabe.
Owner approved implementation on 2026-12-07. This document defines the
new manager's contract, not a claim of full existing compatibility.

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

## Phase 0 audit

- src/skills.rs and skills_cli.rs: private operator catalog, 128 entries,
  64 KiB per UTF-8 manifest, strict legacy flat metadata, audited import,
  enable/disable, grant/revoke. Single-file import intentionally excludes
  resources; ordinary import refuses replacement. Existing marketplace
  skill upsert/remove is not a general collection transaction.
- src/upstream/installer.rs and installer/transaction.rs: existing pinned
  bundle installer, operation status/cancel/recover, exclusive lease and
  journal, rollback/commit reconciliation. Reuse that transaction owner;
  do not introduce a competing policy lock order or a second updater.
  Existing package resolver implements bounded npm/PyPI dependency
  resolution in Rust. Leave it working in Milestone A; the approved later
  resolver strategy uses installed package tools, after parity tests.
- src/upstream/stdio.rs and jobs upstream worker: fresh process, bounded
  MCP frame/deadline, environment cleared, Bubblewrap namespace teardown.
  Existing local stdio registration is NOT automatically an unsandboxed
  grant. Verify descriptor-bound identity and isolation before adding any
  alternative. No new unrestricted local-executable mode in the first cut.
- src/upstream/http.rs: HTTPS certificate validation and pinned connect IP;
  legacy literal loopback HTTP is supported. New source fetching/remote
  onboarding must separately enforce public-address defaults and explicit
  exceptions without regressing existing operator-approved providers.
- src/http/dashboard.rs: paired session and CSRF token for POST, origin
  checks, confirm flag, remote/local paths. Existing skills and servers
  registration routes have different remote restrictions from newer local
  consent routes. New activation/approval routes must enforce exact local
  operator session and origin; do not assume older routes satisfy the new
  contract. Audit all routes and add negative controls before promotion.
  app.js uses textContent/DOM creation for dynamic display; exhaustive XSS
  review and malicious metadata/browser tests remain a gate.
- The current bundled marketplace metadata has 116 entries, not 116
  independently runnable recipes. Existing providers and grants must
  remain functional throughout migration.
- Dependency inventory: hyper/hyper-util, tokio, tokio-rustls, serde/json,
  sha2, rustix and existing installer archive helpers. No new dependencies
  for local discovery. Evaluate existing extraction helpers before adding
  archive parsing; do not implement a new package resolver for Milestone A.

## Authority and trust contract

Only the trusted operator CLI and paired local dashboard may approve,
activate, update, remove, grant, or widen an extension's execution policy.
MCP clients may submit inert proposals, not auto-approve them. The local
same-UID native YOLO client already possesses broad OS authority; operator
routes are not a security boundary against arbitrary outside same-UID
processes or the operator's existing sudo policy. Never claim otherwise.
New extensions are ungranted for scoped clients. Retain established native
YOLO semantics rather than silently modifying mode policy. Independently
validate extension execution isolation regardless of client mode.

Separate static discovery from approved runtime probe. No executing
setup, skill scripts, hooks, build scripts or providers in static discovery.
Runtime probe requires operator approval, no network or credentials by
default, a bounded deadline, isolated data directory and environment
allowlist. Tool descriptions, schemas and skill text are untrusted model
influence. Namespace identities, record approved tool/schema/description
hashes, reapprove changed capabilities. Render text with DOM text APIs.

Future extension identity binds origin/source, resolved commit/version,
publisher provenance when available and artifact digest. A digest is
integrity, not a publisher trust guarantee. Reusing a name must not
inherit stale grants. Verify exact bytes and bind opened executable to
execution; timestamp-based cache alone is not a security proof. Existing
local executable paths need explicit trust and sandbox by default;
unsandboxed larger grant deferred until separate acceptance.

For new outbound source resolution: HTTPS, bounded redirects, resolved
address validation, no automatic private/link-local/metadata/loopback
access, no DNS rebinding between validation and connect. Explicit approved
local/private endpoints are distinct from general source downloads.
Network policy initially off/on per extension, not claimed per-host
filtering. Do not expose control-plane credentials on enable. No Docker
config execution in this milestone; npx/uvx unpinned fetch-and-run
must be rewritten to a pinned install or refused, never run by import.

## Transaction contract (implementation gate, not yet shipped)

Prepared -> Downloading -> Verified -> Staged -> Activating -> Confirmed.
Cancellation/failure before activation rolls back staged artifacts.
Persist intent, artifact and old/new manifest pointers; a single durable
activation commit is the recovery authority. After commit finalize,
never revert implicitly on a lost response. Use versioned directories and
manifest pointer, not Windows-privileged symlinks. Reuse existing policy
and audit locks. Each mutation must bind operator, source, identity, digests,
approval, deduplication key and compatible grants; redact secrets.
Provide bounded data snapshots, explicit keep/purge policy, credential
revocation, process shutdown, managed-file-only deletion and retention
limits. Never silently restore revoked grants.

For archive/repository import: reject escaping paths, symlinks/hardlinks,
device/special files, unsafe mode bits, reserved names, case collisions,
oversized entries, entry-count/total bytes/decompression limits. No
submodules, hooks or LFS smudge. Harden Git environment and pin a reviewed
commit; prefer plain release URLs where suitable. Preserve original
manifest bytes and references. Validate all staged resources, not only
SKILL.md. No auto script execution.

## Cut line and acceptance

A0: architecture audit and security contract, fixture inventory.
A1: local and pinned repository skills discovery, selective import,
reference support, updates/diffs/removal with transactions.
A2: native binary/local executable identity and sandbox, update/rollback.
A3: configuration import (absolute argv; no shell or inline secrets).
A4: essential shared CLI and thin dashboard; exact candidate qualification.
B: later npm/PyPI resolver improvements, remote OAuth/SSRF, expanded UI.
C: platform adapters; Windows execution disabled until native Standard
isolation/restricted token gates pass. Preserve existing Linux behavior.

Tier 1: deterministic temporary fixtures, fake registries and OAuth,
pinned Git fixtures, mutation/negative controls, locked V7/M8, release and
hooks tests, Clippy, no skips in selected required gates. Tier 2: reviewed
real pinned sources and actual ChatGPT discovery/invocation after
operator-approved promotion. Resource target: 25 MiB soft RSS tripwire
against matched v1.2.0 baseline, no new idle loop, lazy initialization,
on-demand last-probe health. Measure before claiming parity.

## Checkpoint A1.1 — local manifest preview (implemented, not installation)

Linux-only command: veyl extensions inspect /absolute/collection
or veyl extensions inspect /absolute/skill/SKILL.md.
Returns original manifest SHA-256, normalized preview metadata, relative
manifest path, byte length, duplicate-name and legacy-import compatibility.
It is an inert JSON preview: installable=false, no approval credential,
no catalog or policy access, no scripts, no network, no resource reads.
No claim of immutable whole-tree snapshot; future staging must re-open and
verify every selected byte. Ordinary file changes may occur after preview.

Conservative bounded subset of Agent Skills frontmatter: name and
description required, optional version/license/compatibility/allowed-tools,
a flat metadata map (16 scalar entries), quoted strings or bounded
indented folded/literal description preview. No YAML anchors/tags/aliases,
merges, arbitrary nested objects or interpretation of allowed-tools as
authority. Preserve exact source bytes. This is not a general YAML parser;
unknown formats are rejected with an explicit reason. Preview supports
legacy flat parser compatibility without changing it.

Limits: 64 KiB per manifest, 8 KiB and 64 lines frontmatter, 128 candidate
manifests, 8192 directory entries, 12 nesting levels, 1024-byte relative
path. Directory descriptors are anchored, operator-owned and not
group/world writable. Skip .git, node_modules, target and .venv, report
link/nonportable-name skips, reject manifest aliases, special files,
oversize, malformed UTF-8 and case-insensitive name collisions.
Conservative ASCII portable path subset. Linux-only adapter; no Windows
execution enabled. A1.1 intentionally does not implement remote Git fetch,
install/update/remove, resource staging, durable transactions or UI.

Qualification at this checkpoint is limited to exact CLI fixtures and
relevant existing regressions. Do not promote until remaining Milestone A
acceptance and operator approval.

## A1.1 verification — 2026-12-07

BridgeDev scoped checkpoint PASS. Optimized preview ELF:
9a491bf9d0bfeec5227a1a2c312c85ddbd157974ec008b17bc25a6b0c789703e
at ../veyl-preview-02. Guarded source fingerprint:
d012760b08a19a2411ce146595c30be6c87cc4a55dbf10602577199be9b131f4.
Release Clippy -D warnings, 4 targeted Rust tests, 8 new CLI fixture
tests, 5 existing skill/recovery tests and locked V7 8/8 passed
(25 cases, zero skips/failures in these selected runs).
M8 pins 15/15 verified, suite not rerun. Full release/hooks matrix,
resource comparison and independent AGY review remain later gates.
Build job 47b82bac198a4fec exit 0, native test controller job
b4339da0-d080-40c6-bc6e-508d13953dbb, V7 receipt in evidence/locked-v7.
V7 and real source checks passed before an incidental PATH failure at
the last production-status command; corrected separate status check
passed. The first system-job integration invocation used unsuitable
default scratch and failed 5 cases at the source-path gate; explicit
private Linux scratch passed all six initial cases. Actual unprivileged
Bubblewrap bind-mount RED on preview-01 showed a mounted manifest could
escape selected directory; corrected descriptor openat2 NO_XDEV denies
it. Added budget regression and retained old preview-01 only as negative
evidence. Real installed source previews: rust-engineering 1, REA 1,
agent-skills collection 27 accepted; rust-skills rejected because its
metadata contains a nested list outside the strict subset. Original
manifest hashes matched. No repository scripts executed or packages
installed. No automatic Git/network import yet.
Evidence: evidence/A1_1_QUALIFICATION.json, SOURCE_SHA256SUMS,
preview-02-tests.log, core-reliability.log, legacy-skill-regression.log,
real-local-sources.json, locked-v7/report.json and durable build log
~/.local/state/chatgpt-local-coder/jobs/47b82bac198a4fec.log.

Next: complete A1 selective staged skill transactions, bounded resource
snapshot and provenance; add reviewed pinned Git acquisition. Audit
existing legacy activation routes before exposing new activation UI.
Do not install preview-02 or mark Milestone A accepted. Canonical main
source unchanged; only status/handoff pointers, production exact
published 1.2.0 PID 6771, audit valid, no restart. Two registered
worktrees retained; isolated git-archive source snapshot is not an
additional registered worktree.

## A1.2 — managed local skill lifecycle (implementation)

Commands, from the isolated candidate only:

- extensions inspect ABSOLUTE_COLLECTION: inert collection discovery.
- extensions plan ABSOLUTE_SKILL_FOLDER: review exact source identity,
  sorted resource hashes, sizes and normalized manifest metadata.
- extensions install ABSOLUTE_SKILL_FOLDER APPROVED_SHA256 --config PATH
- extensions update ABSOLUTE_SKILL_FOLDER OLD_SHA256 NEW_SHA256 --config PATH
- extensions rollback NAME CURRENT_SHA256 RETAINED_SHA256 --config PATH
- extensions remove NAME CURRENT_SHA256 --config PATH

The approved digest binds the local source path, skill name and all
captured resource bytes via the sorted, bounded file index. It is an
integrity identifier, not publisher attestation. A selected folder must
be clean and portable: no nested skill manifests, hidden names, links,
mounted descendants, devices, special files, unsafe owners or modes,
case collisions or reserved names. 128 files, 512 entries, 12 levels,
1024-byte paths, 64 KiB/file and 4 MiB total resource bytes. No scripts
run; stored files have mode 0600. Strict frontmatter now supports
a bounded list of scalar values under the metadata map, in addition
to A1.1. Preserve the manifest and reference bytes exactly.

The private store is skills_dir/.veyl-managed/<digest>/v-<digest>,
with a validated .veyl-extension.json receipt in the digest directory.
The existing exclusive policy lock protects the only activation
commit: skills_managed NAME -> DIGEST in clients.json. Stage/verify/fsync
the content-addressed directory before policy commit; never expose a
partial package. The prior digest stays inert and can be explicitly
selected for rollback. Old legacy skill directories still use their
existing format. Refuse name takeover or legacy marketplace mutation
of an active managed skill. New versions (including rollback) are
disabled until explicitly enabled and all static client skill grants
for that name are removed. Existing unified OAuth catalog behavior
is unchanged: an operator enabling a package makes it available to
clients whose established OAuth mode/catalog permissions include it.
No new MCP mutation tool. Resource reads extend skills_read with an
optional path, subject to the same enabled/grant check and exact
resource hash. CLI skills read NAME RESOURCE supports local review.
Catalog rows show the managed digest; legacy rows unchanged.

The policy pending marker binds the exact operator command. Repeat
the original command to finish an interrupted policy publication.
Matching pending install/update uses the already verified staged
version instead of opening changed/missing source. Unrelated pending
policy edits fail closed. Exact completed activation replay does not
revoke grants that were explicitly assigned afterward. This is not a
global forever-deduplication operation ID. After complete removal an
explicit new install may reactivate the same digest without inheriting
grants. Failed or incomplete stages are preserved, not guessed at or
deleted automatically. Retention limits are 128 version/stage entries
and 64 MiB resource payloads (bounded receipt/directory overhead);
no auto-GC. Remove detaches the policy pointer and revokes static
grants, retains inert content; explicit verified purge and general
orphan-stage repair remain pending. The strict 1.2.0 parser cannot
read policies containing skills_managed; promotion requires a tested
backup and reverse migration, not blind binary downgrade.

Workflow: Veyl durable exec_command jobs build isolated candidates and
track persistent goal 316c15190f9710dd59df2aea0c1e66df. BridgeDev runs
test/verification; disruptive production operations remain BridgeDev.
The owner will perform the final independent skill/MCP qualification.
No production feature activation, version bump, dependency changes or
new registered worktree.

Initial preview-03 failed closed at the omitted strict policy field.
Explicit policy and worker parser registration fixed the issue;
preview-04 passed four managed lifecycle and eight preview fixtures.
The subsequent candidate adds retained-digest rollback and matching
pending recovery independent of the original source. Qualification
must be recorded separately from this implementation description.

## A1.2 verification — local managed skills

Veyl durable release and hooks build 1b417eab9d86d535a49b70ec8fb40030
completed exit 0. Release preview-05 SHA-256
dcec3c37b84da4366622a177624c8932d22233e86dd602ade4e2674856226f7f;
hooks f3091e7ac86e0a52cfd2f1a24cd17e4b5202bb038cd8be3ff0583865a510b354.
Guarded source fingerprint
7874fe17c69665566a7b5a4d9fc14eafc690886c92ecf871c7217d07f4236d2e.
BridgeDev: 4 managed lifecycle, 8 discovery, 5 legacy/core, locked
V7 8/8, and 2 hook SIGKILL tests passed (27 selected cases; no skips).
Final release all-target Clippy -D warnings PASS. M8 15 pins verified,
full suite and full Rust/hook regression/resource comparison remain
pending. Real previews 30/30 (including rust-skills nested metadata
list). No real new skill packages or providers installed. Evidence:
A1_2_QUALIFICATION.json, A1_2_SOURCE_SHA256SUMS, a12-locked-v7/report.json,
a12-real-local-sources.json, preview-05-*.log and a12-final-clippy.log.
Preview-03 strict policy field registration failure was fixed; earlier
Clippy nested-if diagnostic fixed. Retain failed artifacts as evidence.
Original source-independent recovery requires the exact original CLI
command while matching pending marker exists. Verified recovery after
source removal before publish and changed source after publish.
No new dependencies, production changes, publication or registered
worktrees. Published local 1.2.0 PID 6771, zero restarts; audit valid.
Scope PASS only; owner performs final independent testing.
Next A1.3 pinned GitHub/git source acquisition, provenance and
safe verified purge/orphan-stage recovery; then native provider and
config import milestones. Downgrade policy compatibility, dashboard
operator/CSRF/XSS gates and full final qualification remain required.

## A1.3 — pinned repository acquisition and explicit cleanup (verified)

New operator CLI, using the existing managed-skill activation:

- extensions github-inspect REPO COMMIT; git-inspect CHECKOUT COMMIT.
- extensions github-plan REPO COMMIT ARCHIVE_SHA256 FOLDER (or git-plan).
- extensions github-install REPO COMMIT ARCHIVE_SHA256 FOLDER APPROVED_SHA256
  --config PATH (or git-install).
- extensions github-update REPO COMMIT ARCHIVE_SHA256 FOLDER OLD_SHA256
  NEW_SHA256 --config PATH (or git-update).
- extensions purge NAME SHA256 --config PATH (inactive verified version).
- extensions discard-stage SHA256 / discard-purge SHA256 --config PATH
  (exact inactive abandoned staging/quarantine only).

GitHub accepts an owner/repo or https://github.com/owner/repo, full
lowercase SHA-1 commit and explicitly reviewed archive SHA-256.
Only fixed codeload.github.com HTTPS, public IPv4 DNS resolution pinned
via curl --resolve, no user config/proxy/redirects; exact HTTP 200, bounded
download/time. Does not resolve arbitrary branches, use private credentials
or support arbitrary remote Git hosts. Local Git accepts a canonical
checkout with real operator-owned .git directory. Read-only Git object
directory under Bubblewrap, no host home, network, checkout, hooks,
submodule fetch, LFS smudge or replace objects. Built-in git archive ZIP
commit comment checked; worktree dirt ignored. Local Git archive export
attributes still define archive bytes; approved archive digest binds them.
No claim that GitHub archive SHA is an independently signed commit tree.

Existing Python zipfile pattern used in isolated -I -S helper with 256 MiB
address-space and CPU/wall limits; no archive paths extracted to disk.
24 MiB compressed, 64 MiB declared expanded, 8192 entries, path/name
budgets, 256x expansion guard (64 KiB small-entry allowance), strict ASCII
portable paths, case/file-directory collisions, duplicate entries,
symlinks/special modes/encrypted/unsupported compression refused.
Selected skill 128 files/4 MiB/64 KiB per file, no hidden resource or
nested skill manifests. Rust revalidates framed bytes and uses the same
snapshot/staging/atomic policy activation path. Receipt format 2 binds
source kind, canonical repository and folder, commit, archive digest,
resource index; format 1 stays readable and retains old digest semantics.
No publisher attestation or universal archive compatibility claimed.
Commit changes keep source identity stable; new activation disabled and
old static grants revoked. Existing native YOLO operator authority limit
unchanged. Explicit resource diff UI/CLI and downgrade policy migration
remain promotion gates; plan gives exact hashes/index for review.

Purge verifies inactive receipt/name/digest and every byte, validates
private tree, audits intent, atomically quarantines to .purge-DIGEST,
then bounded descriptor-anchored unlink/fsync. No active digest or
pending policy deletion; links, special and mounted entries denied.
Discard-stage/discard-purge explicitly delete matching abandoned
private directory only, with preflight traversal, no guessed auto-GC.
After a crash in quarantine, repeat explicit discard; original uncertain
audit remains truthful. No unrelated file or outside path deletion.

### Verification, 2026-12-07

Veyl build 4b238d3bb522c59856d84dbde6342e48 exit 0; exact release
preview-06 SHA-256 e1b4bd45c7d6e3326984b3bcb116f91595e76534dcbf3bf41e52e57a5524ab4e,
hooks 2981dd8ddb34f9e029f7743fc50b7b64330b995bfdc327dff6e416f00fc1185a.
Build guard fingerprint ac93a6c6f9a1e0ef0cc757715574bfa38249b80b09da2d4a6a7c73a645bde2c8;
final 21daeed0738983f7eb0d37a1199cbef46b683f269c485c9a480de4238fa45544
because one Python fixture owner typo was fixed after the build, no
compiled Rust sources changed. Existing release/hook hashes reverified.
BridgeDev full Rust release 229/229 and hooks 229/229, both all-target
Clippy -D warnings pass. New repository fixtures 3, managed lifecycle
4, discovery 8, crash hooks 3, legacy/core 5, V7 8, M8 reviewer 29:
518 automated passed, zero failures/skips in corrected runs. M8 15 pins
verified before/after, selected 29-case reviewer suite (not all supplemental
suites). Actual public obra/superpowers commit
22f0b463e7a5e579904dd6211a520321035526f7, archive SHA-256
211294b8df6ce0362068fd9e783fb9e8418721124fd7855ffe4067c9e802cb9b,
15 valid manifests, no rejected. Selected brainstorming skill 8 files,
exact isolated MCP read after explicit enable/grant, then remove/purge,
no scripts executed. Actual mounted cleanup attack refused, original
stage and external canary unchanged. No new dependencies.
Initial cleanup fixture used wrong object field; corrected Python only.
Initial restricted system-job M8 native setup and Rust durable OAuth
directory tests failed before exercising functionality; unprivileged
native controller confirmed and reran unchanged tests successfully.
Controller response interrupted during hook test compilation; no duplicate
build, existing process finished and full final log verified.
Evidence A1_3_QUALIFICATION.json, A1_3_SOURCE_SHA256SUMS,
a13-rust-{release,hooks}.log, a13-clippy-hooks.log,
a13-locked-v7/report.json, a13-locked-m8-native/report.json,
preview-06-*.log/json, a13-mounted-cleanup.json. Preserve failed fixture
logs and BridgeDev durable job records. Production exact published 1.2.0,
PID 6771, no unexpected restart, audit VALID 59683 records, no managed
policy installed. Owner final independent all-skills/MCP test pending.
Next: explicit old/new resource diff and downgrade migration test,
then native providers/descriptor-bound execution, config import and UI.

## A1.4 — resource comparison and skill policy downgrade (verified)

Read-only operator commands (all --config PATH):
extensions diff NAME OLD_SHA256 FOLDER;
diff-retained NAME OLD_SHA256 NEW_SHA256;
github-diff or git-diff NAME OLD_SHA256 REPO COMMIT ARCHIVE_SHA256 FOLDER.
Verify retained and selected bytes, reject different source identity;
return added/removed/modified paths, old/new file sizes and digests and
provenance. This is a resource-index diff, not a semantic/text diff.
No policy edit, no grant or execution.

extensions downgrade-plan computes canonical managed NAME -> DIGEST map
and SHA-256. Explicit downgrade SHA256 validates the exact approved map
and content, persists a private .veyl-downgrade-DIGEST.json record
containing only the map (not credentials), then atomically removes
skills_managed using the existing policy journal. Retain inert versions,
disable affected names, remove static grants. restore-policy SHA256
validates exact record and bytes, refuses legacy-name collision and
nonempty managed-map merge, restores pointers disabled with no old grants.
Up to 16 migration records, no automatic deletion. Explicit purge of
retained artifacts can make restoration impossible; keep them until the
operator has accepted the migration. Matching pending operation retries
recover after either publication boundary; no arbitrary historical
policy restoration or forever-idempotency promise. This is only skill
policy schema compatibility, not an authorization to replace the binary
or a complete future native-provider downgrade procedure.

Veyl release/hooks build ba51e2a734c4d29816c2b20fa844f4f0 exit 0.
Release preview-07 bc16a6da5c1a235aeadaee3cc2894777b98d3d184b425f60127b88fcdb142d08;
hooks c5b5364b47a7795499cefb52345edd8207c9d83b0c681e53ad91c0b4f0ad2733.
Source 994224a3dc63267f2cb27a78df02fbe72c1c205815e739eacc27dbca7ce514d1.
BridgeDev 17 new/current Python + 5 legacy/core + 4 hook crash + V7 8
= 34 selected PASS, zero skips. All-target release Clippy PASS.
Actual unchanged published 1.2.0 started with migrated disposable
policy, denied detached skill; restored candidate started and required
fresh enable/grant. Tampered migration record and legacy name collisions
denied. SIGKILL after downgrade publication and before restore
publication recovered. One V7 invocation rejected relative output path;
corrected absolute path passed. M8 pins verified 15/15; full Rust/hooks
and M8 not rerun (A1.3 evidence remains historical). No production
changes, new dependencies or additional worktree. Phase 1 scoped PASS
subject to final owner qualification. See A1_4_QUALIFICATION.json,
A1_4_SOURCE_SHA256SUMS, a14-live-downgrade-restore.json, preview-07 logs.

## A2 — native provider launch design (next)

Reuse existing upstream Catalog/Server transport, Process::start,
upstream worker, descriptor-backed Bubblewrap mounts and marketplace
transaction machinery. Do not introduce a parallel process manager.
Current worker pins external executable file descriptors for mounting,
but ordinary local entries do not bind an approved content hash;
the /usr/bin path goes directly through the existing read-only runtime.
Add an optional explicitly managed pinned native provider, strict
validated content identity and descriptor-bound hash on every launch.
Check exact admitted executable bytes and mode, use the same descriptor
for the read-only sandbox bind, reject replaced/changed content before
dispatch; account for same-UID outside writers in threat model. No
unsandboxed fallback, no network/secrets by default, no shell/interpreter
or runtime package fetch in native-binary-only initial checkpoint.
Use existing permissions and audit; disabled registration, explicit
probe, exact tool schema/description fingerprint, changed-capability
reapproval, namespaces and lifecycle remain A2 gates. Preserve legacy
providers and verify REA/rust-anything/node-utils regressions. Require
real MCP fixture, actual swapped-file denial and sandbox tests before
claiming native provider milestone. Config import and dashboard follow.

## A2 implementation and exact checkpoint — 2026-12-07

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

Operator CLI under `mcp-servers`: native-plan PATH; register-native ID PATH
VERSION; probe-native ID; approve-native ID TOOLS_SHA256; update-native ID
CURRENT_VERSION PATH VERSION; rollback-native ID CURRENT_VERSION RETAINED_VERSION;
purge-native ID VERSION; discard-native-stage NAME. Ordinary disable clears
approval and grants, remove retains version bytes, generic enable cannot bypass
approval. Content store 0500 regular ELF files inside private native-versions,
max 32 versions/256 MiB, individual max 64 MiB. Source mode admitted separately,
managed mode normalized 0500. Version hash includes content identity, size and
managed mode; source path is preview metadata, not persisted provenance.
Runtime uses existing worker/sandbox, rejects args/bundle/workspace/scratch and
does not grant networking or secrets. Description/schema fingerprint verified
on discovery/call; explicit scoped per-tool grants required. Standard/unified
OAuth managed-native binding deferred; existing legacy YOLO semantics retained.
Concurrent mutation by an outside process with the same UID is outside the
threat model; descriptor bind is not protection against arbitrary same-UID writers.
No scripts, runtime fetch, argument support, native provider downgrade
migration or arbitrary executable format in this initial checkpoint.
Build job 3bb7767ad31dd53e461c6931b845dfac; native E2E
6035f5c0dfa752ce5a24e79c3fe8e0b2; crash 9a1bdedd20ab4d213b187618f6948478;
legacy 1622422aed4a81df7ca3b7ce1e484cc6; V7 3668ff5a3a8ba3fd48956036a9cf14bc.
REA failure job af21f2dc3592da5c09d7ed2f2c451746 and control
d856f255c48c3af0b006d5ace90d0a08. Old reader negative control
df275d54ef6b63e226c0ac36d4742168. Initial compile errors corrected before final
build. All execution/edit/build jobs used unprivileged Veyl; initial BridgeDev
preflight was routed through its root runner unexpectedly (no production change).

## A3 configuration import implementation and exact checkpoint — 2026-12-07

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

CLI: `mcp-servers config-plan /absolute/FILE` returns ready entries with
canonical approval JSON strings and domain-separated SHA256 digests, or
blocked entries with bounded reason codes (no rejected field values).
Accept exactly one JSON wrapper: mcpServers, servers or mcp_servers;
max 64 KiB, 32 source entries. Source must be regular, user-owned,
non-symlink, singly linked and not group/world-writable. Reject duplicate
JSON keys, malformed/ambiguous entries, credential-bearing fields, unknown
fields, relative commands, common shell/interpreter/package-runner names,
unsafe args and remote URLs. Native input is A2-reviewed ELF with canonical
absolute path; only empty argv or one of mcp, stdio, --mcp, --stdio.
Loopback HTTP is explicitly numeric 127.0.0.1 with port and / or /mcp,
without credentials, query or fragment. Preview never starts a process
or contacts a server; it does hash candidate native executables.
`mcp-servers config-import APPROVAL_JSON SHA256 [APPROVAL_JSON SHA256 ...]`
selects up to 8 reviewed entries, rejects duplicate IDs, existing-provider
collisions, altered approval identity and stale binary content, stages
native bytes before a single existing PolicyFile commit_edit transaction.
Registration is disabled/ungranted, even when source says enabled.
Native follows A2 explicit inventory approval, and scoped calls require
fresh per-tool grants; HTTP uses existing operator enable/grant controls.
Approval snapshot, not original config path, is the immutable import
authority. Operator must retain the approval JSON+digest for exact retry.
Original source and executables may disappear after pending marker creation;
retained native versions allow exact recovery. If staging fails before
policy commit, inert retained versions can remain for explicit purge.
No new transaction journal or dependencies. Audit records selected IDs and
approval digests in selection order (digests bind IDs), not rejected values.
Native updates/rollback preserve the current literal argv, but remove
approval and grants. No general arbitrary argv, package fetching, shell,
remote HTTP/OAuth or parsing full arbitrary app settings, TOML or YAML.
A source path is not persisted as original config provenance; approved
native identity is persisted. Outside same-UID processes remain outside
sandbox threat model. Digest is review integrity, not publisher trust.
Build job c1a16444331e17d43451bb1c6bcf4dfe; import E2E
88f49cc44f5f528a2c9d7a90165e7ed1; legacy/native/V7
4608db605109c59c8f889923a68ce554; crash 6a4b09014be6186f625548820f1c31ea.
Initial Clippy chunks_exact warning corrected; all-target check and
both warning-denied Clippy builds pass. Existing REA baseline issue not
rerun, not resolved. Canonical checkout unrelated dirty docs preserved.

## A4 implementation and exact checkpoint — 2026-12-07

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

The new CLI aliases use the same dispatcher as the paired local dashboard
route POST /api/dashboard/extensions (GET returns unified inventory).
CLI keeps existing explicit --config PATH convention and all legacy
commands. The dispatcher is an exact argument-shape allowlist, not arbitrary
CLI or shell execution. Skills use A1 snapshot/repository/lifecycle/cleanup
and grant owners; native providers use A2 registration/probe/approve and
version lifecycle; config uses A3 canonical approval pairs. Generic provider
operations reuse existing enable/disable/remove and per-tool grant/revoke.
No new authorization semantics introduced for legacy routes. New endpoint
requires local host session with CSRF, exactly one Cookie header, no query
or forwarded headers, explicit confirmation and exact origin/content type
on POST; rejects duplicate keys, extra fields, malformed/oversized args.
Existing legacy dashboard routes remain unchanged; not a redesign of remote
authorization. Config replay uses exact reviewed JSON/digest pairs. Dashboard
8 KiB request bound remains; larger approved CLI batches use CLI. Repository
operations are explicit and may fetch pinned data, never auto-fetch on tab
open. Native updates and skill version changes preserve existing reapproval
and fresh grant rules. UI is thin local operator console, not a package
resolver, credential editor or new marketplace. Retained-version selection
uses explicit digests; expanded retained inventory and textual diffs deferred.
Actual browser test exercises install disabled skill, preview/register
disabled native, probe exact inventory/approve/grant, selective HTTP config
import, review invalidation, and mobile width; real native MCP call after
browser grant verified. Uses installed Helium with isolated profile and
DevTools, no new dependencies. Initial test fixture timeout corrected by
separating browser field-entry and submit evaluations; first MCP connector
timeout recovered by reading existing job receipts, no duplicate build.
No additional worktree, privileged operation, production restart, publication
or change to canonical checkout. A3 source seal checked before edit; exactly
five prior source files changed and four new source/test files added.
Build job 72e08ffeb913b1c585e3f00b72f8d97b, final regression
bd52b6dfc65f22e716cb8dd4ab9eeb33, browser retry
c66f82c34c1663df324ad2d915ff5fa5; initial test failure
ccbe05082c63258da959b307ecd6b3bf. Full Rust/M8, resource comparison, actual
remote dashboard negative test, pre-existing REA failure and native downgrade
remain qualification gates. Independent AGY/owner acceptance not performed.
