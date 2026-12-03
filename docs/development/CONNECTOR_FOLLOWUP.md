# Connector follow-up — verification (2026-12-03)

## Retained qualification checkpoint

**Phase 5 remains open.** Exact follow-up source manifest
`cb0b4cc3a3a274c72cbe85bcbf37677f6257ae1f134dd8e5b1db2fe6550f126c`.
Guarded release SHA-256
`2adc47ce96575fa65ccc2f674ba6350aeec01483d0ef5764b6cea60906b041ed`.
Test-hooks SHA-256
`b147d0e58f5d7b2ad48a0d26013bfd0f324c09e68886a515e37e91952adf91f3`.
Evidence and a source archive are in `../qualification.UsEiFF90/`, with
the original manifest retained separately from these documentation updates.

The referenced BridgeDev job ID returned `Invalid Local Coder job ID`.
The shared Cargo depfile named this worktree and the retained ELF carried
both new behaviors. A guarded invocation verified the source and reused
the exact artifact in 0.08 seconds. Existing storage refusal and earlier
RED evidence remain intact. Follow the on-demand cache restoration
procedure in the workstation's storage reproducibility documentation.

| Gate | Result |
| --- | --- |
| Guarded build, tests and Clippy | Release and hooks builds passed. 203 tests passed for each configuration, zero failures or ignores. Warning-denied release all-target Clippy passed with and without hooks. |
| Current acceptance | Release 35 suites, 195 passes and one intended skip. Hooks 29 suites, 273 passes. Supplemental six suites, 33 passes and four intended skips. V7 8/8 and M8 29/29. |
| Historical acceptance | Exact candidate and published-release comparison each ran 330 cases in 34 suites, with 23 suites green, 66 matching historical failed cases and zero skips. V7 and M8 supply current-mode replacement evidence. No old failure was reclassified in this checkpoint. |
| Connector contracts | Direct MCP 2/2, persistent OAuth JSON and lifecycle 6/6, Standard OAuth upstreams 3/3, static upstream activity 4/4, TUI 1/1. Browser marketplace and OAuth consent each pass. OAuth JSON fixture uses a local tunnel control double with actual OAuth and gateway dispatch. |
| Guest workflows | Nine cases passed, zero skips. Frozen upgrade and schema 4 recovery, real daemon and preflight, live install/call/teardown for three providers, sessions 10/10 and fresh install. Both new overlays powered down and passed QCOW2 checks. |
| Fresh archive | Installed the exact private archive in a separate offline guest. Verified paired dashboard readiness, unauthenticated MCP denial, systemd recovery after forced stop and graceful shutdown. |
| Independent check | BridgeDev job `eeb53342-321d-47cf-933b-b10859c8b1bc` verified source and ELF checksums and executed both connector contracts, 2/2. This covers the staged 0.9.5 ELF and direct MCP. |

The unmodified frozen failed-start case emitted `service not active`
through the new diagnostic and restored the binaries and aliases.
The witness only observed the captured error. The original authenticated
intermittent timeout remains unexplained. No deadline, ownership or
rollback rule changed. Production 0.9.5 is still running PID 1027.
Recorded physical reboot and current authenticated connector service
status agree, with zero restarts. The running and installed ELF hashes
match, policy hash is unchanged and audit verification passed.

**Live JSON delivery is a post-upgrade acceptance gate.** The published
app returned the 24-byte probe with its final LF in this check. The
earlier 23-byte observation remains in the evidence. The owner selected
the original connected app and authorized checking it after the exact
0.9.6 candidate passes pre-promotion qualification. Refresh discovery
and verify the decoded `text` and `size_bytes` of a JSON-format read.
Preserve the OAuth registration. The separate Preview result is historical.

Private-copy pairs against published 0.9.5 showed paired idle RSS
-2 KiB (95% interval -58 to +30 KiB), 12,240 to 12,226 KiB medians,
and file-read equivalence CI90 [0.91539, 1.01349]. The initial
installed-inode comparison showed +2,854 KiB, predominantly clean ELF
mappings, with different sharing and residency. Both runs are retained.
Versus the historical v0.9.3 baseline, idle RSS remains above the soft
+3% target. All four allocator ceilings passed. Raw reports are in the
qualification directory.

## Original source draft evidence

Base: published 0.9.5 commit 782a3c2e95cb991cc1145e2229941cf791e10812.
The independently verified edit_file schema correction is inherited from
the connector-095.MjwOwYls candidate; all 368 original manifest entries
were verified before copying its exact sources into this separate
worktree.

Live host boot time 18:16:15 IST, service entered active 18:16:21.
The existing OAuth connection answered service_status after boot,
MainPID 1027, NRestarts 0. Running ELF matched the published 0.9.5
SHA-256 636e1ea98c048f03acfe6146ddda68000c0d6c3817565fcafef06cf331ac67f3.
Policy hash unchanged, audit exit 0, no pending updater journal.
Physical reboot/reconnect is now observed PASS on the existing release.
The earlier intermittent 0.9.4 timeout remains unexplained.

The same live read_file probe again lost its final LF at the ChatGPT
adapter boundary (23 returned ASCII characters; disk 24 bytes).
Prior direct MCP regression preserved original UTF-8 exactly. The draft
adds optional Linux HTTP read_file format=json with escaped text and byte
length. Default text and stdio schemas remain unchanged. The JSON read
uses the same admitted root, reader, limits and audit path. Regression
tests include empty files, whitespace, UTF-8/CRLF, max-size input,
oversize/invalid UTF-8, existing outside-scope targets and symlinks,
unknown properties and invalid formats. The first RED run against the
prior verified ELF failed the missing-format schema assertion
(BridgeDev process mx7k5mvz-h5kj73, exit 1).

The draft updater reports the last failed readiness predicate via fixed
labels rather than generic timeout alone. Its ten-second deadline,
listener ownership, process/unit identity, connection probe and rollback
contract are unchanged. A 32-combination predicate regression is added.
This is observability, not a demonstrated resolution of the old
intermittent startup failure.

Native OAuth YOLO upstream semantics and gated tool catalog are unchanged.
No permission changes, release, version bump, reboot or production restart.

BLOCKED: after the operator's reboot, the expected NTFS bind mount at
~/Projects/veyl/target resolves to /home (Btrfs). The configured storage
identity expects /mnt/Games/Development/BuildCache/veyl. The existing guard
refuses this mismatch. Restore the approved mount before compiling;
do not bypass the guard, change storage policy or silently build into /home.
New Rust changes are NOT compiled or accepted. Required next gates:
guarded release build, Rust tests and Clippy; exact-candidate connector
contract, existing authorization and lifecycle regressions, locked
acceptance affected by the new HTTP response option, isolated updater
failure/rollback and actual connector schema/JSON delivery after authorized
preview. Preserve both candidate trees and their evidence.
