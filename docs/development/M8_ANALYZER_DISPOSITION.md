# M8 analyzer review and finding disposition

Connected REA read the guarded intermediate ELF `e73ba037fb061b4c0f3506f598c80fad37f64263dcfe3e77072f72fa93850989`. Its x86-64 ELF has PIE, NX and full RELRO, three runtime loader dependencies, and no RPATH or RUNPATH. REA found no embedded cargo-auditable metadata, so Rust dependency provenance belongs to the lockfile and compiler-artifact receipts. Static inspection does not establish runtime isolation or exploitability. Raw REA outputs are in `../remediation-evidence/rea-*.json`.

Installed Rust Anything replayed five external CLI cases on the guarded ELF, with 5 passed and zero skipped. Its language mapper does not directly analyze Rust source. This run verifies observed CLI output and exit behaviour for the recorded inputs. The pinned Rust source review and guarded runtime tests cover the implementation. Raw replay output is in `../remediation-evidence/rust-anything/replay.json`.

| Audit finding | Disposition | Evidence or owner |
| --- | --- | --- |
| Rejected 0.9.1 ELF fails systemd and stale foreground recovery | Rejected as an integration baseline | Published 0.9.2 is already the ancestor. Actual transient preflight and managed SIGKILL tests pass. |
| Incomplete source provenance for the old 0.9.1 artifact | Deferred | Historical artifact owner may recover the missing bytes. Preserve the rejected artifact unchanged. |
| M8 reader compatibility, same-version downgrade and recovery | Fixed | State-5 floor, released-reader rejection and compatible forward recovery, including journal interruption. |
| Shared guardian pinned listener accepts no response while LocalAPI is down | Fixed | Bounded deny-only responder, retirement proof, CAS tests and route audit. |
| Diagnostic synchronous output and silent loss | Fixed | Bounded queue, local counter and runtime backpressure tests. |
| Snapshot export under both admission locks and unreachable pre-receipt cleanup | Fixed in the starting checkpoint | Signed Starting receipt precedes export, leased runner owns export and cleanup. Hook crash, cancellation and contention tests are required in the final gate. |
| Legacy reporting wrapper exits zero | Fixed for candidate receipts | Independent harness owner reviews the proposed patch and immutable case dispositions. |
| Ambiguous receipt-pin release after M8 worker/review publication | Deferred | Orchestration maintainer should verify interrupted post-publication GC, revisit conservative retention, and preserve fail-closed dispatch. |
| Read-batch budget cannot preempt the current child | Deferred | Orchestration maintainer should measure slow reads and decide between a deadline at each dispatcher or documented inter-child budget. The existing request and byte ceilings remain. |
| Current Rust dependency advisory coverage | Deferred | Release owner runs an independently maintained advisory scanner. No analyzer finding establishes advisory clearance. |
| Authenticated cold boot and external ChatGPT refresh | Deferred | Operator supplies a separately authorized independent Tailnet and external client. Live production did not participate. |
