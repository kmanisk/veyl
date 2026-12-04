# Phase 5 — measured optimization

**Phase 5 COMPLETE — LOCKED (2026-12-03; owner accepted).**
Published and running 0.9.6 (`debc3e397c2e73bc9f26cbf6dcaa22951e686a1d`).
The refreshed original ChatGPT connector exposes the JSON read format and
both edit forms. Independent live replay verified exact 29-byte UTF-8
JSON, guarded single and ordered batch edits, existing OAuth, service
identity, audit integrity, and zero unexpected restarts. The prior sealed
qualification evidence remains intact. The new closure receipt is sealed
separately. See [0.9.6 qualification](RELEASE_0.9.6_QUALIFICATION.md).
Phase 5 closure applies to the accepted Linux x86-64 contract; no claim of
full BridgeDev or CoS parity. Historical startup timeout and soft older-
baseline RSS target remain documented limitations. Phase 6 not started.

**Historical Phase 5 connector follow-up (2026-12-03).** The exact
staged 0.9.5 follow-up passed guarded build, runtime and rollback
qualification. Physical reboot, automatic production startup and
persistent OAuth continuity are verified on the published 0.9.5.
The owner selected the original production connector for
post-upgrade JSON read acceptance. Release 0.9.6 qualification and
Phase 5 lock remain open. See [connector follow-up](CONNECTOR_FOLLOWUP.md).

## Phase 5D final operational requalification — 2026-12-03

**PASS for the tested Linux x86-64 deployment profile.** The exact 5C
optimized release is the final candidate. Ready for owner evaluation.
Qualification made fixture corrections without changing the product ELF.

### Release and receipts

- Release executable SHA-256
  `b6af766aa2d5d044f57b467be1655cf64f537f635ee100352a61978db5b07717`.
  The 365-file source manifest SHA-256 is
  `cc27361ebc664e9632720a975ef43326a443e20555f70dc1e496ff4d0b9fa517`.
  Source fingerprint
  `4991dc23beb29da0c96d150048e0bda50cb73a9f5935b2a00e978ce5fc2730f2`.
- Bundle `../phase5-optimization/final-5d/operational.UywfWzW3/veyl-0.9.3-phase5-linux-x86_64.tar.gz`
  SHA-256 `cbe2fd6107ece041300cf144d9cfb3d3a92b3e3c07dfe4dbd61a11776efb508b`.
  Includes the single ELF, checksum, license and deployment instructions
  for fresh install, upgrade, migration and rollback or forward recovery.
- Operational receipt and verifier are in that same directory as
  `final-operational-receipt.json` and `verify_operational.py`. The verifier
  checks the exact release and hooks identities, source inputs, guarded
  build receipts, suite counts, bundle identity and raw operational logs.
- The release ELF has PIE, NX, RELRO and BIND_NOW. Test-hooks ELF
  `800e3b936bbb4aba8c3836ff463a6d98998c33e95b1c64eb9da829844b7975e9`
  and allocator probe
  `a1960d91b1faf103a2e7c25fc26ddc09c07267ddace00925cbece68434ba7309`
  stay outside the shipping archive.

### Exact artifact qualification

| Area | Result |
| --- | --- |
| Guarded Rust and Clippy | Release and hooks each 202/202 Rust tests. Warning-denied normal and release Clippy passed, including test-hooks. |
| Retained 5D matrices | Release 35 suites, 195 pass and one intentional hook-only skip. Hooks 29 suites, 273 pass and zero skips. Supplemental six suites, 33 pass and four intentional release-only skips. |
| Fresh pinned replay | V7 8/8 on release and M8 29/29 on hooks, zero skips. |
| Operator workflow | TUI 1/1 (real tmux PTY), jobs 6/6, signed local adapter goal runner 3/3, unified MCP/OAuth/migration workflows 6/6, zero skips. |
| Browser | Marketplace current contract and real browser OAuth consent each 1/1, zero skips. Exact 99/93, cancellation and fresh reload verified. The no-reload control failed at the intended assertion. |
| Live providers | REA/Rust Anything 1/1 in 32.482 s, Sequential Thinking 1/1 in 11.158 s, and live teardown 2/2 in 73.570 s, zero skips. |
| Guest service and sessions | Frozen single-ELF upgrade and schema 4 rollback/forward recovery each exit 0. Real daemon and preflight each 1/1 (1.110 and 1.216 s). Real systemd-backed process sessions 10/10 (13.764 s), zero skips. |
| Fresh release archive | In a fresh offline guest, extracted and verified the exact archive, installed the executable, started the generated user unit, checked anonymous MCP refusal and authenticated dashboard status, forced a systemd restart and rechecked readiness on the new PID, then shut down and verified the audit ledger. |

The first deployment overlay correctly rejected root-owned updater inputs.
The retry staged user-owned private files and passed without changing any
product guard. Initial operator fixtures omitted the systemd session
environment, bundled monitor alias and CLI argument. Replays supplied the
normal prerequisites. The fresh-install readiness fixture originally used
an unasserted /health probe. The final archive workflow instead required
paired dashboard status and checked unauthenticated MCP denial before and
after restart. Its first replay exposed a case-sensitive HTTP header lookup
in the fixture, corrected on a fresh overlay. Raw failures, frozen inputs
and the Phase 4 frozen browser RED remain intact. All four new overlays
powered down and passed read-only QCOW2 checks. No owned test VM, gateway or
TLS relay remained.

### Final performance and scope

Thirty balanced CPU6 startup pairs versus the matched v0.9.3 baseline,
with 8,400 verified 4 KiB reads per ELF, gave read TOST ratio **1.01841**
(CI90 **0.96189–1.07825**), inside **0.90–1.10**. Four allocator maxima
**2,112 / 5,675 / 10,815 / 3,308 B** passed the owner-approved ceiling and
median criterion. Seven individual positive batch/auto pairs are retained
in the raw receipt.

Idle RSS medians were **11,222 → 12,390 KiB** (paired +1,160 KiB, CI95
[1,132, 1,324]), PSS **9,128 → 10,304 KiB** and private clean
**8,644 → 9,816 KiB**. Startup medians were **0.915 → 0.934 ms**.
Final max RSS was 12,756 KiB. The final run met the absolute budget and
missed the soft +3% relative target. The earlier favorable 5C run and the
final result both remain on record. No general idle-memory reduction is
claimed. The measured gzip install peak reduction remains about 40 MiB
for the paired synthetic archive workload.

The original live-provider delay cause remains unresolved. Qualification
covers loopback and the documented x86-64 guest fixtures. External
authenticated tailnet routing, real external OAuth accounts, stock Debian
tailscaled path compatibility and alternate architectures remain outside
the tested profile. The goal tests use a local signed test adapter.
The owner still needs to exercise the candidate and authorize any
production promotion.

## Entry disposition — 2026-12-03

Phase 4 accepted by Codex at exact locked release SHA256 25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c, hooks f192b525da60bfa89f20d5d68ebb15328c012cf2052b29600b80d32d2784b52e, source manifest 930003ec1be979a6e8a2e25d85009218d0d10c11501bff69e340ac4f2a614f58. Owner directed continuation to optimization. Codex assigned both corrective and final acceptance; no AGY blocker. BridgeDev independently checked retained evidence, not another fresh VM execution: mx76e6r8-a0sgyi exit0, prior final verifier plus all 50 Codex evidence hashes, exact six successful retry cases, 2 teardown tests, 16 regression results, browser PASS and no-reload RED, three new overlay qemu-img checks clean. Codex final acceptance receipt SHA256 e16ea2cdc612c4329291831ccf4a6ddc8922449ad34835ffbdc44b6271f693b5. Original frozen browser RED and initial provider-install timeouts preserved; current 99/93 browser contract accepted. Phase4 scope is exact x86-64 guest and Arch-style trusted daemon path, not stock Debian or authenticated routing. No production promotion authorized.

**Phase 5 status: checkpoints 5A–5C locally verified; final requalification remains open.** The historical baseline and missing-mount diagnosis below are retained; see the 5A–5C records for current status. Preserve Phase3/4 artifacts and all strict security, correctness, allocator and read-equivalence gates; RSS soft target <25 MiB and <=+3% relative to matched v0.9.3, review tripwire unchanged. No manifest, flags, dependency, unsafe, persistent service or permission changes.

## Fresh baseline and residency attribution

Exact retained v0.9.3 b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5, pre-recovery Phase3D edb182f4bf3083120c1781aedce6b1bf26ac87257caa3f6c6abe2028614e7e22, accepted Phase4 25adc38e... . Two separate 30-pair balanced randomized AB/BA comparisons, CPU6, seed21757, exact files fully pre-read, isolated Standard read_file clients, 500ms idle after handshake, pipe-based startup measurement, 210 groups of 40 checked 4KiB reads per binary per comparison, paired median bootstrap CI95 and process-cluster log-ratio TOST CI90. No concurrent builds, no cache flush or host security changes. Clean inherited env HOME/USER/PATH/LC_ALL; differs from some historical measurements. Historical exact binaries reused, no new build to claim identical present-day build flags. smaps per mapping groups added. CPU tick measurements coarse (100Hz); zero median idle ticks over 0.5s is not proof of zero CPU overhead. Scope gateway process, not full provider process-tree or live dashboard/TUI workloads.

| Metric | v0.9.3 | Accepted release (A) | Phase3D | Accepted release (B) |
| --- | ---: | ---: | ---: | ---: |
| Idle RSS KiB | 11144 | 9822 | 12206 | 9718 |
| PSS KiB | 9048.5 | 7738.5 | 10118.5 | 7628.5 |
| Private_Clean KiB | 8572 | 7246 | 9628 | 7136 |
| Private_Dirty KiB | 460 | 472 | 468 | 472 |
| Heap RSS KiB | 100 | 100 | 100 | 100 |
| Executable map RSS KiB | 7640 | 6204 | 8490 | 6146 |
| Startup median ms | .871127 | .9373275 | .874816 | .9350475 |
| Read p50 ms | .241042 | .245814 | .2384805 | .2417345 |
| Read p95 ms | .5014311 | .50001575 | .44185815 | .4309889 |

Comparison A mx76gwsv-j7gwhd and summary mx76ikpe-vpgtlw exit0: paired RSS -1312 KiB CI95 [-1364,-1188]; read ratio 1.0137813756 CI90 [.9810175192,1.0476394737] PASS. Raw SHA256 918c9489e5ca2d09c231b894c7be5fdb312c5c3819a62861c570b1e5de2ae3ec.
Comparison B mx76jclg-x24v3r and summary mx76kg4j-9v5co7 exit0: paired RSS -2452 KiB CI95 [-2530,-2420]; read ratio 1.0129005720 CI90 [.9872279312,1.0392408241] PASS. Raw SHA256 62986c5bc4dc2e8194ce35d492fc3fc4f44ed92ae7076da1115637f961516e03. Max accepted idle RSS 10092/10112 KiB. Median idle CPU ticks 0 in all four measured series; median read CPU ticks 3/3 and 2/3, insufficient granularity to claim CPU improvement.

Previously accepted Phase3H compared Phase3D/Phase4 medians 10438/12704 KiB (+2288 paired), with earlier matched-cache diagnostic of AGY intermediate also positive. Current exact Phase3D/Phase4 comparison reverses that direction (-2452 paired). Both historical and current measurements retained. Large changes principally clean resident executable pages; no material heap growth observed. Do not infer a specific mechanism (kernel readahead, file layout, host memory state, etc.) without evidence. No optimization code change; no performance improvement attributable to Phase5 implementation. The current workload meets the soft RSS budget, but historical discrepancy remains unresolved. Current startup regression small but measured; prioritize actual active workloads over speculative micro-optimizations.

ELF inspection mx76hu0k-pr7ox6: retained file sizes 15671880 / 16923848 / 17000136 bytes; .text 9312667 / 10151659 / 10231851 bytes respectively. Final .rodata 1273548; .eh_frame 876436 bytes. Tool::schema largest measured text symbol 292298 bytes (0x475ca); this is static code-size attribution, not measured runtime hotness or a proposed automatic rewrite. Perf/strace not present in checked PATH; kernel perf_event_paranoid=2. No installation or policy change. Rustc/Cargo 1.100.1, LLVM23.1.5 match historical recorded compiler identity; system binaries /usr/bin, not ~/.cargo/bin. Loaded Rust engineering/domain routing, rust-performance, rust-profiling, pinned rust-skills index at 0e94a9e517cb2539bfd30694f5d785f610c27374; no Rust edits made, so no rule-specific change claimed.

## Historical build storage blocker

System bootstrap mx76cu0w-t3g8ai exit0; no active Cargo/rustc/VM worker. Guard's read-only storage_identity probe mx76h7kr-ba9076 exit75: expected NTFS bind mount missing or incorrect. /mnt/Games is mounted NTFS3 UUID 26D298A8D2987DAD, expected backing /mnt/Games/Development/BuildCache/veyl exists. /home/onyx/Projects/veyl/target resolves to /home Btrfs, uncovered mode-000 mountpoint; mount unit not found. This follows intentional temporary bind contract in /home/onyx/.local/share/veyl-development/ntfs-build-migration-20261202/README.md, fstab unchanged. No fallback builds or guard bypass; restore only operator-authorized bind after checking volume UUID and absence of active builds, exactly documented sudo mount --bind /mnt/Games/Development/BuildCache/veyl /home/onyx/Projects/veyl/target. Do not automate boot persistence or change permissions. No privileged operation performed.

## Historical entry plan

After restoring verified build storage, first investigate reproducible startup and active request cost (99-tool discovery/dashboard, ordinary read/search, bounded real-provider lifecycle) on exact baseline using targeted isolated profiling. Provider install wait delays in Codex's first runs remain an unresolved reliability/performance observation; no deadline relaxation. Separate elapsed download time, extraction, startup/health probe, policy lock/audit and teardown before attributing cost. Use measured hotspot evidence, preserve existing scope and hardening, no cache/security shortcuts. Make only demonstrated minimal source improvements, with baseline/candidate paired runs, current strict read-equivalence (0.90–1.10 TOST), allocator ceilings and required Rust/Clippy, frozen/accepted regression and deployment checks on any changed exact release. Keep locked Phase4 inputs intact; no promotion/version bump/commit. If no meaningful measured improvement, retain original implementation rather than manufacture one.

Evidence ../phase5-optimization/{phase4-entry-verification.json,baseline_profile.py,baseline-profile.jsonl,baseline-summary.json,recovery_delta_profile.py,recovery-delta-profile.jsonl,recovery-delta-summary.json}. All profiling processes exited; no ongoing job promised.

## Checkpoint 5A — owned MCP response envelope (2026-12-03)

Owner restored the temporary cache mount. Bootstrap mx76rmai-e9e84i exit0,
storage preflight mx76sulx-y05hlp exit0: exact expected NTFS3 bind
/dev/nvme0n1p5[/Development/BuildCache/veyl], 355 GiB free; storage identity
(66309,216710), accepted pre-change guarded fingerprint
56d64eb18700a63d8dd24086b84bca0026743f371d659d02a8dca63fd75cb89b.
Compiler and Cargo configuration unchanged (rustc/Cargo 1.100.1,
LLVM 23.1.5, config SHA256 2331387b98cea4e6b84551d8f0ce7402e913d24fefbe1bd40b57f505d94d65e2).
No host mount changes by agent. Historical missing-mount blocker resolved.

**Local checkpoint PASS; Phase 5 remains open.** First measured change:
`src/core/protocol.rs` moves the existing owned result and listing array
into JSON-RPC result maps, rather than serde_json::json! reserializing the
owned trees. No schema, permission, admission, validation, error, audit or
lifecycle change. Error construction unchanged. New unit test checks
initialize, empty/nonempty lists, invalid cursors, exact Unicode 64KiB
response, both tool error flags, nested structured content, u64 ID and
preserved string storage. `examples/phase5_protocol_probe.rs` is an on-demand
development benchmark, not a shipped background worker or runtime dependency.
Rust skills loaded directly: engineering/domain routing, rust-performance,
pinned rust-skills commit 0e94a9e517cb2539bfd30694f5d785f610c27374,
own-borrow-over-clone applied to owned response trees, err-no-unwrap-prod
preserved; mem-with-capacity applied to known benchmark sample length;
mem-reuse-collections reviewed but not applicable because request bodies must
remain independently owned. No unsafe, dependencies, profile or flag changes.
rustfmt on both changed Rust files; git diff --check PASS.

Baseline diagnostic built via guarded Cargo mx76w84l-9mr9ib exit0, actual
baseline sample mx76xn4k-5wkr5b exit0, prebuilt 99 schemas: 330101 ns median;
64KiB body 1642 ns; body storage not preserved. List-array pointer equality
alone is not proof of no copying (allocator reuse possible); body storage
negative control and paired timing provide separate evidence. Rebuilt
candidate mx76yjy2-iamz2s exit0 (2m37s) with exact library and production bin.

| Workload | Baseline median | Candidate median | Paired geometric ratio (95% CI) |
| --- | ---: | ---: | --- |
| Isolated 99-schema envelope | 329637 ns | 448 ns | .001367 [.001350,.001385] |
| Isolated 64KiB result envelope | 1636.5 ns | 238 ns | .145179 [.139703,.150869] |
| Actual HTTP tools/list (29 granted tools) | .88228125 ms | .77442 ms | .882079 [.848530,.916955] |
| Actual HTTP read_file 64KiB | .356645 ms | .32897725 ms | .923554 [.898732,.949062] |
| Actual HTTP dashboard status | .4193495 ms | .41970675 ms | .991975 [.966561,1.018057] |

Microbenchmark 10 balanced process pairs, 1000 operations per kind per
binary/pair; construction of input fixture and result drop outside measured
interval, check exact complete JSON result each operation. HTTP 30 balanced
AB/BA fresh process pairs, CPU6 seed21757, 24 samples per workload per process,
exact 29-tool schemas and 99-entry dashboard inventory verified, 64KiB read
bytes checked, narrow second client listed only read_file and denied
list_directory. Both paired suites mx772d8z-yput2b exit0; no builds running
during timing. Microbench speedup is response wrapping only, not whole
request. HTTP p95 medians .955815/.865542 (list), .418368/.410651 (64KiB),
.472806/.473222 (dashboard). No significant dashboard speedup claimed.

Exact Phase4/5A footprint comparison mx772zo7-zqbn36 exit0, summary
mx7744cu-4lprtw exit0: 30 pairs CPU6, 8400 checked 4KiB reads per binary,
strict TOST ratio .9919927633 CI90 [.9627118795,1.0221642252] PASS.
RSS medians 12308/13166 KiB, paired +916 KiB CI95 [722,1024]; candidate
max13492, below 25MiB and +1536 KiB review tripwire. PSS 10215/11069 KiB
paired +910 CI95 [716,1022]. Soft absolute target met, historical
+3% target not established; do not claim memory improvement. Prior Phase4
median 9822/9718 KiB differs on unchanged ELF; exact residency variability
remains. Startup median 1.1147005/.961624 ms paired -.0938365 CI95
[-.201865,.047215] inconclusive, candidate p95 9.6665ms/max17.7861ms
versus baseline p95 9.4134/max9.7276ms; no startup improvement claimed.
File size 17000136/17020608 bytes (+20472 bytes). Retain speed/memory tradeoff
for further measurement, not unconditional final acceptance.

Regression mx776bui-aj7k9q exit0: 39/39, zero skips, eight suites (product10,
upstream activity4, signed provider turns8, workspace dashboard2, scope
reauthorize1, platform probe2, CoS read/find9, activity3). Guarded
mx774qrt-sqpzzo exit0: release Rust 201/201 (55+124+3+9+6+4), zero failures,
ignored or skips; normal and release all-target Clippy -D warnings PASS.
Receipt protocol-rust-clippy-receipt.json. Exact release ELF readelf
mx775v4f-94ah92 exit0: x86-64 PIE, nonexecuting stack, GNU_RELRO/BIND_NOW,
three existing DT_NEEDED, no RPATH/RUNPATH shown. This is structural
inspection, not whole hardening recertification. No unsafe/dependency changes.

Artifact `../phase5-optimization/protocol-release/veyl`, SHA256
f61cc7f1e132d613d95e2421ec218aa63ee8dd71813612005b82575160bf470a.
Probe baseline/candidate SHA256 4b65ef80f15d572b5caa917a2f6c753c49c2fdc1fd3bc168ed6ef2099993f947 /
682fa10f63b43a285da62dd63d9dab6e1fd557e7b71c18c7a603ce3fef112607.
Pre-doc source receipt protocol-provenance.json: 363 files; manifest
5e9366d5f9776ba67c50e88906a9da6132fb241af8146d05d19d0f2344117c26;
guarded fingerprint 9f8f1be97922a626867a11d89de4c4a53170d5cefa5787e74f49a9ac6dfb17a3.
Only product delta from locked Phase4 is core/protocol.rs; added benchmark
and docs. Retained locked Phase4 source and ELF unchanged.

Raw evidence under ../phase5-optimization/: protocol-baseline.jsonl,
protocol-paired.jsonl, active-http-profile.jsonl, protocol-footprint.jsonl,
paired_protocol_profile.py, active_http_profile.py,
protocol_candidate_profile.py, protocol-regression/results.json and per-suite
logs, protocol-rust-clippy-receipt.json, protocol-provenance.json.

Next: continue measured optimization with static schema generation/code-size
and runtime allocation attribution, investigate actual provider install
stage delays separately; do not assume the largest symbol is a measured
runtime hotspot. Full locked matrix/crash suites, test-hooks Clippy and
fresh instrumented allocator ceilings, complete Phase4 deployment
requalification of any final changed ELF remain required before final
Phase5 acceptance and operator approval. No production promotion, commit,
version bump, new dependency or VM launch in 5A. No running test/build
work promised after the checkpoint.


## Checkpoint 5B — embedded native schema documents (2026-12-03)

**Local PASS.** Owner requested continuation to 5B. Scope selected: native
schema generation and executable size; provider startup delays deferred
to the next measured checkpoint. Bootstrap mx77cl5l-3rwjtj exit0 verified
restored NTFS cache, 355 GiB free, 7317 MiB available memory and no active
build/VM workers. Rust engineering, domain routing, rust-performance,
own-borrow-over-clone, err-no-unwrap-prod and mem-with-capacity reviewed.
No dependency, compiler/profile, permission, background-service or host
configuration changes.

Measured baseline: exact 5A release f61cc7f1e132d613d95e2421ec218aa63ee8dd71813612005b82575160bf470a.
Baseline schema probe 17a4e3a5b5ed627655eea1d8b46482baa37023e3f208e3d2d6d6b6f221883377,
guarded build mx77ea5h-rgrlsz exit0; 99-schema compiled output oracle
961d04e4552b7049b6913d8b46a135b5d2cf3fbe72b84ee04ae03a92209708c4.
Initial diagnostic mx77f2zd-s406su emitted the oracle and 225652 ns median;
its final nm symbol lookup returned exit1 (symbol not found), not a failed
schema benchmark. All raw evidence retained.

Implementation: replace the pure Tool::schema/goal_schema/job_schema JSON
construction code with one exhaustive match of embedded schema documents
in src/core/tool_schemas.rs, parsed on demand by src/core/tools.rs.
No resident schema cache, shared mutable JSON, policy cache or extra runtime
dependency. Existing tool enum, names, actions, grants/mode mapping unchanged
(formatting only outside the schema code). The 99 documents are now the sole
production schema source, not a second catalog. Trusted static literals are
parsed with an explicitly documented invariant; exhaustive unit test verifies
all entries and independent caller-owned mutation. Invalid external input
does not reach the embedded-document parser. Conversion script and original
source preserved outside the worktree; no generated runtime process.
Maintenance tradeoff: compact nested JSON lines rather than compositional
Rust expressions, with duplicated schema fragments; future schema edits
must preserve the catalog tests. New on-demand example phase5_schema_probe.rs.

Guarded release build mx77g8if-wb7xhh exit0. Source-level comparison
mx77ifx0-iozzbx exit0: exact baseline documents and registry prefix modulo
formatting; 50367 bytes of embedded schema text. Compiled candidate schema
probe 45d99a6c609f2fd44bcea2472def4ba9c14e6041c372589f55c992a5ba1f530a
produced byte-identical complete serialized 99-tool catalog. Balanced
randomized 10-pair microbenchmark with 1000 samples per process, CPU6
seed21757; 30-pair HTTP test as in 5A (29 granted tools, 99 dashboard entries,
cross-client denial). Both mx77jo4v-0i0aji exit0; summary mx77k3nw-efqbxr exit0.

| Workload | 5A median | 5B median | Geometric ratio (95% CI) |
| --- | ---: | ---: | --- |
| Isolated 99-schema construction | 224615 ns | 142081 ns | .630391 [.624190,.636653] |
| HTTP tools/list | .785593 ms | .781015 ms | .987604 [.968142,1.007458] |
| HTTP read_file 64KiB | .334898 ms | .334107 ms | .998165 [.980257,1.016399] |
| HTTP dashboard status | .421989 ms | .425077 ms | .998406 [.986958,1.009986] |

Microbench p95 274793/152662 ns. No established end-to-end latency
improvement over 5A. Binary 17020608 -> 16667152 bytes (-353456 bytes,
345.17 KiB, -2.08%); .text 10234283 -> 9891179 (-343104 bytes), .rodata
1273548 -> 1310412 (+36864 bytes), gcc_except_table 607696 -> 565464.
5B candidate below original Phase4 17000136 bytes by 332984 bytes.
Structural ELF inspection mx77m23v-mp7wsn exit0: x86-64 PIE, NX stack,
RELRO/BIND_NOW, original three DT_NEEDED, no RPATH/RUNPATH shown.
No full hardening certification claimed.

30-pair exact 5A/5B footprint mx77kd88-uubjwn exit0, mx77le54-uq1ktg
summary exit0: idle RSS medians 10152/10128 KiB, paired -64 KiB CI95
[-184,12]; PSS 8054.5/8042.5 KiB, paired -64 CI95 [-174.5,14].
Max RSS 10304 KiB, heap medians 100/100. Startup .974467/.971875 ms,
paired -.016592 CI95 [-.058983,.027232], inconclusive; candidate
p95 2.217742 vs 1.380365 ms baseline. No statistically established RSS
or startup gain. Read TOST ratio 1.0055961222 CI90 [.9688528645,1.0437328495]
PASS. 25 MiB absolute budget met; direct final comparison against matched
v0.9.3 soft +3% target remains pending. No cache flush, profiler security
policy change or concurrent compile during timings.

Verification: mx77lhvk-osx3kr exit0, 84/84 release integration cases across
15 suites, zero skips, including 5A regressions, permission modes,
CoS patch/code mode, OAuth upstream/image and plugin isolation/identity.
Corrected Phase4 real-browser contract mx77ovxm-l5mgwl exit0 on exact 5B
ELF: 99 tools, 93 selections for both modes, six exclusions, cancel and
fresh reload. No-reload negative control mx77r0bx-k56hd8 expected exit1
at fresh-document assertion; retained unchanged accepted browser test hash.
First guarded Rust run mx77lfw3-z46on1 exit101: new test incorrectly
assumed all schemas contain annotations. Exact original oracle has six
without annotations (search_files, git_inspect, system_info, service_status,
mcp_servers_list, mcp_servers_call). Corrected only cfg(test) to require
that exact missing set, not product or frozen tests; original RED retained
in rust-red.json. Reversal in memory reproduced pre-correction file hash
(mx77r28l-fqflwu exit0). Corrected mx77opq2-ycsp6n exit0: Rust 202/202
(56+124+3+9+6+4), no ignored/failures, normal/release warning-denied
all-target Clippy PASS. Rebuilt shared-cache release byte-identical to
measured retained ELF (mx77vzg7-pmsuwq exit0), no pending build processes.

Exact release ../phase5-optimization/schema-5b/veyl SHA256
f663c4267f5a9f8777227806c597ef912eb10b4e2e14ce0c3a01303bb42ac844.
Initial measured source 365 files, manifest
62c2a9933643680339596a33dda748d3b9c716b268b410abd45b4c20cb973a82;
guard fingerprint e4d29db66ca6e463354a75ce44482d2e29e2c93b5d3124bde118c02854c4fadb.
Corrected test fingerprint
007dde8e24c9499128f567443e2e13ea23af76613695cbbf07d81b16fd464f4c.
Compared with 5A: only src/core/tools.rs changed and two added source files
(src/core/tool_schemas.rs, examples/phase5_schema_probe.rs) before docs.
Phase4 snapshot and 5A ELF reverified mx77s6nb-c1rz68 exit0.
Raw evidence in ../phase5-optimization/schema-5b/ (baseline-schemas.json,
paired.jsonl, http.jsonl, footprint.jsonl, regression/results.json and
logs, browser and browser-no-reload receipts, rust-red.json,
rust-clippy-receipt.json, provenance.json and manifests).

Next checkpoint 5C: investigate provider install-stage latency and
reproducible memory/startup costs; no deadline relaxation or speculative
security/authority changes. Final Phase5 allocator ceilings, hooks
Clippy and full locked/crash/deployment requalification on exact final
ELF remain pending. No independent final acceptance claimed, production
promotion, commit, version bump or VM launch in 5B.

## Checkpoint 5C — archive ownership and provider-stage profiling (2026-12-03)

**Local PASS (targeted).** Owner requested next checkpoint. Scope: measure
provider-install stages, active archive allocation and direct matched idle/read
footprint; no deadline/security relaxation. Bootstrap mx7829j8-3wr3b5 exit0;
5B source manifest and ELF verified mx785xe8-ax8zt7 exit0, NTFS cache present,
355 GiB free, no existing build/VM workers. Rust engineering/domain routing,
rust-performance and rust-skills index at 0e94a9e517cb2539bfd30694f5d785f610c27374;
own-borrow-over-clone applied by moving already-owned bytes into existing
writer; err-no-unwrap-prod preserved. No dependency/flags/permissions change.

### Real provider profiling

Fresh overlay /mnt/Games/VirtualMachines/veyl-phase4/phase5c-profile/
backed by disk-recheck.qcow2, same authorized restricted KVM guest,
2 vCPU/3GiB, read-only seed, three existing public HTTPS relays only.
Original guest input manifest verified before/after, exact Node24.22.1
and 5B release f663c4267f5a9f8777227806c597ef912eb10b4e2e14ce0c3a01303bb42ac844.
Observer profile.py wraps existing fixture HTTP request to record first
observed operation phase, byte counters and poll durations. No frozen
method, wait cadence or deadline changes. Observer repeats completed
samples during later polls; first observed phase used; timing granularity
~100ms, not internal tracing or exact per-function timing. Test process
mx787orc-wuvgpz exit0; marker and disk verifier mx789buu-w81f3u exit0,
both inherited real-provider cases pass (2/2, no skips, 33.452s).
Observed elapsed seconds from install POST:

| Provider | Download begins | Verifying | Staging | Probing | Ready |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust Anything | .002 | not sampled | 1.733 | 2.043 | 2.144 |
| REA | .105 | 12.110 | 14.202 | 15.011 | 16.037 |
| Sequential Thinking | .719 | not sampled | 1.232 | 10.135 | 10.442 |

REA 42255486 downloaded bytes; download/setup ~12.11s, verification plus
gzip ~2.09s, staging/registration ~.81s, probe/finalization ~1.03s.
Sequential Thinking staging label also includes dependency downloads
(bytes 13180 at first staging, 7455420 at probe); do not call the ~8.9s
interval pure extraction. Rust Anything 6296272 downloaded bytes.
Historical timeouts not reproduced in profiled run; no specific network,
gateway, storage or provider root cause established. No latency fix claimed.

### Measured archive allocation change

Code inspection identified gunzip_bounded cloning an entire compressed
archive although all four callers own it and no longer need it following
integrity verification. Actual loopback baseline on exact 5B (7 fresh
processes) measured 123308 KiB median additional gateway VmHWM for a
synthetic 40 MiB incompressible-data npm package. Payload and file
hash verified; real sandboxed fixture installation, grant, call and
uninstall. Artifact 41956730 bytes SHA256
530ffca463255be1c0b4d9d0651fe1df82711052187a8f3dd0e5a39cb0a9d238.
Baseline mx78be4c-1w1pvu exit0.

Only product change src/upstream/installer.rs: take Vec<u8> into
gunzip_bounded and move it into existing pipe writer, updating root npm,
dependency npm, binary and skill gzip callers. Digest checks, gzip process,
256 MiB expansion limit, archive validation, cancellation/deadlines,
transaction and security logic unchanged. No new lifetime, helper or
worker; existing ZIP implementation not changed. In-memory reversal
reproduces prior source hash mx78djrv-8d82ma exit0.
Build mx78cvqm-xw9wl2 exit0 (2m24s); new release SHA256
b6af766aa2d5d044f57b467be1655cf64f537f635ee100352a61978db5b07717,
16666752 bytes (-400 vs 5B).

Balanced randomized AB/BA 10 process pairs, CPU6, seed21757, same archive
and exact fixture, no concurrent build during measurements:
mx78h1s7-ag996u exit0, summary mx78hjj0-3weg8b exit0.
20/20 valid installs, byte verification, grant/call/uninstall passed.
Median additional gateway VmHWM 123644 -> 82754 KiB; paired median
-40908 KiB (~39.95 MiB, ~33%), each pair delta between -41176 and -40464
KiB. Median elapsed .203216/.203161s; no latency improvement claimed
(100ms polling granularity). Process-only peak RSS, not total tree PSS.
No idle improvement attributed to the ownership change.

Gzip negative probes on both exact 5B and 5C: 4/4 each, invalid magic,
truncated stream, bad CRC and synthetic 256 MiB+1 expansion rejected,
policy bytes unchanged, no committed receipt/bundle/staging entries.
Existing marketplace auth/CSRF, invalid URL, malformed archives, integrity,
dependency closure, rollback and cancellation test methods 2/2 PASS
zero skips, mx78hx5l-klf4sk exit0. Supplemental fixture scripts outside
worktree; historical tests unchanged. Rust targeted release installer
unit tests 4/4 (120 unrelated binary tests filtered, not a full Rust suite),
normal/release warning-denied all-target Clippy PASS mx78k8ud-8z3w99 exit0.
Exact shared cache ELF identical, structural PIE/NX/RELRO/BIND_NOW and
three DT_NEEDED unchanged; no RPATH/RUNPATH shown mx78nbcr-09pxxm exit0.
Full Rust and hooks/crash matrices remain for final checkpoint.

Fresh separate phase5c-verify overlay on /mnt/Games (original backing
disk unchanged) ran both exact original frozen real provider cases without
observer, on exact 5C ELF, Node24.22.1, unchanged deadlines; mx78lke0-aqb6gg
exit0 guest shutdown; actual tests 2/2 zero skips, 96.464s. Slower than
5B profiled run, concurrent local Clippy during this functional run, no
matched network latency comparison. REA/Rust Anything case took roughly
85s combined, both passed. No conclusion that historic timeouts fixed.
Both overlays cleanly powered off, zero qemu-img check errors, guest
no veyl/tailscaled survivors and input pin recheck PASS
(mx78ofd7-1cx1fs exit0). Raw serial logs and scripts retained in respective
VM directories; receipt ../phase5-optimization/provider-5c/guest-receipt.json.
5B serial SHA256 51e24b93841c4155d8bf4f7068d67fccffb88e7e0f455f8ac2b0bd63dbb0da80;
5C serial SHA256 81bc930beb12cfae7061b0fdd07f26c80c81e85b2be0e0062802504492b0a41e.
Do not delete original backing chain.

### Direct idle/read footprint

Two direct 30-pair balanced comparisons against retained matched v0.9.3
b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5:
5B mx789s3j-151dkr exit0, summary mx78bqca-5ke3ap; 5C mx78iqxt-trq4w5
exit0, summary mx78jvxf-ka2yml. Same CPU6/seed21757, warm files, isolated
Standard read fixture and strict TOST methodology as previous checkpoints.
5B direct RSS 11140 -> 12282 KiB (+1202 paired CI95 [1124,1270]),
PSS 9045 ->10187; read ratio .995169 CI90 [.967147,1.024003] PASS.
Soft +3% relative RSS not met in that run. 5C direct RSS 11058 ->10074 KiB
(-1018 paired CI95 [-1062,-952]), PSS 8962.5 ->7979 (-1025.5 paired).
Max candidate RSS 10244 KiB. Private_Clean 8484 ->7494, paired -1030 KiB;
Private_Dirty 460 ->464. Meets absolute <25MiB and relative <=+3% in that
run; variable clean file-backed residency across comparisons remains.
Do not infer an idle effect of gzip ownership from separate binaries/layout.
Startup .871352 ->.941032 ms (paired +.0637485 CI95 [.049801,.087147]);
small measured regression. 4KiB read ratio 1.0162212826 CI90
[.9925042179,1.0405050947] strict [0.90,1.10] TOST PASS.
No performance measurement concurrent with VM or build. Final reproducible
RSS budget disposition remains needed, not a universal memory guarantee.

### Evidence and next

Exact 5C release ../phase5-optimization/provider-5c/veyl
b6af766aa2d5d044f57b467be1655cf64f537f635ee100352a61978db5b07717.
Pre-doc 365-file source manifest 775df2501a06225c43a30d6217349d05a748072604067544ea4276b7092692e4,
guard fingerprint 4991dc23beb29da0c96d150048e0bda50cb73a9f5935b2a00e978ce5fc2730f2
(mx78jbek-mlfynp exit0). Only installer.rs changed relative to 5B.
Evidence provider-5c/{memory-baseline.jsonl,memory-paired.jsonl,synthetic-40m.tgz,
fixture-data.sha256,direct-footprint.jsonl,final-footprint.jsonl,
gzip-regression-receipt.json,rust-clippy-receipt.json,guest-receipt.json,
provenance.json,source manifests}; runners installer_memory_profile.py,
paired_installer_memory.py,gzip_regression.py,provider-5c-direct-footprint.py.
Prior archive clone removed without weakening boundaries. No production
promotion, host installs, version bump or commit. Both VMs off.

Next 5D: final exact candidate acceptance/requalification, including
full Rust release tests, test-hooks Clippy and pinned crash/recovery/locked
matrix, fresh allocator ceilings (separately instrumented unshipped binary),
final paired footprint/read-equivalence, all seven Phase4 gates/current
browser contract plus teardown. Preserve historical failures and explicitly
report unresolved provider delay and variable residency. No more speculative
optimization required before measuring final gates. Owner approval remains
separate from acceptance and production promotion.
