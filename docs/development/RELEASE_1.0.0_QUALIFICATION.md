# Veyl 1.0.0 Linux qualification

Status: native integration PASS; local promotion and live connector acceptance pending operator approval.

## Scope
Linux x86-64. Recurring schedules, approved host-resident project access,
provider-bound image retrieval, private authenticated provider homes,
guarded reconstruction/undo and explicit MCP annotations. Browser control,
Wayland portal desktop control and external-host project backends are not
release features. Existing optional local observation remains. BridgeDev
retirement and other platform releases are separate gates.

## Evidence
AGY: release and hooks Rust 208/208 each; warning-denied Clippy; V7 8/8,
M8 29/29; allocation ceilings; all locked paired latency thresholds passed.
ChatGPT: all 407 original source hashes and 55 independent pins checked;
raw performance confidence bounds independently recomputed; direct authenticated
provider turn succeeded; all seven corrected 1.0.0 regression suites and
seven historical controls passed. Native full integration replay passed:
55/55 release (255 passes, 6 intentional skips), 36/36 hooks (305 passes),
6/6 supplemental (33 passes, 4 skips). Total 97/97 suites, 593 passes,
10 intentional skips. No runtime checks weakened.

Qualified release SHA-256: 13f9c44dc7f378be08d570f5a7ba2bd675884879e9d5f96dc30ea8044647184f
Qualified hooks SHA-256: 2d1e2d7c2bbd95a8ad57e493aca4383e704495cd981ed10c590c20c0fb483ad2
Qualified provider adapter SHA-256: 7a8b3adfc92c98ec77e75b5e1dfc341dff227f88650ce4e3eb354ae5ed08eaf9

Original evidence is preserved outside the public source tree. Earlier
restricted-runner failures are recorded; the native session runner passed.
No claim of complete CoS/BridgeDev parity or universal Linux compatibility.
No production installation, public release, or new grants performed.

## Release order
Reconcile exact artifacts with release sources; obtain explicit approval;
validate idle jobs, service identity, installed binary and persistent state;
snapshot rollback state while quiescent and use transactional updater.
Verify the running version, hash, grants, audit and original MCP connector
after refresh. Only then push and publish matching GitHub/crates.io release.
Do not bypass version or persistent-format refusal. A pre-upgrade snapshot
is not a safe generic downgrade after new writes; preserve new state and
require explicit rollback approval. No BridgeDev removal.
