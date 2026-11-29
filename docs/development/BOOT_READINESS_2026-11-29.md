# 2026-11-29 — Unified boot readiness candidate

**Result: candidate PASS for the reproduced startup-readiness defect; live deployment remains BLOCKED/PARTIAL.**

## Current host evidence

After the recent boot, veyl.service was enabled but failed (exit 2/INVALIDARGUMENT, NRestarts=3, start-limit-hit, PID=0). BridgeDev remained active. Both tailscaled and the first Veyl attempt started at 14:14:02 IST. The available user journal contained only systemd manager messages, not the Veyl error. Actual boot root cause remains unconfirmed. `veyl status --json` indicated the saved YOLO mode and one active OAuth grant family; `veyl audit verify` passed (6654 records, one segment). Shared Tailscale routes remained active proxies to 127.0.0.1:7331, but no listener was present. This is an urgent cold-boot stale-route safety/availability gap, not a claim of observed hijacking. The existing route guardian cannot span host power loss. No production route, mode, service, credentials, or installation was changed. Operator-approved recovery/start is required before live connector acceptance. Previous live Job not found cause remains open.

## Candidate

Base c1565b4815abca15009a709391e6288a743399de; branch candidate/boot-readiness-091; isolated worktree. Exact binary ../release/veyl, SHA-256 2b2383253a9ad15f9a760a8797f934d9d01ac3405d2f3eb0cb23c558456fc994. No version bump. Changes: src/tailnet/oauth_provider.rs and src/http/mod.rs, with product test fixture changes in tests/oauth_funnel.py and tests/shared_oauth.py. Systemd startup only: 30s retry budget for absent LocalAPI socket, read transport errors and Starting/NoState backend states; poll interval 250ms, in-flight bounded LocalAPI request can finish after retry deadline. Permanent errors (permission denial, invalid config, invalid socket type, route conflict) remain immediate failures; explicit CLI detection unchanged. No route writes during readiness probes; existing validation and CAS apply only after readiness. No persistent monitor or dependency.

## Verification

- Installed exact 0.9.1-beta: delayed backend test failed at startup (exit 2, Tailscale must be running); permanent denial test passed. Negative control mx1lv2vc-wllo07.
- Guarded release build and checksum PASS mx1lwje4-pc8dx7. 1m56s compile.
- Final shared OAuth suite 15/15 PASS (mx1m58cf-qivnj5, 11.507s): delayed Starting, missing socket, no route writes during wait, denial fails immediately; existing round-trip, refresh, scope/migration, route conflicts and SIGKILL/reboot explicit-recovery cases. Earlier 14/14 run mx1lz9b9-oe7n6j.
- Candidate unified_oauth_yolo 1/1 PASS, native outside-workspace execution and downgrade.
- Historical oauth_yolo_lifecycle: 2 pass, 1 fail on both installed and candidate binaries, exact same assertion at line 185 (`process_start` should be absent). Current native YOLO intentionally includes interactive tools, but the obsolete contract and remaining assertions require explicit review; not treated as green or silently rewritten.
- oauth_commands 2/2 PASS, unified_yolo 5 pass / 3 skips (requires explicit 0.6.1-beta baseline), mx1m2z2b-hl3hr1.
- dynamic_jobs 5/5 PASS mx1m3vwf-x87kqy with explicit candidate veyl-monitor symlink. Initial invocation lacked monitor alias and produced PTY EIO; corrected harness invocation passed. Dedup and isolated execution checks pass; actual earlier production Job not found not reproduced.
- Unique candidate tests: 30 pass, 3 skip, 1 existing failing assertion (15+1+2+2+5+5 passes). Python fixture ResourceWarnings remain. Full locked matrix and independent review not rerun.

## Next

Operator approval to recover the existing owned stale shared OAuth routes using the installed native recovery command and start the existing service; collect actual startup error and verify live OAuth without re-pairing. Do not blindly install this candidate or assume the reboot defect is fully resolved. Design/test cold-boot public proxy safety (including unrelated process bound to the fixed port), preserve unrelated routes and BridgeDev, then live job/goal recovery, remaining migration and acceptance gates. No production promotion without exact candidate approval.

## CoS direction

Reference https://github.com/totec448-spec/chat-on-steroids; README and package.json retrieved through GitHub, version 2.1.56 and MIT declaration. README advertises persistent workers, Goal/Loop, Compact & Resume, operator handoff, notification/pause/deny, projects and context-only related folders. Its desktop architecture is Electron/TypeScript, browser extension and MCP; README warns browser automation is not a public ChatGPT automation API and must respect provider limits. No source-level comparison or port has yet been completed. Rust Anything Veyl tool unavailable while service is failed; no standalone CLI on PATH and BridgeDev upstream inventory has only REA. Once the current acceptance baseline is restored, pin a reviewed source snapshot, use Rust Anything to analyze actual modules and dependency/port order, retain attribution, implement better designs in small Rust checkpoints. Keep Veyl headless and optional UI integrations; no bypassing provider usage/access/safety controls. 
