# CoS follow-up — local operator orchestration visibility

Status: implementation and focused JavaScript checks complete; integrated release build and browser acceptance pending. This is a follow-up candidate, not an amendment to AGY's frozen M8 audit target.

- Branch: candidate/cos-operator-visibility
- Base: c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4 (M8 documentation-only handoff, exact audited build 2a1372eae5694c2d7f75d0cdf7cb6a509477d5aa).
- Rust Skills reference consulted at 0e94a9e517cb2539bfd30694f5d785f610c27374, v1.7.0. No Rust code or dependency changes: needless ownership/cache optimizations rejected in favor of this small presentation-only increment.

## Change

The existing authenticated, local-only GET /api/dashboard/goals?goal_id=ID returns the goal registry view. Display an allowlisted subset of its existing orchestration fields in goal details:

- Active and historical continuation generation/phase; uncertain outcomes explicitly require reconciliation or local abandonment, not automatic replay.
- Independent-review preparation, recorded dispatch, or persisted operator acceptance; reviewer, profile, pinned commit/tree, expected stdout digest, accepted job ID and receipt digest.
- Bounded durable worker offers, active offer count, context-only versus scoped profile, reported result and acknowledged proof.
- Do not label a persisted dispatch or active iteration as a currently running process. Worker jobs retain their own lifecycle when a goal is paused or canceled.
- All displayed values are inserted through the existing textContent helper. Do not render internal claim, request, credential-binding or nonce fields. This is display minimization, not a new server-side redaction or authorization boundary.

No new endpoint, tool, policy grant, persistence format, user-controlled HTML, background task, dependency, or polling loop. Existing revision-sensitive rendering and local-only dashboard guard remain unchanged.

## Evidence

BridgeDev process mx2iknpf-hiyrwj exit 0:
- node --check src/http/dashboard/app.js: PASS
- node --test tests/dashboard_goal_orchestration.mjs: 5/5 PASS; ordinary goal compatibility, review phases, worker phases and proof, uncertain continuation, actual helper call-site checks. Text-only fake DOM executes the real rendering functions; this is not a browser or HTTP integration test.
- git diff --check: PASS.
- AGY M8 worktree clean. Production veyl PID 46817 and bridge-dev PID 1020, active, zero restarts.

No Cargo build or resource-heavy test was started while AGY was running. No commit/push/promotion. Next: after AGY completes, reconcile any required M8 fixes into a separate follow-up checkpoint, run guarded release build, exact-binary browser/HTTP tests with real prepared/dispatching/accepted goals and worker proof states, and confirm no layout or refresh regression. Do not apply this unbuilt source to production.
