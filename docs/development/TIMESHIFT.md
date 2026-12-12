# TimeShift

Scope: native text mutation history. This is native text mutation history, not a filesystem snapshot or general-purpose backup system. Nightshift is out of scope.

## Unified OAuth candidate extension

The optional `oauth.yolo_timeshift_retention_count` (1–256) enables scoped native text history for the configured OAuth workspace in YOLO. Use `veyl mcp-servers oauth-timeshift COUNT` only during stopped, uninitialized unified OAuth provisioning. The policy binding includes the option, and existing OAuth state is never silently rebound. The three rewind tools remain absent from the default preset. History is owned by the OAuth grant family, survives refresh/restart and is inaccessible through another family. The explicit scope is disjoint from gateway/protected state. Off-workspace native YOLO changes, shell, Git and binary changes remain untracked. A downgrade to Standard removes access. See [parity](../PARITY.md) for deployment limitations.

## Authorization and use

TimeShift is opt-in per managed client. Grant `rewind` and `read_file` for capture and history. Grant `rewind_restore` and `write_file` for restore; grant `rewind_clear` and `write_file` for clearing retained history. The three rewind grants are excluded from the YOLO preset and dashboard bulk selection. Existing clients remain opted out until explicitly granted. FULL mode does not expose TimeShift. Current file scope, mode, protected paths, permissions and audit availability are checked by the normal gateway admission path.

- `rewind {"path":"src/example.rs","action":"list"}` lists active and archived checkpoints for one path. `status` returns the same metadata and retention totals. Results are capped at 256 entries, newest first with a deterministic ID tie-break. Supply `limit` (1–256) and the returned `next_cursor` as `cursor` for further pages. A removed or invalid cursor requires restarting the list. History lookups scan signed archive records on demand; they are not constant-time indexed searches.
- `rewind {"path":"src/example.rs","action":"inventory"}` lists the owner's active checkpoints and their paths in the approved workspace. Use it to locate a checkpoint when the active retention limit is reached.
- `rewind {"path":"src/example.rs","action":"preview","checkpoint":"<id>"}` returns the original/current text, a changed-line region and a current checkpoint guard if restore is possible.
- `rewind_restore {"path":"src/example.rs","checkpoint":"<id>","current_checkpoint":"<guard>","confirm":true}` restores a retained pre-edit version. Use the guard from preview. The guard defaults to the requested checkpoint for immediate undo.
- `rewind_clear {"path":"src/example.rs","checkpoint":"<id>","archive":true,"confirm":true}` frees an active slot by archiving a finalized checkpoint. Use the exact ID and path returned by inventory. The archived record remains available for preview and guarded restore.
- `rewind_clear {"path":"src/example.rs","checkpoint":"<id>","confirm":true}` permanently clears the selected active or archived checkpoint. The source file is unaffected.

The local dashboard's client grant section sets the active retention limit (default 64, 1–256). Changing the setting preserves history. At active capacity, covered native edits and restores automatically move the oldest authenticated, non-pending file checkpoints into a separate archive under the same owner lock. Lowering the hot-window limit does not delete history: subsequent writes roll over enough finalized records to make room. Stale original paths are allowed for automatic archival because no source path is opened or changed. The archive supports up to 16,384 records of up to 512 KiB each per owner. Captures protect a 2 GiB free-space reserve, plus bounded write headroom and inode checks. Finalized archived file checkpoints older than 30 days from signed capture time are eligible for permanent expiry. Active records, recent archives and unresolved stages are excluded. Expiry runs on a subsequent rollover, at most hourly per archive per process (capacity pressure bypasses this cadence), in bounded batches of up to 32 or the number of slots needed. It checks both file mtime and authenticated capture time and records durable audit intent/outcome. No idle service or timer. If recent records fill the ceiling, the disk reserve is reached, or the signing key, audit or unresolved mutation gate prevents safe capture, the edit still fails closed. TimeShift cannot determine project completion from a finalized file mutation; the age rule applies to archived file history, not project checkpoints or goals. The project-checkpoint subsystem is unchanged.

## Persistence and security

Capture occurs within the native audited write path before publication. Records are HMAC-SHA256 authenticated with a private per-config/per-owner key. The store uses descriptor-relative, no-symlink/no-mount-crossing access, private directories/files, an exclusive advisory lock, bounded records and atomic publication. Snapshot content is stored as plaintext under the gateway's private state directory. The audit ledger receives metadata. Protect backups of the private state and retain the archived records and signing key together. Restart retains history. Loss of an existing signing key fails closed. The store cleans interrupted private staging files under its lock.

Restore checks the current file against a signed post-write checkpoint (path, parent and inode identity, birth time, ownership, link count, mode/group where recorded, and content hash). Rewind uses the existing audited descriptor-pinned publication path and captures the version being replaced for redo. Stale guards, changed current contents, path escape, symlink/hardlink targets, foreign client records and tampering are rejected. Advisory locks and pre-publication identity checks do not eliminate the final race with a noncooperating external writer. Quiesce external writers before restoring.

## Coverage and limits

Automatic capture covers native UTF-8 `write_file`, `apply_patch`, `edit_file` and rewind restore when opted in. File sizes remain subject to existing native mutation and record size limits. New-file creation produces an inspection-only checkpoint; this beta does not delete files during rewind. Directory creation, shell commands, Git operations, binary changes and upstream provider mutations are not tracked. A version changed outside tracked tools cannot be restored until a valid tracked post-write guard exists. The preview is a changed-line region, not a complete unified diff. Retention is count-based, not time-based; no background worker or automatic eviction.

## Candidate verification

From the isolated source directory, with the adjacent 1.0.0 qualification artifacts:

```sh
(cd ../qualification/final-release && sha256sum -c SHA256SUMS)
MCP_GATEWAY_BIN="$PWD/../qualification/final-release/veyl" python3 -B tests/timeshift.py -v
python3 -B tests/live_100_oauth.py ../qualification/final-release/veyl
VEYL_TIMESHIFT_CRASH=1 python3 -B tests/live_100_oauth.py ../qualification/final-hooks/veyl
```

No production upgrade, connector refresh, grant activation, commit or publication before exact-candidate operator approval.

Automatic rollover retains the existing HMAC envelope and key; moves are descriptor-relative, no-replace atomic renames followed by fsync of both directories and audited intent/outcome. Existing OAuth and static client retention settings, approval bindings and grants are unchanged. This candidate's age policy requires exact operator acceptance before installation; no live history has been expired during development. Manual clear/restore still enforce current path and confirmation gates. Older binaries cannot read archives beyond their old 256-record limit; preserve history and do not roll back blindly after exceeding that limit.
