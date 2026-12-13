//! Provider-neutral Compact & Resume context capsule (first checkpoint).
//!
//! Design reference: Chat On Steroids v2.1.57, MIT, src/main/session/
//! handoff.ts and continuation.ts. A handoff carries context, never authority.
//! This is a read-only snapshot of the existing durable goal, not a second
//! registry or a provider-session rebind.
use super::{Goal, Owner, State, Task, decode, is_id, resolve_config};
use mcp_gateway::platform::private_store::Store;
use mcp_gateway::security::audit::AuditSink;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::Read;
use std::path::PathBuf;

const SCHEMA: &str = "veyl-goal-handoff-v1";
const USAGE: &str = "Usage: veyl goal handoff ID [--expect SHA256] [--client ID] [--config PATH]\nveyl goal handoff import --client ID --confirm-import [--config PATH] < CAPSULE";
const MAX_WIRE_BYTES: usize = 52_000;
const RECOVERY_USAGE: &str = "Usage: veyl goal handoff recover --target-goal ID --expect-target SHA256 --confirm-recovery [--config PATH] < CAPSULE";

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
    goal_id: String,
    revision: u64,
    snapshot_sha256: String,
}

impl Origin {
    pub(super) fn valid(&self, child_id: &str) -> bool {
        is_id(&self.goal_id)
            && self.goal_id != child_id
            && self.revision > 0
            && valid_digest(&self.snapshot_sha256)
    }
}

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
    if context.to_string().len() >= MAX_WIRE_BYTES {
        return Err("Handoff exceeds 52 KB; condense the goal context".into());
    }
    Ok(context)
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    if args.first().is_some_and(|arg| arg == "import") {
        return import_cli(&args[1..]);
    }
    if args.first().is_some_and(|arg| arg == "recover") {
        return recover_cli(&args[1..]);
    }
    if args == ["--help"] {
        println!("{USAGE}\n{RECOVERY_USAGE}");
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
    // The operator projection includes transient observations. Never bind
    // controller liveness into the durable handoff digest.
    let goal = super::decode_goal_view(snapshot)?;
    let result = capsule(&goal, expected)?;
    println!("{result}");
    Ok(())
}

fn reset_tasks(tasks: &mut [Task]) {
    for task in tasks {
        task.completed = false;
        reset_tasks(&mut task.subtasks);
    }
}

// A local, explicit, same-owner import. Reconstruct only from the current
// authenticated source record, never trust user-supplied capsule fields.
fn import_cli(args: &[OsString]) -> Result<(), String> {
    let (mut config, mut client, mut confirmed) = (None, None, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.to_str() {
            Some("--config") if config.is_none() => {
                config = Some(PathBuf::from(rest.next().ok_or(USAGE)?));
            }
            Some("--client") if client.is_none() => {
                client = Some(rest.next().and_then(|v| v.to_str()).ok_or(USAGE)?);
            }
            Some("--confirm-import") if !confirmed => confirmed = true,
            _ => return Err(USAGE.into()),
        }
    }
    let client = client.filter(|_| confirmed).ok_or(USAGE)?;
    let submitted = read_capsule()?;
    let id = submitted["goal_id"]
        .as_str()
        .filter(|v| is_id(v))
        .ok_or("Invalid source goal")?;
    let expected = submitted["snapshot_sha256"]
        .as_str()
        .filter(|v| valid_digest(v))
        .ok_or("Invalid handoff digest")?;
    let config = resolve_config(config)?;
    let policy = crate::http::operator::PolicyFile::lock(&config, false)?;
    let settings = policy.snapshot()?;
    crate::http::operator::verify_approvals(&settings)?;
    let client = settings
        .clients
        .iter()
        .find(|c| c.id == client && !c.is_disabled() && c.expires_at > crate::http::unix_seconds())
        .ok_or("Enabled goal client unavailable")?;
    let owner = Owner {
        id: &client.id,
        workspace: &client.root,
    };
    let audit = settings
        .audit_log
        .as_ref()
        .ok_or("Goals require an audit ledger")?;
    let sink = AuditSink::open_with_limits(audit, settings.audit_limits)
        .map_err(|_| "Goal audit unavailable")?;
    let store = Store::open_goals(&config)?;
    let mut registry = super::load(&store)?;
    let archived_id = super::retention::lookup(&store, &registry, id)?;
    let source = registry.goals.get(id).or(archived_id.as_ref())
        .filter(|goal| goal.owned_by(Some(&owner)))
        .ok_or("Goal unavailable")?;
    if capsule(source, Some(expected))? != submitted {
        return Err("Handoff capsule does not match current source".into());
    }
    if source.execution.is_active() {
        return Err("Source controller is active; reconcile it before importing".into());
    }
    let origin = Origin {
        goal_id: source.id.clone(),
        revision: source.revision,
        snapshot_sha256: expected.to_owned(),
    };
    let digest = format!(
        "{:x}",
        Sha256::digest(
            json!([
                "veyl-goal-handoff-import-v1",
                owner.id,
                owner.workspace,
                origin
            ])
            .to_string()
            .as_bytes()
        )
    );
    let child_id = digest[..32].to_owned();
    let archived = super::retention::lookup(&store, &registry, &child_id)?;
    if let Some(existing) = registry.goals.get(&child_id).or(archived.as_ref()) {
        if existing.owned_by(Some(&owner))
            && existing.request_digest == digest
            && existing.handoff_from.as_ref() == Some(&origin)
        {
            println!("{}", existing.with_liveness(&store, json!(existing)));
            return Ok(());
        }
        return Err("Handoff import ID collision".into());
    }
    let child = context_child(source, &owner, origin, digest, child_id.clone(), false)?;
    registry.goals.insert(child_id.clone(), child);
    let result = super::publish_with_jobs(&store, &registry, &child_id, settings.job_state_path(), &|id, phase| {
        sink.record_runtime_mode(
            "local_operator",
            &format!("goal_handoff_import/{id}"),
            "standard", // local operator context import, not client execution
            phase,
            crate::http::unix_seconds(),
        )
        .is_ok()
    })?;
    println!("{result}");
    Ok(())
}

fn read_capsule() -> Result<Value, String> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take((MAX_WIRE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read handoff")?;
    if bytes.len() > MAX_WIRE_BYTES {
        return Err("Handoff exceeds wire size limit".into());
    }
    crate::http::operator::parse_unique_json(&bytes)
}

fn context_child(
    source: &Goal,
    owner: &Owner<'_>,
    origin: Origin,
    digest: String,
    child_id: String,
    keep_checkpoint: bool,
) -> Result<Goal, String> {
    let mut child: Goal = decode(json!(source))?;
    child.owner = owner.id.to_owned();
    child.workspace = owner.workspace.to_owned();
    let now = crate::http::unix_seconds();
    child.id = child_id.clone();
    child.request_digest = digest;
    child.handoff_from = Some(origin);
    child.state = State::Pending;
    child.revision = 1;
    child.created_at = now;
    child.updated_at = now;
    child.completed_at = None;
    child.active_task = None;
    child.jobs.clear();
    child.job_receipts.clear();
    // Historical blockers remain accessible through handoff_from; the new
    // pending goal must independently reassess them before declaring a block.
    child.blockers.clear();
    child.evidence.clear();
    if keep_checkpoint {
        // Preserve only reviewed narrative, not linked receipt authority.
        if let Some(mut checkpoint) = child.checkpoints.pop() {
            checkpoint.at = now;
            checkpoint.handoff.jobs.clear();
            child.checkpoints = vec![checkpoint];
        }
    } else {
        child.checkpoints.clear();
    }
    child.execution = super::runner::Execution::default();
    child.review = None; // linked context cannot transfer review proof
    child.workers = super::workers::Inbox::default();
    for criterion in &mut child.acceptance_criteria {
        criterion.evidence = None;
    }
    reset_tasks(&mut child.roadmap);
    Ok(child)
}

// Deliberately local, explicitly reviewed cross-family context recovery.
// The destination is selected by an existing goal, not by an untrusted owner
// string or an OAuth client name. Neither original goal is modified.
fn recover_cli(args: &[OsString]) -> Result<(), String> {
    let (mut config, mut target, mut target_digest, mut confirmed) = (None, None, None, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.to_str() {
            Some("--config") if config.is_none() => {
                config = Some(PathBuf::from(rest.next().ok_or(RECOVERY_USAGE)?));
            }
            Some("--target-goal") if target.is_none() => {
                target = Some(
                    rest.next()
                        .and_then(|v| v.to_str())
                        .filter(|v| is_id(v))
                        .ok_or(RECOVERY_USAGE)?,
                );
            }
            Some("--expect-target") if target_digest.is_none() => {
                target_digest = Some(
                    rest.next()
                        .and_then(|v| v.to_str())
                        .filter(|v| valid_digest(v))
                        .ok_or(RECOVERY_USAGE)?,
                );
            }
            Some("--confirm-recovery") if !confirmed => confirmed = true,
            _ => return Err(RECOVERY_USAGE.into()),
        }
    }
    let target_id = target.filter(|_| confirmed).ok_or(RECOVERY_USAGE)?;
    let target_digest = target_digest.ok_or(RECOVERY_USAGE)?;
    let submitted = read_capsule()?;
    let source_id = submitted["goal_id"]
        .as_str()
        .filter(|v| is_id(v))
        .ok_or("Invalid source goal")?;
    let expected = submitted["snapshot_sha256"]
        .as_str()
        .filter(|v| valid_digest(v))
        .ok_or("Invalid handoff digest")?;
    if source_id == target_id {
        return Err("Choose a different authorization family".into());
    }
    let config = resolve_config(config)?;
    let policy = crate::http::operator::PolicyFile::lock(&config, false)?;
    let settings = policy.snapshot()?;
    crate::http::operator::verify_approvals(&settings)?;
    let audit = settings
        .audit_log
        .as_ref()
        .ok_or("Goals require an audit ledger")?;
    let sink = AuditSink::open_with_limits(audit, settings.audit_limits)
        .map_err(|_| "Goal audit unavailable")?;
    // Drop the first store lock before acquiring OAuth admission. Revalidate
    // the exact target snapshot after reacquiring the store, with the
    // current destination family pinned until durable publication.
    let target: Goal = {
        let store = Store::open_goals(&config)?;
        let mut registry = super::load(&store)?;
        super::retention::include_archive(&store, &mut registry, target_id)?;
        decode(json!(super::get(&registry, target_id, None)?))?
    };
    if !crate::jobs::oauth_owner(&target.owner) || snapshot_digest(&target) != target_digest {
        return Err("Destination goal is not the reviewed OAuth snapshot".into());
    }
    let _target_guard = super::review::owner_guard(&config, &settings, &target)?
        .ok_or("Destination OAuth authorization is unavailable")?;
    let store = Store::open_goals(&config)?;
    let mut registry = super::load(&store)?;
    let archived_target_id = super::retention::lookup(&store, &registry, target_id)?;
    let current = registry.goals.get(target_id).or(archived_target_id.as_ref())
        .ok_or("Goal unavailable")?;
    if snapshot_digest(current) != target_digest {
        return Err("Destination goal changed; review the current snapshot".into());
    }
    let archived_source_id = super::retention::lookup(&store, &registry, source_id)?;
    let source = registry.goals.get(source_id).or(archived_source_id.as_ref())
        .ok_or("Goal unavailable")?;
    if !crate::jobs::oauth_owner(&source.owner)
        || source.owner == current.owner
        || source.workspace != current.workspace
        || source.execution.is_active()
        || source.workers.active()
    {
        return Err("Recovery requires distinct OAuth families in the same workspace and an inactive source controller and workers".into());
    }
    if capsule(source, Some(expected))? != submitted {
        return Err("Handoff capsule does not match current source".into());
    }
    let owner = Owner {
        id: &target.owner,
        workspace: &target.workspace,
    };
    let origin = Origin {
        goal_id: source.id.clone(),
        revision: source.revision,
        snapshot_sha256: expected.to_owned(),
    };
    let digest = format!(
        "{:x}",
        Sha256::digest(
            json!([
                "veyl-goal-family-recovery-v1",
                owner.id,
                owner.workspace,
                origin
            ])
            .to_string()
            .as_bytes()
        )
    );
    let child_id = digest[..32].to_owned();
    let archived = super::retention::lookup(&store, &registry, &child_id)?;
    if let Some(existing) = registry.goals.get(&child_id).or(archived.as_ref()) {
        if existing.owned_by(Some(&owner))
            && existing.request_digest == digest
            && existing.handoff_from.as_ref() == Some(&origin)
        {
            println!("{}", existing.with_liveness(&store, json!(existing)));
            return Ok(());
        }
        return Err("Handoff recovery ID collision".into());
    }
    let child = context_child(source, &owner, origin, digest, child_id.clone(), true)?;
    registry.goals.insert(child_id.clone(), child);
    let result = super::publish_with_jobs(&store, &registry, &child_id, settings.job_state_path(), &|id, phase| {
        sink.record_runtime_mode(
            "local_operator",
            &format!("goal_family_recovery/{id}"),
            "standard",
            phase,
            crate::http::unix_seconds(),
        )
        .is_ok()
    })?;
    println!("{result}");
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
