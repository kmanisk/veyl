# Veyl 1.0.0 live MCP corrective candidate

The starting point is the 409-file release seal
`55b191f2b694bd680a499c859495260a0e0c577333d624b2c200cbe88d24cd34`
and the installed 1.0.0 executable
`13f9c44dc7f378be08d570f5a7ba2bd675884879e9d5f96dc30ea8044647184f`.
The release-review receipts, the previous passing matrix, the installed
binary and the owner's checkpoints remain intact. The candidate retains
package version 1.0.0.

## Clearing an active TimeShift slot without discarding history

An explicit active checkpoint count remains configurable under the existing
local policy. Use the approved workspace and the existing connection:

1. Call `rewind` with `action: "inventory"` and a known path in the approved
   workspace. The response lists active checkpoint IDs and their paths for
   the current principal. This is useful when another file used the last slot.
2. Review the checkpoint. Use `rewind_clear` with its exact `path` and
   `checkpoint`, plus `archive: true` and `confirm: true`. The response
   confirms the archived ID.
3. Retry the interrupted file operation. Normal `rewind` path listing and
   preview still show archived history. A guarded restore can use archived
   history and uses an active slot to save its undo checkpoint.

The operation moves the signed record within private, same-filesystem state
under the active store lock. It requires the existing clear grant and
confirmation. A pending audited mutation is ineligible. The archive holds
at most 256 records of at most 512 KiB per principal. Nothing is evicted
automatically. A full archive requires an explicit decision about earlier
history. The original `rewind_clear` form still explicitly deletes the
selected owned checkpoint. After SIGKILL following rename, the new reader
can locate the record and retry its archive operation without duplication.
A process crash test establishes restart behavior. Physical power-loss
qualification remains outside this run.

## Catalog and live dispatch

OAuth `task_run` now advertises a default and maximum wait of two seconds
for both accepted OAuth modes. The runtime limit was already two seconds.
The advertised task timeout now follows the effective job policy and the
runtime clamps the omitted Standard default to the configured maximum.
Task discovery also publishes the effective CPU, memory and output ceilings,
and requires exactly one of command or argv. The local schema describes
the existing 0–60 input range and 20-second
wait cap. Raw MCP already accepted omitted goal handoff arrays on the
installed baseline. That baseline rejected explicit null arrays. The
candidate normalizes null at request admission, keeps stored values as
arrays and still rejects other malformed values. The original connector's
wire request was unavailable, so its omission failure cannot be attributed
to null serialization with certainty.

The candidate's 99 compiled native schemas were compared against the
previous 99. The static changes affect `task_run`, `goal_checkpoint`,
`rewind` and `rewind_clear`. The audit receipt records each tool's required
fields, properties and annotation checks. OAuth-specific discovery and
execution were checked separately over actual HTTP MCP. Protected
provider-image and project access still require the applicable enrolled
provider or scoped Standard grants.

The exact release initialized MCP sessions over HTTP, listed the actual
OAuth catalog, and dispatched requests using authorization-code/PKCE
tokens. The loopback fixture implements the LocalAPI routing dependency.
The gateway, persisted tokens, job processes, file operations and response
serialization are real. The catalog receipt checks all 99 compiled inputs
in both builds, both declared structured output schemas and their real
command/session responses. The audit samples live argument enforcement
at affected boundaries. Existing production OAuth grants remain as
recorded in the original live acceptance receipt.

## Bounded Git inspection

The previous implementation traversed the entire checkout even for
metadata-only requests. It copied about 34.4 MiB on an actual Veyl
`info` request before the walk rejected the checkout. In the ignored
directory fixture, 17,000 irrelevant entries exhausted the walk even
when the gateway copied almost no file content. The empty repository
failure came from resolving the unborn HEAD as an object revision.

`info` now reads Git metadata without copying objects or walking the
workspace. History uses a filtered metadata snapshot. Diff reads the
tracked inventory from the private index and copies the relevant regular
files and Git attributes. The intermediate attribute regression is retained
alongside its corrected replay. Status uses Git to prune ignored root directories and materializes
untracked names without copying their contents, apart from Git attributes
and ignore files. The original isolated, offline worker remains in use.
The 64 MiB snapshot, entry, output and deadline budgets remain bounded.
Unrecognized metadata, invalid paths, oversized output and insufficient
snapshot budgets still fail closed. Large nested ignored subtrees and
large Git object stores can still exhaust the bounded inspection budget.

The exact release completed 120/120 profiled MCP calls across the actual
Veyl checkout and empty, small, dirty, large and adversarial fixtures.
The prior release refused both trials for every operation on the actual
checkout, including `info`. Median completion times on that checkout
were 8.78 ms for info, 102.00 ms for status, 106.51 ms for diff and
65.54 ms for history. Gateway writes measured through `/proc/PID/io`
fell from 36,040,940 to 6,753 bytes for info, and to about 40.5 MB
from 63.7 MB for status and diff. The status and diff snapshots require
an extra bounded Git invocation. On the small checkout these operations
added 3.05 and 4.09 ms to median latency. The largest recorded candidate
gateway peak was 13,932 KiB across the six fixtures. These are gateway
RSS samples, with idle RSS/PSS and paired read timings measured separately.

## Operator recovery and release boundary

Use the candidate bundle only after approval of the exact executable.
The native updater retains its own binary rollback bundle. Before an
approved installation, capture a quiescent state snapshot under the
existing recovery procedure. The prior 1.0.0 reader understands the
unchanged active directory and leaves the archive sidecar intact. Use the
archive-aware candidate to read archived records. Preserve its private
state and signing key together. Publication and original ChatGPT catalog
refresh/final connector replay remain separate owner-controlled steps.

## Reproduce the live checks

From the isolated source directory:

```sh
(cd ../qualification/final-release && sha256sum -c SHA256SUMS)
(cd ../qualification/final-hooks && sha256sum -c SHA256SUMS)
python3 -B tests/live_100_oauth.py ../qualification/final-release/veyl
VEYL_TIMESHIFT_CRASH=1 python3 -B tests/live_100_oauth.py ../qualification/final-hooks/veyl
MCP_GATEWAY_BIN="$PWD/../qualification/final-release/veyl" python3 -B tests/live_100_git.py
python3 -B ../qualification/verify-discovery.py ../qualification/final-release/veyl
python3 -B ../qualification/verify-wire-catalog.py ../qualification/final-release/veyl
VEYL_GIT_TRIALS=5 python3 -B ../git-mcp-profile.py ../qualification/final-release/veyl "$HOME/Projects/veyl"
```

The focused baseline failures remain in `../oauth-focused-red.log` and
`../git-baseline.jsonl`. The earlier attribute failure remains in
`../qualification/attributes-red.log`. The current release runs three
focused OAuth cases and skips the hook-only SIGKILL case. The hook build
runs all four cases. Git runs all four focused cases in the release build.

The dedicated real-provider gate uses an operator-signed-in private Codex
home. The signed local fixture covers enrollment, execution, private home
selection, scoped artifact delivery and rejection paths. The empty-home
preflight failed as expected. With the operator's dedicated signed-in home,
the exact adapter and gateway completed a real Codex turn over a disposable
workspace. MCP `goal_get` confirmed the completed state and exact marker
in saved acceptance evidence. The fixture verified the marker file and
workspace entries stayed unchanged. See
`../qualification/authenticated-model.json`. Earlier model and probe
failures remain in the `authenticated-model-*.log` files. The latter
included a fixed port in the disposable admin configuration and an HTTP
client context-manager error. The corrected fixture uses a dynamically
assigned loopback admin port and checks its MCP connection before the turn.

```sh
python3 -B ../qualification/provider-model-probe.py "$(realpath "$(command -v codex)")" /path/to/dedicated-private-home
```

## Exact artifacts and acceptance results

| Artifact | SHA-256 |
| --- | --- |
| Linux release | `5b7504fb03e7d44b07438bc10a152356a6c7751e1b010611ed79a156ed90681b` |
| Linux release with test hooks | `c7b21003bdbd9c9f3f9dd7349e3bb4d25761ff5eb92eecb050c0a553bc6250e8` |
| Release Codex provider adapter | `7a8b3adfc92c98ec77e75b5e1dfc341dff227f88650ce4e3eb354ae5ed08eaf9` |
| Native update archive | `a2717f3402813035a4ec7bbc8c0803c516b1eadef133c4331e6e1d7c162a0020` |

Guarded release Rust tests passed 208/208 without skips in each build.
Warning-denied Clippy passed development, release and release with hooks.
The release ELF retains PIE, GNU_RELRO, BIND_NOW and a nonexecutable stack.
Locked V7 passed 8/8. Locked M8 passed 29/29. Both retained their existing
pins and ran without skips. The integration matrix passed all 97 suites
with 593 passing executions and 10 expected skips. Release had 255 passes
and six skips, hooks had 305 passes, and supplemental runs had 33 passes
and four skips. The relevant hook modes exercised the skipped crash or
migration paths. Individual case and skip dispositions remain in the
matrix logs and result files. Targeted recurrence, scoped projects, signed
provider images, private provider home, Codex adapter, Standard OAuth
commands and the existing TimeShift suite passed. The standalone recurrence
run skipped its hook-only case and the full matrix executed the hooks.

An isolated native same-version update and compatible return preserved
the policy bytes, both installed binary locations and their aliases and
produced the expected rollback artifacts. The receipt is
`../qualification/update-bundle-proof.json`. This exercised the actual
transactional updater with a disposable home and no production service
manager. The production service retained PID 523871 and zero restarts.

The four allocator ceilings passed on the instrumented candidate source.
Capture peaked at 2,112 bytes, restore at 5,675 bytes, batch at 10,815
bytes and automatic capture at 3,308 bytes. The uninstrumented release
was used for the live and latency gates. Thirty paired starts against the
installed release identity established 4 KiB read equivalence. The
geometric latency ratio was 1.0020 with a 90% interval of 0.9645–1.0409.
Idle RSS medians were 11,894 and 12,310 KiB, and PSS medians were 9,814 and
10,233.5 KiB. The paired RSS increase was 392 KiB (95% interval 236–514
KiB), below the review tripwire and within the 25 MiB absolute target.

The historical M8 latency checks used the retained 0.9.6 executable and the
unmodified 1.10 upper-confidence-bound criterion in 30 pairs per workload.
The cold burst passed with p50/p95 upper bounds of 1.0944/1.0593. Steady
within the mixed workload passed at 1.0217/1.0518. The separate steady
workload passed at 1.0064/1.0136. The original 800 ms post-idle workload
missed the bound at 1.2442/1.1614. Its exact replay gave 1.1332/1.0263,
with p50 still above the cutoff. Median p50 was 357.10/354.16 µs in
the first run and 354.38/352.26 µs in the replay. Both raw runs remain
in `../qualification/perf`.

The identical-binary control also exceeded the p50 bound at 1.2587.
The matched prior 1.0.0 control gave p50/p95 upper bounds of
1.1682/1.1126. That variability warranted one predeclared 120-pair run
with the original workload. It yielded upper bounds of 1.1391/1.0830
and therefore did not pass the p50 gate. Its baseline/candidate medians
were 355.85/361.35 µs. The p50 interval includes 1.0, so the results do
not establish a candidate-caused slowdown or the required non-regression
bound. The post-idle performance gate remains open. The raw data and
exact-ELF identities for every control and replay remain in
`../qualification/perf`.

**Verdict: PARTIAL.** Functional and live MCP checks passed against the exact
candidate. The post-idle p50 gate keeps the candidate out of production
promotion and publication. The source, update bundle and evidence hashes
are in `../qualification/ARTIFACT-SHA256SUMS` and
`../qualification/EVIDENCE-SHA256SUMS`. Public ChatGPT connector replay
remains the owner's separate post-approval check.

For independent reproduction of the locked replay and diagnostics, give
the runner a new output path. It uses CPU 6 and the historical workload
and thresholds, with a same-binary and prior-1.0.0 comparison after the replay.

```sh
python3 -B ../qualification/replay-postidle.py ../postidle-review
python3 -B ../qualification/replay-postidle.py ../postidle-extended-review --extended
```
