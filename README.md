# Veyl

**Your machine. Your tools. Your rules.**

Veyl 1.0 is a lightweight, local-first MCP gateway and agent control plane for Linux. Connect ChatGPT, Codex and compatible MCP clients to your development environment through one Rust executable. Keep workspace access, persistent permissions, supervised jobs, recoverable edits and monitoring under your own control.

[Download Veyl](https://github.com/kmanisk/veyl/releases/latest) · [Install from crates.io](https://crates.io/crates/veyl) · [Documentation](https://github.com/kmanisk/veyl/tree/main/docs)

## What you can do with Veyl

- **Connect AI clients.** Use compatible MCP clients over local HTTP or a configured HTTPS endpoint, with OAuth onboarding and local approval.
- **Work on real projects.** Give clients scoped access to files, search, Git, patching, skills and command execution.
- **Run long-lived work.** Supervise durable jobs, interactive terminal sessions and development goals across MCP sessions.
- **Expand your toolkit.** Register upstream MCP servers, install reviewed marketplace providers and choose the capabilities each client can access.
- **Stay in control.** Inspect activity, job output, permissions and resource usage from a web dashboard or native terminal monitor.
- **Recover safely.** Use TimeShift snapshots and project checkpoints, inspect proposed restoration, archive older snapshots, and use guarded recovery and transactional application updates.
- **Coordinate durable work.** Resume goals, dispatch approved workers and scheduled work, and use explicitly authorized provider adapters.

Veyl runs on your machine. No hosted relay is required for local operation, and the dashboard and terminal monitor are built into the same executable.

## Get started

**Supported release platform:** Linux x86-64. Install Bubblewrap for sandboxed execution and local stdio providers, and Git for Git operations. A Rust toolchain is only necessary when building from source or installing through Cargo.

### Install

These commands are for a fresh installation. To upgrade an existing installation, use the transactional updater described below.

**Cargo**

```sh
cargo install veyl --locked
```

Ensure Cargo's binary directory is on your PATH.

**Prebuilt executable**

Download `veyl` and `SHA256SUMS` from the [latest GitHub release](https://github.com/kmanisk/veyl/releases/latest). In the download directory:

```sh
sha256sum -c SHA256SUMS
install -Dm755 veyl "$HOME/.local/bin/veyl"
```

Ensure `~/.local/bin` is on your PATH.

### Start locally

Open a terminal in the workspace you want to share:

```sh
cd ~/your-project
veyl up --local
```

Veyl prints its MCP connection information. Use the connection settings of a compatible local client. Review the [client setup guide](https://github.com/kmanisk/veyl/blob/main/docs/CLIENTS.md) for authentication and configuration.

In another terminal:

```sh
veyl ui       # Browser dashboard
veyl tui      # Terminal monitor
veyl status   # Gateway and client status
```

### Connect a remote AI client

For remote clients such as ChatGPT, configure an HTTPS endpoint. With a compatible Tailscale installation and Funnel enabled:

```sh
veyl tailnet login --hostname veyl
veyl up --managed-tailnet --public-port 443
```

Add the printed MCP URL to your client's custom MCP connection settings. When the authorization page displays a code, run `veyl connect` locally and enter it. Review the requested access before approving.

See the [ChatGPT setup guide](https://github.com/kmanisk/veyl/blob/main/docs/CHATGPT.md) for prerequisites and issuer configuration, and the [Tailscale guide](https://github.com/kmanisk/veyl/blob/main/docs/TAILSCALE.md) for private access. Remote availability depends on your client, network and HTTPS configuration.

## Change the default workspace

Choose an existing absolute directory in the local dashboard or terminal:

```sh
veyl workspace show
veyl workspace set /absolute/path/to/projects
# After reviewing the staged change and finishing active work:
systemctl --user restart veyl.service
```

For foreground operation, stop and start Veyl instead. Use `veyl workspace cancel` before restarting to discard the request. Applying the change invalidates old OAuth credentials; reauthorize the existing client. Earlier TimeShift snapshots remain private to their original grant family and are not transferred. Preview and save needed snapshots before changing the workspace.

With the TimeShift grant, call `rewind` with `{"action":"inventory"}` to list active snapshots in the approved workspace, or include a descendant directory to filter them.

## Built for everyday development

| Capability | What it provides |
| --- | --- |
| Workspace tools | Scoped file operations, search, Git inspection and editing |
| Commands and jobs | Supervised execution, persistent job records, output and cancellation |
| Interactive sessions | Pipe and PTY sessions with explicit access and lifecycle controls |
| Development goals | Roadmaps, checkpoints, evidence and resumable work |
| Project history | Signed checkpoints, restoration preview and guarded undo |
| MCP providers | Upstream stdio and HTTP servers, OAuth, reviewed marketplace installation |
| Skills | Discover and load locally configured agent guidance |
| Monitoring | Live dashboard and keyboard-friendly terminal interface |

Durable work and state are separate from an individual MCP conversation. ChatGPT or another approved client can reason, run tools and resume the same goal without a separate inference API key. Veyl stores checkpoints and execution evidence; the client supplies model turns. Optional local adapters require separate authorization.

## Permission model

Veyl separates client authentication from workspace access, execution mode, individual tool grants and upstream server permissions.

| Mode | Execution |
| --- | --- |
| Standard | Explicit workspace and tool grants, with sandboxed execution |
| YOLO | Native host-user execution, with locally attended privileged host jobs on supported Linux hosts |

Start with Standard and grant only what a client needs. YOLO is intended for trusted clients because native execution can reach resources accessible to your user account. A privileged host job requires a system-owned approval helper and approval of the exact command in a local terminal. Modes persist until changed locally. Credentials follow their own expiration and revocation rules.

```sh
veyl clients           # Review connections
veyl standard          # Set Standard mode
veyl yolo              # Explicitly confirm native access
veyl disconnect ID     # Revoke a connection
```

On a host where the approval helper has been installed, an authenticated YOLO client can call `exec_command` or `task_run` with `{"privileged":true,"argv":["/usr/bin/id","-u"]}`. Review the returned job with `veyl host-job show JOB_ID`, then use `veyl host-job approve JOB_ID` to authenticate with sudo and confirm the command. Job status, logs and cancellation use the same interfaces as ordinary commands. See the [host-job operator guide](docs/development/YOLO_HOST_AUTHORITY.md).

Keep the administrative interface private. See [permissions and recovery](https://github.com/kmanisk/veyl/blob/main/docs/BROAD-YOLO.md) for scope, isolation boundaries and migration rules.

## Operate Veyl

| Command | Action |
| --- | --- |
| `veyl up` | Start the gateway |
| `veyl down` | Stop the gateway |
| `veyl status` | Inspect gateway, service and client state |
| `veyl ui` | Open the dashboard |
| `veyl tui` | Open the terminal monitor |
| `veyl connect` | Approve a client connection |
| `veyl clients` | Manage registered clients |
| `veyl workspace show/set/cancel` | Inspect or stage the default workspace |
| `veyl goal list` | Inspect durable goals |
| `veyl marketplace` | Manage reviewed provider packages |
| `veyl update` | Update the installed release |

Veyl can run in the foreground or as an optional systemd user service. To enable persistent operation, stop any foreground instance first:

```sh
veyl service install
veyl service enable --now
```

For updates, finish active work first. Veyl's updater verifies release payloads, preserves policy and configuration, and retains a rollback bundle. Use a compatible reader when recovering persistent state. For a verified local bundle, run its `veyl update --from-dir /absolute/path/to/bundle`.

## Documentation

| Guide | Covers |
| --- | --- |
| [Linux](https://github.com/kmanisk/veyl/blob/main/docs/LINUX.md) | Installation, runtime prerequisites and service operation |
| [Clients](https://github.com/kmanisk/veyl/blob/main/docs/CLIENTS.md) | Local connections and OAuth |
| [ChatGPT](https://github.com/kmanisk/veyl/blob/main/docs/CHATGPT.md) | Remote onboarding |
| [Permissions](https://github.com/kmanisk/veyl/blob/main/docs/BROAD-YOLO.md) | Execution modes, scope and recovery |
| [Dashboard](https://github.com/kmanisk/veyl/blob/main/docs/DASHBOARD.md) | Monitoring and administration |
| [Goals](https://github.com/kmanisk/veyl/blob/main/docs/GOALS.md) | Durable development workflows |
| [Upstream MCP](https://github.com/kmanisk/veyl/blob/main/docs/UPSTREAM-MCP.md) | Providers, installation and grants |
| [Skills](https://github.com/kmanisk/veyl/blob/main/docs/SKILLS.md) | Agent guidance |

Linux x86-64 is the supported release profile. Veyl 1.0 has passed release and test-hook suites, workspace/OAuth recovery, and real ChatGPT connection acceptance. Strict latency repeatability remains inconclusive; measured pooled bounds passed and the operator accepted the residual uncertainty. See [releases](https://github.com/kmanisk/veyl/releases) for shipped changes and [issues](https://github.com/kmanisk/veyl/issues) for feedback and bug reports.

## License

[MIT](https://github.com/kmanisk/veyl/blob/main/LICENSE).
