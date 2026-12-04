# Phase 6C.3e independent review and integrated repair

Result: original AGY qualification passes its stated matrix, but independent
review found a persistent reader compatibility defect. Production promotion
BLOCKED. No changes to the original sealed source or binaries.

## Independent evidence

AGY sealed 386-file source manifest:
8ffb5071fcc0c692f2c8b6f6f3487be34e5b215db4248f3b520fdc97f825d505.
Release ELF d8077af2675625402b25a4f997ea8f79fc3f4cbbfa94f952d08cdee324e8c26f,
hooks ELF 1b8f2bde0a2743771923e97a520cab865f72b066a4e6aa88d4b22948140e1a00,
adapter ELF 8bd9d0552219ab7aa90d2113d688cc1da3810fc3e3f803ad5240c1275970c142.
All actual hashes, complete worktree inventory, guarded fingerprint and 38
locked pins independently matched the final receipt. Earlier
SHA256SUMS-binaries identifies superseded ELFs and is not the final seal.
No changes made to the AGY evidence.

Independent reconstruction plan 3/3, subtree 4/4, crash suite 4/4,
recovery 2/2 against the intended pre-reconstruction 6C.3c reader.
Initial recovery replay selected 6C.3d and failed its downgrade assertion;
both invocations retained. Evidence:
../../bridgedev-6c3e-independent-skj77wo5 (relative to candidate parent).
These are targeted independent replays, not a second full qualification.

## Confirmed incompatibility

6C.3d and 6C.3e advertise the same checkpoint-reconstruction-1 floor.
On the exact 6C.3e release, undo moved a restored tree to quarantine,
and the current reader refused clear of the source checkpoint.
A disposable restart on the exact 6C.3d release reported the reconstruction
as complete despite quarantine_present=true, admitted source checkpoint
clear, and subsequently reported TimeShift storage unavailable or corrupt.
The probe stopped at that assertion; no production data was used.
Witness process mx7wzoua-46srfj and undo-reader-incompatibility-witness.json.
This is not a full data-loss analysis, but proves incompatible old-reader
admission and violation of source-retention behavior.

## Integrated repair

Fresh worktree from the 386-entry AGY seal plus 13-file parallel 6D/E patch
f84dd6a12e45b3b851eaa2493ae36f30f0d21e27c25f6761d1896784eea7639e.
The only overlapping input file was tool_schemas.rs; git apply --check
and application succeeded without overwriting AGY reconstruction changes.
All untouched AGY source identities matched after integration.

Added monotonic reader floor veyl-linux-state-5-checkpoint-undo-1 and
--checkpoint-undo-format probe. Existing reconstruction reader floor remains
recognized. Managed update, rollback and forward recovery require the new
reader when the higher floor is present. Hold the native updater lock and
durably publish the floor before undo, recovery, clear-marker publication
or resuming clear. A refused operation may conservatively raise the floor.
No runtime authorization widening or dependency change. Ordinary checkpoint
capture does not publish the new floor. Existing unpromoted preview state
needs explicit compatible reaffirmation before managed downgrade; no
migration of live production was attempted.

New checkpoint_undo_reader_fence.py reproduces both downgrade admissions
on exact AGY release (2/2 RED, mx7x4yi4-zolyu2); Clippy release -D warnings
passes on integrated source (mx7x57e9-d7j1mo). Guarded release build/replay mx7x62ni-1njwez built exact ELF
 e990f79366d94c501e727f497eec957be5ba4d6c56986a2b79165ef85df691c0
(build-time fingerprint 41ef0cb9df2edf8f3bdb9931a9901b48c8bcbeb5dfe9d9dd8b8b3c387795424b).
Initial two new tests reached downgrade refusal but their fixture lacked
installation aliases, causing follow-up assertion errors. Only the new test
fixture was corrected; no Rust source changed. Same ELF corrected replay
mx7xam3x-4azw99 exit 0, 2/2: both updater entry points refuse the older reader,
compatible reinstall succeeds, source retained and quarantine state preserved.
All ten release suites pass with corrected replay: 61 executed cases and one
hook-only skip. Raw first failure and replay receipts retained separately.
Integrated hooks build/replay mx7xg8cy-hm8wry exit 0. Hooks ELF
237d1f811ee2f688ea702b37fd2843a0371f9000c375e59e30df99c3c27980db;
source fingerprint 91446425685046274ef6b6aac8ff21c96260933781d65e37b1ee092aeb2003e7.
Crash reconstruction 4/4, undo reader fence 2/2, schedule 7/7, no skips.
Release/hook targeted PASS; full qualification and promotion remain open.
Original release ELF predates only the corrected Python test fixture.
Retain both build fingerprints and the corrected replay evidence.

Further gates: independent review of repaired source and exact integrated
ELFs, full locked matrices and performance/allocator requalification,
real authenticated model/provider turns, 6D browser and desktop action
grants and observation reference lifecycles, image/provider export,
recurring timer integration, final owner-approved promotion. Phase 5
remains locked. Production 0.9.6 PID 85601 and BridgeDev PID 997 unchanged.
