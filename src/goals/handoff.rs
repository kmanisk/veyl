//! Provider-neutral Compact & Resume context capsule (first checkpoint).
//!
//! Design reference: Chat On Steroids v2.1.57, MIT, src/main/session/
//! handoff.ts and continuation.ts. A handoff carries context, never authority.
//! This is a read-only snapshot of the existing durable goal, not a second
//! registry or a provider-session rebind.
use super::{Goal, decode, is_id, resolve_config};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::path::PathBuf;

const SCHEMA: &str = "veyl-goal-handoff-v1";
const USAGE: &str = "Usage: veyl goal handoff ID [--expect SHA256] [--client ID] [--config PATH]";

fn snapshot_digest(goal: &Goal) -> String {
    // Domain-separated canonical serialization of the validated stored
    // record, including owner, workspace and revision. Not an auth token.
    format!(
        "{:x}",
        Sha256::digest(json!([SCHEMA, goal]).to_string().as_bytes())
    )
}

fn valid_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn capsule(goal: &Goal, expected: Option<&str>) -> Result<Value, String> {
    let digest = snapshot_digest(goal);
    if expected.is_some_and(|expected| !valid_digest(expected) || expected != digest) {
        return Err(
            "Goal handoff is stale or invalid; export the current snapshot before continuing"
                .into(),
        );
    }
    // All reported evidence stays explicitly reported; a context capsule
    // never grants tools or establishes that a test actually passed.
    let context = json!({
        "schema": SCHEMA,
        "snapshot_sha256": digest,
        "goal_id": goal.id,
        "revision": goal.revision,
        "workspace": goal.workspace,
        "objective": goal.description,
        "state": goal.state,
        "active_task": goal.active_task,
        "roadmap": goal.roadmap,
        "acceptance_criteria": goal.acceptance_criteria,
        "reported_progress": goal.progress,
        "reported_decisions": goal.decisions,
        "reported_findings": goal.findings,
        "blockers": goal.blockers,
        "reported_evidence": goal.evidence,
        "linked_jobs": goal.jobs,
        "latest_checkpoint": goal.checkpoints.last(),
        "controller_active": goal.execution.is_active(),
        "controller_iterations": goal.execution.count(),
        "controller_stop_reason": goal.execution.stop_reason(),
        "context_only": true
    });
    if context.to_string().len() > 52_000 {
        return Err("Handoff exceeds 52 KB; condense the goal context".into());
    }
    Ok(context)
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let id = args
        .first()
        .and_then(|v| v.to_str())
        .filter(|v| is_id(v))
        .ok_or(USAGE)?;
    let (mut config, mut client, mut expected) = (None, None, None);
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.to_str() {
            Some("--config") if config.is_none() => {
                config = Some(PathBuf::from(rest.next().ok_or(USAGE)?))
            }
            Some("--client") if client.is_none() => {
                client = Some(rest.next().and_then(|v| v.to_str()).ok_or(USAGE)?)
            }
            Some("--expect") if expected.is_none() => {
                expected = Some(
                    rest.next()
                        .and_then(|v| v.to_str())
                        .filter(|v| valid_digest(v))
                        .ok_or(USAGE)?,
                )
            }
            _ => return Err(USAGE.into()),
        }
    }
    let config = resolve_config(config)?;
    let policy = crate::http::operator::PolicyFile::lock(&config, false)?;
    let settings = policy.snapshot()?;
    crate::http::operator::verify_approvals(&settings)?;
    // Reuse the existing operator goal-get path, including its policy
    // verification and owner/workspace filtering. Only one snapshot read.
    let snapshot = super::operator_call(
        &config,
        &settings,
        client,
        crate::tools::registry::Tool::GoalGet,
        json!({"goal_id":id}),
    )?;
    let goal: Goal = decode(snapshot)?;
    let result = capsule(&goal, expected)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|_| "Cannot encode handoff")?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digest_format_is_strict() {
        assert!(valid_digest(&"a".repeat(64)));
        assert!(!valid_digest(&"A".repeat(64)));
        assert!(!valid_digest(&"a".repeat(63)));
        assert!(!valid_digest(&"g".repeat(64)));
    }
}
