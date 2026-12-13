# Durable development goals

A goal stores a client's objective, roadmap, acceptance criteria, active task,
decisions, findings, blockers, evidence, linked jobs and resumable checkpoints.
State and revisions persist across gateway restart. The client or workspace
that created a goal can retrieve it in a new MCP session. OAuth goals are
bound to the same grant family and survive refresh, while a new authorization
family receives its own namespace. The paired local dashboard and CLI provide
operator access.

## Continue through MCP

1. Use `goal_create` with a description, a stable `request_id`, acceptance
   criteria and a roadmap. Reuse that ID only for identical creation inputs.
2. Read `goal_next` to find the current or next incomplete task. Use
   `goal_update` with the latest revision to record progress, mark completed
   tasks and attach owned durable job IDs.
3. Use `goal_checkpoint` with the latest revision and a compact handoff. Note
   completed work, outstanding work, files, commits, linked jobs, verification
   results and the next action. `goal_next` returns the latest handoff.
4. To resume in a later MCP session, use `goal_list`, `goal_get` and
   `goal_next`. Use `goal_resume` after a pause. To clear blockers, update the blocker list and state together.
5. Record evidence for each criterion and complete the roadmap before calling
   `goal_complete`. Use `goal_cancel` to terminate a goal or `goal_update`
   with state `failed` to record a failed attempt.

Manual continuation uses turns supplied by the connected client. Each linked
job has independent controls. The operator may separately start the bounded
foreground adapter below to supply automatic turns.

In Standard, grant the `goal_*` tools by name. Newly confirmed YOLO includes
them when a private audit ledger is available. The goal registry is a
private atomic snapshot alongside the policy, with 128 goals, a 2 MiB store
limit and up to twelve recent checkpoints per goal. Each goal is limited
to 48 KB. The caller can reread the current revision after interrupted
delivery. Malformed records fail closed.

## Goal retention and recovery

The dashboard shows occupied slots and terminal counts. Run `veyl goal cleanup`
locally to reclaim older completed, failed and cancelled goals immediately.
The command reports before, after and archived counts. It never creates goals.
Goal creation, handoff import and terminal transitions also reclaim
space under the same registry lock. The eight most recent terminal records
stay in the working set unless admission needs a slot. Active controllers,
workers, in-flight iterations and references from companion, transcript,
schedule or related-folder records protect additional goals. A full registry
of protected or nonterminal goals still refuses admission.

Each eligible record and its event journal are synchronized to a private
`archive-<id>.json` alongside `goals.json` before registry replacement.
Use `veyl goal get ID` for inspection. Authorized clients can read by ID
within their original owner and workspace scope. Listing covers the working
set. Replaying a request returns its original goal, including after archival.
Archive files accumulate on disk. Keep the directory together when backing
up or restoring. Older releases lack archive lookup, so restore a matching
pre-cleanup snapshot before rolling back and reconcile newer work first.
After interruption the live registry takes precedence. Retry cleanup to
finish a matching staged archive. If a failed goal advances on retry, the
older snapshot stays in `archive-<id>-r<revision>.json`. Conflicting copies
require operator review. Receipt reconciliation precedes eviction. A goal
with job dependencies stays active when the job store is not configured.
Pause and cancellation remain available if unrelated archives are damaged.
Run cleanup explicitly to diagnose deferred archival.

## ChatGPT-first continuation (client-driven)

Use the existing authorized ChatGPT MCP connection, not a separately billed
model backend. Veyl does not call a model or require an inference API key for
this workflow. A model turn is supplied by the connected client. The gateway
cannot observe ChatGPT's thinking state or independently start a new turn.

- Start with `goal_list` to locate an existing goal; use a stable request ID
  for `goal_create` when creating a new one.
- `goal_next` returns the current revision, next item, latest checkpoint,
  blockers, acceptance criteria and authenticated captured job evidence.
  The advisory `client_continuation` object distinguishes ordinary client
  progress from terminal, paused, blocked, review and unreconciled work.
  It does not grant authority or imply a live model session.
- Read project instructions and load relevant authorized skills. Discover
  existing tools and upstream MCP servers rather than expanding permission.
  Run bounded durable jobs with stable request IDs. Link them and inspect
  signed receipts before starting replacement jobs.
- Use `goal_update` with optional `handoff` to save progress, job links and
  the next action in one revision. The existing `goal_checkpoint` permission
  is also required for this combined operation. Stale or unauthorized writes
  fail without changing the goal.
- Continue within the client's supported task execution window; checkpoint
  before ending the turn. Completion is never inferred from model silence.
  Respect pause, cancellation, blockers, independent review and provider limits.

The dashboard labels ordinary goals as client-driven and provides a
selectable resume prompt containing only the goal ID. Copy it into an
authorized ChatGPT or Work session to resume. The model must retrieve the
latest revision and respect the existing permissions. A different OAuth
grant family does not inherit access. Scheduled or long-running client
execution requires the client's own supported continuation mechanism.
No automatic browser control, private API, cookie handling, usage-limit
bypass, model credential or additional resident service is introduced.

## Operator access

```sh
veyl goal list
veyl goal get GOAL_ID
veyl goal pause GOAL_ID
veyl goal resume GOAL_ID
veyl goal cancel GOAL_ID
```

Use `goal create --client CLIENT` with the MCP creation JSON on stdin. Use
`goal update` or `goal checkpoint` with the corresponding JSON on stdin.
Open Goals in the paired local dashboard for controls, roadmap, checkpoint
history and linked logs. In the terminal monitor, press `8` for Goals, Enter
for details, `l` for linked logs, `P` to pause, `R` to resume, or `C` to cancel.


During executable recovery, the goal registry stays alongside the current
policy. Verify a recovered goal with `veyl goal get GOAL_ID --config PATH`.
Its revision and linked job IDs should match the checkpoint recorded
before recovery.

## Provider-neutral context handoff (development candidate)

```sh
veyl goal handoff GOAL_ID
veyl goal handoff GOAL_ID --expect SNAPSHOT_SHA256
```

Exports a bounded JSON context capsule from the current durable goal. Use
`--client ID` to apply the same enabled, unexpired static client ownership filter as
operator goal-get. The capsule records revision, objective, roadmap, reported
evidence, blockers, linked job IDs and latest checkpoint. The digest binds
the stored snapshot, not the receiving model's identity. The command never
changes the goal or grants access; `--expect` refuses a stale snapshot.
Review user-authored context for sensitive information before sharing.
A recipient must reread the current goal revision before a mutation.
The exported JSON (including its newline) is limited to 52,000 bytes.

The M1b candidate additionally supports explicit local linked import:

```sh
umask 077
veyl goal handoff SOURCE_ID --client dev > capsule.json
veyl goal handoff import --client dev --confirm-import < capsule.json
```

Import checks the entire capsule against the current source record under the
goal-store lock. It rejects a stale, modified, foreign, oversized, or truncated
capsule. The source must be in the same currently enabled client/workspace
and its controller must not have an active iteration. A new pending goal has
`handoff_from` with the source ID, revision and digest. Repeating the identical
import while the source is unchanged returns the same child (not a new goal).
Prior evidence, completion flags, job links, checkpoints, blockers and execution
budget are not inherited; the original goal remains available for context.
This is local operator import, not a remote MCP grant, automatic provider-session
rebind, or worker broker. User-authored context is not a secret scanner.
Review it before sharing. See development/COS_CONTINUATION_CONTRACT.md.

### Cross-family OAuth goal context recovery

When a client reauthorizes into a new OAuth grant family, the previous family's
goals stay isolated in the original namespace. Operators can copy context across
active families in the same approved workspace after inspecting both the source
capsule and destination family:

```sh
umask 077
veyl goal handoff SOURCE_ID > capsule.json
veyl goal handoff --expect-target TARGET_ID
veyl goal handoff recover --target-goal TARGET_ID --expect-target TARGET_SNAPSHOT_SHA256 --confirm-recovery < capsule.json
```

Recovery verifies source capsule integrity, destination family activity, matching
workspace ownership, and the absence of active controllers or workers on OAuth
goals. The recovered child goal starts `pending` at revision 1 without transferring
client permissions, jobs, worker offers, evidence, blockers, or review proofs,
and repeats idempotently while source and target snapshots are unchanged.

## Durable foreground continuation (M2 candidate)

An explicitly confirmed local runner persists Prepared, Claimed and Dispatching
before launch. Its operation key, argv digest and generation survive restart.
Recovery checks the signed job receipt; missing or contradictory evidence holds
an Uncertain active intent and prevents retry. A pre-dispatch crash can be
archived safely without launching the operation. No new daemon is required.

For an uncertain operation, inspect the current goal, jobs and workspace first.
Re-run the same goal controller to reconcile its original receipt. If the
operator decides to abandon an unresolved operation, use the exact current
revision and operation generation:

```sh
veyl goal abandon-continuation GOAL_ID --revision N --generation N --confirm-abandon
```

Abandonment preserves uncertainty in history, pauses the goal and does not
prove that the operation did not execute. A new run requires a separate
explicit retry decision. Remote runner admission fencing and evidence-gated
completion are not implemented by this checkpoint. See
development/COS_M2_CONTRACT_ADDENDUM.md.

## Combined orchestration candidate (M8 development)

New foreground goal receipts remain retention-pinned until durable result
publication. Recovery checks the original native authorization revision,
resource ceilings, command and workspace. A crash after result publication
can leave a conservative pin; reopening that controller retries release.
Old unmarked receipts are not retroactively protected.
Controller recovery verifies terminal stdout against the signed length and
SHA-256 digest before accepting a result. Missing or mismatched evidence
holds the operation uncertain without automatic replay.

### Independent review

Create a goal with JSON `require_review: true` (or CLI `--require-review`).
Reported completion is not sufficient to complete this goal. A trusted local
operator prepares a check for an explicitly granted, distinct static Standard
reviewer with the same clean Git workspace:

```sh
veyl goal review prepare ID REVISION REVIEWER PROFILE EXPECTED_STDOUT_SHA256 --confirm-review
veyl goal review accept ID REVIEW_REVISION --confirm-review
```

Grant the distinct Standard reviewer `review_run` and only its own job
observation/cancellation tools. Do not grant generic execution or file tools
to that principal. Call `review_run` with the prepared goal_id and request_id.
Admission persists the intent before starting the configured check; repeated
calls only reconcile the original signed receipt. The check runs against a
bounded, private, read-only export of the pinned Git commit/tree, without
checkout filters, symlinks, submodules or .git metadata. The accept command
requires successful execution, exact stdout hash, empty stderr, no truncation,
matching scoped receipt, unchanged clean source commit/tree and explicit local
signoff at the current revision. Ordinary goal revisions invalidate a plan.
Handoff import never transfers review proof. The snapshot is not a hermetic
build environment or a defense against ambient unsandboxed same-UID processes.

### Worker inbox

Grant `worker_inbox` explicitly to a distinct static Standard client; it is
not inherited from a native preset. The local operator can offer work:

```sh
veyl goal worker offer ID REVISION WORKER 'Review the specified task' --confirm-offer
```

The paired local dashboard also offers a worker-selection panel with exact
goal revision, explicit operator confirmation, bounded task context, and an
optional configured fixed job profile. Remote dashboards cannot use it.

OAuth-owned goals can offer work while their original grant family is active.
The worker keeps a separate, explicitly authorized Standard credential
scoped to the goal workspace. Revoking the owner family stops access to its
worker offers. OAuth refresh within the same authorized family preserves
ownership.

The local dashboard shows recent offer sequences, workers and phases.
Cancel an offered or claimed assignment before dispatch with the dashboard
or `veyl goal worker cancel ID REVISION SEQUENCE --confirm-cancel`.
Cancellation invalidates the claim and frees its slot for a new follow-up.
Inspect any job already dispatched and use its normal job controls.

An already authenticated worker calls `worker_inbox` with action discover to
list only its eligible active offers (up to 32 metadata entries, no task
context, claim tokens or credential bindings), or action next to acquire the
next authorized offer atomically. Existing dispatching/claimed offers take
precedence over new offers; repeat calls reconcile the same claim rather than
launch a new process. Exact poll by goal_id and sequence remains supported.
The worker receives a persisted claim. A subsequent ack with the same goal_id, sequence,
claim and bounded result records reported context. Exact retransmission is
idempotent; stale claims, credential rotation, pause and cancellation reject
further delivery. Up to three distinct active workers and twelve retained
offers per goal. An offer cannot grant tools, run a job or authorize YOLO.
Local automatic iteration cannot start while offers remain active.

### Bounded output and batching

`task_run` with `head_tail: true` reserves up to 4096 bytes (at most half the
stream cap) for a terminal suffix. Ordinary log reads retain prefix byte
cursors. Read the suffix with `job_logs` and `tail: true`, without cursors;
the result reports observed bytes, omitted bytes and original source offsets.
Prefix-only remains the default. Binary suffixes support base64.

`batch_read` is an explicit static-client grant. It accepts a calls array
of up to eight individually permitted native read calls with name and
arguments. It stops on errors or budget (32 KiB input, 128 KiB inner JSON
result, three-second cooperative inter-call deadline). No scripts, mutations,
upstream tools or recursive batching. No automatic OAuth grant.

### Scoped worker execution

Use the optional `--profile PROFILE` on a confirmed worker offer to bind
a fixed configured noninteractive job to the current clean Git commit/tree.
The worker must be a dedicated Standard principal with explicit worker_inbox
and only its own job observation/cancellation tools. An offer without a
profile remains context-only. After polling, use action dispatch with the
same goal_id, sequence and claim. The server chooses the profile, snapshot
and resource limits; no caller-supplied command or mode is accepted. A
persisted dispatch can reconcile only its exact signed receipt, not relaunch.
The worker executes offline in its own disposable writable snapshot with
CPU/memory ceilings enforced by a transient user scope. An ack for a
profile-bound offer requires a successful terminal receipt and cleanup.
The source checkout is not modified and worker edits are not merged.
Pause/cancel fences new dispatch and acknowledgement; already admitted jobs
retain the ordinary job cancellation lifecycle. Uncertain or abandoned
receipts can remain conservatively pinned pending operator reconciliation.
These new paths require working Bubblewrap and local user resource scopes;
they refuse admission when isolation is unavailable.

## Run a goal from the terminal

```sh
veyl goal create 'Implement and verify the parser change' \
  --client dev --request-id parser-change \
  --criterion 'Run and pass the focused parser tests'
veyl goal list
veyl goal get GOAL_ID
veyl goal pause GOAL_ID
veyl goal resume GOAL_ID
veyl goal cancel GOAL_ID
```

The CLI uses the unified registry by default. Omit `--client` when only one
eligible static client exists. An explicit `--request-id` is recommended for
delivery retries. Without it, CLI creation deduplicates the same objective and
criteria within the same owner and workspace. The JSON forms remain available.

The manual MCP workflow runs through the client's own model session, including
for OAuth. To run automatically from a terminal, explicitly choose a local
adapter that can request one model turn and grant the goal's static owner native
YOLO access. Veyl does not discover or configure model credentials.

```sh
veyl goal run GOAL_ID --runner /absolute/path/to/approved-adapter \
  --confirm-runner --iterations 8 --seconds 900 --retries 2
```

The controller runs in the foreground. The currently admitted turn is a signed
durable job in the owner's workspace, so exiting the controller leaves that
turn supervised. Repeat `goal run` with the same adapter to reconcile the
original receipt and continue the remaining budget. One controller may operate
a goal at a time. If delivery cannot be proved, Veyl stops and records the
uncertainty. Review the workspace, receipts and logs before explicitly using
`goal retry` to authorize a fresh run. The same command accepts a new runner or
budget after exhaustion, stagnation or a failed goal. A pause ends the current
turn. Reconcile it, then use `goal resume` and `goal run` for the remaining
budget. Resolve blockers with an update that clears them and sets state to
running. Cancelling stops the active runner, while independently linked jobs
retain their own controls.

Veyl stops automatically on recorded acceptance and completed roadmap,
a blocker, three consecutive turns without additional verified work, excessive
runner failures, time or iteration budget exhaustion, or cancellation. Defaults
are eight turns, 900 seconds and up to two retries after failed turns. Each run
allows at most 16 turns and 86,400 seconds. The goal retains up to 16 recent
turns and up to 32 job links. The controller never reruns a completed turn when it
can reconcile the signed receipt. Neither Veyl nor the adapter can guarantee
exactly-once external side effects after an interrupted command.

### Adapter contract

Veyl invokes the configured executable in the goal workspace using the
existing native job supervisor. It sends one UTF-8 JSON request split across
argv elements. Concatenate the elements in order with no separators. The
`veyl-goal-turn-v1` object includes the objective, iteration, criteria,
roadmap, active task, last handoff and prior attempt. The Phase 6 candidate
also supplies decisions, findings, blockers, evidence and require_review as
additive v1 fields. Adapters should tolerate these fields and preserve the
existing response contract. The complete encoded context remains limited to
8 KB. An oversized handoff durably pauses the goal before dispatch; review
and condense the stored context before an explicit retry. Never put secrets
in goal fields: the confirmed runner receives these fields through argv and
may send them to a model provider. The adapter writes one
JSON object to stdout and returns 0. Send diagnostic logs to stderr. The
optional fields below use the same shapes as the MCP goal tools.

```json
{
  "progress": "Reproduced the failure with a focused test",
  "roadmap": [
    {"id": "fix", "description": "Repair the parser", "completed": false},
    {"id": "check", "description": "Run the focused tests", "completed": false}
  ],
  "findings": ["The parser rejected a valid input"]
}
```

The result may also contain `acceptance_criteria`, `blockers`, `decisions`,
`evidence` and `checkpoint`. Preserve criterion text, existing criterion
evidence, and completed tasks. Attach test evidence to each completed criterion.
Veyl validates record structure and completion requirements. The adapter is
responsible for executing verification and accurately reporting its results.
Operator inspection remains part of release acceptance.

A Codex adapter can use `codex exec --sandbox workspace-write --ephemeral
--ignore-user-config --output-last-message FILE -` with the assembled prompt on
stdin. Provision a dedicated `CODEX_HOME` and model access explicitly inside
the adapter. Review Codex's workspace trust and provider settings before use.
Direct Codex console output to stderr and return the validated final JSON file.
An AGY adapter can use its installed `--print`, `--sandbox`, `--mode
accept-edits` and bounded `--print-timeout` options with an operator-provisioned
account. Inspect the final response format of the selected CLI before adding
it. Veyl launches neither provider until an operator selects and confirms its
adapter. Use a small, private adapter that keeps credentials out of logs and
budgets provider spend separately from Veyl's time and turn limits.

## Wait for one scheduled occurrence

Use `veyl goal schedule wait-next` to wait for the earliest pending
occurrence in the current policy. The foreground command exits idle if
nothing is pending. At most one waiter owns a policy at a time. It uses the
earliest approved UTC deadline and wakes
when the schedule registry or autonomy settings change. It releases policy
and goal locks while waiting, then invokes the same audited claim and
runner path as `tick-next`. This permits at most one eligible dispatch per
invocation. Expired occurrences are recorded according to the existing
missed-run policy.

An operator can disable autonomy while the command is waiting. The pending
occurrence stays available for a later explicitly invoked wait within its
approved time window. Killing the waiter before it claims an occurrence
leaves the occurrence pending. Once a claim is durable, inspect its goal
and receipts if delivery is uncertain. For local inspection and confirmed
cancellation of a pending occurrence, see [Dashboard](DASHBOARD.md).

## Managed controller liveness (autonomy development checkpoint)

Goal lifecycle state is durable intent. The `state` field stays compatible
with existing MCP clients and handoff capsules. For goals with stored state
`running`, the create/update/get/list/next projections may additionally
report:

- `live_state: running`: the existing local controller holds its kernel
  lifetime guard and its execution budget has not expired.
- `live_state: stalled`: no managed controller holds the guard, or its
  execution budget is unavailable/expired. This does not assert that a
  remote MCP client or independently linked job is dead.
- `live_state: unknown`: guard identity/ownership could not be verified.

`controller` is null when no controller is verified; otherwise it reports
the local runner kind, current turn generation (when present), and existing
budget deadline. The observation does not grant dispatch authority. The
kernel guard is released on controller death; it is never forcibly stolen
because a wall-clock deadline passes. The existing continuation fence
remains authoritative for uncertain or interrupted turns. Reading liveness
does not create a controller lock or change the goal revision. The CLI
`goal park` is an alias for the existing audited pause operation; resume
alone still does not launch a model.

TUI and dashboard use the live state where present. The handoff digest
excludes transient controller observations. Manual MCP users can continue
normal goal calls, and an external agent's reasoning state is not observable
through MCP. The opt-in native supervisor described below can own a managed goal.

Ordinary OAuth jobs have bounded per-owner retention. In this isolated
candidate, terminal linked receipts are captured as authenticated metadata
bound to the goal, owner and job. Active links receive bounded signed pins.
The capture is published before its pin is released; explicit unlink/cancel
and safe startup reconciliation can also release pins. The candidate limits
pending links to 32 per job and 64 globally. Captured metadata is not a copy
of the logs or independent acceptance. Already-evicted historical receipts
cannot be reconstructed.

## Gateway-managed native autonomy (isolated development candidate)

The existing foreground continuation engine can now be hosted by the gateway.
No controller, periodic scheduler or timer runs for an idle goal. Admission is
local-operator-only; creating or updating an MCP goal never starts execution.

1. Create a goal with `require_review: true` under an existing static native
   YOLO client that has task execution and goal grants.
2. Approve the absolute executable and its exact SHA-256. A wrapper around
   the existing Codex adapter can supply the adapter's explicit options.
   The wrapper is a trusted native executable, not a Veyl sandbox or a new
   client grant. Verify all dependencies and provider credentials separately.
3. Use the local Goals dashboard or the running gateway's private control
   socket. The CLI below addresses that socket, not a remote MCP endpoint.

```bash
veyl goal autonomy start GOAL_ID REVISION \
  --runner /absolute/path/to/approved-adapter \
  --sha256 EXACT_SHA256 --confirm-native-runner \
  --iterations 8 --seconds 900 --retries 2
veyl goal autonomy status
veyl goal autonomy disable --confirm
veyl goal autonomy enable --confirm
```

The default admission limit is two concurrent managed controllers. A single
gateway ownership guard and per-goal kernel guards prevent duplicate local
ownership. The signed authorization binds generation, executable digest,
owner, grant revision, credential fingerprint, kill-switch epoch and boot
deadline. No client is upgraded automatically. The existing goal revision and
continuation fence serialize publication and job admission. The controller
rechecks current authority before each dispatch.

The active controller waits on receipt and goal-directory events, a stop
event, and one bounded BOOTTIME timer; retries use bounded backoff. A short
goal-store lock retry occurs only before mutation. Turn count, deadlines,
output limits, failures and stagnant progress are bounded by the existing
runner. Pause, cancel and global disable stop further dispatch. Disabling
autonomy persists the kill switch; enabling creates a new epoch, not a replay
of prior approvals.

The same persisted switch governs the browser companion. Disable blocks new
reservations, launch, resume and authorization checks. Enabling changes the
epoch, so a claim from before the transition cannot authorize a later send.
A send already authorized by the native host can still deliver its matching
acknowledgement. Inspect held receipts before rearming. Settings that cannot
be read or validated block new browser dispatch.

Completion requires authenticated terminal evidence for every current job
link. Completed, failed and canceled jobs can provide that evidence. A running,
uncertain or missing receipt keeps the goal open. After an ordinary receipt
expires, its authenticated compact evidence remains usable if Veyl captured
it before expiry. Pause and cancel remain available during evidence recovery.

A foreground runner that finishes the reported work while a linked receipt
is pending records the turn and pauses. Inspect or wait for the job, then
resume and complete the goal using its current revision. A signed independent
review also requires the goal owner's linked receipts. Once they settle,
repeat review acceptance at the same unchanged revision. The original
independent review job and its signed result remain bound to that revision.
An authorized automatic review can wait for the pending linked receipt using
the existing managed deadline and receipt notification. Restart recovery
reuses the same signed review. Missing or uncertain linked evidence stops
automatic acceptance and requires reconciliation.

`--resume-on-restart` opts into same-boot recovery of the existing generation
and remaining budget. It does not permit automatic recovery across a host
reboot. Explicit `goal autonomy recover` takes the same goal ID, revision,
runner identity and confirmation; it reconciles existing state rather than
granting a new budget. Prepared/claimed crashes stop safely. Ambiguous
dispatches and interrupted signed receipts are held for inspection, never
replayed. In particular, the existing systemd scope launcher may not
initialize its worker before a gateway launch-boundary crash. A signed
successful turn is required to progress; an attached job ID alone is not
proof of successful initialization.

A managed goal pauses for independent review when its roadmap and acceptance
criteria are reported ready. The existing signed scoped-review prepare,
dispatch and accept protocol remains required. A reported blocker stops the
controller. Neither text evidence nor provider success alone authorizes
completion.

### Operator input and isolated preview

Managed turns can return a structured human question. The goal durably
blocks until the local operator answers the matching request. Answer and
resume uses the existing generation and unexpired budget, including after
same-boot restart. A revoked or expired run requires a separately confirmed
new budget. Answers provide context only, never new permissions. Stale,
replayed and wrong-request answers are rejected. Pause/cancel remain
available even if evidence verification fails.

From a normal user terminal:

```bash
P="$HOME/.local/share/veyl-development/candidates/autonomous-goals-20261209"
python3 -B "$P/source/tests/autonomy_preview.py" --binary "$P/evidence/answer-hardened/veyl"
```

Use the printed loopback dashboard URL and pairing code. The three disposable
goals demonstrate unattended turns, an operator question and cancellation.
Use the printed fixture runner path and hash. The question fixture expects
the answer `Use verified fixture`. Disable autonomy before Ctrl+C.
The private preview directory remains for inspection. No actual provider
call, production credential or production state is used.

### Confined offline adapters

A managed goal owned by an explicitly provisioned `veyl-model-*` Standard
principal can be started with `--confirm-confined-runner` instead of
`--confirm-native-runner`. The confirmations are mutually exclusive.
The principal has only goal and job-observation/cancellation grants, not
arbitrary command execution, native authority, upstreams, skills or extra
workspace roots. The approved executable must be inside the authorized
workspace; the operator confirms its digest. The signed job uses the existing
kernel sandbox and enforced resource scope, with no network or ambient
provider credentials. Admission rejects unsupported filesystem aliases and
protected roots. The dedicated worker revalidates the exact policy snapshot
before spawn and during execution; any policy change conservatively revokes
the active turn, even if the gateway has stopped. Recovery retains the
existing generation, limits and authority. The dashboard exposes this mode.
The configured independent reviewer remains distinct from the goal owner.

This is an offline adapter boundary, not an authenticated LLM integration.
The approved workspace is trusted to contain only data intended for the
adapter. A separate unsandboxed process with the same host UID is outside
the isolation threat model. Existing explicitly trusted native adapters
remain available under their separate native confirmation.

### Remaining gates

Authenticated Codex dispatch is refused: no enforceable hard token/spend
ceiling has been established for the installed CLI. The fixture adapter
also rejects preexisting credentials in its private home. Real provider
verification and enforceable provider-budget reservation/settlement remain
open. Offline fixtures consume no model credits; this is not a provider
budget implementation. Independent AGY acceptance and the full locked
regression gate remain required. No existing goal is enrolled automatically,
and no production deployment is authorized.


## Optional browser continuation preview

The separate browser-extension companion uses native messaging and explicit local goal/conversation enrollment. See browser-extension/README.md for preview setup. It supplies bounded prompts only; ChatGPT and authorized MCP tools own reasoning and execution. Do not use private provider APIs, credentials or quota bypass. Unknown delivery must be reconciled before rearming.


### Multiple browser conversations and explicit context rebind

The native browser ledger supports eight distinct explicitly enrolled goal/conversation pairs and bounded history. `goal browser bundle` produces an uninstalled native messaging wrapper/manifest bound to the extension ID. `goal browser rebind OLD NEW --confirm` preserves the original goal and budget after the previous conversation is stopped and settled. See browser-extension/README.md. No hidden-tab sends, automatic model selection or account usage interception. The subsequent bootstrap implementation supports opt-in fresh standard chats and checkpoint-based rotation.


### Fresh-chat bootstrap and Compact & Resume

Browser companion 0.2.0: `goal browser prepare GOAL --turns N --seconds N --confirm` produces a one-shot prepared ticket. An explicit popup launch reserves a turn and requires actual observed delivery before binding a new chat. `goal browser arm ... --compact-every N` enables checkpoint-gated automatic fresh-chat rotation; Compact & Resume is available in the popup. The new conversation inherits the original goal, deadline and remaining turns. Source intent is preserved until acknowledged; uncertain sends stop. An optional exact ChatGPT host permission is required for new-tab injection. No cookie/credential access, private endpoints, hidden-tab sends or account quota inference. Visible model/effort and limit warnings are advisory. See browser-extension/README.md and tests/browser_companion_preview.py for personal isolated acceptance. Prepared worker goals do not confer independent worker credentials. The combined browser-window integration and live signed-in acceptance remain open.


### Fresh-chat permission preflight correction

A normal or explicit compact request must pass the extension-controlled fresh-chat permission and settled-source preflight before Rust reserves a bootstrap turn. A missing or false preflight returns fresh_chat_permission_required without altering the ledger. Recheck before side effects; a post-reservation race remains uncertain. The popup distinguishes optional site access from ordinary continuation.


### Local dashboard browser orchestration

The paired local goal panel offers inspect, prepare, enroll and stop over /api/dashboard/goal-browser. Mutations require the existing local Origin and CSRF checks plus explicit confirmation, and share the exact CLI enrollment policy and locked ledger. It cannot dispatch native prompts, override uncertain sends, change configuration paths or authorize MCP tools. Archived source status reports goal_moved without granting actions.


### Prepared browser goal queue

The extension popup can explicitly discover eligible prepared goal enrollments through a bounded read-only native request. The exact popup is the only extension message sender allowed to list tickets. Selecting an item does not dispatch; launch and fresh-chat grants remain explicit. No new worker authority or model selection.


### Combined retention and browser regression checkpoint

CLI goal runner prints the same goal view as MCP goal_get, dashboard JSON parsing rejects duplicate keys before admission, and controller lock acquisition has a bounded 500 ms retry. Project-scoped browser rotation is rejected without a reservation and reports a distinct reason. TimeShift file-history rollover and age expiry are described in docs/development/TIMESHIFT.md. No changes to live permissions or deployment.


### Existing project chat controls

The local dashboard accepts an exact existing project conversation URL, validates the path and disables rotation by explicit operator choice. Project-scoped automatic fresh-chat creation remains unsupported; the extension never redirects a project conversation to an unrelated chat. A visible model/effort change parks local continuation until explicit start. Provider warnings are not retried. No inferred quota or automated model switching.


### Model continuity across standard-chat rotation

A settled source controller supplies a validated visible model/effort snapshot. The worker compares the source again after admission; the new tab checks the known values before editing or sending and before auto-start. Unknown metadata stays unknown. No provider selection clicks, durable cross-restart pin, or retry/refund of uncertain reservations. Project rotation remains disabled.


### Same-project browser rotation (supersedes earlier project limitations)

Canonical project IDs explicitly enrolled through local dashboard are pinned in Rust. Rotation requires exact visible same-project link preflight and destination route/receipt scope verification. Legacy and unrecognized project routes cannot rotate. No fallback to root, no private provider API, no new grants.

Worker acquisition uses an existing, separately authenticated Standard
identity. The goal owner can use an authorized static client or an active
OAuth grant family. The worker initiates the next, dispatch and
acknowledgement calls under its own grants. Browser tabs sharing an account
cannot establish independent worker authentication.


### Browser enrollment pause and capacity

A separate persisted pause flag stops future claim/check/launch authorization without resetting the enrollment. Exact already authorized receipt ACK is accepted while paused; resume is explicit and rechecks policy, goal eligibility, budget/deadline, uncertainty and global active-enrollment cap. Auto-start never resumes a pause. Paired local dashboard capacity 1–8 applies to unpaused, unexpired enrollments with remaining budget or an uncertain receipt; no provider-generation queue. Browser operations reuse bounded 500 ms goal-lock acquisition before state transitions, not a retry of Send.

### Optional concurrent automatic-generation admission (2026-12-10)

The local paired dashboard configures a separate generation limit (0 disabled,
1–8 enabled). Enable before the first automatic send; existing untracked
delivery records block enabling rather than guessing whether a generation has
finished. A slot is reserved atomically with the existing receipt and turn
decrement. Waiting admissions use a persisted monotonic FIFO sequence and
30-second observation lease, without reserving prompts or spending turns.
Only visible, settled eligible adapters retry queued automatic claims (1.5 s
interval); an explicitly launched prepared ticket must be retried by the operator.
Paused, stopped or expired waiters are excluded; a hidden or idle waiter loses its position after the 30-second lease.
A held slot is never expired by time, pause or stop. It moves with the exact
bootstrap receipt and is released only by a matching delivered user turn and
a fresh visible final assistant turn, or explicit paired local operator
reconciliation after pause/stop/expiry and inspection. No refund, new dispatch
or replay follows reconciliation. Disabling or lowering the limit below held
slots is rejected. These bounds apply only to Veyl-originated sends, not manual
provider conversations. Provider quotas/safety restrictions remain authoritative.
No additional permissions, dependencies or resident service are required.

The browser adapter handles same-document navigation using a current trusted
top-frame route and browser document ID when the message sender URL is stale.
Stale document IDs, foreign origins and unverified routes fail closed. The
extension never uses hidden provider state or private endpoints.

### Browser recovery timeline and missing ordinary receipt (2026-12-10)

The local paired dashboard exposes a per-goal projection of the bounded
128-event browser ledger. Events are atomically persisted with enrollment
changes, include monotonic sequence, timestamp, phase, remaining budget and
pause/stop/slot flags, and never include prompt text, message IDs, checkpoint
contents or policy hashes. Older diagnostic events roll out without deleting
delivery receipts or changing admission. The private browser snapshot bound
is 64 KiB. Legacy snapshots have no fabricated historical events. Last
transition age is not a provider generation-duration estimate.

Use the extension's Recover missing send receipt control after the old
controller has parked or the operator has explicitly paused and reopened the
enrolled chat. For an ordinary authorized Sending record, the host reconstructs
only the original fixed prompt and recorded turn IDs. The visible adapter
requires the exact latest user text, its unique ID, and its exact preceding
user/assistant identities in the same conversation/project. Missing,
different or ambiguous evidence changes nothing. Successful recovery
atomically acknowledges the existing receipt and pauses continuation. It
does not click Send, create a new receipt, refund turns or release a held
generation slot. Settlement is separate. Explicit resume requires the
existing admission gates and a new eligible checkpoint. This is an
acknowledgment-only recovery path, not automatic reload or retry of a
provider request. Bootstrap/rotation receipt recovery remains manual.

### Rotation receipt recovery and browser park diagnostics (2026-12-10)

An explicitly selected destination tab can now recover an already authorized
missing bootstrap receipt. The isolated adapter requires a visible first
user turn with a unique ID, no second user turn, and the exact fixed prompt
shape. It hashes that prompt locally and sends only the goal, receipt ID,
user ID and SHA-256 digest; the native host recomputes the fixed prompt.
The extension validates the current active top-frame conversation and
canonical project scope, rejects unknown routes and an active transfer.
Rust requires a matching BootstrapSending record, an unoccupied destination,
and the exact digest and project identity. It atomically archives the old
source and transfers the existing receipt, deadline, budget, selection
and held slot to the destination, then pauses. This grants no new send,
refund or automatic resume. If a normal ACK won the race, recovery does
not transfer again. The existing normal ACK replay is still idempotent.
An explicit matching settled-turn action releases a held generation slot.
Recovery evidence is advisory visible DOM, not independent provider-signed
proof; it never substitutes for MCP authentication or grant admission.

The browser adapter also reports allowlisted park reasons to the existing
bounded diagnostic timeline. Identical consecutive per-goal observations
are deduplicated; no raw provider text, credentials or arbitrary error
strings are persisted. The dashboard labels the reason as last reported,
not current provider truth. These diagnostics never grant or deny a send.
Automatic reload/reopen and broader model/worker lifecycle remain open.

### Explicit safe reload of a paused chat (2026-12-10)

The extension's Reload paused chat safely action requires explicit operator
confirmation and a known current standard/project conversation. The isolated
controller must be parked with no pending operation, held slot or draft.
It requires the visible final-turn copy control, a unique composer, no
streaming, pending attachment, dialog, alert or provider limit warning.
It reads the existing Rust enrollment and requires status paused, matching
project scope, and no waiting/held generation. It then rechecks the same
conversation, document route, composer identity, and final turn before
calling the current document's reload. It does not target an arbitrary tab,
send a prompt, clear a receipt, write provider selection or re-inject/start
the controller automatically. The operator must explicitly inspect and
resume. Unknown/busy pages, uncertain receipts and drafts fail closed.
This is an explicit settled-page reload, not automatic stuck-generation
recovery or reopening a missing tab. No Rust/manifest changes.

### Explicit reopen of a missing paused chat (2026-12-10)

The popup accepts an exact existing HTTPS ChatGPT standard or canonical
project conversation URL after explicit confirmation and existing optional
site permission. The extension worker validates the route, UUID and active
window, reads the Rust status for that enrollment and requires a matching
project scope, paused state and no uncertain/held/waiting receipt. It checks
existing matching tabs before and after the status request, and serializes
concurrent reopen requests for the same UUID in the current service worker.
Only then does it create a tab at the supplied URL. No new receipt, budget
change, provider API call, automatic controller injection, send or resume.
If already open, select the existing tab. The operator supplies the exact
URL; no project slug is guessed. Manual navigation races and provider
redirects remain possible; inspect the opened tab before resuming.

Provider model/effort observation in both the continuation controller and
fresh-chat bootstrap excludes message, conversation-turn, article and
markdown ancestors. Ambiguous visible controls cannot establish a pin.
This guards the existing observation boundary; no automatic selection or
pin update is added.

The fresh-chat and existing-chat browser adapters require a genuinely empty
composer before insertion. Modern exchange markers block blank-chat
admission; a shared exchange key is not a pair of independent receipt IDs.
Whitespace and unknown rich editor structure are preserved without a new send.

The browser companion can explicitly select an already open paused chat
in the current window after exact route, unique target, permission and
native state checks. This does not reserve a continuation or change any
goal state. It is not a general tab-management tool.

For a follow-up, add `--follow-up SEQUENCE` to a confirmed worker offer,
or enter the previous acknowledged sequence in the paired local dashboard.
Only the latest acknowledged retained assignment for the same worker and
current credential on this goal qualifies. The new offer has its own
sequence, claim and independently authorized optional job profile.
Lineage does not transfer permission or automatically replay prior context.

An independently authenticated worker can call `worker_inbox` with
`{"action":"history","goal_id":"<exact goal ID>"}` to inspect its own
retained assignment metadata under its current credential. This is a
bounded read of up to twelve records, not a claim or context replay.
It returns sequence, phase, profile presence and optional follow-up
lineage. History remains available after a goal pauses or is cancelled
while the owner and the worker's original credential remain authorized.
Unavailable, unrelated or revoked grants return empty history.
Discovery includes optional follow-up lineage and remains limited to
active offers.

A separately confirmed cross-window selection can activate an existing
unique loaded paused chat without navigation or reload. It requests
window focus only with verified source focus and reports unconfirmed
target focus explicitly. It does not reserve or resume a turn.
### Remote goal status events

A Standard OAuth client with the existing goal_get grant can open
one of two concurrent goal streams on the configured OAuth MCP URL.
Use an initialized MCP session. Send GET with Authorization: Bearer
<access token>, Mcp-Session-Id, Accept: text/event-stream, and
Veyl-Goal-Id containing the goal's 32-character ID. Other transports and
tools are unchanged.

Each goal_state event contains the goal ID, persisted state and update
time. The SSE id is the goal's decimal revision. Reconnect with
Last-Event-ID set to the last applied revision. A history_gap event
reports when more than one revision elapsed between snapshots. Read
goal_get for authoritative details. Old status snapshots and provider
transcripts are outside this stream's contract.

The stream rechecks the access token, credential family, mode, live
MCP session, goal grant and workspace. Refresh and reconnect with a
valid access token when needed. Revocation closes the stream, as do
shutdown, expiry and backpressure. A client can close its HTTP
connection to release the slot. Heartbeats carry no goal or client data.
Use the revision-fenced MCP goal controls for operator actions.

### Save a visible ChatGPT turn locally

Pause the enrolled ChatGPT chat and wait for the last response to settle.
Open the Veyl Goal Companion and confirm **Save latest visible turn**.
The companion uses the visible conversation, rendered text and provider
message IDs or visible conversation turn key. It stores a bounded copy
of the user and assistant text for local inspection. A saved turn
does not advance a goal or supply provider dispatch or completion
evidence.

Use **Read saved visible turns** in the paired local dashboard’s
session history. The gateway accepts up to 16 captures across its goal
store, with at most 1,536 UTF-8 bytes per side. Entries leave the view
after seven days. The next successful transcript mutation reclaims
expired rows. **Clear this goal’s saved turns** requires confirmation
of the current sequence and leaves other goals intact. A repeated exact
capture returns the recorded sequence. Different text for the same
provider identity requires review and preserves the retained copy.

The private transcript file is separate from goal execution and browser
receipts. Older production binaries ignore it on rollback, so preserve
the file with the goal directory. The capture covers text visible in the
active tab. Provider-generated attachments, hidden output and tool
payloads require their own capture paths and authorization.
