# Veyl Linux x86-64

The archive contains the `mcp-gateway` daemon and CLI and the on-demand
`veyl-monitor` terminal client. Dashboard assets are embedded in the
daemon. Linux jobs and Git inspection need unprivileged user namespaces
and Bubblewrap. The Git tool also needs `/usr/bin/git`. Neither systemd
nor Tailscale is required for a foreground server.

## Session activity and optional retained audit history

By default, or with `"audit_retain_history": false`, ordinary MCP activity
is kept in bounded memory for the protocol session, not appended to the
historical ledger. Session records expire with the idle MCP session
(30 minutes) or on service exit. This does not identify a ChatGPT chat or
delete durable job receipts, job output, TimeShift checkpoints, grants,
essential security transitions, or diagnostic service logs.

The security ledger remains mandatory. Signed current job receipts support
detached execution and recovery; an unresolved staged file has a bounded,
checksummed proof in the atomic audit checkpoint. A successful operation
retires its staging proof rather than accumulating an activity history.
Uncertain operations may retain recovery proofs. The checkpoint is version 3
while these proofs exist and returns to version 2 when all are resolved.
The legacy chain and external anchors continue to verify historical records;
the compact proof checksum is not a separate externally anchored history.

A local operator can opt into complete durable activity history by setting
`"audit_retain_history": true` in the private credential configuration
while stopped, after verifying and exporting the existing audit head.
This option preserves OAuth bindings. Switching the setting does not
delete existing historical records or abandon pending recovery proofs.
Do not downgrade to a reader that does not support a pending version 3
checkpoint. Resolve all pending stages before downgrading, verify the
chain and check the older reader's capacity and format requirements.

Retained-history mode removes the fixed total byte quota for appends.
Segments default to 64 MiB (an explicit max_audit_file_bytes remains honored).
Writes fail closed below 2 GiB free space plus write headroom or fewer than
16 available inodes on a filesystem with a fixed inode count. The 4096-segment
limit remains. Session-only mode retains the configured capacity limit for
the durable security ledger, not ordinary session activity. Neither mode
automatically deletes historical records. Keep independent audit anchors.

## Bounded MCP session capacity and worker backpressure (1.4.4)

- **Expanded session table (`4096` slots)**: Raises active concurrent MCP
  sessions from `128` to `4096` with a single shared background expiry timer
  (`schedule_session_expiry`) preserving the 30-minute idle timeout without
  per-session task or timer growth.
- **Lazy expiration sweep**: Reclaims expired sessions on ingress capacity
  pressure and via the single earliest-deadline timer, failing closed with
  `503 Session capacity reached` if all `4096` active sessions remain live.
- **Bounded tool worker queue**: Retaining `64` execution workers, queued tool
  and `tools/list` dispatches wait up to `1s` on `WORKER_QUEUE_TIMEOUT` before
  failing closed with `503 Tool workers busy`, and re-verify session ownership,
  existence, and liveness after acquiring a worker slot.
- **Secret-free unavailability diagnostics**: HTTP `503` responses emit fixed
  `MCP_UNAVAILABLE reason=...` labels (`session_capacity`,
  `tool_worker_capacity`, `policy_admission`, `audit_admission`,
  `oauth_policy_admission`, `oauth_state_lock`, `oauth_clock_or_storage`, and
  session allocation/worker failure labels) without tokens, session IDs, or
  request bodies.

## Multi-client OAuth & Funnel compatibility hardening (1.4.3)

- **Cross-family reconnect recovery**: `POST /mcp` `initialize` carrying an
  expired, unknown, or sibling-family `Mcp-Session-Id` leaves unrelated sessions
  untouched and establishes a fresh session for the authenticated family instead
  of failing with `403`, while non-`initialize` cross-family calls continue to
  fail closed with `403`.
- **Unified Funnel browser Origin & CORS preflight**: Public Funnel routes validate
  `Origin` against `https://chatgpt.com`, `https://chat.openai.com`, and the
  configured Funnel origin (preserving `403` for untrusted origins and all
  admin-listener `Origin` headers), and serve `OPTIONS /mcp` CORS preflights
  with `204` and standard MCP exposed headers.
- **Protocol & OAuth client tolerance**: `MCP-Protocol-Version` accepts prior
  published MCP revisions (`2025-11-25`, `2025-06-18`, `2025-03-26`,
  `2024-11-05`) while still rejecting malformed/duplicate headers (`400`);
  `grant_type=refresh_token` defaults omitted `resource` to the gateway's
  single canonical resource while rejecting mismatched `resource` (`400`).
- **Authenticated concurrency, upstream budgets & browser reload stability**:
  Public OAuth semaphore permits match `64`, authenticated `/mcp` requests use an
  isolated `600/10s` capacity budget separate from the `60/10s` unauthenticated
  public budget, enabled upstream `tools/list` and tool calls receive bounded
  dispatch headroom beyond 5s, the `/oauth/authorize` waiting view replaces the
  browser URL to `?wait=<proof>` so hard reloads preserve pending approvals, and
  non-secret HTTP/OAuth error statuses emit bounded diagnostics.

## Persistent OAuth connectivity & suspend recovery (1.4.2)

- **Refresh idempotency before delivery**: Unredeemed refresh rotations cache
  their newly issued `(access_token, refresh_token)` pair in memory for 15s
  (cleared immediately when the new `access_token` is used, rotated, revoked,
  or mode-switched), preventing dropped Funnel responses or parallel client
  refreshes from revoking active persistent grant families while keeping
  post-redemption replay protection intact.
- **Worker-dispatch family check**: Requests already admitted at HTTP ingress
  via an active `access_token` verify active grant-family liveness, mode, and
  access expiry inside the dispatch worker so concurrent refresh rotations
  cannot race in-flight tool executions into spurious `401` responses.
- **Suspend clock reconciliation**: Durable OAuth state reconciles Linux host
  suspend intervals where `CLOCK_BOOTTIME` advances alongside wall time while
  `CLOCK_MONOTONIC` is paused, advancing in-memory monotonic deadlines so
  expired access tokens expire cleanly while persistent refresh families and
  OAuth storage survive sleep/resume without entering `clock_discontinuity`.
  Unbacked wall-clock jumps and rollbacks still fail closed.
- **Reconnect, forwarding & lock tolerance**: `POST /mcp` `initialize` cleanly
  replaces an expired or same-owner `Mcp-Session-Id` (preserving `403` for
  foreign sessions), `DELETE /mcp` returns `204`, `application/json; charset=utf-8`
  is accepted, Funnel `X-Forwarded-For` validates single and comma-separated
  IPv4/IPv6 hops (clients with unreachable host IPv6 fall back to IPv4 Funnel
  relays cleanly), policy lock admission tolerates transient CLI locks (250ms),
  and connection/worker concurrency limits are raised to 64.

## Local platform diagnostics

On the supported Linux x86-64 target, run:

```sh
veyl platform --runtime
veyl platform --desktop
```

The first command checks descriptor resolution, genuine procfs, pidfd,
Bubblewrap admission and the user systemd manager. An unavailable manager
is not evidence that an installed unit is inactive. These are prerequisite
observations, not client authorization.

The second command reports coarse Sway and session-bus endpoint availability
and whether manual dashboard pairing is suggested. It verifies the canonical
private runtime directory and socket peer identity. It does not query
compositor state, launch a browser, grant desktop permissions or establish
D-Bus protocol readiness. In a headless or unrecognized session use the
existing local dashboard pairing and human-request operator commands.
This diagnostic is not exposed through MCP. Real screenshot, clipboard
and input control are not provided by this diagnostic.

Other Linux architectures retain only the inert platform bootstrap;
native acceptance on alternate architectures is still required.

## Install and run

Check the archive against its accompanying SHA-256 file, extract it into
a private directory and run `sha256sum -c SHA256SUMS` in the extracted
directory. Copy both executable files to a stable user-owned binary
directory if you plan to install the optional user unit.

Copy `clients.example.json` to your chosen private state directory. Create
the workspace, audit, job and skills directories before startup. Keep the
state root mode 0700 and the policy file mode 0600. Replace the illustrative
paths, provision a distinct random bearer for each client and set its
SHA-256 verifier and expiration. The example credential is unusable and
expired. Keep public tool grants minimal. The [mode guide](BROAD-YOLO.md)
covers dedicated state layout, limits, and the explicit opt-in for Broad
YOLO and FULL.

```sh
mcp-gateway service validate --config "$config"
mcp-gateway http --listen 127.0.0.1:7331 --config "$config"
mcp-gateway dashboard pair --config "$config"
```

Use the separately printed admin listener and its pairing form.
For MCP setup see [Codex and Gemini](CLIENTS.md). For private network
access see [Tailscale Serve](TAILSCALE.md).

## Optional user service

For unified deployments under `~/.local/state/veyl/`, install and control the
opt-in `veyl.service` user unit (`ExecStart="<abs-veyl>" serve`, `Restart=on-failure`,
inactive and disabled until explicitly started):

```sh
veyl service install               # writes ~/.config/systemd/user/veyl.service (remains disabled)
veyl service enable --now          # explicitly enables and starts veyl.service
veyl service status                # inspect veyl.service runtime state
veyl down                          # stops active veyl.service cleanly
veyl service uninstall             # verifies exact unit ownership and removes unit (data preserved)
```

If you want `veyl.service` to remain active after logout, run `loginctl enable-linger`
explicitly as your own operator action; Veyl never modifies linger state automatically.
If legacy `mcp-gateway.service` is active, stop and disable it before starting `veyl.service`.

Legacy `--config PATH` service management remains supported for isolated config paths:
Use the installed executable and repeat the same configuration path and
MCP listener on all legacy lifecycle commands. Previewing the unit or validating
the configuration leaves the service off. You can run
`systemd-analyze verify` on a saved copy of the rendered unit.

```sh
mcp-gateway service install --dry-run --config "$config"
mcp-gateway service install --confirm --config "$config"
mcp-gateway service start --confirm --config "$config"
mcp-gateway service status
mcp-gateway service diagnostics
```

Installing writes a private unit file. Starting and enabling at login are
separate operations. Use `service enable --confirm` only if you want login
activation, and `service disable --confirm` to remove it. Other lifecycle
actions are `restart` and `stop`. These commands verify the loaded unit's
path and reject shadowing units and drop-ins. The service stays under the
user manager and starts with memory, task and restart limits. The gateway
reconciles durable job receipts after restart, and the stop policy leaves
tracked detached runners in place for that recovery.

## Terminal monitor

```sh
mcp-gateway dashboard pair --config "$config" |
  veyl-monitor --listen 127.0.0.1:7332 --client dev
```

Press Enter after keyboard commands. Use 1–7 to change views, `p CLIENT`
to select a client's jobs, `l JOB` for logs, `x JOB` for confirmed
cancellation, `r` for refresh, and `q` to sign out. For scripted output,
provide `--view` and the matching identifiers. The monitor uses a
one-time pairing code through stdin and authenticates to the admin
listener. It does not open the gateway's policy, job or audit files.
Refresh is on demand and the monitor has no background process.

## Upgrade and rollback

Save the two binaries, the private configuration and audit and job data.
Check audit integrity before changing state. Stop issuing new work and
wait for detached jobs if you need to preserve a quiet snapshot. To remove
activation, roll back owned Serve routes first, stop and disable the
unit, then uninstall it with the same binary and configuration arguments.
Uninstall preserves data. Restart with the matching configuration and
binary, and pair clients again as necessary.

Older builds reject new configuration keys. Remove unsupported
`tailscale_serve` settings and new inspection grants before rolling back
to the Gate 3e checkpoint. Restore only state appropriate to that
checkpoint and review any revocations since the backup. The Gate 3d
execution-only archive is a separate, earlier rollback baseline.
