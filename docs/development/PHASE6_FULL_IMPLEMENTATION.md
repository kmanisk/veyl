# Phase 6G–6J implementation handoff

This candidate contains source for recurring goals, discovery and operations on
explicitly scoped projects, signed workspace artifact delivery, and dedicated
Codex home provisioning and preflight. Compilation and exact-binary tests are
pending. Browser control, Wayland portal capture and input, and real provider
qualification remain open.

## Recurring schedules

Use the existing local `veyl goal schedule create` command with the first
`--at UNIX_SECONDS`, `--every SECONDS`, `--count N`, `--missed skip`, and
`--confirm-schedule`. Supply `--grace SECONDS` shorter than the interval. The
interval is at least two seconds, the count is 2–128, and the final start is
within 366 days. The source goal must be a fresh revision-one template. Existing
`tick` and `tick-next` invocations process at most one occurrence each. A tick
can record expired slots as skipped. It never dispatches a backlog of expired
slots or shifts the series anchor. Existing timer provisioning remains local.

`src/goals/schedule.rs` records the random occurrence identity under the signed
registry lock before creating an occurrence goal. Publication uses the
existing update lock and an additional reader fence in `src/update_cli.rs`,
advertised by `src/platform/linux/cli.rs`. One-shot-only registries retain
their original JSON fields and marker. `src/goals.rs` shares the existing
goal creation, validation, and publication path with the recurring dispatcher.
Each admitted occurrence gets its own goal and job identities. The source
template and pinned runner are rechecked, and the original owner's current
workspace and grant revision must authorize dispatch. `src/goals/runner.rs`
exposes the existing iteration outcome for the recurrence decision.

The claim is durable before goal publication and runner preparation. A process
loss after any of those boundaries holds the series. An unsuccessful or
uncertain runner outcome also holds it. The series can be cancelled while
pending. An active occurrence uses the existing goal and job cancellation
controls. A crash can leave a fresh pending occurrence goal, or an admitted
job with independently recoverable receipts. Neither restarts automatically
from the schedule. The schedule claim, fresh goal audit record and durable
job receipts provide the inspection path. Eligible series share the existing
goal registry capacity and fail closed if it is exhausted.

## Remote project scopes

`src/inspection.rs` projects each Standard client's canonical operator-approved
`extra_roots` into `project_context {"discover_projects":true}`. The limit
is the existing 16 explicit roots, sorted by path. New absolute-path project
context, directory listing/tree and file metadata calls select only a root
currently approved to that client, re-open and compare its identity, then use
the existing bounded inspection implementation. No root scanning, implicit
home scope, or project grant is derived from YOLO or FULL. Root discovery
excludes filesystem root, home and its ancestors, and protected roots.

`src/http/mod.rs` advertises discovery in the authenticated tools catalog and
adds audit intent/outcome and identity checks for existing scoped absolute
`read_file` operations. Each operation still needs its own tool permission.
Descriptor-relative operations preserve underlying no-symlink, no-cross-mount
and regular-file link checks. Root removal revokes discovery and selection on
the next admitted policy snapshot. The implementation covers projects on the
Veyl host through the existing remote MCP connection. SSH and other external
host backends remain outside this implementation.

## Provider images

An explicitly granted native Standard `view_image` call can specify
`path` and `provider_artifact_sha256` in the exact signed request body.
`src/http/mod.rs` publishes that field for enrolled clients with the
prerequisite grants. Unsigned attempts, nested calls and incompatible modes
fail closed. Ordinary `view_image` and `save_image` continue through their
existing paths.

`src/http/provider_turn.rs` uses the existing signed provider lease and
revocation checks. It requires the enrolled signing key, client and transport
binding, valid request sequence, approved workspace, `view_image`,
`project_checkpoint` and `read_file`. It records audit intent and outcome
and checks expiry and cancellation before retrieval and before response
delivery. An in-flight image worker has its existing hard deadline.
`src/tools/image_view.rs` copies at most 512 KiB from a singly linked regular
file into a sealed descriptor, checks the exact SHA-256, validates content in
the existing isolated decoder and emits a canonical MCP image content block
for PNG, JPEG or WebP. The signer approves those exact bytes and relative
path. There is no URL, redirect, endpoint, ambient credential lookup,
or provider download service. An integration must first make the artifact
available in the explicitly approved workspace.

## Codex homes

`examples/codex_goal_adapter.rs` adds these local invocations:

```sh
"$VEYL_CODEX_ADAPTER" --provision-home "$PRIVATE_CODEX_HOME" --confirm
"$VEYL_CODEX_ADAPTER" --preflight "$PINNED_CODEX" "$PINNED_SHA256" "$PRIVATE_CODEX_HOME"
```

Provisioning creates a new owned canonical directory with exact mode 0700
under a canonical operator-owned parent without group or other write access.
Existing paths, aliases and the default `.codex` name are refused. Preflight
verifies the pinned executable and checks the dedicated file-based login in a
cleared environment with bounded execution and suppressed subprocess output.
After separate operator sign-in to that home, prefix the established adapter
turn arguments with `--authenticated` to require preflight at each turn and
force the file credentials store. An authentication failure returns a held
goal result. The real provider login and one authenticated turn remain
operator-dependent and have not been performed. The new fixture exercises
preflight refusal and process/environment boundaries only.

## Browser and Wayland gaps

The local read-only CDP discovery and local Sway tools remain available as in
the parent. Browser MCP control still needs a private, operator-owned CDP
companion transport and a broker to bind read/control grants to targets and
navigation generations. The parent localhost discovery endpoint does not
establish process or profile ownership. A disposable browser with a browser
debugging pipe is a possible transport. Its descriptor handoff, lifetime and
target invalidation need implementation and real isolated tests before
exposing MCP grants. [Chrome DevTools Page protocol](https://chromedevtools.github.io/devtools-protocol/tot/Page/)

Wayland MCP control still needs a session owner for the actual XDG portal
request/response and Closed signals, plus bounded acquisition of frames from
the portal-returned PipeWire remote and control on the consented stream. The
current dependency set has no portal or PipeWire client. For review, the
Linux-only helper's minimum direct dependency proposal is
`ashpd = { version = "=0.13.13", default-features = false, features = ["tokio", "screencast", "remote_desktop"] }`
for consent and session lifecycle, and `pipewire = "=0.10.1"` for the
consented stream. The helper API, safe frame mapping and dependency cost
remain unverified. No dependency or install change is included. Actual
operator portal interaction remains pending.
[XDG RemoteDesktop](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html),
[ashpd features](https://docs.rs/crate/ashpd/0.13.13/features),
[PipeWire bindings](https://docs.rs/crate/pipewire/0.10.1)

## Verification and remaining gates

The Rust engineering guidance and domain routing were read with the local
Rust Skills checkout pinned at `0e94a9e517cb2539bfd30694f5d785f610c27374`.

Guarded `check --locked` and `check --offline --locked --all-targets` both
stopped before Cargo with `OSError: [Errno 30] Read-only file system` at
`/home/onyx/.local/share/veyl-development/guarded-cargo.lock`. No bypass was
used. Rustfmt parsed the changed Rust files, all four Python scripts compiled
and accepted `--help`, and `git diff --check` completed. The Python functional
cases were not run against a new binary. Existing manifests, tests,
reconstructed atime logic, and conservative MCP annotations were preserved.

Reproduce on the exact isolated checkout through the external build driver:

```sh
python3 -B tests/guarded_cargo.py check --offline --locked --all-targets
python3 -B tests/guarded_cargo.py clippy --offline --locked --all-targets -- -D warnings
python3 -B tests/guarded_cargo.py test --offline --locked
python3 -B tests/guarded_cargo.py build --offline --locked --release --example codex_goal_adapter --bins
export MCP_GATEWAY_BIN=/absolute/path/to/exact/veyl
export VEYL_CODEX_ADAPTER=/absolute/path/to/exact/codex_goal_adapter
for test in tests/phase6_full_*.py; do python3 -B "$test" || exit; done
python3 -B tests/goal_schedule.py
python3 -B tests/checkpoint_reconstruction_atime.py
python3 -B tests/view_image.py
python3 -B tests/cos_image_export.py
python3 -B tests/codex_goal_adapter.py
```

Rebuild the isolated hook variant with the same guarded wrapper and
`--features test-hooks`. Run `VEYL_SCHEDULE_TEST_HOOK=1 python3 -B
tests/phase6_full_schedule.py` with `MCP_GATEWAY_BIN` selecting that exact hook
binary. The new coverage includes both dispatched goal identities, a
concurrent tick, missed slots, cancellation, grant replacement, crash
boundaries before and after goal publication and after dispatch, project
scope isolation and revocation, signed exact artifact transport and negative
inputs, and refusal of unsafe provider homes. ChatGPT connector-side schema
normalization, exact-binary regression and performance qualification,
independent AGY evidence, and operator approval remain separate gates.
