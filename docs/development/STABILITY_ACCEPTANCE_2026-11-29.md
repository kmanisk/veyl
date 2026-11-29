# Veyl stability checkpoint — 2026-11-29

**PARTIAL.** The candidate is isolated. The live service has failed and
the shared HTTPS ingress remains a cold-boot safety blocker. See the
[prior boot-readiness checkpoint](BOOT_READINESS_2026-11-29.md) and the
[matched benchmark](STABILITY_BENCHMARK_2026-11-29.md).

## Host observations

The installed 0.9.1-beta unit returned exit 2 (`INVALIDARGUMENT`) at the
14:14 boot, retried three times, then hit `start-limit-hit`. Its first
attempt and tailscaled startup were in the same second. The available
journal contains systemd manager messages without Veyl's error text.
An isolated late Tailscale fixture reproduced an early-start failure.
The production failure's exact cause remains unconfirmed. While Veyl
was down, its persisted shared routes still targeted 127.0.0.1:7331.
The real ChatGPT Veyl connector returned `-32603 Internal error`. The
earlier mid-session error has no matching diagnostic record in the
available evidence.

The live audit verified 6,654 records. Goal
`0d86c5ceefb05f3acc8042fcc557c2cb` already records completion at
revision 8, three criteria with inline evidence, six linked jobs and
one checkpoint. All six linked receipt signatures verified. The
recorded evidence includes an intentional exit-7 test and a cancellation.
The separate outstanding job `4fc4f6cd63b96cdb98d50ac1a9a4be29` has a
valid signed receipt, exit 0 and a run duration of 30,153 ms. Both
streams were empty. Existing records were inspected read-only.

## Changes

- System-managed startup bounds its wait for transient Tailscale LocalAPI
  and backend readiness. A permanent Funnel denial fails directly.
- Shared startup retires owned stale routes before binding the local
  listener. A surviving guardian holds the port through a gateway crash
  and retries LocalAPI with bounded backoff until the routes stop
  forwarding. A conflict targeting a different backend releases the
  unused listener. Other handlers are preserved.
- Native argv execution searches the runner's fixed user PATH. The old
  ELF reported `Job not found` for a fixture in `~/.local/bin`. The
  candidate executes the fixture and returns a durable receipt. A
  request ID replays equivalent argv, rejects differing inputs and
  preserves job ownership. The earlier production call's exact argv is
  unavailable.
- Native file tools honor the same protected-path rules as Git. Ordinary
  host paths remain available. The native shell retains Linux user
  permissions. The legacy OAuth suite now verifies actual PTY execution
  and isolation under the two-mode contract.
- Git uses a deadline-bounded pidfd wait where available. The changes add
  no dependency or permanent watcher.

## Acceptance boundaries

Process-level tests cover route pinning during a LocalAPI outage,
receipt-based recovery from a simulated boot and a foreign process
occupying the recorded port. After a host shutdown, Tailscale can
restore the persisted route before the user service can run. The
guardian cannot survive that interval. Foreground Serve cannot share
the existing background 443 listener. Modern Unix socket Serve
configuration requires a root actor. Resolving the pre-start interval
requires an operator-approved ingress design that preserves or
deliberately migrates the current issuer. BridgeDev remains available.
See [Tailscale Serve](https://tailscale.com/docs/features/tailscale-serve),
[Serve's implementation](https://github.com/tailscale/tailscale/blob/main/ipn/ipnlocal/serve.go)
and [Tailscale security bulletins](https://tailscale.com/security-bulletins).

Following operator approval, retire the owned stale route using
`veyl serve recover-shared-oauth` and confirm the root handler still
serves BridgeDev. Capture the service startup diagnostic, then verify
ChatGPT reconnect and refresh under the existing grant. Privileged host
controller parity remains separate. Veyl native YOLO uses ordinary
user permissions and has no BridgeDev-equivalent privileged controller.

## Artifacts

Base commit is `c1565b4815abca15009a709391e6288a743399de`. Source is the
dirty `candidate/boot-readiness-091` worktree. The optimized 0.9.1-beta
ELF is `../release-stability/veyl` relative to the source root. SHA-256 is
`b73b81d9fdb3bdbafdbbd07a386954b4d84ddeeafcc172bf99f9b70ec0754de6`.
The candidate receipt under `../release-stability` lists test counts,
exit codes and inventories. Raw logs are under `../stability-evidence`.
The pinned inputs, prior candidate executables and live installation
were preserved.
