# Dedicated foreground ingress candidate — 2026-11-29

**Result: isolated implementation PASS; production cutover awaits exact operator approval.**

## Live containment

Operator authorized the dedicated port 8443 migration and temporary bounded tmpfs test. Installed 0.9.1-beta recovery command `veyl serve recover-shared-oauth` returned `SHARED_OAUTH_RECOVERED=true` (mx1ok41x-m8f7j9, exit 0). Verified all three old shared forwarding handlers are disabled text responses. Complete Serve configuration excluding four owned OAuth paths was byte-equivalent after canonical JSON normalization. BridgeDev stayed active PID 974, zero restarts. Veyl stayed failed, PID 0, start-limit-hit, three prior restarts. No production executable, policy, credentials, grant, job, service or port 8443 exposure changed. Actual prior boot failure remains undiagnosed.

## Candidate

Isolated successor source branch candidate/dedicated-ingress-091 at base c1565b4815abca15009a709391e6288a743399de. Inherited all 253 Codex source-manifest entries before editing (mx1ob2kr-unqpjn). Original stability candidate remains separate. Final optimized veyl 0.9.1-beta: ../release-final/veyl, SHA-256 2001fded9d0ab46e62984c8354169e2540c5aeef5c43cdb4c6f9c1562b214979. Guarded build mx1onb4q-4fkcbg exit 0. First successor artifact retained ../release/veyl, hash 582dcd9e4e3c6fc6ca18b62e4ba1f0c15bf21299cc33493d20c7781488504f97; not the final candidate.

New operator command: `veyl serve migrate-dedicated-oauth --funnel-port 8443 --yes` (10000 also supported). Requires stopped gateway, verified signed idle job state, explicit local confirmation, correct saved issuer and binding, available authorized port, no conflicting transaction or Cloudflare configuration. Preserves original policy under clients.pre-dedicated-PORT.json, old private OAuth registry and registrations plus bounded lifecycle audit, existing static clients and permissions, jobs and goals. Revokes every old token family through existing durable revoke intent, keeps original owner identities and refuses implicit access by a freshly paired family. No copying active token families to the new issuer. The old registry remains at its original path with retired grants; new private oauth-dedicated-PORT directory is initially empty. Policy transaction marker closes admissions until verified retirement, policy publication and audit succeed. Explicit repeat recovers interrupted publication on either side. Verifies old shared route ownership and non-forwarding tombstones; preserves unrelated routes. No new dependency or daemon. New issuer requires fresh local OAuth approval. Historic jobs/goals remain available to local operator; no automatic ownership transfer. Do not restore old active shared configuration or replay old token state.

## Verification

| Exact final ELF suite | Pass |
|---|---:|
| Shared-to-dedicated migration, both ports | 2 |
| Shared OAuth | 16 |
| Unified lifecycle | 6 |
| Native OAuth | 17 |
| Native unified OAuth YOLO | 1 |
| Unified YOLO with actual 0.6.1-beta | 8 |
| Existing locked AGY two-mode | 8 |
| Complete dedicated Funnel incl. advanced | 5 |
| Dedicated cold-boot/refresh | 1 |
| Total | 64 |

Migration tests exercise real synthetic OAuth clients, signed completed job/goal bytes, detached job survival and refusal to migrate until idle, no-confirmation refusal, occupied port refusal, foreign-route denial, synthetic before/after policy interruption recovery, old access and refresh rejection, fresh consent, cross-owner job/goal denial and local historical goal inspection. Dedicated cold-boot test uses fake LocalAPI, not a physical reboot. Existing two-mode input hash unchanged before/after. Trusted harness pins 28/28 verified. Rust all-targets 153/153; warning-denied Clippy passed, mx1orfs4-rsvfjs exit 0. No fresh full 234-case matrix or 65-red historical suite rerun, no new independent AGY audit.

Receipts: final migration mx1opdzi-0y5nmb exit 0; focused regression mx1oq16y-pddmq7 all six suites 56/56 passed, wrapper exit 2 because an unintended trailing nonexistent script was appended after tests (not a product failure); final Funnel mx1oqsvk-9l4yo2 exit 0, bounded 64 MiB/4096 inodes, mode 0700, nosuid,nodev, cleanup verified. Original Codex ELF advanced Funnel also passed 5/5 mx1o7fh2-q0sjtr; mount removed mx1o7onp-pey12x. First migration test used fake shared-only CAS while starting a dedicated lease and failed; corrected fixture mode, then passed mx1oii21-g1xjga. Both final port tests passed after active-job/route preflight hardening. A checksum check used the wrong cwd (mx1os9ft-ez183p); final bundle verification must use its directory. Source and artifact manifests recorded in release-final.

## Remaining

Exact candidate approval before installation/restart/publication. Cutover ordering must avoid starting old shared ingress: keep old shared tombstones, confirm signed idle jobs, use exact approved candidate migration while stopped, install and start using reviewed native lifecycle (no blind updater rollback to shared issuer), verify 8443 foreground lease and unchanged BridgeDev 443, local fresh ChatGPT authorization, live refresh, tool calls and safe restart. Physical host reboot test and new independent AGY security acceptance remain outstanding. Preserve historical legacy failures and prior receipts. No CoS work yet.
