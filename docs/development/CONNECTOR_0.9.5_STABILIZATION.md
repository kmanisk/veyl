# Veyl 0.9.5 connector stabilization

Base commit `782a3c2e95cb991cc1145e2229941cf791e10812`. Isolated preview
ELF SHA-256
`216f6e418882fa1cd5234ecf65bd5edd26ca0d1ede3130f4aa52eba2e2895823`.
The production binary and policy were left in place.

## Live results

The connected Veyl app returned the existing probe with its final LF.
A second fixture included leading and trailing spaces, a tab, CRLF, a
blank line, multibyte UTF-8 and two final LFs. The app text matched the
disk bytes after UTF-8 encoding. The SHA-256 is
`b9357ca384e70a7e82ae899b8d05607e5bc56c93e217f1dc5a6fc9859a356f19`.
The original reported loss was not reproduced at the app tool-response
boundary. Display or downstream handling in the original interaction
remains unverified. No read serialization change.

The fixture skill under the approved `~/veyl-test/.agents/skills` root
appeared in `list_skills` and loaded with its frontmatter and final
newline. The initial empty listing preceded creation of this fixture.
Raw read, skill and sanitized tool inventory observations are in
`../live-observations.json` relative to the worktree root.

The live persistent YOLO connection returned 81 authorized core names
from `system_info`. The surfaced core set matched exactly. The remaining
18 built-ins are excluded by OAuth mode or tool availability rules:

- `read`, `find`, `project_checkpoint`, `worker_inbox`, `review_run`,
  `batch_read` and the three `cos_*` mutation/command forms depend on
  local admission and, where applicable, managed Standard capabilities.
- `update_plan`, `session_finish`, `usage`, `agents`, `ask_user_to_run`,
  `user_request_status`, `exec` and `save_image` depend on scoped
  provider-session or signed-turn capabilities.
- `view_image` needs the Standard workspace image admission path.

The native persistent OAuth YOLO policy exposes enabled upstreams
server-wide. Enabled Node-utils and its `ungranted_check` therefore
match the existing policy. Standard OAuth supports an exact upstream
map. Static clients with exact maps retain those restrictions under
both Standard and YOLO, including revocation within an existing
session. Native OAuth YOLO does not expose a per-tool deny list.
No live grant or token was revoked. Changing native OAuth grant
semantics would require a policy decision and migration.

## Corrective candidate

Describe the single `target` / `replacement` form and ordered
`edits` array using `old_text` / `new_text` in discovery. Document
exact whitespace matching, empty replacements, checksum guards
and dry runs. Comparison of all 99 embedded schemas verified that
only edit_file descriptions changed. Validation keywords and action
bindings are identical.

The published ELF passed raw UTF-8 equality and failed the new schema
description assertion. The candidate passed the same regression,
including both actual edit forms. Product 10/10, upstream activity
4/4, OAuth upstreams 3/3 and unified lifecycle 6/6 passed with zero
skips. The upstream activity suite now asserts live revocation of a
statically authorized YOLO tool through direct and wrapper dispatch.
Existing locked tests were left intact.

## Startup and reconnect

The prior authenticated transactional deployment receipt recorded a
successful 4.37-second upgrade, with both listeners owned by the new
gateway at 3.878 seconds. The intermittent timeout's cause remains
unconfirmed. The possibility of pre-bind managed readiness taking
longer than the updater probe is documented in the release staging
record. No evidence justifies changing that deadline or rollback.
The live service remained active without a restart during this review.
The existing connection was usable. Reboot and reconnection after a
reboot require the separate authorization specified by the owner.
