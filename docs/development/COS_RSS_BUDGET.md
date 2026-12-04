# CoS feature-work resident-memory budget

## 1.0.0 live MCP corrective candidate

Thirty CPU-6 paired starts compared the exact corrective release with the
installed release identity. Idle RSS was 11,894 → 12,310 KiB and idle PSS
was 9,814 → 10,233.5 KiB. The paired median RSS rose 392 KiB, with a 95%
interval of 236–514 KiB. The RSS increase stayed within the Phase 6
incremental tripwire and the 25 MiB absolute target. It contributes to
the existing gap from the older soft target. Executable mappings rose by
466 KiB in paired RSS; the heap and anonymous medians stayed flat. Both
builds recorded zero idle CPU ticks across the 30 settling trials.

The 4 KiB read geometric ratio was 1.0020, with a 90% interval of
0.9645–1.0409, inside the original equivalence bounds. The installed
release is the reference only for that matched correction measurement.
The historical M8 performance workloads still use their own 0.9.6
reference. See [live MCP closure](LIVE_1.0.0_CLOSURE.md) for their
separate outcome and the raw artifact paths.

**Owner decision — 2026-12-02.** Feature sets first; optimize later if necessary and only when the owner requests the optimization pass. This supersedes the disabled-feature idle-RSS nonincrease gate in the 2026-12-01 Phase 2 report, not the recorded measurements or any security/functional gate.

## Targets and review tripwire

**Owner decision — 2026-12-03 (Phase 6):** Continue feature development despite
per-milestone idle RSS increases of approximately 2–3 MiB; defer footprint
optimization to a later owner-directed stage. The measured 6B.3 paired median
increase of 2,378 KiB is explicitly accepted for continued development. For
Phase 6, interpret the incremental review tripwire below as 3 MiB (3,072 KiB),
not 1.5 MiB. Retain the existing 25 MiB absolute review threshold, soft
relative target, raw evidence and all correctness/security/allocator/read
acceptance gates. This is not production promotion approval.

**Owner disposition — 2026-12-02:** Proceed with the remaining correctness and
integration repairs toward Phase 4; perform optimization in Phase 5. The
reported Phase 3E matched RSS paired increase (+2454 KiB, 10426/12928 KiB
medians, 95% CI [2364,2692]) is accepted for continued candidate development.
This resolves that review hold, not the measured increase. Preserve all raw
evidence and continue reporting; no security, correctness, allocator, or
read-equivalence gate is waived. No production promotion authorized.

- Idle RSS is a **soft reporting budget**, not a release or implementation acceptance failure. Targets: below 25 MiB (25,600 KiB) absolute and no more than +3% versus the matched v0.9.3 median of 11,150 KiB (target 11,484.5 KiB). A feature addition may exceed either target; measure it, attribute it to the relevant milestone and document it.
- Review tripwire: stop further milestone work and report for an explicit owner decision if disabled-feature idle RSS exceeds 25 MiB, or a single milestone increases paired/like-for-like median RSS by more than 1.5 MiB (1,536 KiB) relative to the preceding milestone. This is a review hold, not an automatic failure. Only the owner may change it. Do not hide a spike, silently rebaseline, change the build profile/flags, or disable already accepted functionality to avoid review.
- Compare the absolute candidate median and matched baseline; retain raw trials and identify any individual trial crossing the absolute ceiling. Report uncertainty; if measurement validity is unresolved, repeat under matched conditions rather than treating uncertainty as permission to proceed. When prior milestone measurements are not comparable, repeat its exact retained binary with the same method before deciding the increment.

## Phase 2 measured baseline

| Metric | Released v0.9.3 | Phase 2 candidate |
|---|---:|---:|
| Idle RSS median | 11,150 KiB | 12,170 KiB (11.88 MiB) |
| Paired median RSS delta | — | +1,058 KiB (95% bootstrap CI +918 to +1,188 KiB) |
| Executable mappings, paired median delta | — | +932 KiB |
| Read-only ELF mappings, paired median delta | — | +150 KiB |
| Heap / anonymous mapping median delta | — | 0 KiB |

Difference of RSS medians +1,020 KiB (+9.15%); do not confuse with paired median delta. The +3% optimization target is exceeded; the absolute budget is not. The total increase versus v0.9.3 is below 1.5 MiB, but a per-milestone increment requires its own matched comparison. The 12-pair smaps attribution supports resident code/data growth, not heap growth; it does not identify individual causal functions. Candidate f368889d4e0a27cbd77b2ad7f404c610ea42d38c, SHA-256 10c3c3f5e92433405cbdd5bd6d04436535adfbff815329c7e3c1da3a829f5b91; baseline 9c1c030b03c917e8d2bdf0373dfbf479ef793cc7, SHA-256 b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5. Evidence: ../phase2-clean-verification/footprint-summary.json and rss-attribution-summary.json (paths relative to candidate source root). Historical 30-pair run measured RSS; supplementary smaps attribution measured 12 pairs, not a 30-pair PSS/Private_Clean result. Do not invent the missing historical series.

## Every milestone: repeatable measurements

Use the uninstrumented exact release candidate and v0.9.3 rebuilt with identical toolchain, profile, flags, Cargo configuration and guarded build invocation; preserve SHA-256, commit, source fingerprint and raw receipts. Record any mismatch and make no improvement claim from unmatched builds. No build flag/profile changes. All newly optional features disabled, same read-only client and isolated synthetic fixture, no real credentials or active service changes. Pin CPU 6 (or document a comparable owner-approved CPU if unavailable), balanced seeded randomized AB/BA ordering, at least 30 independent starts per binary; idle after the same successful handshake and 500 ms settling. No concurrent builds/test workloads. Collect RSS, PSS and Private_Clean in KiB from the same /proc/PID/smaps_rollup snapshot for each start (also record VmRSS if comparing with the historical status-based metric); retain raw rows and report min, quartiles, median, p95, max, paired deltas/95% bootstrap intervals. Report PSS and Private_Clean even when RSS alone triggers review. Apply review tripwire to matched RSS; investigate outliers, record per-milestone delta, and preserve prior evidence. For the first Phase 3 comparison rerun retained Phase 2 ELF with the new same-snapshot method alongside v0.9.3 and 3A; no fabricated 30-pair PSS baseline. These measurements are reporting only.

Report startup via actual readiness pipe events, all >=30 trials, distribution and spike diagnosis (spawn/runtime/scheduler wait), not polling artifacts. For file reads use at least 200 groups per binary (e.g. 30 pairs x7 groups x40 verified 4 KiB reads after warmup); keep CPU pinned and interleave binaries. Formal paired log-ratio TOST using process pairs as independent units, 90% interval within [0.90, 1.10] at alpha .05; equivalence must be established, not inferred from lack of significance. Preserve raw reads, seed and analysis. Do not drop outliers to force equivalence.

## Unchanged strict gates

No waiver for security, fail-closed provider fencing, isolation, negative controls, crash recovery, Rust/Python/locked tests, warning-denied normal/release Clippy, ELF hardening or allocator ceilings: 0 B positive regression and <=2,112 / 5,675 / 10,815 / 3,308 B in the four measured call regions. File-read equivalence remains strict. No production changes or promotion, no dependency or build-flag changes, no unsafe code. Independent Phase 2 acceptance still required before Phase 3 implementation. Phase 5 optimization only at owner's direction; manifest changes (including image feature narrowing) require written owner approval.
