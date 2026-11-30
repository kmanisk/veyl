# CoS image I/O checkpoint

Candidate: candidate/cos-image-io. Source base c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4 with preserved operator-visibility working changes. No promotion or version bump.

## Reference evidence

CoS v2.1.57, 7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec. Reviewed actual view-image.ts, tools-core.ts, code-mode-runtime.ts, user-request-tools.ts and task-request.ts, not merely descriptions. Rust Anything whole-app analysis: 613 source files, 544 test files, 149413 LOC, 18 units (1 ready, 16 caution, 1 blocked). REA targeted six TypeScript files: 6 parsed, 17332 AST nodes, 350 static findings, semantic graph coverage incomplete due to budget. Reports and source hashes in ../reference-evidence/. Rust Anything cannot directly map Rust; executable behavior replay passed 5/5. Rust Skills v1.7.0 at 0e94a9e517cb2539bfd30694f5d785f610c27374: own-slice-over-vec, err-no-unwrap-prod, mem-with-capacity, async-spawn-blocking, perf-io-buffering applied as relevant.

## Implementation

Explicit view_image grant for managed static Standard clients only. Existing grants, presets, OAuth and stdio do not gain image access. Descriptor-pinned regular file, no symlink traversal, hardlink or protected root; bounded input and metadata revalidation. Decode in on-demand self-executable child, using anonymous memfd and cleared environment; one concurrent decode, four-second parent deadline, two-second CPU ceiling, 128 MiB address space ceiling, core dumps disabled. PNG, JPEG, GIF, WebP accepted; normalized first frame PNG only, not original container bytes or animation. Input/output limit 4 MiB, dimension limit 4096, pixel limit 4194304. Audit intent and outcome and target-only trace; no image contents logged. Child is resource-limited but NOT a filesystem/network sandbox. Decode-worker kernel confinement, cancellation and contention stress, and migration of the new grant to older readers require further verification. Old readers do not recognize view_image; do not assume a downgrade with that grant enabled is safe.

One new direct dependency image 0.25.10 (Linux only, default features disabled, four codecs), 23 new lockfile entries, no previous version or checksum removed. Local advisory DB 55e1c3dfbd834237a05bbbf7b50ba3b5be27b662: new image and zlib-rs versions above patched floors for the three matching advisories. Not a current comprehensive vulnerability scan.

## Exact verification

Optimized ELF ../preview/veyl SHA256 4f380051320d02fecfbfb30a83b4a86a0ef7ed0ed60bb5ebd4f2395583af2449; hook ELF ../hooks/veyl SHA256 434b87c1e5da2055690c1dee2e064226d7e51ad719c40684190be8cecf5bec01. Cargo receipts adjacent. 300 build-time source hashes verified; original copies of later edited status/handoff/matrix in ../build-documents/. Release size 15127504 bytes, previous 14057448 bytes. Release has no crash-hook markers.

BridgeDev process mx2juhh9-y5as28 exit 0: guarded Rust 165/165, warning-denied Clippy, image HTTP 4/4, product features 9/9, scoped pin crash recovery 2/2, JS 5/5. Hook image HTTP 4/4 also passed (mx2jsjyz-zblddu). Rust Anything CLI replay 5/5 (mx2jynod-qes0ku). Initial test compilation missing trait import fixed and retested. REA exact ELF reports in reference-evidence. Full locked acceptance for this ELF not rerun. 60-pair CPU-6 pinned benchmark (mx2k1dob-faydmp; exit 1, INCONCLUSIVE; complete 60 pairs in ../benchmark.json and ../benchmark-raw.jsonl): baseline/candidate median p50 0.240413/0.240643 ms, p95 0.357158/0.359099 ms, startup 78.575/79.237 ms, idle RSS 10094/10784 KiB, active RSS 10406/11062 KiB, active PSS 4782.5/4897.5 KiB. Paired p95 ratio 1.01356, 95% CI [0.91429,1.12737]; upper bound +12.74% exceeds +10% gate. No speedup or performance-gate pass claimed. git diff --check passed. Production Veyl and BridgeDev remain active, unchanged PIDs 46817/1020, zero restarts.

## Remaining parity

No full parity claim. CoS original generated-image export needs provider-bound asset identity; view_image is a limited read capability, not that export. Provider session authority, full Code Mode (not read batch), inert human request/status records, schedules, browser/Wayland adapters, full checkpoint restore, cross-host project access, privileged host parity, broader OAuth and authenticated external reboot gates remain. Preserve old locked suites and require exact candidate verification before production changes. No further work delegated.
