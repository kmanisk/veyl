# Phase 3 — consolidated milestone and checkpoint record

Updated 2026-12-03. Scope: isolated candidate only. This file is the single
forward-moving checkpoint record; historical receipts remain in STATUS.md,
HANDOFF.md, COS_PHASE3_DESIGN.md, COS_PHASE2_TOOL_AUDIT.md and the sibling
evidence directories. The design document remains the acceptance contract.
Local implementation verification is not independent acceptance or deployment.

## Milestone status

| Milestone | Status | Source / evidence |
| --- | --- | --- |
| Phase 2 | OWNER CLOSED | fb9d665; independent functional/security evidence at 0d2b62f; amended allocation criterion |
| 3A-1 plugin lifecycle | Local PASS | e96820b; ../phase3a1-lifecycle and ../phase3a1-policy-crash |
| 3A-2 isolation and limits | Local PASS | d710e4e; ../phase3a2-isolation |
| 3A-3 HTTP/OAuth | Local PASS; checkpoint not committed | Uncommitted delta on d710e4e07739f1829420e1af0759c4245af293bc; ../phase3a3-registration and ../phase3a3-http |
| 3B Linux platform boundary | Local x86-64 PASS | ../phase3b-platform and ../phase3b-platform-final; alternate target native testing unavailable |
| 3C optional browser adapter contract | Local PASS (reference fixture only) | Owner requested 3C before 3B; ../phase3c-adapter; final adapter regressions passed |
| 3D Wayland | Local PASS (minimal local handoff) | ../phase3d-desktop; screenshot/clipboard require separate agreed scope |
| Final matrix / independent verification | OWNER CLOSED — AGY PASS / BridgeDev targeted PASS; RSS optimization deferred to Phase 5 | ../phase3-accepted-lock; original ../phase3h-final; Phase 4 deployment gates remain separate |

**Owner closure (2026-12-03):** Exact AGY final manifest, 359 files, 56 pins, 3 registry identities and four artifacts independently verified (mx6hgob5-z4pnqb exit0); 26/26 targeted recheck (mx6hiqu2-z61i4c exit0), zero skips. Complete exact source/artifact snapshot locked by hash at ../phase3-accepted-lock (mx6hkoxw-xe99ow exit0), manifest 930003ec1be979a6e8a2e25d85009218d0d10c11501bff69e340ac4f2a614f58. No local commit or promotion. Continue in [PHASE4_DEPLOYMENT.md](PHASE4_DEPLOYMENT.md).

## BridgeDev independent AGY delta review — 2026-12-02

**PARTIAL / REVIEW HOLD.** Exact AGY release 0b51bd3dcf7bffe662705204bc1f18f911ea7acb34c7e856e0497608f65d7916 and hooks 6a12683c2497222d5e92cb06de340c7e5f0d25daf33912e2b12c0f51243acc84. Before documentation edits, mx6f0qvi-sn7fnt exit0 independently matched all 355 manifest entries by path/hash (manifest ordering differs), 56 frozen pins and 3 registry identities; no production source changes. mx6f1zvw-zjlnkx exit0: affected release 75/75 and hooks 28/28 (policy/OAuth and synthetic marketplace recovery twice), zero skips. All four AGY-reported corrections pass their regressions. Real marketplace installer SIGKILL coverage remains outstanding; synthetic journal reconstruction is not real interruption.

Independent M8 exact pinned replay mx6f6n3u-55ao3s exit0: 29/29, zero skips. AGY's earlier transient detached pause/retry/cancel failure remains preserved, not reproduced; root cause unestablished. Do not weaken fail-closed uncertain outcome behavior.

Matched-cache diagnostic mx6f3nz6-z1380i and summary mx6f4y8i-ey8egm: 30 seeded balanced AB/BA CPU6 pairs with both exact ELF files pre-read before each process start, no global cache drop. Prior 3D/candidate RSS medians 10426/12928 KiB; paired +2454 KiB CI95 [2364,2692]; candidate max 13392 KiB. PSS 8344/10853.5 KiB; Private_Clean 7840/10346 KiB; Private_Dirty 472/468 KiB; startup .9871875/.915707 ms. Read TOST ratio 1.02509 CI90 [.9722703,1.0807791] PASS. Equal file pre-read does not eliminate the increase. Predominantly clean file-backed residency, not demonstrated heap growth; exact attribution unresolved. The +1536 KiB per-milestone review tripwire in COS_RSS_BUDGET.md is crossed despite remaining below absolute 25 MiB. Explicit owner disposition required before further milestone work. No rebaseline/flag change or repeat-to-green.

New deterministic RED mx6fctzw-1j3r26 exit1 on exact AGY release: interrupted update journal reports had_previous_bundle=true, but backup absent (possible before first rename or after restore). marketplace recover exits0 with recovered:[pydemo], deletes original bundle and journal, changes config. Disposable synthetic fixture only. Root cause src/upstream/installer.rs writes swapping journal before backup rename (2663–2684), then rollback_failed_swap unconditionally removes destination before checking backup (2870–2873). Recovery needs identity/phase-aware restoration, preservation of ambiguous legacy states, checked I/O and repeat-safe commit order; real installer/rollback interruption boundaries must be tested. Two callers currently discard rollback errors and claim rollback success. Other suspected windows (post-restore and finalization) are source-review findings, not separately reproduced. Preserve RED; do not certify Phase 3 until repaired and verified.

Evidence directory ../phase3e-agy-audit/: bridgedev-recheck-provenance.json, bridgedev-recheck/results.json, bridgedev-closure-m8/, bridgedev-warm-footprint.jsonl, bridgedev_missing_backup_red.py, bridgedev-missing-backup-red.json. Independent diagnostics only; no new source fix/build, no locked test changes, no production promotion. Queue ../POST_PHASE3_BUGFIX_TODO.md remains open (REA SQLite, Rust Anything port map, TUI diagnostics, Standard upstream allowlist); no claim of completion. Next: owner RSS disposition, resolve marketplace recovery and test, then queued integration repairs, final gates, Phase 4 deployment acceptance.


## 3A-1 and 3A-2 retained evidence

3A-1: disabled/ungranted registration, lazy stdio, metadata-only status,
audited policy transactions, active removal and no stale grants. Six real
register/remove SIGKILL boundaries, 11/11 twice, active-removal test passed.
Exact retained release SHA256 b3cb0262947986cf5414d62c8733d8c6b99eecdf7048c5f02ade919ed9ae5243.
3A-2: reject ambiguous names, external schema references, duplicate declarations,
depth/size excess, bounded lazy stdio crash backoff. Six red controls;
isolation17/17, product9/9, workspace4/4, workspace jobs3/3, OAuth1/1,
active removal1/1, backoff Rust2/2, warning-denied Clippy. Exact release
SHA256 db4867a3d46895d448dd00f40ac97b34a2c7757d21ca95cd7ba0ce5bc44b85ef.
Matched 30-pair 3A-1/3A-2 RSS12448/10936 KiB, PSS10352.5/8842.5 KiB,
Private_Clean9874/8352 KiB, startup .9198915/.9701205 ms, read ratio .9815901
CI90 [.9246963,1.0419845], PASS. No tripwire crossed. Historical evidence
is not reissued as fresh verification of 3A-3.

## 3A-3 HTTP/OAuth — implementation and negative controls

Registration identity: random 128-bit validated lowercase hex; bind fingerprint
and principal OAuth sidecar. Exact interrupted registration retry preserves ID.
Fresh CLI/marketplace install/update ID; failed installer update restores
prior entry. New register-http disabled/ungranted; legacy add-http remains
enabled-by-default. New static bearer/private CA path binds registration,
config basename, endpoint/route, flags and OAuth binding; no old-path fallback.
Local credential-paths returns paths only. Existing manual entries without ID
retain legacy layout; migration is explicit remove/re-register/provision/grant,
not automatic credential deletion or movement. Static bearer provider-wide,
OAuth principal-bound. Direct local same-UID policy edits remain operator trust.

HTTP: reject URI fragments and specified unsafe numeric routes (including
mapped link-local and known metadata address); preserve literal loopback plain
HTTP and explicit pinned HTTPS TLS identity. Reflection guard checks direct,
Base64, hex and percent representations of bearer in structured responses and
session header. This is bounded known-pattern rejection, not a guarantee
against arbitrary adversarial provider exfiltration. Active removal waits for
admitted bounded operation; it does not guarantee remote termination.

OAuth: private per-config nonblocking rotation lock; actual nonempty grant,
audit preflight and policy recheck before token exchange. Separate audit
exchange intent/outcome, exact policy and old-sidecar CAS before publication.
Bounded digest-only pending marker under policy transaction lease; fsync and
audit before finish. Local oauth-recover verifies owner/policy/credential
digest and records uncertain outcome without repeating token requests. Pending
marker denies admissions. A remote exchange may succeed without local
publication. Local recovery is not remote rollback or physical power-loss proof.

RED receipts (preserved, no weakened assertions):
- mx68j9l2-hsmf0m exit1: old access/refresh and overwrite after re-registration.
- mx692c3e-2jq2ll exit1: old static credential reuse and three encoded reflections.
- mx694tjg-g0xw2m exit1: six invalid route/fragment registration cases. No
  network attempt to forbidden endpoints.
- mx69bq41-fnji4y exit1: concurrent second refresh reached token endpoint.

GREEN receipts:
- mx68h76n-whliva / mx68iebh-gdju1h: registration-bound OAuth, crash and regressions.
- mx697pdr-dhh1f8 exit0: product2/2 and OAuth1/1 on intermediate hook build.
- mx69gum3-4x80gd exit0: OAuth1/1 normal and 1/1 with three actual publication
  SIGKILL stages; wrong recovery/modified state/refresh denied; exact recovery
  did not exchange another token, verified audit.
- mx69ljc3-73se0z exit0: final debug hook product10/10 (including live HTTP
  removal), OAuth1/1 normal, OAuth1/1 crash, policy crash11/11, active removal6/6,
  isolation17/17, workspace4/4 and workspace jobs3/3. 53 total unittest cases.
- mx69p9wm-re1ayh exit0: marketplace identity1/1 (install, failed update,
  successful update, uninstall/reinstall and stale grant), existing synthetic
  malicious archives/integrity/local packages/rollback/cancel/recovery1/1;
  all-target test-hooks Clippy -D warnings PASS.

Final retained debug hook ELF ../phase3a3-http/hooks/veyl SHA256
fb964859911c3ae42ff1ca9e73ca2086aab2a1d1ee07f30e0462090abef7aa98.
Guarded optimized release mx69qset-yqpbem exit0 (2m35s), exact retained
../phase3a3-http/release/veyl SHA256
debb263d08e1e99ee558fa32f58afa3f2a40de63871a5c7fe168321e404fb86f.
mx69ujs7-qlffql exit0: product10/10, OAuth1/1, lifecycle5/5, active removal6/6,
isolation17/17, workspace4/4, workspace jobs3/3, marketplace identity1/1 and
synthetic marketplace1/1 (48 cases total), release all-target Clippy -D warnings.
No skips. Exact release REA mx69uxix-smtgfg exit0: PIE/NX/full RELRO and
stack-protector evidence, no RPATH/RUNPATH; FORTIFY unknown, CET disabled.
Manifest diff empty and git diff --check passed (mx69tubi-nrnz33).
Focused guarded release Rust tests mx69z6oi-hxaya6 exit0: upstream:: 7/7,
zero failures/ignored; filtered tests are not claimed as executed. This
includes backoff, typed reauthorization, and installer validation.
Full real-provider/browser marketplace cases are not implied by synthetic
PASS; existing Phase 4 deferrals remain.

### Matched footprint and active samples

mx69x3s6-9lms61 exit0; summary extracted mx69ysj2-5bk5a2 exit0.
Exact 3A-2 release vs exact 3A-3 release, CPU6, 30 balanced randomized AB/BA
pairs, 500ms idle, same existing fixture, 210 groups of 40 timed reads per ELF.

| Median metric | 3A-2 reference | 3A-3 candidate |
| --- | ---: | ---: |
| Idle RSS (KiB) | 12472 | 12540 |
| PSS (KiB) | 10371 | 10439.5 |
| Private_Clean (KiB) | 9882 | 9954 |
| Startup (ms) | 0.8850915 | 0.917047 |

Paired median RSS delta +60 KiB, CI95 [-18,146]; max candidate 12780 KiB.
Neither review tripwire crossed; no generalized nonincrease claim. Read TOST
ratio .9883365652 CI90 [.9720383362,1.0049080676], PASS inside [.9,1.1].
Previous 3A-2 absolute RSS measurement differs from same-run reference;
compare matched pairs, do not infer regression from unrelated runs.

Separate 10ms sampled active disposable tests, no statistical claim:
stdio gateway peak 12932 KiB, peak 3 descendants, sampled aggregate tree RSS
32464 KiB (shared pages may be counted twice); HTTPS gateway peak 13564 KiB,
zero gateway descendants. Both tests passed; all gateway processes exited
and stdio removal asserted no matching worker. Remote TLS peer lives in the
fixture process and is excluded from gateway tree. These active measurements
are not part of idle budget. Raw samples and harness retained.

Evidence ../phase3a3-http/{targeted-receipts.json,hardening.json,footprint.jsonl,
active-footprint.py,active-footprint.jsonl,hooks/veyl,release/veyl}.

## 3C optional provider adapter contract

Owner requested 3C before 3B. 3B remains pending; this is not a waiver
of its exit requirements. Added docs/PROVIDER-ADAPTER.md,
examples/provider_adapter_fixture.rs and tests/provider_adapter.py.
One-shot VYADPT01 framing, exact capability mask 0x01, existing 272-byte
provider claims, SHA-256-bound request body <= 1 MiB, Ed25519 evidence,
bounded typed refusal. The Rust example is a test signer, not a real browser
observer, production signer, new gateway endpoint, tool grant, or runtime
service. Controller checks pinned executable and launches an offline
Bubblewrap child with disposable keys. Verified distinct network namespace,
no effective capabilities, NoNewPrivs, and inaccessible gateway config,
workspace, audit and user runtime directory. No real provider keys used.

Six integration cases cover real signed capture/restore/usage, version and
capability refusal, exact maximum body and oversize, malformed/trailing
frames, hash/expiry/binding/sequence rejection, independent forged proof
rejection, cross-session/client denial, replay, nested unauthorized tools,
grant and key revocation, disconnect/timeout and observed child teardown.
Initial timeout test exposed an EOF/kill race in the fixture controller;
keep stdin open until the owned sandbox exits and discard late output.
Initial rotation test accidentally duplicated a trust anchor (503); retain
that invalid-policy control, then test valid unique replacement, old proof
denial and successful fresh replacement-key admission. No gateway change
was made to accommodate these test failures.

Final adapter release mx6agwhr-kqnoed exit0, 6/6; hook matrix
mx6ahfdx-al1l08 exit0, 50/50 (adapter 6, provider fence 9, Code Mode 9,
human requests 9, image export 10, sessions 7). Release regression results:
provider fence 8, Code Mode 6, human requests 5, image export 6, sessions 5
plus adapter 6 = 36 passing; two hook-only session cases intentionally
skipped in release and executed in hook matrix. Fixture rustfmt and
guarded release Clippy -D warnings mx6ahhn2-02h693 exit0.

Retained reference fixture ../phase3c-adapter/provider_adapter_fixture
SHA256 0a7968dda6c52ec41f94bed6069b6bb4d38b510882a18ec15950327819531e0f.
Reused exact 3A-3 gateway release and debug hooks, not rebuilt or deployed.
No production Rust, Cargo manifest, lockfile, gateway persistence or runtime
path changed for 3C; the existing 3A-3 footprint/read-equivalence evidence
therefore remains evidence for the identical gateway bytes. No fresh
performance claim about external adapter work. All tests were local to the
candidate; independent locked acceptance, real browser automation and
deployment remain out of scope. Raw process receipts in
../phase3c-adapter/targeted-receipts.json.

## 3B Linux platform boundary

Added explicit local `veyl platform --runtime`. The historical
`platform` and stdio `platform-probe` reports remain unchanged.
Runtime reports actual strict descriptor resolution, genuine procfs,
pidfd opening, existing sandbox no-op admission, and read-only systemd
user manager query. Prerequisite availability is not a client grant:
`authority=not_evaluated`. No polling, background service or new dependency.
The no-op diagnostic binds /usr/lib read-only rather than caller workspace.
Strict private-store directory opening now reuses linux_fs::open_absolute_dir;
procfs fd validation is shared by regular-file reopening and sandbox fd
checks. Existing owned process, resource, launch and teardown primitives
remain concrete; no additional generic OS/process abstraction.

Fixed installed-service state handling: unavailable/malformed manager
responses no longer become false/inactive; unexpected unit type is refused.
Transitioning states remain active; inactive/failed needs MainPID=0.
Explicit config-only status stays independent of the user bus. Unified
status with an installed unit and unavailable manager now returns an error.
This intentionally changes the previous ambiguous status behavior.
Absent unit file retains existing semantics; no root/system service fallback.

Red on 3A-3 mx6atq6s-2kskex: 4 runtime tests failed (new command absent);
existing inherited-fd denial passed. First debug mx6aw2aa-txbo0q 18/18.
Additional red mx6axtlw-ggfmvh: 7/8; installed-unit unavailable bus
incorrectly reported inactivity. Corrected build mx6ayjau-zpbp9v exit0.
Final debug runtime/probe/isolated service mx6b4w5m-fiizi6 11/11.
Native OAuth selected corruption/root replacement/scoped edit
mx6b8duw-4li72v 3/3. Historical OAuth preview invoked with wrong executable
name failed startup; supported veyl-connector alias, byte-identical copy,
mx6b8lwc-cdwkap 6/6; historical suite untouched. Command tests and
provider crash recovery mx6b6v9v-01ez89: 20 passing, two hook cases
skipped then explicitly run; goal import crash test mx6b9i49-2gyp80 passed
(subsequent incorrect class selector failed); Fenced.test_crash_recovery
mx6baxdf-99yb36 passed. Its subsequent ps returned 1 for no cargo/rustc.
No live service activation or lifecycle test executed.

Release build mx6b56bk-zkyy56 launcher deadline SIGKILL left detached
Cargo/rustc; observed completion before retry. Guarded follow-up
mx6bbadc-e3fnv6 exit0, retained release SHA256
4d2930ae885abd1dd3a4db98572b88d16e7fcf82552ccc9ac7cb9b63fbb9bde8.
Hook SHA256 d9d7d665fddc92cf554a5e0a0817b50d3255511ac0f4a4a0efb50e1041b194c0.
Release mx6bbon3-ksy7rk exit0, 24/24: runtime 8, platform 2, product 10,
isolated service 1, OAuth native 3. Runtime tests include genuine missing
Bubblewrap/procfs, fake procfs, disabled nested user namespaces, seccomp
openat2 denial, inherited fd and installed-unit unavailable manager.
Guarded warning-denied release all-targets Clippy and focused Rust
mx6bbm1h-to5xwr exit0: 2 linux_fs, 1 PID-reuse/boot/namespace identity,
4 service CLI (7 total). Hardening mx6bcf3r-eqguwn: exact release PIE,
NX, full RELRO, stack protector symbol, no RPATH/RUNPATH; FORTIFY
unknown, CET disabled. Binary bytes 16,903,080 vs 16,888,224 (+14,856).
Manifest/lockfile unchanged.

Matched footprint mx6bg1jc-ki48qs exit0, summary mx6bho7c-pp2cpv exit0:
30 balanced AB/BA pairs, CPU6, 8400 reads per ELF; exact 3A-3 versus
3B release hashes above. Median RSS 12594/12562 KiB; paired median
delta +10 KiB, CI95 [-116,48], candidate max 12864 KiB; no review tripwire.
Median PSS 10500/10462, Private_Clean 10012/9974 KiB, startup
.9598325/.966945 ms. Read ratio .9948122706, CI90
[.9569395732,1.0341838518], strict TOST PASS within [.9,1.1].
No generalized RSS reduction or speedup claim.

Only x86_64-unknown-linux-gnu installed. Added compile-time baseline flag
and entry-point denial before aliases/internal workers on other Linux
architectures; inert platform/version/probe only. Native other-architecture
execution cannot be certified; no new toolchain installed.
Final guarded build mx6bip4z-7azwn4 exit0, release SHA256
b08aef0981f437d4313ac6bb4e0582bc3d8be7f76c91d19833d7559aba7a63bc.
Exact final release 24/24 targeted Python mx6bx1j9-ervm8s exit0.
Exact matched footprint mx6bxyo3-8gdseo and summary mx6bzmrh-19thqe
exit0: 30 pairs vs 3A-3, RSS medians 12550/12966 KiB, paired median
+434 KiB CI95 [338,516], max 13320 KiB; PSS 10478.5/10879,
Private_Clean 9978/10382 KiB, startup .901266/.9146945 ms.
Read ratio 1.03818015 CI90 [.98787964,1.09104185], strict TOST PASS.
RSS increased in this comparison but below both review tripwires.
REA and manifest/diff verification mx6bzp4q-fvlhdm exit0.
Final matrix will exercise the additional baseline unit test and Clippy.
Independent acceptance and commit remain pending.

## 3D scope and design deviation (before implementation)

Keep the existing explicitly invoked dashboard pairing and inert local
human-request workflow; do not add a remote desktop tool or launch a
browser from a new gateway path. Add an on-demand local CLI-only coarse
session prerequisite report. Validate the canonical private user runtime
directory, exact Wayland/Sway socket names and socket peer UID/PID/executable
against the installed Sway, plus a canonical local session-bus peer.
Connections are bounded, send no protocol bytes and disclose no paths,
process IDs, environment or compositor state. No session = unavailable,
manual terminal handoff remains possible. Existing explicit legacy browser
open and onboarding semantics remain unchanged; the new report grants
no permission and is not a certification of those launchers.
Screenshot and clipboard extension require a separately agreed exact
per-client grant/consent/isolation design. Do not infer authorization from
phase continuation. No real desktop interaction; isolated fixture only.

## 3D local desktop boundary — implementation and tests

Added src/platform/linux/desktop.rs, CLI routing and
tests/wayland_operator.py. `veyl platform --desktop` reports only
sway, session_bus, graphical_handoff and authority=local_operator_only.
Canonical /run/user/<uid> must match XDG_RUNTIME_DIR, be owned by the
non-root user and mode 0700, with strict descriptor resolution and genuine
procfs. Validate canonical wayland-N and exact sway-ipc UID/PID socket;
require both peers to match the installed Sway executable inode and same PID.
Canonical bus endpoint must have a known installed broker/daemon or user
systemd peer. Before/after socket identity and peer credentials checked,
250ms timeout per connect, no protocol bytes sent. This is a coarse local
endpoint observation, not D-Bus readiness, GUI ability, or a grant; no
general defense against a compromised same-UID operator. No new remote
desktop tool, permission, dependency or resident process.

Red on exact 3B release mx6c2kde-s13hpb: three expected missing-command
failures; existing remote-tool denial/manual pairing test passed; actual
private Sway fixture started. Debug hook build mx6c3hks-qbzex9 exit0.
mx6c4je0-m1n0xx exit0: desktop4, human9, runtime8, probe2 (23 cases).
Expanded desktop5/5 mx6c5f4z-hwdapo exit0: saturated socket backlog bounded,
fake peers receive EOF without protocol bytes. Real fixture is separate
headless Sway/pixman and D-Bus, no host display/runtime bus, no real GPU
or input devices; private processes explicitly reaped. Includes wrong
environment/socket, symlink, headless/no-bus, manual pairing and remote
tool denial. Extra tests were added after hook build, production Rust
unchanged. Exact optimized final build mx6c5okh-2bw1se exit0 (2m24s).

## Phase 3 final local verification

Exact retained uninstrumented release ../phase3d-desktop/release/veyl:
edb182f4bf3083120c1781aedce6b1bf26ac87257caa3f6c6abe2028614e7e22.
16,923,848 bytes (3B final 16,903,088; +20,760).
Debug hook ../phase3d-desktop/hooks/veyl:
d3e4be36d08611a3e9aea37ef6ea414bfb32af840db1ac83e5514c6cb4f5a364.
Release matrix mx6c97jl-k27apy exit0: 32 suites, 185 executed/passing
(180 Python, 5 Node), one intentional release-only command crash skip
executed on hooks. Hook matrix mx6c8w4p-uesnk8 exit0: 26 suites, 257/257,
zero skips. Two rounds of 118 cases (checkpoint39, provider9, patch11,
command11, session7, code9, human9, image10, policy11, OAuth1, goal import1),
plus scoped receipts2, adapter6, desktop5 and platform8. Real SIGKILL
publication/recovery boundaries, not only injected persisted state.
Per-suite exact binary digests before/after, raw logs and results.json
in matrix-release/ and matrix-hooks/; final_matrix.py retains inventory.

mx6c9afs-w7do8i exit0: normal and release all-targets Clippy with warnings
denied, full release Rust 197/197 (54 library, 121 binary, 3 parity,
9 operator, 6 onboarding, 4 mutation), zero ignored.
mx6cbxp2-ei2lp0 exit0: fresh exact ELF REA PIE/NX/full RELRO, stack protector
symbol present, no RPATH/RUNPATH, FORTIFY unknown, CET disabled; three
DT_NEEDED entries, not an ABI or exploitability certification.
mx6carqs-gz2v1f exit0: 56 frozen pins and three registry identities,
v0.9.3 manifest and lockfile equality, crate forbid(unsafe_code) headers
and diff check; source manifest 355 entries, guarded source fingerprint
900e48bd2a7408afcfbdb63a0ff0a42999ca81269da8322a2ac234bf281ef9d2.
provenance-before.json and SOURCE-before-SHA256SUMS retain the pre-doc-edit
identity. No frozen test changed or independent certification inferred.

Supplemental exact-artifact verification mx6cmosf-kl6f3r exit0:
permission modes 3 pass/2 missing-baseline skips, SEC-04 release4 pass/
4 expected hook-only skips, synthetic marketplace2/2, hook active-removal
6/6 and SEC-04 twice 8/8 each including actual interruption/recovery.
Verified the retained published 0.6.1-beta baseline digest
b534c40338a9a52e2d9e7805ee551051bbb88ce0655cbffdc23d37b9ffea9a39;
both migration cases executed mx6cndwg-88jsu5 exit0, no remaining skip
in this supplemental selection. Additional 11 release and 22 hook passes,
separate from the planned matrices; combined 196 release, 279 hook.
No real-provider downloads or real browser invocation.

### Final allocation gate — PASS

Isolated instrumentation copy mx6cbcjr-q706s8 exit0, four exact changed
files as approved; guarded release build mx6cfxad-57r7t1 exit0 (2m09s).
Reference ../allocator-phase2-sessx-preview/veyl SHA256
7ad9db1e135091da0e99cbd005332ca2cc9e7e61ca6956b640f2efafe5fbcd4c;
candidate ../allocator-phase3-final-preview/veyl SHA256
bb779216693737ab1404df3019dddc1e5daf61ea681ddf2d280f95efc189f676.
Matched 111-byte executable paths, pinned three benchmark script digests,
instrumentation marker absent from retained uninstrumented release.
mx6cjdlh-12a0qe exit0, all five benchmark stages passed:

| Region | Pairs | Reference min/median/max B | Candidate min/median/max B | Ceiling B |
| --- | ---: | ---: | ---: | ---: |
| Capture | 42 | 2112/2112/2112 | 2112/2112/2112 | 2112 |
| Restore | 42 | 5675/5675/5675 | 5675/5675/5675 | 5675 |
| Batch | 18 | 10815/10815/10815 | 10815/10815/10815 | 10815 |
| Auto capture | 18 | 3308/3308/3308 | 3308/3308/3308 | 3308 |

No positive paired delta in any region; every sample meets its unchanged
ceiling and candidate median <= same-trial reference maximum.
Raw matched logs, allocator-identities.json, allocator-stages.json,
allocator-summary.json and allocator_matrix.py under ../phase3d-desktop.
Logical Rust requested-byte peaks during established fixed-path-count
calls; not total process, allocator metadata, kernel or Git memory.

### Final matched footprint and read equivalence — PASS

mx6ckhyn-6y5z77 exit0; summary mx6cm9tc-a4jo3b exit0.
Same retained exact 3B release versus exact final uninstrumented release,
30 randomized balanced AB/BA pairs on CPU6, 500ms idle,
210 groups of 40 reads per binary, no discarded observations.

| Median | 3B | Phase 3 final |
| --- | ---: | ---: |
| Idle RSS KiB | 12584 | 9764 |
| PSS KiB | 10503.5 | 7674 |
| Private_Clean KiB | 10008 | 7176 |
| Startup ms | .8634575 | .9955145 |

Paired median RSS delta -2880 KiB, CI95 [-3010,-2756], max 9940 KiB.
Neither tripwire crossed; no causal attribution or general memory
improvement claim. Startup paired median +.153425ms CI95 [.1117905,.1991535].
Read geometric ratio 1.038053074 CI90 [.981358401,1.098023091], strict
TOST PASS inside [.9,1.1]. Full raw distributions in footprint.jsonl.
Compare matched observations only, not unrelated milestone medians.

## Closure replay and independent-review disposition

Exact final candidate V7 replay mx6cs5ud-bcm6jf exit0: 8/8, zero
skips, pinned migration baseline and release identity unchanged. The
four pinned M8 replacement suites and pinned product helper copied
unchanged into a disposable fixture: first closure run
mx6ctvll-6blf13 failed its skip gate (missing VEYL_GOAL_CRASH_TEST);
corrected runner environment only, retained first result.
mx6culck-8gt9mr exit0: durable goals11/11, goal runner13/13,
scoped orchestration3/3 and independent scoped probes2/2, zero skips.
All 37 additional executed cases passed on exact final release/hooks.
This is same-agent reproduction of independent-authored tests,
not independent AGY acceptance. Evidence ../phase3d-desktop/
{closure-v7,closure-m8,closure-m8-final}.

Independent review snapshot prepared mx6cwov3-tgecod exit0, 355 source
files copied and hash checked, manifest SHA256
5a10d3bd9edded9f88f13f3689e9f056a98fa0d4ed49e2b73b5a7653399fa3f1.
Snapshot and exact binary copies in ../phase3d-desktop/independent-review-input.
Local AGY wrapper was not used because it automatically adds
--dangerously-skip-permissions. Direct sandboxed CLI first invocation
mx6cx8b9-sladve stopped after plan-mode incompatibility warning;
mx6cybst-w4udks exit0 produced a read-only plan, not a verdict.
Scoped continuation mx6d0ixe-paay2d stopped (auto mode unavailable,
default fallback); exit1, no independent verification result.
No permission bypass, source mutation or promotion authorized.
Original manifest and git diff check mx6d205i-df9036 exit0 before this
documentation-only addition. Formal independent acceptance remains OPEN.

## Remaining gates and continuation

3A through the minimal 3D functional scope implemented and exercised in
the final matrix above. Final matched-path allocation and footprint gates
passed. Formal local commits remain pending under owner's no-auto-
commit rule. No independent certification or production readiness claim.
Screenshot/clipboard extension requires explicit per-client consent and
isolation agreement; real browser, live desktop actions, native Windows,
Termux and alternate Linux architectures remain unverified/deferred.
All seven Phase 4 deployment deferrals remain mandatory. No threshold
change and no silent repeat to seek a green result.

## Build and safety provenance

Candidate base d710e4e07739f1829420e1af0759c4245af293bc. Existing local-only
guarded_cargo.py modification preserved. Rust 1.100.1; guarded Cargo only;
NTFS3 cache bind verified, not modified. Live agent-context system/project
bootstrap, Rust engineering/domain-routing/networking/hardening rules read;
reference skills pin 0e94a9e517cb2539bfd30694f5d785f610c27374. No new dependency,
service, package, mount, fstab edit, main edit, production credential change,
automatic apply, commit, push or deployment. Retain raw red/green receipts.

## AGY Independent Phase 3 Acceptance & Remediation — 2026-12-02

Verdict: PARTIAL (all Phase 3 functional, security-remediation, release/hook
matrix, V7, allocation, and read-TOST gates PASS on corrected binaries; overall
verdict remains PARTIAL because AGY authored four Rust/test fixes that require
subsequent independent BridgeDev verification, `rss_nonincrease_established` was
false vs cold-cached 3D binary under Linux page-cache fault-around, one
intermittent M8 `goal_runner` failure was observed and preserved in run 1 before
passing cleanly, and agreed Phase 4 deferrals remain intact).

Evidence root: `../phase3e-agy-audit/` (historical `../phase3d-desktop/`
preserved untouched).

### Baseline provenance and pins verified before edits

- Repository base commit `d710e4e07739f1829420e1af0759c4245af293bc` plus
  BridgeDev's uncommitted Phase 3A-3/3B/3C/3D working tree; 354/355 files matched
  `../phase3d-desktop/SOURCE-after-SHA256SUMS` (sole delta: BridgeDev's closure
  doc addition in `docs/development/PHASE3_MILESTONES.md`).
- `Cargo.toml` and `Cargo.lock` verified byte-identical to tag `v0.9.3`;
  `#![forbid(unsafe_code)]` verified in `src/main.rs`, `src/lib.rs`, and
  `src/monitor.rs` with zero `unsafe` blocks anywhere in `src/`.
- Verified 56/56 frozen test pins (28 legacy, 10 Step 1, 15 M8, 2 V7
  `locked_two_mode_v7.py`/`gate_fixture.py`) and 3/3 registry identities;
  preserved prior ELFs `../phase3d-desktop/release/veyl`
  (`edb182f4bf3083120c1781aedce6b1bf26ac87257caa3f6c6abe2028614e7e22`),
  `../phase3d-desktop/hooks/veyl`
  (`d3e4be36d08611a3e9aea37ef6ea414bfb32af840db1ac83e5514c6cb4f5a364`), and
  `../phase3c-adapter/provider_adapter_fixture`
  (`0a7968dda6c52ec41f94bed6069b6bb4d38b510882a18ec15950327819531e0f`).

### Defects reproduced on prior 3D release and fixed by AGY

All four defects were reproduced (RED) on the exact retained 3D release ELF
`edb182f4bf3083120c1781aedce6b1bf26ac87257caa3f6c6abe2028614e7e22` in
`../phase3e-agy-audit/red-defects.log` and `../phase3e-agy-audit/red-defects2.log`.
The Rust changes and added regression tests below were authored by AGY and
require independent BridgeDev verification:

1. **Interrupted marketplace install rollback policy deadlock (`src/upstream/installer.rs`):**
   - Root cause: `execute_install` opened `PolicyFile::commit_edit` with marker
     `marketplace:install:{id}:{op_id}`, whereas `rollback_failed_swap` passed
     `marketplace:rollback:{id}:{op_id}` and discarded `commit_edit` errors via
     `let _ = ...`. An interrupted install after `policy.begin` caused rollback
     to fail silently, delete `.journal-{op_id}.json`, return `{"recovered":[id]}`
     (exit 0), and leave `.clients.json.policy-pending` permanently wedged.
   - Fix: fail closed before bundle swaps if `policy.pending_client()?.is_some()`;
     keep `.journal-{op_id}.json` if `commit_edit` fails after `pending_client`
     publication; make `rollback_failed_swap` return `Result<(), String>`, detect
     and reuse matching `marketplace:install:{id}:{op_id}` pending markers,
     require healthy audit when `audit_log` is configured, call shared
     `remove_server_grants`, and delete journal/bundles only after `commit_edit`
     succeeds; propagate error in `reconcile_interrupted_inactive`.
   - Regression test: `tests/plugin_marketplace_identity.py::test_interrupted_install_recovery_and_oauth_uninstall`
     (covers `before_publish`/`after_publish` recovery and audit-unavailable
     negative control).
2. **Marketplace uninstall fails when OAuth references the provider (`src/upstream/{mod.rs,admin.rs,installer.rs}`):**
   - Root cause: `installer::uninstall` (and `rollback_failed_swap`) stripped
     `target_id` only from `mcp_servers` and `clients[*]`, leaving dangling
     entries in `oauth.allowed_server_tools` and `oauth.yolo_workspace_roots`,
     so `parse_clients` rejected `commit_edit` with
     `Tool grants require a registered and granted server` (exit 2).
   - Fix: extracted shared `pub(super) fn remove_server_grants(document: &mut Value, id: &str)`
     in `src/upstream/mod.rs` and used it uniformly in `admin.rs`,
     `installer::uninstall`, and `installer::rollback_failed_swap`, plus pending
     policy guard on skill uninstall and unit test
     `remove_server_grants_clears_client_and_oauth_references`.
   - Regression test: `tests/plugin_marketplace_identity.py::test_interrupted_install_recovery_and_oauth_uninstall`.
3. **AWS IPv6 IMDS ULA SSRF bypass (`src/upstream/http.rs`):**
   - Root cause: `endpoint()` checked IPv4 metadata (`169.254.169.254`), mapped
     v4 link-local, and `fe80::/10` / loopback / unspecified, omitting `fd00:ec2::254`.
   - Fix: added `Ipv6Addr` parsing check blocking `fd00:ec2::254` in `endpoint()`
     with unit test `endpoint_rejects_metadata_link_local_and_fragments`.
   - Regression test: `tests/product_features.py` (`fd00:ec2::254` SSRF case).
4. **Duplicate `Mcp-Session-Id` header reflection validation bypass (`src/upstream/http.rs`):**
   - Root cause: `Http::request()` read only `.get("Mcp-Session-Id")` (the first
     header); an upstream sending a benign first header and reflecting the bearer
     token in a second `Mcp-Session-Id` header bypassed `probe`.
   - Fix: reject any response with `response.headers().get_all("Mcp-Session-Id").iter().count() > 1`
     and use checked/saturating accumulation (`total.saturating_add(chunk.len())`)
     for streamed response length accounting.
   - Regression test: `tests/product_features.py` (duplicate `Mcp-Session-Id`
     secret reflection subtest).

### Corrected candidate artifacts and post-fix verification ledger

- Corrected release ELF: `../phase3e-agy-audit/release/veyl` SHA-256
  `0b51bd3dcf7bffe662705204bc1f18f911ea7acb34c7e856e0497608f65d7916` (16,945,376 bytes).
- Corrected test-hooks ELF: `../phase3e-agy-audit/hooks/veyl` SHA-256
  `6a12683c2497222d5e92cb06de340c7e5f0d25daf33912e2b12c0f51243acc84`.
- Guarded Clippy (`dev`, `--features test-hooks`, `--release`, `--all-targets -- -D warnings`): all PASS (`../phase3e-agy-audit/clippy-and-rust-tests.log`).
- Release Cargo tests: `199/199` passed, `0` failed, `0` ignored (`54` lib + `123` bin + `3` parity + `9` operator + `6` onboarding + `4` mutation).
- Release matrix (`../phase3e-agy-audit/matrix-release/results.json`): `32/32` suites PASS, `186` passed cases, `1` intentional release-only `cos_commands` crash skip (`ran=187`, `skipped=1`).
- Crash-hook matrix (`../phase3e-agy-audit/matrix-hooks/results.json`): `26/26` suites PASS (`257/257` cases, `0` skips: twice-executed 11 crash suites including `goal_import` + `scoped_receipts` `2/2` + `adapter_hooks` `6/6` + `desktop_hooks` `5/5` + `platform_hooks` `8/8`).
- Supplemental matrix (`../phase3e-agy-audit/matrix-supplemental/results.json`): `6/6` suites PASS (`33` passed cases, `4` intentional `mutation_audit_modes_release` crash skips; includes `permission_modes` `5/5` with pinned `0.6.1-beta` baseline `b534c403...`, `marketplace_synthetic` `2/2`, `active_removal_hooks` `6/6`, and twice `mutation_audit_modes_hooks` `8/8`). Note: first `supplemental` invocation (`matrix-supplemental-harness-fix`) failed on wrong harness env var names before correcting `../phase3e-agy-audit/final_matrix.py`.
- Frozen V7 replay (`../phase3e-agy-audit/closure-v7/report.json`): `8/8` PASS, `0` skips.
- M8 replacement replay: run 1 (`../phase3e-agy-audit/closure-m8-run1-intermittent-fail`) hit an intermittent failure in untouched M8 `goal_runner.py::test_04_detached_pause_retry_and_cancel` (`Job execution outcome uncertain`, 0/25 standalone reproductions, 0/5 full-suite reproductions); subsequent clean full replay (`../phase3e-agy-audit/closure-m8/results.json`) PASS `29/29` (`durable_goals` `11/11`, `goal_runner` `13/13`, `scoped_orchestration` `3/3`, `independent_scoped_probe` `2/2`, `0` skips).
- REA ELF inspection (`../phase3e-agy-audit/{hardening,dependencies}.json`): `pie=enabled`, `nx=enabled`, `relro=enabled` (`PT_GNU_RELRO` + `BIND_NOW`), `stack_protector=enabled`, `rpath=disabled`, `runpath=disabled`, `needed_count=3`, `issue_count=0`.
- Allocation gate (`../allocator-phase3e-agy1-preview/veyl` SHA-256 `1f3fa19ff5c5f423026ddab52faa21363a2da2de040f8feaba129622238035d3`, 111-byte path length, `../phase3e-agy-audit/allocator-summary.json`): all 4 unchanged ceilings PASS under owner-approved criterion (`capture` 42 pairs ref `2103/2112.0/2112` cand `1728/2112.0/2112` cap `2112`, positive deltas `pair 17: +9, pair 19: +9`; `restore` 42 pairs ref `5291/5675.0/5675` cand `5291/5675.0/5675` cap `5675`, positive deltas `pair 15: +288, pair 28: +384`; `batch` 18 pairs ref `10806/10815.0/10815` cand `10431/10815.0/10815` cap `10815`, positive delta `pair 12: +9`; `auto` 18 pairs ref `2924/3308.0/3308` cand `2924/3308.0/3308` cap `3308`, positive deltas `pair 1: +9, pair 2: +9, pair 3: +384, pair 9: +9`).
- Matched CPU6 footprint and strict read-latency TOST (`../phase3e-agy-audit/{footprint.jsonl,footprint-summary.json}`, 30 AB/BA pairs comparing `phase3d-desktop/release/veyl` `edb182f4...` vs `phase3e-agy-audit/release/veyl` `0b51bd3d...`):
  - Read equivalence PASS: geometric ratio `1.017713993`, 90% CI `[0.980908508, 1.055900489]` inside `[0.90, 1.10]` (`210` groups x `40` reads per binary).
  - Startup median improved (`0.9463 ms` -> `0.9060 ms`, paired `-0.0479 ms`, CI95 `[-0.0698, -0.0130]`).
  - Idle RSS/PSS/Private_Clean medians: baseline `10480 / 8407 / 7894 KiB` vs candidate `12924 / 10844 / 10336 KiB`, `rss_nonincrease_established: false` (raw measurement preserved without rerun). Direct `/proc/<pid>/smaps_rollup` inspection confirms writable heap/stack `Private_Dirty` is `400 kB` (`3E`) vs `404 kB` (`3D` and `3B`) and `Shared_Clean` is `2116` vs `2100 kB`; the `+2380 kB` delta on `0b51bd3d` vs `edb182f4` comes entirely from read-only `Private_Clean` page-cache fault-around on the newly written ELF (note `3B` warm cache was `12584 KiB` in `phase3d-desktop/footprint.jsonl`).
- Process cleanup verified: zero leftover `veyl`, `provider_adapter`, `cargo`, or `rustc` processes after completion.
- All agreed Phase 4 deferrals remain intact and unexpanded.

## AGY Post-Phase-3 Final Verification Checkpoint (`phase3h-final`) — 2026-12-03

Verdict: **PASS (Ready for Phase 4 isolated deployment verification; NOT production promotion).**

AGY independently verified the post-Phase-3 corrective candidate built cleanly by BridgeDev (`mx6ghm83-35bbwn`) from base `d710e4e07739f1829420e1af0759c4245af293bc` (`359` source files, working tree digest `77971b18cfe4b359d622f748709a8e4c25e3472efd94bf0bc58c853aadf5bc83`, guarded fingerprint `56d64eb18700a63d8dd24086b84bca0026743f371d659d02a8dca63fd75cb89b`) without introducing any new AGY Rust source changes in `phase3h-final`. Owner disposition in `COS_RSS_BUDGET.md` defers optimization to Phase 5 and approves proceeding past the RSS review tripwire while preserving measurements and enforcing all other gates.

### Exact verified artifacts

- Release ELF: `../phase3h-final/release/veyl` SHA-256 `25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c` (17,000,136 bytes).
- Test-hooks ELF: `../phase3h-final/hooks/veyl` SHA-256 `f192b525da60bfa89f20d5d68ebb15328c012cf2052b29600b80d32d2784b52e`.
- Instrumented allocator ELF: `../allocator-phase3h-fin1-preview/veyl` SHA-256 `1fcb0fb127ec60e1efb8ac37dc9d481c5a8c94fe7fe196a5b08d1b2b02b10b4d` (111-byte matched path; four expected instrumentation files only).
- Provider adapter fixture: `../phase3c-adapter/provider_adapter_fixture` SHA-256 `0a7968dda6c52ec41f94bed6069b6bb4d38b510882a18ec15950327819531e0f`.
- Provenance snapshots: `../phase3h-final/{provenance-before.json,SOURCE-before-SHA256SUMS,provenance-after.json,SOURCE-after-SHA256SUMS}` (56/56 frozen pins, 3/3 registry files, `Cargo.toml`/`Cargo.lock` byte-identical to `v0.9.3`, `#![forbid(unsafe_code)]` intact).

### Recovery & integration verification

1. **Marketplace recovery (`src/upstream/installer/transaction.rs`):**
   - Verified `committed_audit_boundary.py` (`6/6` pass on `hooks/veyl`: committed install with corrupted ledger fails closed preserving pending marker, journal, backup, and `2.0.0` receipt, then recovers cleanly once healthy).
   - Verified `../phase3h-final/verify_marketplace_extra.py` (`10/10` pass): repeated SIGKILL recovery on committed update (`after_commit` -> `after_cleanup` -> `after_finish` -> clean `2.0.0`), missing backup during `swapping` fails closed preserving journal/pending/receipt while missing backup during `committed` cleanly finalizes `2.0.0`, concurrent `recover`/`uninstall`/`update` denied while lease active, and corrupt journal preserved fail-closed.
2. **Reviewed integration fixes:**
   - **REA SQLite database/WAL projection** (`src/upstream/workspace.rs`, `src/jobs/upstream_workspace.rs`): `reviewed_provider_paths.py::test_sqlite_wal_and_isolation` plus `verify_marketplace_extra.py::test_subdir_sqlite_wal_and_nonregular_wal_denied` pass (top-level and nested subdir WAL rows match verbatim, outside paths/symlinks/hardlinks/non-regular `-wal` directories fail closed).
   - **Rust Anything port map** (`src/upstream/workspace.rs`): `reviewed_provider_paths.py::test_port_map_and_isolation` passes (approved `repo` projections succeed, outside paths and non-empty `crates` arrays fail closed).
   - **TUI qualified tool names & sanitized diagnostics** (`src/http/activity.rs`, `src/http/mod.rs`, `src/bin/monitor_tui/mod.rs`): `upstream_activity.py::test_metadata_attribution`, `activity_features.py` (`3/3`), and Rust unit test `qualified_upstream_failure_detail_is_rendered` pass without leaking sensitive payloads/canaries.
   - **Standard/YOLO allowlist, revocation & isolation** (`src/upstream/mod.rs`, `src/upstream/installer.rs`): `upstream_activity.py` (`4/4`: Standard allowlist exclusion/pre-dispatch denial for direct & `mcp_servers_call`, YOLO explicit allowlist enforcement, explicit server-wide legacy compatibility, cross-client isolation, and live revocation) passes.

### Full test, hardening, allocation & performance gates

- **Guarded Clippy (`-D warnings`) & release Cargo tests (`../phase3h-final/clippy-and-rust-tests.log`):** `dev`, `--features test-hooks`, and `--release` `--all-targets` exit `0`; Cargo tests `200/200` pass, `0` failed, `0` ignored (`54` lib + `124` bin + `3` parity + `9` operator + `6` onboarding + `4` mutation).
- **Release matrix (`../phase3h-final/matrix-release/results.json`):** `35/35` suites pass (`195` passed, `1` intentional release-only `cos_commands` crash skip; `ran=196, skipped=1`).
- **Crash-hook matrix (`../phase3h-final/matrix-hooks/results.json`):** `29/29` suites pass (`273/273` passed, `0` skips: twice-run 11 crash suites including `goal_import`, twice-run `marketplace_crash` `5/5`, `committed_audit_boundary` `6/6`, `scoped_receipts` `2/2`, `adapter_hooks` `6/6`, `desktop_hooks` `5/5`, `platform_hooks` `8/8`).
- **Supplemental matrix (`../phase3h-final/matrix-supplemental/results.json`):** `6/6` suites pass (`33` passed, `4` intentional `mutation_audit_modes_release` skips).
- **Locked closures:** V7 replay (`../phase3h-final/closure-v7/report.json`) `8/8` pass, `0` skips; M8 replacement replay (`../phase3h-final/closure-m8/results.json`) `29/29` pass, `0` skips.
- **REA hardening & ELF dependencies (`../phase3h-final/{hardening,dependencies}.json`):** `pie=enabled`, `nx=enabled`, `relro=enabled` (`PT_GNU_RELRO` + `BIND_NOW`), `stack_protector=enabled`, `rpath=disabled`, `runpath=disabled`, `needed_count=3`, `issue_count=0`.
- **Allocation gate (`../phase3h-final/allocator-summary.json`):** All 4 unchanged ceilings PASS (`capture` 42 pairs `1728/2112.0/2112` <= `2112` B, positive delta `pair 12: +9`; `restore` 42 pairs `2987/5675.0/5675` <= `5675` B, positive deltas `pairs 20,28,39: +2688`; `batch` 18 pairs `10431/10815.0/10815` <= `10815` B, positive deltas `pair 12: +288, pair 14: +384`; `auto` 18 pairs `2924/3308.0/3308` <= `3308` B, positive deltas `pairs 7,15: +375`).
- **Matched CPU6 footprint & read-latency TOST (`../phase3h-final/{footprint.jsonl,footprint-summary.json}`, 30 AB/BA pairs `phase3d-desktop/release/veyl` `edb182f4...` vs `phase3h-final/release/veyl` `25adc38e...`):**
  - Read equivalence **PASS:** geometric ratio `0.975838946`, 90% CI `[0.924641381, 1.029871330]` within `[0.90, 1.10]` (`210` groups x `40` reads).
  - Startup median improved (`0.9945 ms` -> `0.8962 ms`, paired `-0.0836 ms`, CI95 `[-0.1361, +0.0346]`).
  - Idle RSS/PSS/Private_Clean medians: baseline `10438 / 8353 / 7848 KiB` vs candidate `12704 / 10630.5 / 10122 KiB` (`+2288 KiB` paired RSS diff, `rss_nonincrease_established: false`; preserved per `COS_RSS_BUDGET.md` owner approval to optimize in Phase 5).
- **Remaining Phase 4 gates (mandatory before production promotion):** Execute the 7 deferred deployment/platform gates on the exact promotion candidate (`forged provider_turn` / OAuth newline / `SCOPE_REAUTHORIZATION_REQUIRED` promotion rechecks per `POST_PHASE3_BUGFIX_TODO.md`, real nested systemd service upgrade/recovery in an isolated guest manager, isolated browser marketplace E2E, live download integration, distribution `tailscaled` + systemd preflight, live desktop action policy expansion if requested, and alternate non-x86-64 architectures). Phase 5 retains idle-RSS optimization. Zero leftover candidate/fixture/cargo/rustc processes observed.