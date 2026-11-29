//! Optional independent evidence gate, using the existing signed Standard job
//! receipt and an explicitly prepared local-operator check contract.
use super::*;
use crate::http::admission::{Client, Configuration};
use crate::http::operator::{PolicyFile, verify_approvals};
use crate::jobs::{ReviewProfile, review_snapshot, verify_review_receipt};
use mcp_gateway::security::audit::AuditSink;
use mcp_gateway::security::policy::{Action, ExecutionMode};
use std::ffi::OsString;

const USAGE: &str = "Usage: veyl goal review prepare ID REVISION REVIEWER PROFILE STDOUT_SHA256 --confirm-review [--config PATH]\n       veyl goal review accept ID REVISION --confirm-review [--config PATH]";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    revision: u64,
    reviewer: String,
    profile: ReviewProfile,
    commit: String,
    tree: String,
    expected_stdout_sha256: String,
    nonce: String,
    request_id: String,
    proof: Option<Proof>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    job_id: String,
    receipt_sha256: String,
}

fn hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn git_id(value: &str) -> bool {
    hex(value, 40) || hex(value, 64)
}

impl Review {
    fn key(&self, goal: &Goal) -> String {
        format!("{:x}", Sha256::digest(json!([
            "veyl-independent-review-v1", goal.id, goal.owner, goal.workspace,
            self.revision, self.reviewer, self.profile, self.commit, self.tree,
            self.expected_stdout_sha256, self.nonce
        ]).to_string().as_bytes()))
    }

    pub(super) fn accepted(&self) -> bool {
        self.proof.is_some()
    }

    pub(super) fn valid(&self, goal: &Goal) -> bool {
        goal.require_review
            && self.reviewer != goal.owner
            && text(&self.reviewer, 128)
            && text(&self.profile.name, 128)
            && hex(&self.profile.argv_sha256, 64)
            && (1..=300).contains(&self.profile.timeout_seconds)
            && (1..=65_536).contains(&self.profile.max_output_bytes)
            && git_id(&self.commit) && git_id(&self.tree)
            && hex(&self.expected_stdout_sha256, 64) && hex(&self.nonce, 32)
            && self.request_id == self.key(goal)
            && match &self.proof {
                Some(proof) => goal.state == State::Completed
                    && self.revision.checked_add(1) == Some(goal.revision)
                    && is_id(&proof.job_id) && hex(&proof.receipt_sha256, 64),
                None => goal.state == State::Paused && self.revision == goal.revision,
            }
    }
}

fn reviewer<'a>(settings: &'a Configuration, goal: &Goal, id: &str, spec: &ReviewProfile)
    -> Result<&'a Client, String>
{
    settings.clients.iter().find(|c| {
        c.id == id && c.id != goal.owner && c.root == goal.workspace
            && !c.is_disabled() && c.expires_at > crate::http::unix_seconds()
            && c.mode == ExecutionMode::Standard && c.job_root.is_some()
            && c.job_extra_roots.is_empty()
            && c.tools.contains(&Tool::JobStart) && c.actions.contains(&Action::StartJob)
            && spec.timeout_seconds <= c.job_runtime_limit_seconds
            && spec.cpu_percent <= c.job_cpu_percent_limit
            && spec.memory_bytes <= c.job_memory_bytes_limit
            && spec.max_output_bytes <= c.job_output_limit_bytes
    }).ok_or("Choose a distinct, enabled Standard reviewer with the same workspace and explicit job access".into())
}

fn snapshot(config: &Path, id: &str) -> Result<Goal, String> {
    let store = Store::open_goals(config)?;
    load(&store)?.goals.remove(id).ok_or("Goal unavailable".into())
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    let mut words = args.iter().map(|s| s.to_str().ok_or(USAGE));
    let action = words.next().ok_or(USAGE)??;
    let id = words.next().ok_or(USAGE)??;
    let revision: u64 = words.next().ok_or(USAGE)??.parse().map_err(|_| USAGE)?;
    if !is_id(id) || revision == 0 { return Err(USAGE.into()); }
    let prepare = match action {
        "prepare" => {
            let reviewer = words.next().ok_or(USAGE)??;
            let profile = words.next().ok_or(USAGE)??;
            let expected = words.next().ok_or(USAGE)??;
            if !hex(expected, 64) { return Err("Expected lowercase SHA-256 of exact stdout".into()); }
            Some((reviewer, profile, expected))
        }
        "accept" => None,
        _ => return Err(USAGE.into()),
    };
    let (mut config, mut confirmed) = (None, false);
    while let Some(word) = words.next() {
        match word? {
            "--config" if config.is_none() => config = Some(PathBuf::from(words.next().ok_or(USAGE)??)),
            "--confirm-review" if !confirmed => confirmed = true,
            _ => return Err(USAGE.into()),
        }
    }
    if !confirmed { return Err("Explicit --confirm-review required".into()); }
    let config = resolve_config(config)?;
    let policy = PolicyFile::lock(&config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let audit_path = settings.audit_log.as_ref().ok_or("Review audit unavailable")?;
    let audit = AuditSink::open_with_limits(audit_path, settings.audit_limits)
        .map_err(|_| "Review audit unavailable")?;
    let (job_path, profiles) = settings.jobs.as_ref().ok_or("Review jobs unavailable")?;
    let goal = snapshot(&config, id)?;
    if goal.revision != revision || !goal.require_review || goal.state.terminal()
        || goal.execution.is_active() || !goal.reported_ready()
    { return Err("Review requires the exact current gated goal, completed reported work and no active iteration".into()); }
    let (commit, tree) = review_snapshot(&goal.workspace)
        .map_err(|_| "Review requires the exact clean Git workspace root")?;
    let next_revision = revision.checked_add(1).ok_or("Goal revision overflow")?;
    let review = if let Some((reviewer_id, profile_name, expected)) = prepare {
        let profile = profiles.review_profile(profile_name).ok_or("Configured bounded noninteractive check profile required")?;
        reviewer(&settings, &goal, reviewer_id, &profile)?;
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|_| "Cannot generate review request")?;
        let mut plan = Review {
            revision: next_revision, reviewer: reviewer_id.to_owned(), profile,
            commit, tree, expected_stdout_sha256: expected.to_owned(),
            nonce: nonce.iter().map(|b| format!("{b:02x}")).collect(),
            request_id: String::new(), proof: None,
        };
        plan.request_id = plan.key(&goal);
        plan
    } else {
        let mut plan = goal.review.as_ref().map(|plan| decode::<Review>(json!(plan)))
            .transpose()?.ok_or("No current independent check plan")?;
        if plan.revision != revision || plan.proof.is_some()
            || plan.commit != commit || plan.tree != tree
            || profiles.review_profile(&plan.profile.name).as_ref() != Some(&plan.profile)
        { return Err("Review plan, Git snapshot or check profile changed".into()); }
        reviewer(&settings, &goal, &plan.reviewer, &plan.profile)?;
        let (job_id, receipt_sha256) = verify_review_receipt(job_path, &plan.reviewer,
            &plan.request_id, &goal.workspace, &plan.profile, &plan.expected_stdout_sha256)?;
        // Recheck worktree after reading the verified receipt. This is a local
        // operator snapshot, not a claim of a hermetic build.
        if review_snapshot(&goal.workspace).map_err(|_| "Review workspace changed")? != (commit, tree) {
            return Err("Review workspace changed".into());
        }
        plan.proof = Some(Proof { job_id, receipt_sha256 });
        plan
    };
    let store = Store::open_goals(&config)?;
    let mut registry = load(&store)?;
    let current = registry.goals.get_mut(id).ok_or("Goal unavailable")?;
    if current.revision != revision || current.execution.is_active() || current.state.terminal() {
        return Err("Goal revision changed before review publication".into());
    }
    current.revision = next_revision;
    current.updated_at = crate::http::unix_seconds().max(current.updated_at);
    current.state = if review.accepted() { State::Completed } else { State::Paused };
    current.active_task = None;
    current.completed_at = (current.state == State::Completed).then_some(current.updated_at);
    current.review = Some(review);
    let result = publish(&store, &registry, id, &|id, phase| {
        audit.record_runtime_mode("local_operator", &format!("goal_review_{action}/{id}"),
            "standard", phase, crate::http::unix_seconds()).is_ok()
    })?;
    println!("{result}");
    Ok(())
}
