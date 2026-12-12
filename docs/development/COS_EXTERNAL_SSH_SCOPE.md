# External SSH projects

The pinned CoS 2.1.59 source at `7546c4337409f1f174e1ee95056b78eceb87b009`
routes remote roots through the SFTP implementation in
`src/main/remote/project-fs.ts`. Its `src/main/remote/ssh.ts` uses BatchMode
and supports ambient SSH configuration. Veyl needs a separate explicit
operator registry and the same workspace authorization on either transport.
Local Veyl workspace association and Tailscale transport already have their
own contracts.

| Boundary | Proposed design and test obligation |
|---|---|
| Operator to host | Register an exact destination, port, login, operator-supplied credential reference and pinned host public key. A client references the opaque registry entry and has no control over SSH options, command strings, host or keys. Test unknown and changed keys and startup without usable credentials. |
| SSH process | Use a fixed trusted SSH executable and isolated configuration. Require BatchMode and strict checking against only the registered key. Disable agent forwarding, ambient agent/identity discovery, proxy and executable config directives, local commands, and unrequested forwarding. Bound connection time, command time, process count, buffering and cleanup. Test that hostile ambient configuration cannot influence the connection. |
| Remote filesystem | Keep the effective workspace on the remote host. The approved unprivileged remote endpoint must enforce canonical roots and descriptor-relative file, search and patch operations. A client-side path check cannot stop server-side symlink races. Prove traversal, rename, symlink and hardlink behavior using real remote fixtures. |
| Client and job | Bind each operation to the live authenticated client, host and workspace grant. Concurrent revocation must fence new admission. Existing cancellation must target the exact owned job. Bind receipts to the remote identity and immutable request. Treat disconnect and missing receipts as uncertain until independently reconciled. Test duplicate requests, permission loss, timeouts, crash and reconnect. |
| Content | Treat remote text, metadata and stderr as untrusted. Keep the same output limits and redaction rules. Copying remote credentials, weakening host trust, or inheriting local YOLO would change the authorization model. |
| Lifecycle | Prefer on-demand reuse with a finite concurrency limit. The transport needs no permanent new local daemon. Approve the exact remote host and scoped helper before exercising a real external machine. |

Start with an explicitly enrolled host and a read-only file operation. Extend
to search and authenticated patching, then to the separately approved command
and job profiles. Use a disposable fixture for destructive and adversarial
controls. A real external host qualification and independent threat-model
review are required before the backend can become a release claim.

Status: NOT IMPLEMENTED. This document records the proposed boundary and test
obligations for the separate milestone.

## Independent design review and OpenSSH preflight (2026-12-11)

AGY reviewed the transport boundaries. The first implementation can enroll
a single exact destination and port with an Ed25519 host pin. Use only a
private per-entry known-hosts file, a fixed absolute SSH executable, strict
host-key checking and no DNS trust, automatic host-key updates, agent,
askpass, forwarding, proxy or ambient SSH settings. The operator explicitly
selects an unprivileged remote account and one validated key file. The
transport must recheck access to that key on admission and redact key paths
and OpenSSH diagnostics before returning client errors. Initial connections
are on demand and non-multiplexed.

The remote endpoint must be entered through a fixed server-configured
subsystem or equivalent enforced command with no interpolated client
payload. The remote job worker needs separate confinement from the
endpoint's receipt state. Require descriptor-relative resolution, approved
root identity, cross-mount, symlink and hard-link policy, nonblocking
metadata checks, bounded output and signed receipts. Scope operations
independently by the client, host pin, approved workspace and credential
epoch. Recheck that binding on revocation and before state changes.
Disconnect or unconfirmed cancellation leaves an uncertain receipt; a
replay must resolve the exact bound operation or refuse execution.
Per-operation remote grants are independent of Veyl's Standard and YOLO
modes.

The installed OpenSSH client established a real pinned SFTP version
handshake with a disposable same-UID daemon on loopback. A wrong host
key and an absent explicitly selected identity each exited 255. Ephemeral
keys and the daemon were torn down. See
`../evidence/ssh-transport-preflight.log` and
`../evidence/agy-ssh-design.log` next to this checkpoint's source.
This is a transport preflight. The Veyl backend and remote grant/revocation
adapter remain unimplemented, and the real external host requires explicit
operator enrollment.
