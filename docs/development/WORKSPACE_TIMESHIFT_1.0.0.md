# Default workspace and TimeShift inventory — 1.0.0 candidate

Implementation checkpoint, not a deployed release. Parent is corrective 1.0.0
SHA-256 `5b7504fb03e7d44b07438bc10a152356a6c7751e1b010611ed79a156ed90681b`.
The original production binary, grants, state and main worktree are preserved.

## TimeShift

`rewind {"action":"inventory"}` defaults to the approved primary workspace.
An existing directory within the approved scope filters results by subtree.
The exact root and "." select the root; the legacy existing file-path inventory
form selects its approved root. Counts remain owner-wide; inventory enumerates
active checkpoint records, not archived contents. Explicitly approved static
extra roots retain their separate inventory scope. File-specific history,
preview, restore and archival still require the file path. Directory handles
use no-symlink/no-cross-mount resolution and are revalidated before returning.
No automatic eviction, new storage path, ownership migration or dependency.

## Operator workflow

- `veyl workspace show` displays current and staged workspace.
- `veyl workspace set /absolute/existing/directory` prompts for confirmation;
  noninteractive local use requires `--yes`.
- `veyl workspace cancel` cancels a staged request after confirmation.
- In the paired **local** dashboard, Connection & settings → Default workspace
  shows the root, lets the operator stage an absolute path, and cancel a request.
  Remote dashboards and MCP clients cannot use this configuration endpoint.

The request is private and persisted with both policy digest and authorization
generation preconditions and old/new durable workspace bindings. The next
unified gateway start, under its lifetime and exclusive policy locks, checks
the signed job receipts, verifies the request and selected root, and commits
policy plus OAuth binding via the durable rebind transaction. Active/uncertain
jobs block apply. No automatic restart. Invalid/stale requests fail closed;
cancel and stage a new one while stopped. Existing provider-only grants that
would violate cross-client overlap rules block staging; explicitly review and
reconfigure them first. Static roots, configured modes and other compatible
policy fields are not altered. Goals/schedules retain their original stored
owner and workspace, never automatically retarget.

**Important:** existing access and refresh tokens are invalidated; clients must
be explicitly re-paired. TimeShift checkpoints are owned by their original
OAuth grant family. New families cannot access old records, including after
switching back. The private signed records and keys are retained unchanged,
but there is no automatic cross-family recovery or migration CLI. Preview and
save needed snapshots before switching. This limitation is stated in the
operator confirmation. Do not weaken ownership checks to make histories appear
in a new family.

## Verification and handoff

Native guarded check across all targets passed. The old deployed binary
reproduced the missing inventory path defect. The first release build passed;
four focused runtime cases passed after correcting fixture setup to distinguish
compatible and conflicting provider-only roots and grant-family retention.
The final source includes those corrections, operator warnings, and preserved
static extra-root inventory selection. Verify the exact final candidate and
the two crash boundaries independently before promotion.

From the candidate source:
```sh
python3 -B tests/guarded_cargo.py build --release --bin veyl
python3 -B tests/workspace_timeshift.py /absolute/candidate/veyl
python3 -B tests/guarded_cargo.py build --release --features test-hooks --bin veyl
VEYL_WORKSPACE_CRASH=1 python3 -B tests/workspace_timeshift.py /absolute/hooks/veyl
VEYL_WORKSPACE_CRASH=1 VEYL_WORKSPACE_PHASE=before_publish python3 -B tests/workspace_timeshift.py /absolute/hooks/veyl test_interrupted_rebind_recovery
```

Use short non-hidden native Linux fixture scratch paths, not long paths exceeding
AF_UNIX socket limits. The initial failed test-driver attempts are retained
outside source. Full acceptance, performance checks and production promotion
are separate AGY gates. No locked tests changed; no install, restart, grant
expansion, publication or Codex invocation by this implementation.
