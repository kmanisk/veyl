# Veyl Goal Companion — candidate 1.5.1

Rust native host + Chromium Manifest V3 extension. ChatGPT supplies reasoning through
the existing separately authorized MCP connection. Veyl owns durable goals, checkpoints,
delivery reservations, deadlines and budgets. No Electron, npm runtime, inference API
key, account credentials, private provider endpoints or additional resident service.

## Install from a ZIP

Extract the companion ZIP into a permanent directory. In Brave, open
`brave://extensions`, enable Developer mode, choose **Load unpacked** and
select the folder containing `manifest.json`. Keep that path stable across
updates. Replace the extracted files there and use **Reload** on the
companion card. Verify the extension ID before registering the native host
as described below. Browser registration and goal enrollment are separate.

From the repository root, reproduce the ZIP with
`python3 -B scripts/package_companion.py veyl-goal-companion-1.5.1.zip`.
The packager refuses an existing output file.

## One-command isolated acceptance preview

From the candidate source directory, run:

```fish
python3 -B tests/browser_companion_preview.py --binary ../evidence/veyl
```

This starts a disposable loopback Veyl gateway, builds a private native messaging
registration, loads the exact unpacked extension in a separate Brave profile and presents
a clearly labeled local UI fixture. It does not sign in, contact ChatGPT or touch the
normal browser profile. Open the extension and select **Start + allow fresh chats**.
The fixture simulates two model responses and real MCP goal updates; after the first
continuation it rotates to a new conversation, preserving the goal and remaining budget.
A failed/unknown delivery stops. Close the isolated browser or Ctrl+C to terminate it.
The script has a 900-second upper bound. `--check` verifies the setup without opening a window.
The interactive window path still requires personal acceptance; the automated combined
test is blocked by the disposable Brave window API (no window returned).

## Integrated Veyl dashboard workflow

After the candidate gateway and extension have been registered against the
same approved configuration, open the paired **local** Veyl dashboard and
select Goals, then the existing client-driven goal. Its Browser continuation
panel lets the operator inspect the current enrollment, set finite turn and
time budgets, choose a rotation threshold, enroll a standard existing
conversation URL, prepare a fresh-chat ticket, or stop continuation. It uses
the same Rust ledger as the CLI and extension, not a separate job controller.
The operator confirms each new enrollment. An uncertain attempt cannot be
overridden from the dashboard. In the extension, explicitly start the enrolled
conversation or select Find prepared Veyl goals, select an actionable prepared
goal, and explicitly launch it. Manual ticket entry remains available. No automatic live login,
permissions change or production installation is performed by the dashboard.

Once a goal moves to a fresh chat, inspecting the previous tab shows
`goal_moved`, not a generic authorization denial. The old tab cannot send,
claim, or stop the new enrollment. The destination retains the original budget.

## Native registration for a separately authorized live setup

Do not register the candidate in a signed-in production profile until the exact
candidate is accepted. Load this directory as an unpacked extension in the selected
disposable Chromium/Brave profile and read the extension ID from its extensions page.

`veyl goal browser bundle /absolute/new/bundle EXTENSION_ID --config /absolute/disposable/clients.json`

This creates but does not install the wrapper and exact-origin manifest. Place the
manifest only in the selected browser's user-specific NativeMessagingHosts directory;
retain the exact executable and config. A new ChatGPT conversation must have access
to the same authorized MCP connection; a browser enrollment does not authenticate it.

For an existing goal and standard ChatGPT conversation:

`veyl goal browser arm GOAL CONVERSATION --turns 8 --seconds 1800 --compact-every 3 --confirm --config CONFIG`

Click **Start** for ordinary continuation; **Start + allow fresh chats** permits
automatic rotation in a selected visible standard chat. **Compact & Resume** requests
an immediate rotation after a settled turn and a durable checkpoint. The optional exact
ChatGPT host permission is needed to inject into the newly created tab. The extension
does not automatically transfer project-specific chats out of their project.

To launch an existing, separately authorized goal in a fresh conversation:

`veyl goal browser prepare GOAL --turns 4 --seconds 900 --confirm --config CONFIG`

In the extension, select **Find prepared Veyl goals**, choose the goal, then
select **Launch prepared goal**. Alternatively paste the returned ticket. The
Rust host reserves one send before the extension opens a tab. An exact observed user
message in a new conversation is required to bind that goal. This also supports
explicitly prepared worker goals; it does not create or elevate worker identities.
The distinct-client broker/reviewer protocol remains the authority for independent
workers and review. Same-family conversations are not independent reviewers.

Up to eight goals/conversations may be enrolled. The history is bounded. Each normal
continuation after the first requires a fresh durable checkpoint, and context rotation
uses a single turn from the original budget. The same goal ID and original deadline
survive rotation. Manual `goal browser rebind OLD NEW --confirm` remains available for
settled stopped conversations. `--loop` permits further meaningful improvements only
inside the original brief and finite budget. Inspect `goal browser status [CONVERSATION]`
and stop with the extension or `goal browser stop [CONVERSATION]` (omit ID to stop all).

## Safety and remaining limits

Only visible, unambiguous settled turns and empty composers are actionable. Stop does
not cancel independently admitted MCP jobs; an already-authorized external click may
race stop. An uncertain attempt is never automatically resent. No automatic background
tab focus rotation, provider approval clicks, private APIs, quota bypass or account
rotation. The popup reports model/effort only when visible provider controls expose
them and flags visible limit warnings; numeric account quota is deliberately unknown.
No automatic model/effort selection. Automatic rotation uses an explicit turn threshold,
not inferred context token counts. Browser markup is not a stable public automation API.
A UI receipt is not a signed model or MCP execution receipt. The provider's usage and
safety rules still apply. Live signed-in behavior, actual unattended tab creation on the
target profile, automatic worker dispatch, independent acceptance and exact operator
approval remain separate gates.

## Permission recovery

The popup displays whether optional fresh-chat site access is granted. Ordinary
continuation does not require it. When rotation is due, the extension preflights
the source tab and site access before the Rust host reserves a turn. A missing
preflight returns fresh_chat_permission_required without changing the enrollment,
budget or receipt. Select Start + allow fresh chats, explicitly grant access and
resume the enrolled goal. If the grant or source changes after reservation,
the existing uncertain-delivery policy still applies; inspect before rearming.
The prepared-goal input accepts a ticket UUID, not a model prompt.

## Prepared-goal queue

The exact extension popup can request a read-only list of already prepared,
actionable, nonexpired enrollments. It excludes stopped, in-flight, paused,
terminal, policy-changed, and otherwise inadmissible goals. It contains only
opaque goal IDs, tickets, remaining turns and deadlines. The list does not
create new authority or cause a model turn. Selection fills the ticket input;
an explicit launch and all normal Rust admission checks remain required.
No automatic independent worker assignment, browser login, model selection,
or use of private provider endpoints is performed.

## Project conversations

Existing enrolled project conversations support same-chat continuation. The extension does not rotate a project chat into an unrelated standard chat. If a configured rotation threshold is reached there, it reports project_rotation_not_supported without reserving a turn. Use a zero/disabled rotation threshold for project chats. Live signed-in behavior remains an independent acceptance gate.

## Existing project enrollment and visible model guard

The paired local dashboard accepts standard ChatGPT URLs, UUIDs, and existing project conversation URLs (https://chatgpt.com/g/g-…/c/…). Project URL enrollment requires rotation disabled in both UI and Rust. Project-scoped new-chat creation is intentionally not inferred from a URL; it remains unavailable until a verified provider UI path exists.

At each explicit start, the controller records only the currently visible model label and reasoning effort. If a known value changes or disappears, it parks before reserving another turn. If a reservation already exists, stop is requested and the existing receipt is retained. Visible provider-limit warnings park without retries. To resume after reviewing a changed selection, explicitly start again. Unknown metadata is not guessed. Automatic standard-chat rotation now carries the known source model and effort from the settled controller, checks them again after reservation and in the new tab before composer insertion and before Send, and requires matching visible selection before starting the destination controller. Unknown values use explicit empty-string wire sentinels, never guessed. A mismatch after reservation parks the run without refunding or automatically retrying the turn. A manually prepared goal has no previous model selection. This is an in-flight continuity guard, not a durable model pin across process/browser restart, explicit operator restart, or automatic model switching. No private endpoints or new permissions.

Known model/effort labels are now retained by the Rust enrollment on successful reservation; future starts and claims must match known labels even after browser/gateway restart. An explicit new enrollment resets the pin. No model selection clicks or unknown-value inference.

In Brave on Linux, press **Alt+Shift+V** in the selected chat to open the
companion. If Brave could not assign the shortcut, check
`brave://extensions/shortcuts` or pin the companion in the Extensions menu.

With an existing conversation selected, **Inspect open model picker** reads
visible choice labels, selection state and availability. If opening the
companion dismissed the picker, close the popup and open the provider's
model list within 15 seconds. In the current ChatGPT layout, open the
reasoning picker and select its current effort row, such as **High**, to show
the model list. Reopen the companion and inspect the captured
choices. To change a durable selection, pause the enrollment, choose the
desired model or effort in ChatGPT, then use **Pin current selection** and
confirm. When prompted, close the popup and open the model list within 15
seconds. Use **Inspect status** to confirm the result. The companion verifies the
current visible settled chat and exact project scope. The Rust host checks
the old pin and preserves the paused state, deadline, receipts and budget.
If the provider hides the selection or changes the picker layout, the
companion may decline to read or change the pin.

**Reopen in background beside active tab** opens the exact enrolled conversation
next to the active tab in the same window. It keeps the current tab focused
and leaves the reopened conversation paused. Resume explicitly when ready.

## Same-project rotation (supersedes earlier same-chat-only notes)

Canonical project URLs with g-p- followed by 32 lowercase hexadecimal characters and an optional display slug may opt into bounded rotation in the dashboard. The Rust ledger pins the canonical project ID. The settled controller must find one visible provider link to the same project home outside conversation transcripts; the extension rechecks the link, opens exactly that URL, verifies the blank composer and known model/effort, then sends once. No root-chat fallback. Unknown routes remain same-chat only. Missing or ambiguous links preserve the budget before reservation; later races remain uncertain. Cold provider project loads may fail closed; live ChatGPT remains unverified. Legacy UUID-only enrollment cannot enable project rotation without explicit re-enrollment.

## Independent worker workflow

Local Goals → Independent workers: inspect eligible workers and explicitly offer context or a configured bounded profile. Active OAuth owners can use the mailbox with a distinct Standard worker. The worker calls `worker_inbox` with action `next`, then uses the returned goal ID, sequence and claim for its authorized dispatch or acknowledgement. The local operator can cancel an open offer before it dispatches and send a new follow-up to the same worker. Browser goal tickets remain a separate same-owner workflow. Start any independent provider session with its separately approved connection.

## Pause/resume and active enrollment limit

The extension Pause control and paired local dashboard persist a pause separately from Stop. Start explicitly resumes a paused existing conversation after checking visible selection. Automatic destination start never removes a pause. Pausing preserves original budget, deadline, project scope, selection and receipts; already authorized sends may finish. Exact acknowledgements remain accepted, and uncertain receipts cannot be resumed or refunded. The local dashboard can set a shared 1–8 active-enrollment limit; lowering below the current count is rejected. Paused, stopped and expired entries do not occupy active slots. The retained registry is still bounded to 8 current entries and 16 history entries. This is not a provider-generation queue or a quota override.

## Concurrent automatic-generation queue

In the local dashboard, inspect chat capacity and set Concurrent automatic
generations (0 = disabled, 1–8). Enable before first automatic send; existing
untracked receipts require review. Visible settled chats wait FIFO and retry
only admission, never a send. Waiting entries spend no budget; inactive waiters
lose priority after 30 seconds. A slot survives pause, stop and restart, and
moves to the new conversation on exact rotation ACK. A matching final turn
releases it, including the last budgeted turn. Use Reconcile settled generation
in an enrolled tab if its controller was parked. For unresolved cases, pause
or stop, inspect actual provider state, and explicitly reconcile the slot in
the paired local dashboard only when the generation has ended. This releases
capacity, not the reserved turn or uncertain receipt. Prepared ticket launch
must be retried explicitly if queued. Manual provider sends are not counted.

## Recovery and recent transitions

Inspect browser status in the local dashboard for the durable reason, phase,
last transition age and bounded timeline. For a missing ordinary send
receipt, reopen the enrolled conversation after the previous controller is
parked and select **Recover missing send receipt**. Veyl checks the visible
latest user message against the fixed original prompt and exact preceding
turn IDs. A successful receipt recovery pauses continuation and preserves
the existing budget and generation slot. Reconcile settlement separately;
resume only when the checkpoint and policy allow. A missing or ambiguous
message never authorizes a retry. Rotation receipt recovery is not automatic.

## Recover a missing rotation receipt

If the actual destination was created and its first user message delivered
but the transfer receipt is missing, select that destination tab and click
**Recover missing rotation receipt**. Veyl validates the exact visible
original prompt via a local digest, the destination route and project, and
the outstanding Rust authorization. It transfers the receipt and pauses.
No second prompt is sent; drafts and the original budget are preserved.
If proof is absent or ambiguous, nothing changes. After recovery, inspect
the settled generation and explicitly resume only if authorized. The
dashboard's recent timeline now also shows allowlisted last-reported
browser park reasons. This is not a live provider-status API.

## Safe paused-chat reload

Pause the enrolled chat, wait until its controller and generation settle,
and use **Reload paused chat safely** after confirming. Veyl checks the
paused Rust enrollment and exact visible current page twice, refuses any
draft/attachment/alert/streaming or held/uncertain receipt, and reloads
only that document. The controller is not restarted automatically.
Inspect the page and resume explicitly. A missing or unknown page still
requires manual recovery; provider warnings are never bypassed.

## Reopen a closed paused conversation

Paste its exact existing ChatGPT conversation URL into **Reopen paused
chat**, confirm and grant the optional ChatGPT site access if necessary.
The worker checks the Rust paused enrollment, exact project scope, no
held/uncertain/waiting receipt, and whether a matching tab is already open.
The tab opens without restarting the controller or sending a message.
Inspect the page before explicitly resuming. No guessed project routes.

## Provider selection evidence

Model and reasoning controls are accepted only when uniquely visible outside
conversation/markdown content and turn wrappers. Unknown or ambiguous
controls are not guessed. The same check is used during fresh-chat
bootstrap. This does not yet switch models or update a durable pin;
provider-specific visible controls and signed-in acceptance remain open.

For **Reload paused chat safely**, Veyl requires the same exact settled
conversation and a completely empty editor. Spaces, draft lines and
attachments prevent reload. Inspect or finish the draft in ChatGPT first.
The conversation stays paused after reload.

Fresh-chat bootstrap and ordinary continuation also treat whitespace-only
drafts and unknown rich editor structures as nonempty. Existing modern
exchange markers are not blank-chat evidence. This is a refusal guard, not
support for automatic sends on the newer provider shell.

**Select existing chat in this window** selects a unique already loaded
paused enrollment at the exact URL. It leaves the existing document and
draft intact, without reload, navigation, injection, or automatic resume.
Duplicate, missing, pending, discarded, or other-window targets are refused.

**Select existing chat across windows** is a separate confirmed action
for a unique loaded paused chat. It activates the tab within its existing
normal window without moving or reloading it. A window-focus request is
made only when source focus is verified; if the browser/compositor does
not confirm target focus, the popup reports that the tab was selected but
the operator must switch windows manually. No automatic continuation.

**Collect picker views** starts an explicit, read-only observation window
for up to 30 seconds. Open and browse the provider's visible picker
sections, then return to the popup and select Collect picker views again.
It retains up to eight distinct snapshots of up to 24 visible radio
options each. The result is single-use and expires 45 seconds after
starting. It is not a complete model catalog, does not switch or pin a
model, and never queries hidden provider APIs. Changing tabs clears an
active collection; navigation away from the observed route invalidates
the result when detected. Only use the existing explicit pin action
to save a manually selected model for a paused goal.
