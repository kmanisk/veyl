//! Advisory continuation packet for external MCP clients. No model calls,
//! dispatch grants, leases, timers or inferred model liveness.
use super::{Goal, State};
use serde_json::{Value, json};

pub(super) fn describe(goal: &Goal, view: &Value) -> Value {
    let managed = goal.execution.is_active()
        || goal.state == State::Running && goal.execution.is_managed()
        || view["controller"].is_object();
    let pending_jobs = goal.jobs.iter().filter(|id| !goal.job_receipts.contains_key(*id)).count();
    let (driver, status, action) = if goal.state.terminal() {
        ("none", "terminal", "Do not resume or replay a terminal goal.")
    } else if goal.execution.awaiting_answer() {
        ("operator", "awaiting_operator", "Wait for the local operator to answer the pending question.")
    } else if managed || view["live_state"] == "unknown" {
        ("gateway", "reconcile_controller", "Inspect the existing controller and signed receipts; do not start another turn.")
    } else if goal.state == State::Paused {
        ("client", "paused", "Do not act until the operator explicitly resumes the goal.")
    } else if goal.state == State::Blocked || !goal.blockers.is_empty() {
        ("client", "blocked", "Resolve recorded blockers within authorized scope; request operator input when required.")
    } else if goal.workers.active() {
        ("client", "reconcile_workers", "Inspect existing worker offers and receipts before dispatching additional work.")
    } else if pending_jobs != 0 {
        ("client", "inspect_jobs", "Inspect linked job status and logs before new side effects; checkpoint the observed result.")
    } else if goal.reported_ready() && !goal.verified() {
        ("client", "awaiting_review", "Independent review and operator acceptance are required; do not self-certify.")
    } else if goal.verified() {
        ("client", "ready_to_complete", "Recheck acceptance evidence and call goal_complete with the current revision.")
    } else {
        ("client", "continue", "Read the latest goal and next task, load relevant project context and skills, use authorized MCP tools, then update progress and handoff atomically.")
    };
    json!({
        "version": 1, "driver": driver, "status": status, "next_action": action,
        "pending_linked_jobs": pending_jobs,
        "model_turn_observable": false, "gateway_starts_client_turns": false
    })
}
