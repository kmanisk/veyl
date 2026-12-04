# Phase 6C.3b — deleted-subtree reconstruction (design, not implemented)

6C.3a distinguishes unavailable original directories from newly created
paths. It does not reconstruct directory identity. The remaining operation
must not relax the parent identity guard in ordinary file restore.

## Proposed bounded contract

Use a separate explicit preview/confirm/recover operation, limited to one
entirely absent captured subtree with an unchanged, descriptor-pinned existing
anchor. Do not merge into any existing path, follow links, cross a mount,
restore an opaque subtree, invent directory metadata, or use recursive
deletion. Existing captured path names alone do not authenticate historical
directory mode, uid/gid or identity. New capture must record those facts
and classify any unsupported directories as non-reconstructable. Legacy
records remain readable but are not sufficient to authorize reconstruction.

The new capture format requires a monotonic compatible-reader floor before
publication; keep prior revocation and coverage fences. Account for the
existing 256 path, 64 MiB combined content, metadata and deadline limits,
including directory records. The operator scope must cover every path and
ancestor. Require a fresh revision binding the source checkpoint, owner,
root identity, unchanged anchor identity, exact missing path, complete
eligible descendants, metadata and content digests. No overwrite or inferred
permission from the existence of a checkpoint.

## Publication and recovery model

1. Verify signed source and current authorization, then lock anchor. Refuse
   any named destination, protected path, ignored/opaque entry, or ambiguous
   ancestor. Record signed intent before staging.
2. Create a private same-filesystem stage with a reserved name, descriptor
   pinning, and a durable identity receipt. Build descendants through
   descriptor-relative operations; verify content/ranges/metadata. Stage
   directory attributes last, sync children then directories. No raw
   provider path joins or shell recursive copy.
3. Revalidate anchor, source, revision and absence before a single
   RENAME_NOREPLACE into the original name. Sync the anchor and verify the
   resulting named inode. Record authenticated completion/uncertainty.
4. On restart, inspect the authenticated stage and destination identities.
   Never automatically replay uncertain publication. If the destination
   is the exact stage inode, finish verification and sync; otherwise refuse.
   Cleanup must be explicitly scoped, identity-bound and only affect
   receipt-owned objects; no recursive cleanup of an unrecognized tree.
5. Undo requires a separate fresh revision with all reconstructed children
   unchanged and no unexpected entries, and a non-replacing quarantine
   rename of the reconstructed subtree, retained for recovery. Finalization
   must reject unexpected entries, not delete them. Retain historical
   checkpoint bytes. Recreated directories have new inodes by definition;
   don't represent reconstruction as original-inode recovery.

## Acceptance before implementation is considered complete

- Missing empty/nested directories with exact supported mode and file
  bytes, restart-stable receipt, no changes to Git index/HEAD, siblings or
  old checkpoints. Undo and explicit recovery.
- No replacement of regular files, directories, symlinks or mount aliases;
  no traversal into ignored subtrees; stale revision, missing scope,
  other-client and legacy-record rejection. Confirm=false is inert.
- Race cases at intent, stage creation, staged-content verification,
  pre-rename, post-rename and pre-outcome; real SIGKILL at each supported
  boundary. Preserve new third-party content, fail closed on ambiguous
  state. Repeat recovery without duplicate effects.
- New-format and old-reader downgrade tests, forward recovery and
  update-lock contention. Guarded release and hooks, Clippy, checkpoint,
  provider and updater regressions, locked acceptance, allocator and
  matched read-equivalence qualification.

This design deliberately prioritizes an absent-subtree atomic publication
over a broad relax-parent-check implementation. No production installation,
new grant, service, dependency or model enrollment is authorized.
