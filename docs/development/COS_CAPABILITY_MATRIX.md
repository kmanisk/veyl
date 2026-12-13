## 2026-12-13 Veyl 1.5.0 qualification

INDEPENDENTLY REPRODUCED for 1.5.0 isolated Brave companion checks, native
registration, process sessions and supervisor crash recovery. Everyday signed-in
companion activation and separate-host SSH remain deferred. Disposable loopback
SSH coverage includes OAuth role revocation and remote jobs.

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
| view_image, save_image (mcp/tools-core.ts) | Candidate `cos-incomplete-parity`: explicit static Standard and fresh opt-in unified Standard OAuth `view_image` return bounded first-frame PNG; descriptor-pinned streamed input, one-shot offline Bubblewrap confinement, audit and redacted trace tested. Pass 3 adds original export to the isolated candidate. Existing issuer scope migration and external verification remain separate gates. | [I/O checkpoint](COS_IMAGE_IO.md) |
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

## CoS 2.1.59 parity gate — 2026-12-10

Reference: local read-only MIT CoS checkout, exact commit 7546c4337409f1f174e1ee95056b78eceb87b009, package 2.1.59. Reviewed README.md, docs/setup.md, docs/tool-surface.md and docs/recovery-inventory.md. This extends the previous 2.1.57 inventory; do not overwrite historical acceptance or equate advertised tool names with functional parity. Goal: equivalent capabilities using Veyl's Rust-owned policy/state/jobs and a minimal browser adapter, not an Electron clone. Current checkpoint Linux-first; platform-specific/cosmetic features remain tracked, not silently counted. The earlier operator deferral of general remote browser and Wayland control remains a safety gate; autonomous ChatGPT continuation is not general browser control.

| Reference capability | Current state / evidence | Required remaining acceptance |
|---|---|---|
| Core approved read/find/image/patch, command output and interactive stdin | Existing Rust Core and CoS-compatible schemas; prior dedicated suites | Compare limits, errors, cancellation and real provider-bound use |
| Code Mode, plans, usage, session finish, human step request/status | Existing provider_sessions, bounded command and human request tools; dedicated suites | Signed-in same-turn correction/finish queue, no invented provider quota, human completion/skip UX |
| Generated image export | Pass 3 adds original PNG, JPEG and WebP export through the enrolled browser companion and signed provider session. | External signed-in preview and independent locked acceptance. |
| Durable goals, Goal/Loop, checkpoints, compact/resume | Local Rust ledger, actual Brave standard/project HTTPS fixtures and crash suites on prior sealed candidates | Real signed-in provider turn, configurable handoff length/brief, provider-specific recovery and context estimates |
| Per-chat model/effort | Durable visible-selection pin and drift refusal | Enumerate supported provider choices and explicitly select/verify via visible UI; no automatic quota bypass |
| Multiple chats; pause/resume; chats working at once | New durable pause/resume and global configurable 1–8 active-enrollment bound; real browser pause and resume | CoS queues automatic messages behind actual generation slots (1–10 or Off), manual messages unaffected; Veyl currently caps enrollments, not provider generations, and does not queue admission |
| Worker families, reusable worker sessions, follow-ups | Static owner and distinct Standard worker inbox, explicit offer, next/dispatch/ack and signed receipts | OAuth-owned goals, authorized automatic launch, per-family limits, persistent reusable session and follow-up routing, safe idle-tab cleanup |
| Background chats and tab placement | Active visible source/new tab requirement | User-approved background tab/window/group behavior without focus steal, preserve drafts, verified provider behavior |
| Project folders, grouping, move and related folders | Approved workspace identities and canonical project route scope | Local project grouping/move/undo, metadata-only related folders; no scope broadening |
| Remote SSH projects | Existing scoped local MCP/Tailscale, not external remote backend | Explicit host/workspace backend, no credential discovery, actual remote test |
| Recovery status and stuck-chat actions | Native receipt/state, explicit stop, fail-closed uncertain delivery, bounded lock acquisition; no blind resend | Durable reason/timestamps/recovery attempt log, bounded safe reload/reopen, operator review for uncertain sends, no quota/safety bypass |
| Session history/outbox/control API/SSE | Goal history, local authenticated dashboard, audit, jobs and checkpoint records | Local session timeline across tabs, provenance and bounded transcript/tool history, resumable event stream, explicitly authorized action outbox |
| Phone notifications and remote commands | Not implemented in Veyl browser workflow | Opt-in redacted ntfy/Telegram notification, quiet hours, authenticated status/stop/pause/resume/deny, no approval from phone, explicit privacy settings |
| Setup, plugin refresh, extension updates | Native-host bundle, approved tools and upstream manager, local dashboard | End-to-end setup wizard, browser pairing/update and approved refresh with no new implicit grants |
| Skills/plugins/lifecycle | Existing Rust skills and upstream MCP management | Match lifecycle and availability behavior against exact source; independent gates |
| Scheduled work | Existing schedule subsystem, historical tests | Confirm exact candidate and live timer workflow under existing opt-in rules |
| General browser tools | Separate deferred capability; local observation not parity | Read/navigate/snapshot/screenshot/actions/evaluate/console/network require separately approved scoped adapter and real tests |
| Desktop observation and actions | Existing authenticated Linux local observation; general portal control deferred | Explicit screen/semantic observation and input scope; Windows/macOS separate platform implementation |
| UI languages, themes, pets/dictation | Existing lightweight dashboard, not full CoS UX | Review equivalent features including accessibility/localization; retain as outstanding until explicitly scoped out or verified |

Parity announcement requires every in-scope row to have positive and negative acceptance evidence against the exact integrated candidate, live signed-in ChatGPT with authorized MCP, independent security/crash qualification, and operator acceptance of the agreed scope. Deferred features must be explicitly accepted as scope exceptions; full unqualified parity cannot be asserted while they are open. No arbitrary parity percentage.

### 2026-12-10 generation-queue checkpoint (supersedes concurrency row)

The opt-in Rust generation queue (1–8, disabled at 0) now handles persisted
FIFO automatic admission, exact held-slot settlement and project rotation,
with no budget consumption for waiting chats. Real isolated Brave fixtures
exercise a blocked automatic claim, subsequent authorized send, pause/resume,
final settlement and actual project transfer. No signed-in provider acceptance
or full CoS parity. Manual provider sends, background tab management,
automatically queued prepared-ticket launch and CoS's 9–10 generation options
remain distinct. See AUTONOMY_GENERATION_QUEUE_REPORT.md for exact evidence.

### 2026-12-10 recovery-timeline checkpoint

Rust-owned bounded diagnostic transition history and dashboard recovery
reason/phase/age are implemented. Missing ordinary authorized receipts can
be recovered using an explicit extension action and exact visible message
proof without replay or a new reservation. Legacy snapshots remain
compatible; diagnostic rollover does not erase actual receipts. Remaining:
durable provider-side park reasons, automatic safe reload/reopen policy,
bootstrap receipt reconciliation across source/destination, background tab
management, signed-in provider acceptance and the rest of the CoS inventory.
See AUTONOMY_RECOVERY_TIMELINE_REPORT.md.

### 2026-12-10 rotation recovery checkpoint

Explicit missing bootstrap receipt recovery and durable allowlisted browser
park diagnostics extend the recovery timeline. Exact visible first-turn
digest and destination project identity are checked without any resend,
refund, automatic restart or new permission. Remaining recovery work:
safe reload/reopen, additional provider-specific statuses, signed-in
acceptance. Model switching, reusable independent workers and the other
reference capabilities remain open. See AUTONOMY_ROTATION_RECOVERY_REPORT.md.

### 2026-12-10 explicit safe reload checkpoint

A confirmed operator reload is implemented for a visible, known, settled
paused conversation with no held/uncertain receipt and an empty composer.
It uses existing Rust admission state and does not auto-resume, retry a
send or clear a provider warning. Full CoS stuck-chat recovery still needs
a verified safe reopen route, broader provider status detection and
signed-in acceptance. Model selection and reusable workers remain next.

### 2026-12-10 missing-tab reopen checkpoint

Explicit URL-based reopening of a paused enrolled standard/project chat
now complements safe current-document reload and receipt recovery. Actual
isolated Brave tests exercise a closed tab, exact restored URL and unchanged
paused Rust state. Automatic lost-tab detection/reopen and broader provider
recovery remain open, along with provider model switching and worker
lifecycle. No signed-in acceptance or automatic quota bypass.

### 2026-12-10 model/effort surface hardening

The controller and bootstrap now ignore model/effort controls nested in
conversation-turn or markdown content. A red/green isolated Brave fixture
reproduced the previous false selection and synthetic bootstrap send;
7 real browser and 31 JS regressions pass after the fix. See
AUTONOMY_MODEL_SURFACE_REPORT.md. This is a prerequisite, not model switching:
explicit choice enumeration, paused selection, Rust pin update and real
provider verification remain open.

### 2026-12-10 explicit selection, background reopen and worker admission

Reference `totec448-spec/chat-on-steroids` 2.1.59, peeled tag commit
`7546c4337409f1f174e1ee95056b78eceb87b009`. The checkpoint uses visible
browser evidence, the Rust goal ledger and independently scoped MCP
credentials. See [the checkpoint report](../../AUTONOMY_CODEX_CHECKPOINT.md).

| Capability | Implemented and verified in isolation | Remaining work |
|---|---|---|
| Model and effort | Bounded visible picker rows. The signed-in private Brave profile verified three visible model choices and the exact durable `GPT-6.2 / high` pin. Compare-and-swap requires the paused, settled enrollment and exact project. Known values cannot be erased by missing evidence. | Complete provider-supported enumeration across picker sections and independent verification of explicit selection changes and resumed continuation. |
| Background and queue | Explicit background reopen of an existing paused chat beside the active tab. Durable generation admission and slot recovery retain the existing bounds. | Verify provider background behavior and implement the remaining tab/window/group placement and lifecycle. |
| Worker orchestration | Active OAuth owners can offer work to the existing independent scoped Standard mailbox. Confirmed local cancellation before dispatch fences an old claim. Follow-ups obtain a new sequence. | Verified reusable independent provider sessions, family limits, authorized launch and idle session lifecycle. |
| Autonomous continuation, recovery and scheduling | Actual unpacked Brave and native host with disposable HTTPS, signed native evidence and bounded recurrence. | Signed-in continuation, provider-specific recovery, full compact/resume UX and integrated unattended operation. |
| Session history, events and outbox | Existing dashboard activity, bounded goal checkpoints, receipt recovery and audit. | Unified session history, resumable authenticated stream and authorized outbox. |
| Project organization and remote | Canonical project conversation scope in the browser, existing approved native workspace roots. | Group/move/undo, related folder metadata and an explicitly scoped external SSH backend with real-host tests. |
| Provider images and tool surface | Existing bounded image tools and signed content receipts. | Original generated-image retrieval, remaining provider-facing tool and lifecycle checks. |
| Notifications, remote commands, setup and updates | Existing native registration and approved upstream management. | Opt-in delivery, authenticated remote controls, quiet hours, pairing and update workflow. |
| Operator interfaces and release | Existing CLI, dashboard and TUI. Isolated candidate only. | Finish the remaining usability and integration checks, independent acceptance, explicit exact-candidate and version approval, deployment and publication. |

General browser automation, desktop control and the deferred platforms keep
their existing scope decisions.

### Current provider shell reload

Explicit paused reload now recognizes the same settled shell used for
selection pinning. A raw draft and structure check refuses whitespace and
blank rich draft lines as well as ordinary drafts and uploads. The
disposable fixture and signed-in browser verified exact route reload,
unchanged pause and turn budget, and zero sends.
General continuation and receipt recovery keep their existing stronger
message-identity requirements.

### Draft preservation across both browser adapters (2026-12-10)

The fresh-chat bootstrap and ordinary continuation now fail closed on
whitespace-only drafts, with aligned conservative empty-editor checks.
Modern exchange markers cannot establish a blank chat. Two negative
controls reproduced the old behavior; 19 real isolated browser cases
and 36 JS cases pass. See AUTONOMY_DRAFT_SAFETY_REPORT.md. This is not
current-shell send/receipt qualification or full parity.

### Explicit existing-tab selection (2026-12-10)

Current-window selection of a unique loaded exact paused chat complements
background reopen, with no reload or draft loss. 11 unpacked-extension
native-host and 37 JS regressions passed. See AUTONOMY_OPEN_TAB_REPORT.md.
General tab/window/group lifecycle and signed-in acceptance remain open.

### Explicit durable worker follow-up (2026-12-10)
Same-goal, same-current-credential acknowledged assignment lineage is now
available through confirmed local CLI/dashboard offers. Restart and stale
claim/sequence checks passed. 45 selected regression cases, guarded release
build; see AUTONOMY_WORKER_FOLLOWUP_REPORT.md. Full worker family/session
routing and integrated acceptance remain open.

### Worker assignment history and integrated qualification (2026-12-10)
Metadata-only current-credential worker history and follow-up discovery
are implemented. Rotated credentials and revoked owners cannot recover
previous assignments. Exact release/hooks and strict Clippy passed;
110 selected release cases (including V7 8/8), pinned M8 29/29 and
15 current hook cases. See AUTONOMY_WORKER_HISTORY_REPORT.md.
Full provider-session history, outbox and independent acceptance remain open.

### Cross-window selection (2026-12-10)
Explicit selection of an exact existing paused tab across normal windows
is implemented and locally verified without moving/reloading the tab,
losing its draft, or sending. 43 JS + 11 real isolated browser cases pass.
Actual Wayland foreground focus remains unconfirmed; API-model branch
tests passed. General group/window lifecycle is not complete.

### Local project organization and picker collection (2026-12-10)
Native local canonical project enrollment membership, confirmed
move/clear/undo and stale reenrollment revision rejection implemented.
Same-project rotation preserves membership. Multi-view visible picker
capture is bounded, read-only and independently confirmed in an actual
isolated extension. Exact guarded release, strict Clippy, 47 integration
and 46 JS cases passed. See AUTONOMY_PROJECT_GROUP_REPORT.md.
Project-wide grouped browsing, empty group lifecycle, related folder
metadata, remote backend, complete live picker/model switching and
remaining acceptance still open.

### Project-wide grouped overview (2026-12-10)
Local-only bounded projection and grouped goal navigation across retained
canonical project enrollments are implemented. Final release, strict
Clippy, 28 native cases and 50 JS cases passed. Nine storage guard tests
passed with owner-authorized lower reserve. See
AUTONOMY_PROJECT_OVERVIEW_REPORT.md. Explicit empty-group lifecycle,
related folders, remote backend and remaining integrated scope remain open.

### Durable project group catalog (2026-12-10)
Bounded explicit empty groups, local confirmed create/rename/delete,
same-scope membership updates, compare-and-swap snapshot, stale revision
and undo fencing are locally qualified. Release and strict Clippy,
49 integration plus one adversarial case and 52 JS cases passed.
See AUTONOMY_GROUP_CATALOG_REPORT.md. General project registry,
related folders, cross-project moves, scoped remote backend and the
remaining integrated capability/qualification rows are still open.

## 2026-12-11 supervisor and OAuth checkpoint

The statuses below apply to the named scope. The complete feature still
requires the remaining acceptance listed in the last column.

| Scope | Status | Evidence and outstanding proof |
|---|---|---|
| Native controller ownership and revision/generation fencing | SELF-VERIFIED | Existing `goals/supervisor.rs` and `goals/runner.rs` use a gateway ownership guard, per-goal kernel lease and durable generation. The native suite exercises concurrent admission and recovery. Unified deadline and stall handling across adapters remains open. |
| Shared autonomous stop for native and browser dispatch | SELF-VERIFIED | The release browser bridge passed 18 cases, including the new SIGKILL restart fence, obsolete claim and prepared-ticket refusal, authorized acknowledgement, and malformed-state controls. |
| Browser generation runtime, compact/resume and recovery | IMPLEMENTED | Local exact 2.1.59 fixtures cover the bounded queue, placement, and explicit reload/reopen. Verify real provider turn identifiers, model/effort changes, project handoff and interrupted-send reconciliation. |
| External signed-in ChatGPT OAuth MCP, early read slice | SELF-VERIFIED | The separate approved `veyl-cos-preview` node ran sealed checkpoint 71. Public metadata, unauthenticated HTTP 401, consent, exchange and a fresh-chat read with a verified canary passed. Automatic refresh after natural expiry returned HTTP 200 and an authenticated fresh-chat `system_info` succeeded in the same connector. Full parity requires the final exact artifact and the remaining real workflows. |
| Completion and linked-job evidence | IMPLEMENTED | Explicit completion and signed review now require all current linked jobs to have authenticated terminal receipts. The foreground controller records completion evidence before retention and pauses if a linked result is pending. See the milestone receipts for qualification. |
| Independent worker sessions and families | IMPLEMENTED | Existing Standard worker mailbox, OAuth owner admission, follow-up lineage and bounded history. Independently authenticated provider sessions, automatic launch and complete family lifecycle remain open. |
| Session event stream, outbox and remote control | NOT IMPLEMENTED | Existing durable job receipts, browser timeline and local controls provide the substrate. Compare the bounded stream and sequence behavior in CoS `src/main/control-stream.ts` and durable inputs in `src/main/scheduled-runs.ts`. |
| Local group catalog and grouped navigation | SELF-VERIFIED | Keep checkpoint 71 group create, rename, delete, persistence and stale-revision tests. Related-folder metadata and cross-project movement remain open. |
| Explicit external SSH backend | NOT IMPLEMENTED | [SSH scope and threat model](COS_EXTERNAL_SSH_SCOPE.md). No real external host was enrolled. |
| Remaining tool, provider image, notification, setup and UX coverage | IMPLEMENTED | Existing native file, process, image-viewing and workflow tools have narrower coverage. Original generated image retrieval, notification routing and the remaining workflow/UI checks have no acceptance here. |
| Generic remote browser control, Wayland automation and additional platforms | DEFERRED | Existing scope decision. The narrow locally authorized companion remains in scope. |
| Independently accepted final Linux deployment | BLOCKED | Pending remaining implementation, exact integrated provider/locked/performance acceptance and explicit promotion approval. No new executable has been installed. |

### Remaining acceptance inventory

The current source reference is CoS 2.1.59 at
`7546c4337409f1f174e1ee95056b78eceb87b009`. Each row tracks the scope named
in the first column. Earlier entries in this file retain their original
checkpoint context.

| Capability | Status | Source anchor and remaining evidence |
|---|---|---|
| Goal control, budgets, dispatch reconciliation and human requests | IMPLEMENTED | Compare CoS `session/continuation.ts` with Veyl's `goals/runner.rs`, `goals/supervisor.rs` and narrow browser bridge. Complete shared scheduler and stall recovery, provider-derived usage/cost only when observable, and actual cross-chat recovery. |
| Completed-work acceptance | IMPLEMENTED | Review, work receipts and completion are separate durable checks. Verify all completion entry points, conservative crash recovery and acceptance against the final candidate. |
| Multiple chats, placement, generation limits and Off mode | IMPLEMENTED | Existing prepared tickets and local Brave queue/rotation tests cover a bounded adapter. Signed-in concurrent generations, Off behavior, interrupted-send receipt reconciliation and draft/focus retention remain required. |
| Visible model and effort, durable pins and drift | IMPLEMENTED | Prior signed-in visible picker verified three model choices and a durable pin. Complete supported selection and drift verification, including ordinary and project continuation. |
| Compact/resume and handoff across chats | IMPLEMENTED | CoS `session/handoff.ts` and `session/handoff-prompt.ts`. Existing local fixtures exercise rotation and handoff. Verify configurable handoff and continuity across real ordinary and project chats. |
| Worker contracts and reusable independent sessions | IMPLEMENTED | OAuth owner enrollment and distinct Standard mailbox fixtures verify basic dispatch, follow-up and revocation. Real reusable authenticated sessions, automatic launches, families and cleanup still need evidence. |
| Unified history, sequence replay, outbox and supported remote controls | NOT IMPLEMENTED | CoS `control-stream.ts` and `session/continuation.ts`. Existing authenticated local activity and signed job receipts are the starting point. Session lineage, resumable streaming, durable replay and remote control remain open. |
| Local related-folder metadata | SELF-VERIFIED | Local paired dashboard selects up to ten existing owner-approved Standard roots, with saved directory identity, revision fencing and mixed-owner rejection. Exact native tests verify SIGKILL, revocation, replacement and stale writes. CoS `projects.ts` and `session/prompt.ts` also project approved metadata to the provider. That provider workflow remains open. |
| Scoped cross-project movement | NOT IMPLEMENTED | CoS `projects.ts` and `session/prompt.ts`. Build on the qualified group catalog and preserve separate filesystem grants. |
| External SSH backend | NOT IMPLEMENTED | CoS `remote/ssh.ts` and `remote/project-fs.ts`. Complete the explicit registry, scoped remote job/filesystem implementation, threat-model review and real approved host qualification. |
| Files, search, patch, view, commands and interactive sessions | IMPLEMENTED | CoS `mcp/tools-core.ts`. Existing native operations and bounded image view. Verify their full schemas and operative signed-in Standard and authorized YOLO paths on the final exact candidate. |
| Original provider-generated asset delivery | NOT IMPLEMENTED | CoS `mcp/provider-session.ts`. Existing bounded file/image export requires separately qualified retrieval of the original provider output. |
| Usage, plans, Code Mode and session finish | IMPLEMENTED | CoS `usage-tool.ts`, `session/usage.ts` and `mcp/tools-core.ts`. Existing scoped Code Mode and usage accounting cover narrower inputs. Complete the provider workflow checks. |
| Human step transitions and scoped project restoration | IMPLEMENTED | Managed human requests and project checkpoints cover distinct subsets. Review approval, skip, terminal state and recovery through the supported interfaces. |
| Turn edits, diffs and automatic checkpoint capture | NOT IMPLEMENTED | Explicit scoped checkpoint recovery is the starting point. Implement turn edit/diff and safe automatic capture before integrated testing. |
| Recurring runs, missed periods and shared scheduling | IMPLEMENTED | CoS `src/main/scheduled-runs.ts`, Veyl `goals/schedule.rs`. Existing bounded recurrence and crash/replay tests. Finish shared wakeups and document the preserved or agreed missed-run policy. |
| Notification channels, quiet hours and remote status/stop/deny | NOT IMPLEMENTED | CoS `turn-notifications.ts` and `control-stream.ts`. Integrate existing supported channels with opt-in delivery and cross-client authorization. |
| Setup, pairing, browser or plugin updates and discovery | IMPLEMENTED | CoS `plugin-refresh.ts`, `plugins/manager.ts` and `mcp/tools-plugins.ts`. Existing isolated OAuth consent and upstream management. Complete update/rollback, visible pairing and real provider refresh on the exact release. |
| Dashboard, TUI, accessibility and localization | IMPLEMENTED | Existing dashboard and TUI views. Verify active-runtime state, consistent control coverage, keyboard/screen reader operation and outstanding localization. |
| Historical performance, independent qualification and exact promotion | BLOCKED | Earlier historical loaded p95 remains inconclusive. Carry out the pinned comparison on the integrated candidate, complete independent real-provider acceptance, and obtain exact operator approval before any local promotion. |

### Worker history after a goal stops (2026-12-11)

**INDEPENDENTLY REPRODUCED** for metadata after pause, cancellation, restart
and owner revocation. Exact release tests preserve credential separation
and denial of actionable work for stopped goals. [Evidence](../../WORKER_TERMINAL_HISTORY_REPORT.md).
Reusable independent provider workers and whole-family lifecycle acceptance
remain open.

### Shared gateway deadline scheduler (2026-12-11)
Existing supervisor now hosts explicitly authorized shared deadline
dispatch, with single-waiter ownership, shared active slots, durable
epoch fencing and event-driven earlier-deadline wakeup. Pending restart,
cancellation, startup-only opt-in, shared capacity and prior crash cases
locally tested. Exact release/hooks, strict Clippy both profiles, 47
selected release integration, 69 hook, V7 8/8 and JS 55/55 passed.
BridgeDev independently repeated worker contention and capacity checks.
See SHARED_GATEWAY_SCHEDULER_REPORT.md. Exact final M8/allocator and
performance, integrated independent/live provider acceptance and
remaining worker/session/remote/backend capability rows are open.

### Reusable local worker family routing (2026-12-11)
Local confirmed persistent family definitions over distinct existing
Standard credentials, exact owner/workspace reservation and bounded
cross-goal assignment routing are implemented. Direct offers share
capacity, credential drift is fenced and idle families can be explicitly
rebound/removed. Release, strict Clippy, 42 selected integration and 58 JS
cases passed, BridgeDev replay 3/3. See WORKER_FAMILY_ROUTING_REPORT.md.
Automatic provider-session launch, independent provider identities,
idle-tab cleanup, OAuth-owned family-route proof and full integrated
acceptance remain open.

### Retained browser session event replay (2026-12-11)
Paired-local exact-goal browser transition pages with durable decimal
cursor, bounded retention/gap signaling and explicit dashboard replay
implemented. Release, strict Clippy, 48 selected integration and 60 JS
passed, BridgeDev native replay 2/2. See SESSION_EVENT_REPLAY_REPORT.md.
Live SSE, unified multi-session transcript/tool history, authorized
outbox and remote controls are not yet implemented.

### Paired-local live browser events (2026-12-11)
Browser transition replay now has bounded authenticated local SSE,
Last-Event-ID, cursor/retention gaps, event-driven wake, logout/shutdown
and explicit dashboard follow/reconnect. Release, strict Clippy, 60
selected native and 62 JS passed, BridgeDev stream replay 4/4. See
LIVE_BROWSER_EVENTS_REPORT.md. Unified session transcript/tool history,
authorized input outbox, supported remote controls and full integrated
acceptance remain open; stream resource/performance stress not yet done.

### Unified goal session metadata (2026-12-11)
Coherent paired-local bounded snapshot of retained goal, native,
worker, browser, job and checkpoint metadata, explicit UI inspection.
63 selected native and 64 JS passed, release/strict Clippy passed,
BridgeDev 4/4 replay. See UNIFIED_SESSION_SUMMARY_REPORT.md.
This is not a full unified transcript/tool event journal or input outbox;
remaining provider/remote and integrated acceptance gaps remain open.

### Durable local browser input outbox (2026-12-11)
Single bounded confirmed queued operator input through existing exact
ordinary browser reservation/authorization/receipt protocol.
Restart recovery, stale and route fences, cancellation, concurrent
claims and rotation deferral tested. Final release, strict Clippy,
65 selected native, 66 JS, V7 8/8 and BridgeDev 5/5 independent replay;
disposable runnable preview smoke passed. See INPUT_OUTBOX_REPORT.md.
General multi-item input journal, remote actions, actual provider
session lifecycle and integrated acceptance remain incomplete.

### External SSH read-only workspace (2026-12-11)
Explicit pinned OpenSSH external project connection, private config,
remote descriptor-scoped bounded UTF-8 read and standalone MCP
read_file adapter. Actual disposable loopback OpenSSH 4/4,
BridgeDev independent replay 4/4; 38 selected native, 64 JS,
locked V7 8/8 and preview smoke passed. See EXTERNAL_SSH_REPORT.md.
External host acceptance, list/stat/write/patch/exec, persistent
catalog/dashboard and per-client routing, remote jobs and full
integrated qualification are still open.

### External SSH catalog and operator mutation

| Capability | Checkpoint status | Evidence |
| --- | --- | --- |
| Persistent catalog, paired dashboard, static Standard grants | SELF-VERIFIED | HTTP MCP honored explicit assignment and revocation, with an independent client and invalid credential modes as negative controls. |
| Remote list, stat and text reads | SELF-VERIFIED | Real loopback OpenSSH and scoped remote helper. Legacy read client support preserved. |
| Operator CLI create, edit and patch | SELF-VERIFIED | Real loopback OpenSSH, UTF-8, hash conflicts, unsafe path denial and one winning concurrent edit. |
| Client writes, remote commands and durable remote jobs | NOT IMPLEMENTED | Operator mutation and read-only client catalog are available. |
| Separate approved host | BLOCKED | External-host verification requires an approved SSH host and scope. |

### Durable ordered input queue

| Capability | Checkpoint status | Evidence |
| --- | --- | --- |
| Bounded multi-input outbox using the existing send authority | SELF-VERIFIED | Preserve order through gateway SIGKILL, recover the exact authorized prompt, and reconcile the receipt before admitting later sends. |
| Paired operator append, revision confirmation and cancellation | SELF-VERIFIED | Native restart and stale revision controls, legacy replacement/cancellation and dashboard JS checks. |
| Populated outbox delivery in signed-in ChatGPT | BLOCKED | This artifact passed isolated Brave/native integration. An approved current preview and live signed-in test remain required. |

### Explicit SSH gateway writers

| Capability | Checkpoint status | Evidence |
| --- | --- | --- |
| Per-client gateway SSH writes, edits and patches | SELF-VERIFIED | Separate project assignment, tool grant and forced-command writer key. Tested with a real writer, a read-only key and a revoked writer while retaining read access. |
| Separate-host integration | BLOCKED | Tested SSH file operations use a disposable loopback SSH host. |
| Durable remote job lifecycle | NOT IMPLEMENTED | The SSH writer grant does not authorize job operations. |

### Confined SSH jobs and chronological local history

| Capability | Checkpoint status | Evidence |
| --- | --- | --- |
| Remote named Standard job start, status, output, cancellation, timeout and receipt recovery | SELF-VERIFIED | Real loopback OpenSSH with a forced command, kernel CPU/memory ceilings, signed restart recovery, and one request receipt after killing the SSH client during response delivery. |
| Managed SSH job client grants and revocation | SELF-VERIFIED | Separate credential and remote identity per assigned client, live gateway grant revocation, independent reader and mismatched forced identity controls. |
| Paired chronological history | SELF-VERIFIED | Goal creation, checkpoint, native and browser sources ordered by stored timestamps, bounded to 32 rows with redaction and restart equality. |
| Standard OAuth goal status, pause, resume and cancellation | SELF-VERIFIED | Separate loopback OAuth families, concurrent replay, stale revision, token refresh and full live revocation. |
| OAuth SSH enrollment, signed-in provider lifecycle and raw transcript/tool history | NOT IMPLEMENTED | The current SSH catalog accepts explicit static Standard grants. Worker-provider lifecycle and raw content retention still require implementation. |
| Separate host, signed-in ChatGPT and exact independent beta acceptance | BLOCKED | Disposable loopback verification and isolated Brave integration do not establish those external gates. |

### Standard OAuth SSH operations checkpoint (2026-12-12)

| Capability | Status | Evidence and limits |
| --- | --- | --- |
| Owner-scoped Standard OAuth SSH discovery, reads, writes and jobs | SELF-VERIFIED | The optimized release `7a3e9755471b39d1e451d555a4cbc7013372212ad5c84fdb57e601a9fd20f300` passed 23 disposable loopback SSH cases. Targeted cases use independently approved OAuth families, a keyed reader and writer, separate job endpoints and live grant revocation. No cross-family discovery or use. A separate approved host and independent acceptance remain open. |
| Signed-in provider lifecycle, transcript/tool history, remote events and notifications | NOT IMPLEMENTED | This checkpoint adds SSH roles. Existing narrow signed-in and loopback evidence retains its previous scope. |

### Standard OAuth goal status stream (2026-12-12)

| Capability | Status | Evidence and limits |
| --- | --- | --- |
| Authenticated Standard OAuth goal status SSE, bounded reconnect and revocation | SELF-VERIFIED | Exact executable `1ce2fbc4724bc1149e6e92e558a5ac8ae54ec48ac4cfe232acadd09220bb6b47`. Two real OAuth listener tests and three unchanged paired-local SSE tests passed. Rejects other families and sessions. Uses each goal's revision. Missed status snapshots are reported as gaps. |
| OAuth SSH reader/writer grants and named job replay | INDEPENDENTLY REPRODUCED | AGY ran the two actual loopback OpenSSH and OAuth tests on exact predecessor `7a3e9755471b39d1e451d555a4cbc7013372212ad5c84fdb57e601a9fd20f300`, 2/2 with zero skips. This covers those roles and cases on that executable. |
| Remote chronological provider events, transcript and tool output, notifications | NOT IMPLEMENTED | The remote stream carries goal status snapshots. A separately scoped retained content journal, notification routes and provider acceptance are open. |

### Integrated CoS qualification, 2026-12-12

| Capability | Status | Evidence and limits |
| --- | --- | --- |
| Standard OAuth goal status SSE and reconnect | INDEPENDENTLY REPRODUCED | AGY reran two exact release tests. Separate family/session denial, current goal revisions, logout and foreign-heartbeat controls passed. |
| Confirmed local ChatGPT visible-turn capture | INDEPENDENTLY REPRODUCED | AGY reran four native cases and the current-shell Brave fixture on the exact release. Classic and current-shell tests use local markup fixtures. No automatic send, raw tool feed or provider transcript import. |
| TUI goal management after resume | SELF-VERIFIED | Corrected real PTY test requires the observed stalled controller status while retaining running persisted state and verifying cancellation. |
| Integrated historical loaded latency | SELF-VERIFIED | 240 pinned pairs passed. The separate file-read equivalence gate and integrated allocator replay are still open. |
| Signed-in provider lifecycle, full session/tool history, notifications and separate SSH host | BLOCKED | See the live trial evidence and outstanding capability rows. Integration scope remains incomplete. |

### Post-Codex allocator closure (2026-12-12)
All four pinned allocation ceilings satisfied by the final instrumented
counterpart. Exact release/hooks 245 tests each, strict Clippy,
selected native21, V7 8/8, M8 29/29, JS72/72, isolated Brave and
BridgeDev independent16/16 pass. See ALLOCATOR_CLOSURE_REPORT.md.
Local evaluation ready; exact new performance, integrated AGY and
remaining external/provider capabilities not yet complete.


### CoS 2.1.59 Pass 3 candidate (2026-12-13)

| Capability | Candidate scope | Local acceptance coverage |
| --- | --- | --- |
| Notification settings read | Paired GET exposes quiet hours and privacy redaction at the top level and within settings. | Private settings, delivery, admission and matching top-level values. |
| Chronological goal session events | Paired JSON and SSE with a goal-local cursor. Standard OAuth owner route shares the chronological payload. Existing MCP status SSE keeps the revision cursor. | Signed provider calls and results, visible-turn capture and redaction, filtering, replay and foreign-owner refusal. |
| Original generated image export | Signed provider requests select an original PNG, JPEG or WebP by newest-first index. The open enrolled chat supplies bytes through the companion. Explicit Standard OAuth workspace and provider grants authorize the same export. | Isolated Brave and native-host fixtures exercise exact original bytes, index bounds, inferred extensions, mismatches and no-replace publication. OAuth coverage exercises a granted family, foreign owner, read-only profile and missing prerequisite. |
| External and independent qualification | Completed (`2026-12-13` on `rc1` `0847c586...`) | Locked RED contracts `5/5 GREEN`, strict Clippy (both profiles), Release & Hooks Rust `245/245`, JS `75/75`, Locked V7 `8/8`, Locked M8 `29/29`, Allocator `4/4`, Frozen Read 48p `PASS` (`0.8745`), Loaded M8 240p `PASS` (`0.8620 p95`), Brave E2E `13/13`, Loopback SSH `23/23`, Live ChatGPT Web OAuth preview `PASS` (`canary.txt` 52B read + `goal_create` + clean revoke). Separate physical/VM SSH host deferred by operator. Controlled production replacement live on `veyl.service` (`PID 539441`). |

### Final rc1 Promotion & Live Activation Summary (2026-12-13)

| Capability | Final Status | Verified Evidence |
| --- | --- | --- |
| Worker orchestration (`agents` spawn/message/status/finish) | ACCEPTED & LIVE | `RED-1` GREEN, `cos_worker_lifecycle.py` `3/3`, `dashboard_worker*` `5/5`, `oauth_worker_owner.py` `8/8`, JS `75/75`. |
| Opt-in notifications, quiet hours, privacy redaction | ACCEPTED & LIVE | `RED-2` GREEN, `notifications.py` `6/6`, live `/dashboard/api/notifications` and `veyl notifications status` verified (`enabled: false`, `privacy_redaction: true`). |
| Chronological goal/tool event transcript & SSE | ACCEPTED & LIVE | `RED-3` GREEN, `chronological_events.py` `3/3`, `oauth_goal_event_stream.py` `2/2`, live preview `goal-session/events` verified. |
| Generated image export (`save_image` + `nth` + OAuth grant) | ACCEPTED & LIVE | `RED-4` GREEN, `cos_image_export_nth.py` `6/6`, `cos_image_export.py` `6/6`, `image_export_integrity.py` `3/3`, `image_export_png_formats.py` `4/4`, `oauth_view_image.py` `2/2`, `browser_extension_end_to_end.py` `13/13`. |
| Extension operator UI & NATIVE/SSH parity | ACCEPTED & LIVE | `RED-5` GREEN, `timeshift.py` `12/12`, `extension_operator.py` `4/4` (Brave unmodified `5.1s` & Helium draft-preservation `sessionStorage`). |
| Performance, allocator & production activation | ACCEPTED & LIVE | Allocator `4/4 PASS`, 48p Frozen Read `0.8745 [0.8663, 0.8832]`, 240p Loaded M8 `p95=0.8620 [0.8440, 0.8800]`, live ChatGPT Web OAuth PASS, `veyl.service` `PID 539441` verified (`0847c586...`). Separate physical/VM SSH host deferred by operator (`23/23` loopback OpenSSH PASS). |
