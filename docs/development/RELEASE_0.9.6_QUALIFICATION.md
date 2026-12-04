# Veyl 0.9.6 qualification

Veyl 0.9.6 is published and deployed on the workstation. The GitHub
release, Cargo index and the downloaded release payload agree with the
qualified Linux x86-64 artifact. The previous release is retained.
[GitHub release](https://github.com/kmanisk/veyl/releases/tag/v0.9.6) ·
[Cargo crate](https://crates.io/crates/veyl/0.9.6)

## Artifact identity

| Item | Identifier |
| --- | --- |
| Tagged source | `debc3e397c2e73bc9f26cbf6dcaa22951e686a1d` |
| Source manifest SHA-256 | `d0748095d73744740bf450957337639bd9f1081b9fbf453199360a4aec3cd172` |
| Release executable SHA-256 | `65d60216a63408208e77affeb8011bf4cc1648eea7ac357e9b33a0a5637df202` |
| Test-hooks executable SHA-256 | `666bff7404805fbc96e8e1b232111eda265c7d22000e4dd91004ee7a3abe9f9a` |
| Crate SHA-256 | `55152be01629af2ccd89936c9233fdc3d4567c5c3a68d13e02b7e9d9c40d81a2` |
| Linux x86-64 archive SHA-256 | `e3902664b4cd5f673c781a4f735fb242fa892e066a6cb188da9a4198c89ac0ba` |

The extracted crate passed a guarded release check. Its embedded Git
identity matches the tag. The two published README sources are
byte-identical, and the rendered crates.io README was retrieved.
The documentation on main after the tag records qualification only.

## Qualification

| Gate | Evidence |
| --- | --- |
| Guarded Rust | Release and test-hooks builds passed. 204 tests passed in each configuration with zero failures or ignores. Warning-denied all-target release Clippy passed in both configurations. |
| Current acceptance | Release passed 195 cases across 35 suites with one intentional test-hooks skip. Hooks passed 273 across 29 suites. Supplemental passed 33 with four intentional skips. Locked V7 passed 8/8 and locked M8 passed 29/29 with zero skips. |
| Historical acceptance | 330 cases across 34 suites, zero skips. The 66 historical failure names matched the published 0.9.5 control. Frozen Phase 4 browser RED remains archived. The previously accepted 99 tools and 93 eligible choices govern the current browser check. |
| Operator workflows | File and command operations, skills import/grant/revoke, jobs, native PTY sessions, durable goals, browser marketplace and OAuth, TUI and all three installed providers passed. Negative authorization and provider revocation were exercised with the established grants. |
| Real service guests | Nine deployment cases passed across fresh QCOW2 overlays. Covered installation, migration, transactional upgrade, failure rollback, real systemd, daemon preflight, sessions, live provider installation and teardown. Both qualifying overlays shut down cleanly and passed disk checks. The initial fresh-case seed failures are retained. |
| Independent reproduction | BridgeDev receipt `2b623615-6257-44dd-9c5f-3cfabf3e559d` verified the source manifest, crate metadata and exact release ELF, then passed both direct connector contract tests. |

On the host, the first 0.9.6 draft refused update preflight while the unit
still held the correct listener. The shared proc TCP table measured
2,507,100 bytes. The old implementation rejected a table larger than its
1 MiB scan budget even if the complete listener row was in the prefix.
The corrected scan considers complete rows within that same budget and
still requires the listening address, TCP LISTEN state, matching socket
inode in the service's file descriptors and normal readiness checks.
In a guest with 1,351,500 bytes of TCP rows, the old updater reproduced
the refusal, and the corrected updater installed, restarted after a
forced crash and shut down cleanly.

The separate intermittent 0.9.4 authenticated startup timeout did not
recur and its cause remains unknown. The retained failed-start guest test
reported `service not active`, rolled back and verified the restored
binary. Readiness deadlines and ownership checks remain in force.

The 30-pair read equivalence 90% intervals were [0.97766, 1.04972] against
0.9.5 and [0.97744, 1.05079] against 0.9.3. The maximum gateway idle RSS
was 12,488 KiB against the 25 MiB ceiling. Paired median RSS changed
−362 KiB against 0.9.5 and +1,026 KiB against 0.9.3. The soft older-baseline
non-increase target is unproven. Instrumented capture, restore, batch
and auto-capture stayed within their 2,112/5,675/10,815/3,308-byte
ceilings.

## Host and recovery

The native transaction completed in 5.811 seconds. Veyl 0.9.6 is active
at PID 85601 with zero restarts at verification. The installed ELF in
both managed bin directories, both sets of compatibility aliases, the
running ELF, persistent OAuth, job receipts and policy bytes were
verified. The audit ledger passed verification. BridgeDev remained
active at PID 997. The prior physical reboot on 0.9.5 verified automatic
service startup and reconnection using the original OAuth registration.

The rollback bundle is
`~/.veyl-update-backups/4ec39c63f7f9d86b8c89ce2dad742d4c/`.
Both retained 0.9.5 executables match the published baseline. For an
interrupted update, keep the active journal and run `veyl update
--recover`. If the saved executable is incompatible, use the verified
release bundle with `veyl update --recover-forward BUNDLE`. With no
active journal, use a compatible, verified local bundle and the
transactional updater. Finish active work first and verify service,
audit and an authenticated MCP read afterward.
[State and recovery requirements](../BROAD-YOLO.md)

## Original ChatGPT connection

The existing app authorized 81 core tools in native YOLO and authenticated
against the new PID. Public HTTPS served OAuth discovery with PKCE S256
and rejected anonymous MCP discovery with HTTP 401. Real post-upgrade
calls to Node-utils, REA and Rust Anything returned results for the
disposable fixtures. REA rejected the optional `view` advertised to
this chat and inspected the bytecode successfully using only `path`.
Single and ordered batch edits passed through the
app with exact on-disk bytes. The probe preserved tabs, Unicode,
mixed line endings, spaces and both final newlines in the returned plain
text. Exact release OAuth/MCP regressions independently covered JSON
fidelity and the new `edit_file` description.

The original app continued to expose the old catalog in this conversation
after the owner refreshed it. The request for JSON yielded plain text.
Live JSON delivery and discovery of the new edit arguments through a fresh
ChatGPT conversation are required to close Phase 5.

## Qualification record

**Phase 5 COMPLETE — LOCKED (2026-12-03; owner accepted).**

The preceding stale-catalog observation is retained as historical evidence.
After the owner refreshed the original ChatGPT plugin, the live tool
catalog advertised `read_file(format="json")` and both `edit_file` forms.
Independent live calls returned the exact 29-byte UTF-8 fixture, including
CRLF, tabs, Unicode, trailing spaces and final newlines. A separate guarded
single edit and ordered batch edit passed, with the final 25-byte fixture
verified independently on disk. Both installed executable hashes and the
running executable matched the release; audit verification passed, the
service remained active without unexpected restarts, and BridgeDev remained
active. No re-pairing, policy change, rebuild or service restart was needed.

The new closure receipt is sealed separately at
`~/.local/share/veyl-development/artifacts/debc3e397c2e73bc9f26cbf6dcaa22951e686a1d/0becdff837fd6bd551c90de6b3f072621054b63420c398351ec2ce8a3ec80426/`.
The previous 31 manifest entries verified unchanged. This closure does not
alter any published binary, tag, acceptance pin or historical failure.
The intermittent 0.9.4 timeout and the soft older-baseline RSS target are
retained limitations, not claimed fixed. Full BridgeDev/CoS parity and
alternate-platform certification are separate scopes. Phase 6 not started.

The sealed evidence is at `~/.local/share/veyl-development/artifacts/debc3e397c2e73bc9f26cbf6dcaa22951e686a1d/e2b9040cb00db5d1c97b0d195884e25cff75da722c2652df9ac239e1acce670e/`.
The directory name is the SHA-256 of its `SHA256SUMS` file.
Verify it with `sha256sum -c SHA256SUMS` from that directory. The
qualification receipt also hashes the retained raw gate logs.
