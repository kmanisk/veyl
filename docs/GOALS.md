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

The worker calls `worker_inbox` with action poll, goal_id and sequence; it
receives a persisted claim. A subsequent ack with the same goal_id, sequence,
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

Ordinary OAuth jobs have bounded per-owner retention. Linking a job to a
manual goal does not currently pin its signed receipt, so a retained goal
can reference a job removed by retention. Existing continuation and scoped
operation pins protect their own pending receipts but are not general
goal-evidence retention. Autonomous evidence-gated completion must preserve
or atomically capture verified receipt evidence before eviction, with a
bounded storage policy. Missing receipts are not successful evidence.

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

### Remaining gates

This candidate supports explicitly trusted native adapters only. The existing
Codex adapter example was tested with a fake CLI, not a real authenticated
provider invocation. Dedicated least-privilege MCP identities and a confined
model adapter, provider cost enforcement, structured human requests and
approval-triggered resumption, automated independent-check orchestration,
and generic ordinary-job evidence retention remain open. No ChatGPT web
adapter, automatic privilege escalation or provider spending was added.
No existing goal is automatically converted to managed autonomy.
