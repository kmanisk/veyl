# Local administration dashboard

Set `"admin_listen": "127.0.0.1:7332"` in the private client configuration.
Omit it to leave the admin listener disabled. Restart the gateway after
changing the listener. The HTTP process prints `ADMIN_HTTP_LISTEN` separately
from `MCP_HTTP_LISTEN`. A port of zero selects an available local port.

```sh
mcp-gateway http --listen 127.0.0.1:7331 --config "$config"
mcp-gateway dashboard pair --config "$config"
```

Run the pairing command from another terminal and open
`http://127.0.0.1:7332/dashboard`, substituting the printed admin address.
Enter the code in the pairing form. A code expires after five minutes,
replaces any outstanding code and can authenticate one browser session.
Keep it out of shell history, chat and copied browser URLs.

The dashboard shows active MCP calls, sessions, TCP connections, current modes and grants, gateway
CPU and RSS, per-client job history, bounded logs and recent verified audit
events. Refresh reads current data from the gateway. The first CPU sample
requires a second refresh. Job cancellation and changes to skills or upstream
servers require an explicit confirmation. Execution mode changes stay in
the trusted local CLI. Credentials and user configuration are excluded from
dashboard responses. The configuration and protection panels show a
redacted summary of service and route status, YOLO state-layout
validation and configured path rules. They have no policy-editing controls.
Standard and YOLO appear with the client's enabled state.
The client view lists effective tool names after preset and denial resolution.
Job logs are visible to the paired operator and may
contain sensitive output written by the job itself.

The sidebar switches between individual views. Arrow keys navigate focused
tabs; / focuses the Activity or Jobs filter. The theme button selects
system, dark or light. Details buttons open JSON dialogs. Live refresh is automatic while the browser is visible; Activity and Jobs refresh every second, gateway status every five seconds, and the selected diagnostics subsystem every ten seconds. Hidden tabs stop polling. No refresh checkbox or manual Inspect action is required. Job rows
show creation timestamp, status, owner, directory, profile and (for new
receipts) executable and measured job duration. The runner measures job
duration from sandbox launch through supervision using a monotonic clock.
Older receipts and jobs that never reached supervision have no execution
duration. Raw command arguments are excluded from receipts.

## Activity and security audit

The authenticated `GET /dashboard/api/activity` endpoint returns
`active_calls` and a newest-first `events` array. Every admitted MCP tool
call has a unique process-local `call_id`, one row, a wall-clock Unix timestamp
for display, and a monotonic duration in milliseconds. Concurrent identical
requests and calls on the same durable job have separate IDs. Activity starts
with dispatch, ends with the RPC result, and records HTTP timeouts and dropped
connections separately. A canceled or timed-out RPC may have started a durable
job or left a bounded worker finishing the original operation. A successful
job status or cancellation request can report a canceled or failed job.

Activity retains up to 32 active calls and 128 completed calls in memory.
The optional Funnel admission filter adds up to 32 recent authentication
outcomes. Their durations are blank. Summaries use fixed operation labels and
omit raw argument values, arbitrary tool names, request paths and responses.
The separate verified audit view reads the durable ledger. It has no MCP call
IDs or reconstructed durations. Activity clears when the gateway exits.

Open the terminal monitor with `veyl monitor`. Its native full-screen view
uses 1–7 or Tab to switch views, arrow keys or j/k to navigate, p to cycle
clients, / to filter Activity and Jobs, Enter for Activity command/target details (d toggles full JSON), or JSON details on other tabs, l for logs,
x then y to cancel a selected job, and q to exit. Click tabs and data rows
with a mouse or use the scroll wheel. Esc closes details or clears filters.
Press f to toggle Funnel admissions or a to open the separate security ledger
while viewing Activity. Times render in local AM/PM. The browser uses its
configured timezone and the TUI uses system timezone rules (or `TZ`), including
historical daylight-saving transitions. JSON retains Unix timestamps.
Activity and Jobs refresh every 500 ms in the terminal (and Activity refreshes
every 1 s in the paired live web view); elapsed values preserve millisecond
precision (`42ms`, `1.234s`, `1m02.345s`). A running job exposes `live_elapsed_ms`
only with a live verified runner in the matching boot/time namespace; final
`execution_duration_ms` remains separate. Local tracing can also show bounded
target paths (`target_preview`) for file tools, never file contents, patch
bodies, or responses.
Scripts can use `veyl monitor --view activity`, `--view audit`, or `--view health`. The local trace control is available from both Activity and Jobs. A successful job-launch trace is correlated with the actual returned job ID and owner; job rows and JSON details can show the captured command or profile while that trace is active. Historical jobs without a captured launch, expired traces, and configured profiles without caller-supplied argv cannot supply exact command arguments. Raw traces remain explicit, local, single-session, bounded, and expire after ten minutes; they are never stored in the durable audit.

## Marketplace and custom integrations

System diagnostics is a paired-loopback-only view. Opening it or changing the subsystem automatically loads a bounded read-only snapshot. Summary cards show key values; Raw JSON retains the complete structured result. No diagnostics run in hidden views or wake suspended GPUs. Skills provides aligned search, import, and per-client grant controls.

Marketplace is a bundled 106-entry metadata snapshot derived from
BridgeDev's MIT-licensed catalog, with attribution in
`src/http/dashboard/marketplace-LICENSE.txt`. Search and filter by
category, type, maintainer, platform and matching registered ID.
Browse 20 entries per page and inspect source, version and requirements
in Details. Browsing is read-only, offline and does not launch providers.
Registration status is an exact ID match, not proof of provider identity
or compatibility. Custom opens the existing registration form for an
operator-reviewed executable or supported HTTP endpoint. Extensions shows
configured providers, explicit health probes, discovered tool names and
existing per-client grant/revoke operations. Skills retains validated local
package import and instruction reading.

The verified Marketplace installer supports pinned REA and Rust Anything runtime bundles, without running package lifecycle scripts or mounting arbitrary host Node package trees. Inspect the provider's installed version and probe its tools before granting them. Use the Workspace folders editor in Configured providers (also linked from Custom) to select a client and provider, enter an absolute local directory path, choose existing-client-root or explicit provider-only scope, and grant or revoke read-only access. The provider-only grant is pinned to the directory identity and does not change native client roots or execution mode.

REA workspace access supports Python bytecode and Rust binary inspection; Rust Anything supports repository analysis. These calls project bounded, selected regular files rather than recursively mounting a host directory. Arbitrary custom providers retain bundle-only access until a reviewed path schema is supported. Folder mutations require a paired local dashboard and explicit confirmation; remote dashboard folder mutations are denied. CLI equivalents are `veyl mcp-servers workspace-folder CLIENT ID ROOT` and `veyl mcp-servers unworkspace CLIENT ID`.

Optional local command tracing: on the Activity tab press t and confirm with
y, or use the local dashboard's Capture button. The trace captures supported
HTTP command, job and diagnostic tool arguments and actual tool results,
client identity and elapsed milliseconds. It is RAM-only, limited to 24
calls and 8192 serialized bytes per argument/result value (oversized values
are replaced by an explicit omission marker). It expires after ten minutes,
is bound to the paired loopback operator session, requires CSRF proof, and
is unavailable via the private remote dashboard. One timer clears raw data at expiration. A call's Details action fetches a fresh matching trace record by call ID. While explicit local tracing is active, list refreshes may retrieve bounded trace previews; otherwise they request metadata only.
Stop or clear with t or the dashboard button. Normal monitor quit and dashboard
sign-out clear their trace. Command output may include sensitive data.
No raw transport credentials, file-tool payloads or upstream payloads are
captured. Historical commands cannot be reconstructed from hashes.

The terminal interface inherits the current terminal foreground and
background. Thin, dim panel borders and footer separators organize the
views; palette-based accents identify the active tab and outcome text.
Success (including jobs exiting zero) is green, failures and nonzero exits
are red, running calls cyan, and starting/canceled/uncertain states amber.
Intent records remain neutral. Selection uses a cyan marker and bold text
without replacing semantic colors or painting the terminal background.

The admin listener uses exact Host and browser Origin checks, a single-use
hashed pairing verifier, an eight-hour in-memory session, SameSite=Strict and
HttpOnly cookies scoped to the dashboard, and a session-bound CSRF token for
privileged POSTs. Sessions are invalidated on sign-out and gateway restart.
The page loads its script and stylesheet directly from the gateway under a
strict CSP. The local operator should open it from a trusted browser profile
and keep the listener off reverse proxies and tunnels. Browsers scope cookies
by host and path, so other loopback services on the same IP are part of the
local browser trust boundary.

An explicitly configured admin listener can report an unavailable ledger.
In that startup state all dashboard operations and MCP admissions return an
unavailable response. Inspect the ledger locally and restart after recovering
it. The daemon never weakens audit checks to admit operations in that state.

The local Goals tab shows persistent progress, associated job logs and lifecycle
controls. The dashboard’s status check reports live audit availability. Use
the audit view or `veyl audit verify` for ledger verification. See [Goals](GOALS.md).

In **Goals**, open **Inspect grouped project chats** and choose **Related
folders** for an enrolled project. This editor uses the enrolled owner's
explicit Standard workspace roots. A saved folder becomes unavailable if
its approval is removed or its directory identity changes. Remove an
unavailable entry before selecting a replacement. Saving updates local
organization metadata and leaves filesystem tool grants and the provider
conversation untouched. Projects spanning distinct owners or workspaces
cannot share a related-folder list.

Open a goal and select **Inspect schedule** to see its stored due time and
current occurrence state. **Cancel pending schedule** requires confirmation
and the current schedule snapshot. If another action changes or claims it,
inspect again before retrying. Claimed work uses its existing goal and job
controls. Schedule creation and due dispatch still use the local CLI.
Disabling autonomy holds eligible pending occurrences and fences claims that
have already been prepared. An admitted scheduled job waits for changes to
its goal state, autonomy settings or signed receipt within the existing
run deadline. The job controller cancels the job when autonomy is disabled
and retains its receipt. A pending
occurrence can run after re-enabling autonomy if it is within its approved
window. An expired occurrence is recorded as missed. A held claim requires
operator inspection.

The Clients view shows bearer and OAuth connections in the same list. Use
the Grants action to open and search individual categories. YOLO, revocation
and the default for future approvals require local confirmation. The default
preselects the consent mode and does not change existing grants. OAuth
registrations that have been approved but have no recent MCP session show as
Authorized.

In the TUI use Tab or 1–8 to select a view, j/k and g/G to move, / to filter
applicable lists, s to reverse the order, and Enter for full details. The Jobs
view reserves room for the command and duration, with a short ID and the full
value in details. Press l for logs, x to confirm cancellation, and p to change
the selected job client. In Clients, Y/S/X select native YOLO, Standard or
revocation. In Upstreams, p probes the selected provider and opens its
capability details. Goals shows the roadmap, evidence, runner iterations and
job links with P/R/C for pause, resume and cancellation.

### Reusable worker families

Inspect eligible workers in a pending/running goal. In **Reusable worker
families**, enter a name, comma-separated existing distinct Standard
worker client IDs, and concurrent assignment limit (1–3). Explicitly
confirm Save. The reservation applies to that goal's owner and workspace
across goals. Enter task context and select **Offer to idle family
member** to create one ordinary authenticated worker offer. Explicit
follow-ups still use the direct worker selector and sequence. Direct
offers respect the family reservation and capacity. An idle family can
be edited or removed with a fresh inspection; credential rotations
require explicit rebinding. The limit concerns assignments, not arbitrary
jobs or provider sessions. No provider account or permission is created.

### Retained browser event replay

Open a client-continuation goal and select **Read retained events**.
**Read next event page** advances the exact decimal cursor, including
after a gateway restart. Pages contain at most 16 displayed events
from the existing globally bounded 128-transition ledger; a retention
warning means older history might be missing. The paired-local GET
endpoint is `/api/dashboard/goal-browser?view=events&goal_id=ID&after=0&limit=16`.
Its response includes exact `next_after`, `high_watermark`, and
`retained_from` decimal strings, `has_more`, `history_gap`, and scoped
event rows. Cursor zero starts at retained history, not necessarily the
first historical event. This is a read-only diagnostic view; no
automatic polling, provider transcript, SSE or send authority.

### Live browser transitions

Within a client-continuation goal, **Follow live events** opens a paired
local SSE connection and **Stop live events** closes it. Reopen explicitly
to resume the last cursor for the goal. The API uses
`/api/dashboard/goal-browser/events/stream?goal_id=ID&after=0&limit=16`
(or the dashboard-prefixed equivalent). A valid `Last-Event-ID` header
resumes after the exact decimal cursor. Events are `browser_transition`,
`cursor`, `history_gap` and `end`. At most four live streams are admitted.
Only existing retained browser transitions are published; no provider
transcript or control authority. Logout, shutdown and bounded lifetime
end the stream. Goal panel replacement or navigation closes the UI
connection; the retained history remains available.

### Session history

Select **Inspect session history** in a goal to read a bounded coherent
snapshot of native iterations, worker assignment metadata, current and
archived browser enrollment, retained browser transitions, linked jobs
and checkpoint times. The paired-local endpoint is
`/api/dashboard/goal-session?goal_id=ID`. Each source returns at most
16 rows, with exact decimal revisions/cursors. A recorded active
iteration or retained receipt summary does not establish live execution
or independent receipt verification. Browser events retain their
existing gap indicators and cursor replay path. The snapshot has no
raw messages, tool outputs or authority to act, and is refreshed only
by explicit inspection.

**Show chronological events** orders up to 32 retained goal creation,
checkpoint, native iteration and browser transition records by recorded
time. Ties retain sequence order within each source. Older untimed
worker assignments remain in the grouped history view. The timeline
contains metadata and uses the same paired-local access requirement.

### Queued operator input

Inspect an existing browser enrollment, enter up to 2048 UTF-8 bytes
and select **Append operator input**. Each enrollment can hold up to
eight inputs, bounded further by its remaining turns. Appending
requires local confirmation and only changes the queue. The existing
authorized claim takes the next input in order. Veyl retains the
exact prompt for receipt recovery.

After the goal revision changes, review the goal and select
**Confirm remaining inputs** to authorize them on the current revision.
Use **Cancel next input** to remove the first unsent item. The paired
dashboard API also accepts `cancel_at` with a zero-based index at the
inspected revision. Uncertain sends must be reconciled before editing.
Rotation or rearming carries no queued input to a new enrollment.

## Phone notifications

Notifications start disabled. Configure ntfy or Telegram as the local
operator. The default policy sends generic status notices. A completed
provider turn uses elapsed time from its first signed gateway request. A
standalone goal uses elapsed time from creation, and a managed goal uses the
finished iteration's elapsed time.

Use `veyl notifications status --config PATH` to inspect settings and
delivery counters. Pass a JSON settings patch on standard input to
`veyl notifications configure --confirm --config PATH`. Supply the ntfy
destination under `ntfy` with `enabled`, `server`, `topic`, and an optional
`token`. Telegram takes `enabled`, a bot `token`, and a numeric `chat_id`.
The response shows whether a token is configured. Use a null token to remove
it. The registry is owner-only, adjacent to the gateway configuration.
ntfy bearer authentication requires HTTPS or an exact loopback destination.

Quiet hours use the machine time zone and wrap across midnight. Automatic
delivery allows one successful notice per kind and session in 120 seconds
and up to 20 per rolling hour. A failed POST leaves those allowances
available. With `only_when_away` enabled, Veyl checks the Linux login session's
idle hint. When that hint is unavailable, Veyl uses recent local dashboard
actions as a presence signal. `veyl notifications test --confirm --config PATH`
sends a generic test immediately through the configured destination.

The paired local API is `/api/dashboard/notifications`. GET requires the
paired cookie and CSRF token. POST additionally requires the exact dashboard
origin and `confirm: true`. Actions are `configure` with a `settings` patch,
`test`, or `remote` with a `command`. The commands are `status`, `pause`,
`resume`, `stop`, and `deny`. Goal mutations require `goal_id` and
`revision`. Denial uses the opaque `request_id` returned in the pending
request summary. A denial resolves the inert request without executing its
command. The same controls are available through `veyl notifications remote`.

## Independent provider workers

The companion's prepared list includes worker starts and wakes after an
authenticated `agents` call. Select the entry and launch it in the chosen
browser window. A start opens a new conversation. A wake opens or focuses
the worker's existing conversation and sends the pending message there.
The native host records the claim before allowing a send and binds the
observed receipt to the worker. A sleeping worker releases its active slot,
and the 400,000-token ceiling makes its next finish permanent.
