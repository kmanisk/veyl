# Veyl 0.9.5 staging checkpoint

State is PARTIAL. Base is the published product README commit
`49d8edfb31e3d25fbec701298de963fd78966fc1`. This worktree stages
0.9.5, includes the Rust development examples referenced by Cargo, and
updates the yanked pin-project-lite 0.2.17 lock entry to 0.2.19.
Cargo also identified 0.2.18 as yanked. The local 300-file package built
without packaging warnings and contains the exact product README.
This package was generated without Cargo's compilation verification.
The guarded source build and tests ran separately.

The guarded release build and warning-denied release Clippy passed.
Rust passed 202 tests with zero failures or ignores. Product features
10/10, upstream activity 4/4, provider turns 8/8, dashboard browser
1/1, real browser OAuth 1/1 and TUI 1/1 passed on the staged ELF.
A fresh offline overlay passed single-binary upgrade, schema 4 recovery,
real unauthenticated daemon, real systemd preflight, 10 session cases
and fresh service install/shutdown. Its disk check passed. The fresh
install used the previous service fixture's status and audit checks.
It does not certify readiness for an authenticated managed tailnet.

Staged ELF SHA-256
`636e1ea98c048f03acfe6146ddda68000c0d6c3817565fcafef06cf331ac67f3`.
Draft crate SHA-256
`bc7d7d350bf989a498009afc7a5d3ee6ed9690cbd375e060bd07fd1c4e12de46`.
Evidence resides in this worktree's parent directory. These are draft
artifact identities, prior to a release commit and publication.

The 0.9.4 updater reported a readiness timeout and restored 0.9.3.
The production policy uses an authenticated managed tailnet. The
startup path can wait for LocalAPI and Tailscale readiness before
binding, while the updater has a ten-second listener deadline.
The original service journal yielded no startup records. The timing
mismatch is a hypothesis for the observed failure and does not establish
its cause. The isolated unauthenticated guest exercised the service
guards but did not reproduce the production failure. No timeout
or security contract was changed.

Production 0.9.3 remained active. Both binary locations and the running
process matched SHA-256
`b0b5bd3fe9d082d473f4401f95bfcc1a7cea6ca8899a7702c50309f501ad66e5`.
The policy matched the pre-upgrade digest and audit verification passed.
Prior rollback bundle is
`~/.veyl-update-backups/7193e552202ff7510348292d2b9370d3`.
At this staging checkpoint, publication, production upgrade and canonical
checkout reconciliation remained pending.

## Authenticated host upgrade — 2026-12-03

BridgeDev independently verified the staged executable and draft crate hashes,
then ran one monitored native transactional upgrade against the actual existing
managed-Tailscale service. Updater exit 0; elapsed 4.37 s. Twenty-six timeline
samples show the replacement process starting at 0.475 s, tailscaled observed
at 0.635 s and the gateway owning both listeners by 3.878 s. The transaction
journal was absent by 4.048 s. Both installed locations and compatibility
aliases match the staged ELF, and the running process matches it. The policy
hash is unchanged; audit verification and status pass. Existing authenticated
MCP system_info, service_status and upstream discovery calls work; public OAuth
metadata endpoints return 200 and unauthenticated MCP initialization returns
401 with an authentication challenge. The local metadata request returned 403
and was not used to claim public route readiness. No service restart loop.

The earlier 0.9.4 readiness timeout did not recur. Its root cause is still
unconfirmed, not a demonstrated fix; neither deadline nor security guard was
changed. The host upgrade is verified for this exact artifact and observed
configuration, not a statistical guarantee of future cold-start latency.
Rollback bundle retained; private capture, updater log and receipts in the
candidate's sibling authenticated-upgrade-capture directory. No credentials or
production configuration copied. Release packaging and canonical reconciliation
remain separate gates.
