# YOLO host jobs

The candidate is based on published Veyl 1.0.0, commit
`857129b66902ce46dfe688dc768eebb0a1d28be3`. The first host-job candidate
was deployed locally and served as the baseline for the live follow-up.
BridgeDev remains the recovery backend.

## Live integration follow-up

The earlier `212c35733b638da8559b5b469e1bfb8602361ed2053a958e6c5bfc03416dcbd6`
gateway sees the installed helper as UID and GID 65534 under the service's
single-UID map. From the host it is root-owned and mode 0755. The earlier
diagnostic reused the root ownership check and incorrectly reported that the
helper was absent.

`system_info` now reports whether it can see the executable separately
from the result of its ownership inspection. In the restricted service the
trust state is `requires_host_check`. The host CLI can confirm the expected
system-owned path with `veyl host-job status`. The dashboard and TUI use
the same status labels. The local approval helper and host worker still
perform their own strict ownership and namespace checks before elevation.

An authenticated ChatGPT connector call to each old command tool reached
Veyl's privileged validator. Both installed wire schemas nevertheless used
nested constraints. The corrected YOLO schemas publish `privileged` as an
ordinary optional named boolean, at the top level. Veyl still rejects
unsupported combinations on the server. Standard cannot request host jobs.
An existing connector may need a catalog refresh after the approved update,
while retaining its existing OAuth registration.

## Execution boundary

The production service was observed with `NoNewPrivileges=yes` and
`ProtectSystem=full`. A native job reported UID map `1000 1000 1`,
`NoNewPrivs=1` and an empty effective capability set. The worker separately
sets `NoNewPrivileges`. Both controls remain in place.

Authenticated, authorized YOLO clients can request a host job with
`privileged: true` in `exec_command` or `task_run`. The gateway records
an inert, owner-bound receipt before returning. Standard rejects the field.
A client cannot approve jobs through MCP, the dashboard or the TUI. The
existing tool grants, policy, OAuth family and job ownership still apply.

The local operator runs the CLI from a trusted terminal. Sudo applies local
OS policy and the system-owned helper presents the exact argument vector
and resource limits for typed approval. The gateway account can create
requests and cancel jobs. The system-owned helper obtains its authority
from the operator and the OS. It never reads user-owned policy, job files,
logs or the workspace as root. Use an existing sudo policy that requires
operator authentication for this command. The CLI ignores cached sudo
credentials for each approval. Provision no new sudoers entries.

The helper launches a one-shot unit through the system manager on Linux
with cgroup v2 and systemd 254 or later. The
worker verifies the host user and mount namespaces, cgroup membership
and resource ceilings before running a command. It watches a local Unix
socket with kernel-verified peer identities. Cancellation, loss of the
supervisor, authorization revocation and audit failures close the control
channel. The worker also enforces the approved timeout.
Systemd manages the whole cgroup, including descendants that detach into
their own process group. Its own runtime deadline backs up supervision.

## Operator workflow

1. Request a job through the existing MCP connection. For a harmless
   identity check, use `{"privileged":true,"argv":["/usr/bin/id","-u"]}`.
   The response includes the job ID, expiry and the terminal command.
2. Run `veyl host-job show JOB_ID` to inspect the request. Run
   `veyl host-job approve JOB_ID` from the local operator account without
   redirecting the terminal streams. Supply
   `--config /absolute/path/clients.json` for a non-default installation.
3. Authenticate through sudo, then review the displayed argv and limits.
   Type the exact approval phrase shown, or press Enter to decline.
4. Follow the result with `job_status`, `job_logs`, or `job_cancel`.
   Local operators can also run `veyl host-job cancel JOB_ID`.
5. If the approving supervisor was interrupted and the receipt is uncertain,
   use `veyl host-job reconcile JOB_ID` from the host. That checks the
   system manager before recording a lost outcome. It never replays the job.

Requests expire after ten minutes. Privileged commands require explicit
argv and a system-owned executable under `/usr`. Their working directory
is `/`. Pass absolute paths when a command operates on a file or directory.
Commands have bounded output, CPU, memory, process count, and wall time.
The maximum runtime is one hour or the client policy limit if lower.
The privilege path is noninteractive after approval. Use noninteractive
forms of package commands and service operations. Avoid passing secrets in
argv or printing them to job logs.

A privileged command can have durable effects outside its own unit.
Stopping the job cannot undo a package transaction, reverse a mount, or
stop a separate VM or system service that the command deliberately started.
Use the relevant subsystem's rollback procedure. Keep using the regular
user session for operations requiring a graphical login or desktop IPC.

## Installation and rollback

A local updater bundle contains the executable and its SHA256SUMS. The
unprivileged update and the optional helper are separate. Wait for the
owner's exact-candidate approval before either installation step. Keep
BridgeDev and the current binary available.

- Transactional gateway update: use the approved candidate's
  `veyl update --from-dir /absolute/path/to/bundle`. Preserve the printed
  backup and fix any active-job blocker before retrying. Verify the running
  process hash, existing OAuth and the audit ledger.
- Helper provisioning: from a trusted root terminal, stage the same approved
  executable at `/usr/local/libexec/.veyl-host-approval.new`. Use
  `root:root`, mode `0755`, and root-owned parent directories without group
  or other write access. Verify the staged file against the approved SHA-256
  from the qualification receipt. Rename it to
  `/usr/local/libexec/veyl-host-approval` only after the hash matches.
  Preserve any previously approved helper before replacing it.
- Rollback: stop or cancel live host jobs and reconcile any uncertain ones.
  Disable the helper by moving it to a root-owned backup name. Use the
  verified prior local update bundle and the transactional updater. For
  an interrupted binary transaction use `veyl update --recover` and retain
  the backup path. Existing job records, policy and audit state must be
  preserved. BridgeDev remains the recovery backend.

## Qualification and local update

- Corrected Linux x86-64 Veyl 1.0.0 executable SHA-256
  `80f03268e6118a56341aba713ef3b0763b5fbf79b98516b30f5b4c236fa9dea3`.
  Build-input manifest SHA-256
  `0187871ed67c4d0cae8ec7d8dcd239f53afdbce58c66b981d93836d494150a74`.
- Guarded release build, release Clippy and test-hooks Clippy passed.
  The native release binary test suite passed 136/136. The restricted build
  namespace and an overlong Unix socket fixture path produced separate
  retained environmental failures before the normal host run.
- Authenticated OAuth discovery passed 2/2, locked V7 passed 8/8,
  product integration passed 10/10, CoS commands passed 10 with one
  test-hooks skip, and the existing OAuth regression passed three with
  one test-hooks skip. The previously accepted M8 hooks evidence is for
  the earlier host-job artifact.
- The exact binary passed 7/7 in the disposable Debian guest. The actual
  workstation service namespace was reproduced in a disposable user
  unit with the same UID map, `ProtectSystem=full` and `NoNewPrivileges=yes`.
  Authenticated MCP, local CLI, dashboard API and terminal monitor all
  reported the visible helper and deferred the ownership check.
- Thirty paired starts measured idle RSS 12,502 → 13,118 KiB and idle PSS
  10,419 → 11,029 KiB. The paired RSS median rose 536 KiB, with a 95%
  interval of 426–700 KiB. Both recorded zero idle CPU ticks. The 4 KiB
  read ratio was 1.0032 with a 90% interval of 0.9703–1.0371. Ordinary
  native command medians were 205.79 → 205.20 ms, with p95 212.00 →
  211.66 ms, over 144 verified calls per binary.
- The isolated updater passed active-job and override refusal, same-version
  upgrade and automatic rollback. The operator approved the exact update.
  Production Veyl restarted successfully as PID 15265. Policy, workspace
  and BridgeDev PID 1011 were preserved. Gateway rollback is at
  `~/.veyl-update-backups/944d8043aeeffaaec8bdbd702564c4ee`.
- The existing live ChatGPT OAuth connection reports the corrected
  visibility and trust fields. It started and canceled an inert
  `task_run` request, and the CLI verified the signed terminal receipt.
- The locally authenticated helper synchronization completed with exit 0
  and a signed receipt. Both installed user executable locations, their
  aliases, the running process and the root-owned 0755 helper match the
  approved hash. The root helper rollback copy is
  `/usr/local/libexec/.veyl-host-approval.rollback-212c35733b63`.
- Through the existing live ChatGPT OAuth connection, the operator
  approved `/usr/bin/id -u` for job
  `3cc0c37fd4f73a6aca0321b59551e074`. The connector returned `0\n`,
  exit 0 and empty stderr. The CLI verified the signed terminal receipt
  and the audit verifier reported 34,318 valid records across three
  segments at that check. The operator has yet to check catalog discovery
  in a fresh ChatGPT conversation.

The guarded cache initially refused the missing host bind with exit 75.
The final artifact built with the approved NTFS cache mounted in a private
namespace. The operator subsequently restored the host bind. The original
failure and all existing acceptance pins are retained. Build receipts and
the [loaded Rust skills](../../../live-integration/SKILLS.md) accompany
the candidate.
