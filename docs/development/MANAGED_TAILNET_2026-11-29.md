# Managed Tailnet release checkpoint

The candidate owns an independent, unprivileged userspace Tailscale
process. Veyl starts it for an explicit login or when the saved managed
policy requires ingress. The child serves no persistent TCP routes.
The gateway publishes only its existing foreground Funnel lease and
releases it before graceful child shutdown. The child and parent hold
the same kernel lock until both exit. Parent death kills the owned
child. A verified dead socket can be removed on the next start.

The private node directory is mode 0700. The client state file must be
an owner-only regular file without hard links. For adoption (`adopt-preview`),
initial login (`tailnet login`), and `--managed-tailnet-child`, Veyl refuses a
state store with any non-empty `_serve` or `_serve/*` route. On owned startup
(`Node::start(..., false)`), after acquiring the exclusive directory lock and
confirming no live daemon/socket, Veyl retires ONLY verified stale Veyl-owned
dedicated `Foreground` Funnel entries (matching `TCP`/`Web`/`AllowFunnel`
loopback proxy `127.0.0.1:<port>` and pinned `tailnet.hostname` when configured,
with zero top-level persistent routes) atomically via `0600` temp + `fsync` +
`renameat` + directory `fsync`; any foreign or persistent route fails closed.
Hostname, HTTPS port, native policy and OAuth resource remain pinned. The node
uses its own LocalAPI socket. Existing system Tailscale routes and
BridgeDev's root handler remain independent.

## 0.9.2-beta systemd compatibility correction

The 0.9.1-beta managed candidate worked in a normal foreground launch but
failed in the generated user service: ProtectSystem=full produced a user
namespace mapping host root to overflow UID 65534. Do not accept arbitrary
overflow-owned executables. The exact generated unit now runs a fixed
ordinary-user Veyl pre-start check outside the mount namespace. It verifies
root ownership and non-writable canonical ancestors of both distribution
Tailscale executables, and records device, inode, mode, size and timestamps
bound to the same systemd invocation in owner-only managed state. Inside
the sandbox the executable check accepts only matching evidence; missing,
stale or changed evidence fails closed. No dependencies or services added.
ProtectSystem=full and NoNewPrivileges=yes remain on the gateway.

After stopping the gateway and installing 0.9.2-beta, explicitly run
`veyl service install` to migrate an exact prior generated service before
switching to the managed issuer. Preserve the private legacy unit backup.
A rollback to a binary predating this pre-start command requires returning
to a compatible issuer and restoring the exact corresponding unit while
stopped; never leave a new pre-start command pointing at an old binary.

The previous production migration failed at service startup and returned to
the system issuer on port 10000. The saved managed identity has already
been adopted into `~/.local/state/veyl/tailnet`; do not adopt it a second
time. The candidate's real transient systemd namespace regression verifies
a genuine unauthenticated daemon startup and rejection of missing/stale
attestations. Full authenticated production acceptance is still separate.

## Preview identity and production cutover

The earlier authenticated ChatGPT preview used
`https://veyl.tail646579.ts.net/mcp`. That is prior live evidence. At
this checkpoint the preview tailscaled process still owns
`tailnet-preview`, while the default Veyl service uses the existing
system Tailnet. The preview port 443 connection was unavailable in the
read-only probe. The authenticated preview identity files remain in
place. Keep the preview credentials and the old release bundle until
production acceptance.

The following sequence requires exact operator approval and a verified
idle job store.

1. Record current service readiness, the audit chain, issued registries
   and the exact binary hashes. Retain the existing updater rollback
   bundle. Stop the old Veyl gateway and the specific preview
   `tailscaled` child. Keep BridgeDev and the system daemon running.
2. With the approved candidate, run `veyl tailnet adopt-preview --yes`.
   It refuses a running preview and transfers the existing state
   directory in place. It never copies private keys or starts another
   daemon during the transfer.
3. Install the approved binary through the native updater with the old
   service stopped. The old policy still supports a verified rollback
   at this step. Then run
   `veyl serve change-funnel-port --managed-tailnet veyl.tail646579.ts.net --public-port 443 --yes`.
   Veyl starts only the private node for preflight and verifies the
   exact hostname. It retains the prior policy and registry, revokes
   old token families, and publishes a fresh issuer generation.
   Jobs, goal ownership, defaults, static grants and upstream
   configuration remain in the unified state root.
4. Start the managed gateway with `veyl up --service`. Verify the local status and dashboard,
   then check public discovery and approval through the actual
   ChatGPT connection. Confirm a tool call and token refresh after a
   controlled restart. Run the physical reboot check with the operator
   and confirm BridgeDev is still serving its existing endpoint.

A transaction marker keeps interrupted migrations closed.
Repeat the same migration command if publication is interrupted.
Returning to the old node uses the candidate's
`veyl serve change-funnel-port --system-tailnet onyx.tail646579.ts.net --public-port 10000 --yes`
while the gateway is stopped. It creates a fresh OAuth generation in
the old issuer and keeps the new and old registries as history. It
requires fresh pairing for that generation. Use a verified compatible
binary after that policy transition. Do not restore retired token
families or start the old preview runner against the transferred
directory.

## Verification scope

The optimized binary and SHA256SUMS are in `../release-managed/`
relative to the source root. The source manifest and receipt are
`../SOURCE_SHA256SUMS-managed` and `../RECEIPT-managed.json`. Evidence is in
`../managed-evidence/`. A release-safe test launches and stops the
distribution's actual Tailscale executable with a disposable unauthenticated
profile. Authenticated lifecycle, failure injection and migration
checks use a disposable LocalAPI fixture in a test-hooks build. The
test executable override is absent from production artifacts. Neither
exercise substitutes for real ChatGPT and host-reboot acceptance of
the production service.

See the [onboarding guide](../CHATGPT.md),
[performance measurements](MANAGED_TAILNET_BENCHMARK_2026-11-29.md) and
[Tailscale Funnel requirements](https://tailscale.com/docs/features/tailscale-funnel).
