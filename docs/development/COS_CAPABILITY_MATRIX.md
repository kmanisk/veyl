# CoS capabilities → Veyl / ChatGPT Web roadmap

## Linux 1.0.0 scope decision — 2026-12-04

Remote browser control and Wayland ScreenCast/RemoteDesktop portal control
are deliberately deferred indefinitely by the operator. Optional local
observation and explicitly confirmed capture remain; neither is equivalent
to remote desktop automation. No browser-control or Wayland-specific
runtime dependency is required by the new capabilities.
Recurring scheduling, scoped host-resident project access through MCP,
provider-bound image retrieval and config-free private provider homes have
independent acceptance evidence. An external-host project backend remains
unimplemented; do not count it as full CoS or BridgeDev parity.
The corrected integration matrix passed 97/97 suites. Exact release build reconciliation and local promotion/live connector acceptance remain separate gates.

Source pin 7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec, CoS 2.1.57. MIT (Copyright 2026 Chat On Steroids contributors). Veyl base 14e9faafc92ee9a4c7b9353d7ec9e717a02d4bbb. This is a targeted source-based inventory and integration proposal, not runtime parity certification. See COS_PORT_PLAN.md and COS_CONTINUATION_CONTRACT.md for sequencing and gates.

Primary goal: the ordinary, authorized ChatGPT Web MCP connection can observe and perform the user's approved local work, resume context, coordinate independent workers and verify evidence. Veyl remains the policy and execution authority; it does not impersonate the browser's user or service. Keep core Rust headless, no required Electron runtime, no persistent extra service by default.

| Capability in CoS (source anchor) | Veyl existing substrate / proposed gap | Stage |
|---|---|---|
| read, find, apply_patch, exec_command, write_stdin (mcp/tools-core.ts) | Existing file, search, patch, jobs, process and session tools; compare detailed schemas, truncation, error and cancellation semantics; avoid duplicate aliases by default | regression parity |
| view_image, save_image (mcp/tools-core.ts) | Candidate `cos-incomplete-parity`: explicit static Standard and fresh opt-in unified Standard OAuth `view_image` return bounded first-frame PNG; descriptor-pinned streamed input, one-shot offline Bubblewrap confinement, audit and redacted trace tested. Original generated-image export, existing issuer scope migration, authenticated external verification and broader parity remain open. | [I/O checkpoint](COS_IMAGE_IO.md) |
| Checkpoints (checkpoints/store.ts), turn edits/session diffs | Candidate `cos-project-checkpoints`: explicit scoped text capture/preview/restore, descriptor-pinned deletion quarantine and recovery, signed explicit empty-directory pruning. Optimized regression passes. Automatic whole-project/turn capture, binary restore, safe finalization retention and broader parity remain open. | [checkpoint hardening](COS_PROJECT_CHECKPOINTS.md) |
| update_plan, session_finish, usage, goals (mcp/plan-tool.ts, tools-core.ts, goal.ts) | Existing goal tools and dashboard; evidence-gated finish, bounded usage accounting per known source, not invented token counts; explicit provider-neutral session end | M1–M4 |
| Compact & Resume (session/handoff.ts, continuation.ts) | Goal snapshot/export/import, durable continuation intent and generation; no provider rebind until supported adapter | M1–M3 |
| agents, worker brief, control-workers, admission (mcp/tools-core.ts, agents.ts, agent-admission.ts, control-workers.ts) | Existing durable jobs/worktrees; bounded coordinator, owner/subset grants, durable mailboxes and receipts | M5 |
| Task dedup/cancel and scheduled runs (task-request.ts, scheduled-runs.ts) | Existing request keys/job receipts; durable schedule definition and explicit opt-in on-demand user timer integration, missed-run and duplicate policy | after M4/M5 |
| ask_user_to_run / user_request_status (mcp/user-request-tools.ts) | Trusted local operator approval/sign-off; explicit request ID, status, expiry and bounded response; never auto-approve | M4/M5 |
| head/tail output buffer and Code Mode (codex/head-tail-buffer.ts, mcp/code-mode-runtime.ts) | Existing output caps and cursors; additive head/tail presentation; optional bounded native dispatcher | M6/M7 |
| Browser tabs, snapshot, screenshot, navigate, action, evaluate, console, network (mcp/tools-browser.ts, browser-control.ts, cos-browser/*) | No browser capability claimed in current Veyl. Separate explicitly approved adapter, use a supported browser connection/companion extension. Start with read-only tab-scoped observation. Distinct tab/document/page refs; navigation invalidates refs. Input requires live scoped grant. Return bounded diagnostic data, redact secrets; no cookie/token capture, arbitrary private provider API access or automatic approval actions. Arbitrary JS evaluation is a separate high-risk opt-in, not a default tool. | B1 read, B2 actions, B3 diagnostics |
| Native Linux observe / act (mcp/tools-desktop-linux.ts, computer/linux-screenshot*.ts, computer/linux-agent-desktop.ts) | Existing system_inspect desktop/Sway metadata is not full control. Wayland portal consent for screen capture; scoped AT-SPI or authorized compositor/portal input on selected window. Separate read/control grants and per-observation refs; never silently switch to X11-only tools or privileged input injection. No capture/input for unattributed calls without explicit separate permission. | D1 observe, D2 action |
| Plugin/upstream tools, skills (mcp/tools-plugins.ts, plugins/*, skills.ts) | Existing Veyl reviewed external MCP/skills manager. Compare catalog, explicit grants, bounded call dispatch, cancellation and lifecycle; do not automatically install packages or copy provider OAuth secrets. | scoped parity |
| Project grouping, remote project FS (projects.ts, remote/*) | Existing approved workspace identities and Tailscale. Optional explicit remote backend, no implicit SSH credential discovery or host grants. | scoped parity |
| Control API, UI, dashboards, session history (control-api.ts, session/store.ts, control-stream.ts) | Existing local paired dashboard/TUI, activity/audit and jobs. Add goal/worker/schedule views and user-visible action receipts. Keep operational UI separate from gateway's public MCP listener. | alongside milestones |

Browser observation is not provider-session authority. Web client tools are granted by local policy. Browser/desktop control is sensitive: use per-client and per-target scopes, explicit consent, short-lived observation references, bounded outputs and audit. Reject stale refs, foreign tabs, revoked grants and self-modification of policy. No automatic login, CAPTCHA or approval bypass; user performs sensitive consent steps. Existing provider UX, browser sign-in transfer, cosmetic features, and notification integrations require a separate benefit/security review rather than wholesale port. No reliance on unsupported internal ChatGPT endpoints or hidden browser state. No claim of exact Electron UI parity. Keep deployment gated until approved M8 candidate.

## Current integrated candidate overlay (2026-12-04)

This supersedes the implementation-status column where historical rows differ.
The published 0.9.6 gateway is unchanged. Targeted tests are not final
independent acceptance, and local commands are not remote MCP parity.

| Capability | Current evidence | Remaining gate |
|---|---|---|
| Checkpoints/rewind | Integrated 61 release and 13 hooks targeted passes; undo reader downgrade defect fixed | Full independent merged qualification |
| Image I/O | Signed digest-bound static PNG export, expanded color types/sample depths; 27/27 image/provider passes | Provider-bound generated asset delivery, other formats, observation references |
| Browser | Explicit local loopback CDP tab discovery; real private Brave, 3/3 | Authenticated companion, document refs, snapshot/screenshot, scoped actions and diagnostics |
| Native Linux desktop | Authenticated Sway outputs/workspaces, native windows and explicit output screenshot via trusted grim on the authenticated Wayland connection; real private Sway, targeted PASS | Portal consent, remote per-client read/control grants, observation refs and input |
| Scheduled runs | One-shot durable claim, due/tick-next, reader fence; 30 executed passes; timer unit syntax verified | Recurring creation/retention, actual timer runtime and UI |
| Continuation/providers | Existing durable adapter, context and signed job regressions pass | Authenticated real Codex/ChatGPT turns, externally authorized provider binding |
| Remote project | Existing Tailscale/workspace authorization is not arbitrary remote-project backend parity | Explicit remote identity/backend and end-to-end tests |

See [independent review](PHASE6C3E_INDEPENDENT_REVIEW.md),
[PNG formats](PHASE6D1B_PNG_FORMATS.md),
[schedule dispatch](PHASE6E2_SCHEDULE_DISPATCH.md).
No aggregate 100% parity claim, credential enrollment, or deployment.

Phase 6C.3e update (2026-12-04): guarded missing-subtree reconstruction, undo, explicit crash recovery, and quarantine clear finalization are implemented and AGY-qualified in the Phase 6C candidate (`PHASE6_ORCHESTRATION.md`). Next Phase 6D scope reviews remaining image viewing/export parity gaps, designs and implements bounded Browser B1-B3 behind an explicit adapter, and scopes Linux/Wayland Desktop D1-D2 behind portal/compositor user consent and separate grants.
