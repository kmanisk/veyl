//! Optional independent evidence gate, using the existing signed Standard job
//! receipt and an explicitly prepared local-operator check contract.
mod grant;
pub(super) mod automatic;

use super::*;
use crate::http::admission::{Client, Configuration};
use crate::http::operator::{PolicyFile, verify_approvals};
use crate::jobs::{Jobs, Profiles, ReviewProfile, ScopedOperation, review_snapshot, scoped_root_safe, verify_review_receipt, release_review_pin};
use mcp_gateway::security::audit::AuditSink;
use mcp_gateway::security::policy::{Action, ExecutionMode};
use rustix::fd::OwnedFd;
use std::ffi::OsString;

const USAGE: &str = "Usage: veyl goal review prepare ID REVISION REVIEWER PROFILE STDOUT_SHA256 --confirm-review [--review-root PATH] [--config PATH]\n       veyl goal review accept ID REVISION --confirm-review [--config PATH]\n       veyl goal review grant REVIEWER ROOT TOKEN_SHA256 EXPIRES_AT --confirm-review [--config PATH]";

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    credential_binding: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    dispatching: bool,
    proof: Option<Proof>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    automatic: bool,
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
        let previous=format!("{:x}", Sha256::digest(json!([
            "veyl-independent-review-v1", goal.id, goal.owner, goal.workspace,
            self.revision, self.reviewer, self.profile, self.commit, self.tree,
            self.expected_stdout_sha256, self.nonce
        ]).to_string().as_bytes()));
        if let Some(binding)=&self.credential_binding {
            let version = if self.automatic {
                "veyl-automatic-review-v1"
            } else {
                "veyl-independent-review-v2"
            };
            format!("{:x}",Sha256::digest(json!([version,previous,binding]).to_string().as_bytes()))
        }else{previous}
    }

    fn binding(&self, goal: &Goal, client: &Client, profiles: &Profiles) -> Result<String, String> {
        let original = format!("{:x}",Sha256::digest(json!(["veyl-review-principal-v1",self.nonce,client.id,client.credential_digest()]).to_string().as_bytes()));
        let principal = if client.root == goal.workspace {
            original
        } else {
            // Bind explicit nested selections without changing the durable
            // goal format. Older readers fail closed on pending nested plans.
            format!("{:x}", Sha256::digest(json!([
                "veyl-review-root-v1", original, client.root
            ]).to_string().as_bytes()))
        };
        if let Some(image) = profiles.review_executable_binding(&self.profile.name)? {
            Ok(format!("{:x}", Sha256::digest(json!([
                "veyl-review-principal-executable-v1", principal, image
            ]).to_string().as_bytes())))
        } else {
            Ok(principal)
        }
    }

    fn operation(&self)->ScopedOperation{
        ScopedOperation{request_id:self.request_id.clone(),commit:self.commit.clone(),tree:self.tree.clone(),
            profile:self.profile.clone(),read_only:true}
    }

    fn current_revision(&self)->Option<u64>{
        self.revision.checked_add(u64::from(self.dispatching))
    }

    pub(super) fn accepted(&self) -> bool {
        self.proof.is_some()
    }
    pub(super) fn release_published_pin(&self, release: impl FnOnce(&str,&str,&ScopedOperation,&str)->std::io::Result<()>)->std::io::Result<()>{
        // Legacy accepted reviews had no scoped receipt; retain them as-is.
        if self.credential_binding.is_some() && let Some(proof)=&self.proof {
            release(&self.reviewer,&proof.job_id,&self.operation(),&proof.receipt_sha256)?;
        }
        Ok(())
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
            && self.credential_binding.as_ref().is_none_or(|b|hex(b,64))
            && (!self.dispatching || self.credential_binding.is_some())
            && match &self.proof {
                Some(proof) => goal.state == State::Completed
                    && self.current_revision().and_then(|r|r.checked_add(1)) == Some(goal.revision)
                    && is_id(&proof.job_id) && hex(&proof.receipt_sha256, 64),
                None => goal.state == State::Paused && self.current_revision() == Some(goal.revision),
            }
    }
}

fn reviewer<'a>(settings: &'a Configuration, goal: &Goal, root: Option<&Path>, id: &str, spec: &ReviewProfile)
    -> Result<&'a Client, String>
{
    settings.clients.iter().find(|c| {
        c.id == id && c.id != goal.owner && c.root.starts_with(&goal.workspace)
            && root.is_none_or(|root| c.root == root)
            && !c.is_disabled() && c.expires_at > crate::http::unix_seconds()
            && c.mode == ExecutionMode::Standard
            && c.job_extra_roots.is_empty()
            && c.tools.contains(&Tool::ReviewRun) && c.extra_roots.is_empty()
            && c.actions.contains(&Action::ReviewRun) && !c.denied_actions.contains(&Action::ReviewRun)
            && spec.timeout_seconds <= c.job_runtime_limit_seconds
            && spec.cpu_percent <= c.job_cpu_percent_limit
            && spec.memory_bytes <= c.job_memory_bytes_limit
            && spec.max_output_bytes <= c.job_output_limit_bytes
    }).ok_or("Choose a distinct, enabled Standard reviewer rooted at the authorized Git directory".into())
}

pub(super) fn owner_guard(config: &Path, settings: &Configuration, goal: &Goal) -> Result<Option<OwnedFd>, String> {
    if !crate::jobs::oauth_owner(&goal.owner) && settings.clients.iter().any(|client| {
        client.id == goal.owner && client.root == goal.workspace
            && !client.is_disabled() && client.expires_at > crate::http::unix_seconds()
    }) {
        return Ok(None);
    }
    let denied = || "Goal owner authorization is unavailable or revoked".to_owned();
    let oauth = settings.oauth.as_ref().filter(|oauth| {
        oauth.enabled && settings.managed && settings.workspace.as_ref() == Some(&goal.workspace)
    }).ok_or_else(denied)?;
    let (binding, _) = crate::http::oauth::unified_state_binding(settings, config).map_err(|_| denied())?;
    mcp_gateway::http_common::oauth_http::active_goal_owner_guard(
        &oauth.state_dir, &binding, &oauth.local_client, &goal.owner,
    ).map(Some).map_err(|_| denied())
}

fn validate_root(config: &Path, settings: &Configuration, root: &Path) -> Result<(), String> {
    if !root.is_absolute()
        || root.canonicalize().ok().as_ref().map(|path| path.as_os_str()) != Some(root.as_os_str())
        || mcp_gateway::security::linux_fs::open_absolute_dir(root).is_err()
        || crate::protected_paths::is_mandatory(config, settings, root)
    {
        return Err("Review requires a canonical Git directory outside protected gateway state".into());
    }
    Ok(())
}

fn snapshot(config: &Path, id: &str) -> Result<Goal, String> {
    let store = Store::open_goals(config)?;
    load(&store)?.goals.remove(id).ok_or("Goal unavailable".into())
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    if args.first().is_some_and(|arg| arg == "grant") {
        return grant::cli(&args[1..]);
    }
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
    let (mut config, mut confirmed, mut review_root) = (None, false, None);
    while let Some(word) = words.next() {
        match word? {
            "--config" if config.is_none() => config = Some(PathBuf::from(words.next().ok_or(USAGE)??)),
            "--confirm-review" if !confirmed => confirmed = true,
            "--review-root" if prepare.is_some() && review_root.is_none() => {
                review_root = Some(PathBuf::from(words.next().ok_or(USAGE)??));
            }
            _ => return Err(USAGE.into()),
        }
    }
    if !confirmed { return Err("Explicit --confirm-review required".into()); }
    let config = resolve_config(config)?;
    println!("{}", publish_review(&config, id, revision, prepare, review_root.as_deref(), None)?);
    Ok(())
}

fn publish_review(
    config: &Path,
    id: &str,
    revision: u64,
    prepare: Option<(&str, &str, &str)>,
    review_root: Option<&Path>,
    fence: Option<&automatic::Fence<'_>>,
) -> Result<Value, String> {
    let action = if prepare.is_some() { "prepare" } else { "accept" };
    let policy = PolicyFile::lock(config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let audit_path = settings.audit_log.as_ref().ok_or("Review audit unavailable")?;
    let audit = AuditSink::open_with_limits(audit_path, settings.audit_limits)
        .map_err(|_| "Review audit unavailable")?;
    let (job_path, profiles) = settings.jobs.as_ref().ok_or("Review jobs unavailable")?;
    if !scoped_root_safe(&settings) { return Err("Private snapshot overlaps configured Standard roots".into()); }
    let mut goal = snapshot(config, id)?;
    if goal.revision != revision || !goal.require_review || goal.state.terminal()
        || goal.execution.is_active() || !goal.reported_ready()
    { return Err("Review requires the exact current gated goal, completed reported work and no active iteration".into()); }
    if let Some(fence) = fence {
        fence.check(&goal, &settings)?;
    } else if goal.review.as_ref().is_some_and(|plan| plan.automatic)
        || goal.execution.automatic_review_pending(revision)
    {
        return Err("Managed automatic review owns this revision".into());
    }
    let next_revision = revision.checked_add(1).ok_or("Goal revision overflow")?;
    let (review, approved_root) = if let Some((reviewer_id, profile_name, expected)) = prepare {
        let root = review_root.unwrap_or(&goal.workspace);
        if !root.starts_with(&goal.workspace) {
            return Err("Review root must belong to the goal workspace".into());
        }
        validate_root(config, &settings, root)?;
        let (commit, tree) = review_snapshot(root).map_err(|_| "Review requires the exact clean Git root")?;
        let profile = profiles.independent_review_profile(profile_name).ok_or("Bounded noninteractive check profile required")?;
        let principal=reviewer(&settings, &goal, Some(root), reviewer_id, &profile)?;
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|_| "Cannot generate review request")?;
        let mut plan = Review {
            revision: next_revision, reviewer: reviewer_id.to_owned(), profile,
            commit, tree, expected_stdout_sha256: expected.to_owned(),
            nonce: format!("{:032x}",u128::from_be_bytes(nonce)),
            request_id: String::new(), proof: None,credential_binding:None,dispatching:false,
            automatic: fence.is_some(),
        };
        plan.credential_binding=Some(plan.binding(&goal, principal, profiles)?);
        plan.request_id = plan.key(&goal);
        if !plan.operation().eligible(principal){return Err("Review profile exceeds isolated job limits".into());}
        (plan, principal.root.as_path())
    } else {
        let mut plan = goal.review.take().ok_or("No current independent check plan")?;
        let principal=reviewer(&settings, &goal, None, &plan.reviewer, &plan.profile)?;
        let root = principal.root.as_path();
        if plan.credential_binding.as_deref()!=Some(&plan.binding(&goal, principal, profiles)?) || !plan.operation().eligible(principal) {
            return Err("Review principal or grant changed".into());
        }
        validate_root(config, &settings, root)?;
        let (commit, tree) = review_snapshot(root).map_err(|_| "Review requires the exact clean Git root")?;
        if plan.automatic != fence.is_some() || plan.current_revision()!=Some(revision) || !plan.dispatching || plan.proof.is_some()
            || plan.commit != commit || plan.tree != tree
            || profiles.independent_review_profile(&plan.profile.name).as_ref() != Some(&plan.profile)
        { return Err("Review plan, Git snapshot or check profile changed".into()); }
        let (job_id, receipt_sha256) = verify_review_receipt(job_path, &plan.reviewer,
            &plan.request_id, root, &plan.operation(), &plan.expected_stdout_sha256)?;
        // Recheck worktree after reading the verified receipt. This is a local
        // operator snapshot, not a claim of a hermetic build.
        if review_snapshot(root).map_err(|_| "Review workspace changed")? != (commit, tree) {
            return Err("Review workspace changed".into());
        }
        plan.proof = Some(Proof { job_id, receipt_sha256 });
        (plan, root)
    };
    // Hold the grant until the fenced goal publication is durable.
    let _owner = owner_guard(config, &settings, &goal)?;
    let store = Store::open_goals(config)?;
    let mut registry = load(&store)?;
    let current = registry.goals.get_mut(id).ok_or("Goal unavailable")?;
    if current.revision != revision || current.execution.is_active() || current.state.terminal() {
        return Err("Goal revision changed before review publication".into());
    }
    let _commit = fence.map(|f| f.run.review_commit()).transpose()?;
    if let Some(fence) = fence {
        fence.check(current, &settings)?;
    }
    // An independent check signs its own result. The goal owner's linked
    // jobs still need terminal evidence before completion can release pins.
    if review.accepted() && !current.jobs.is_empty() {
        crate::jobs::goal_evidence::prepare(job_path, id, &current.owner, &current.jobs,
            &mut current.job_receipts, &current.jobs, true)
            .map_err(|_| "Goal evidence capture unavailable; inspect linked receipts")?;
        if !current.all_linked_jobs_captured() {
            return Err(LINKED_JOB_EVIDENCE_REQUIRED.into());
        }
    }
    current.revision = next_revision;
    current.updated_at = crate::http::unix_seconds().max(current.updated_at);
    current.state = if review.accepted() { State::Completed } else { State::Paused };
    current.active_task = None;
    current.completed_at = (current.state == State::Completed).then_some(current.updated_at);
    current.review = Some(review);
    let mut result = super::publish_with_jobs(&store, &registry, id, Some(job_path), &|id, phase| {
        audit.record_runtime_mode("local_operator", &format!("goal_review_{action}/{id}"),
            "standard", phase, crate::http::unix_seconds()).is_ok()
    })?;
    result["review"]["review_root"] = json!(approved_root);
    if let Some(completed)=registry.goals.get(id)
        && let Some(plan)=completed.review.as_ref()
        && let Some(proof)=&plan.proof {
        #[cfg(feature="test-hooks")]
        if std::env::var_os("VEYL_TEST_SCOPED_PIN_CRASH").as_deref()==Some(std::ffi::OsStr::new("review")) {
            let _=rustix::process::kill_process(rustix::process::getpid(),rustix::process::Signal::KILL);
        }
        if release_review_pin(job_path,&plan.reviewer,&proof.job_id,&plan.operation(),&proof.receipt_sha256).is_err() {
            eprintln!("Review receipt pin retained; gateway restart can reconcile published proof");
        }
        if crate::jobs::goal_evidence::release(job_path, id, &completed.owner, &[],
            &completed.jobs, &completed.job_receipts, true).is_err() {
            eprintln!("Goal evidence pin retained; gateway restart can reconcile published proof");
        }
    }
    Ok(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LaunchRequest{goal_id:String,request_id:String}

pub(crate) fn launch(config:&Path,settings:&Configuration,client:&Client,jobs:Option<&Jobs>,
    args:Value,record:impl Fn(&str,AuditPhase)->bool)->Result<Value,String>{
    let request:LaunchRequest=decode(args)?;
    dispatch(config, settings, client, jobs, request, record, None)
}

fn dispatch(
    config: &Path, settings: &Configuration, client: &Client, jobs: Option<&Jobs>,
    request: LaunchRequest, record: impl Fn(&str, AuditPhase) -> bool,
    fence: Option<&automatic::Fence<'_>>,
) -> Result<Value, String> {
    let id=&request.goal_id;
    if !is_id(id)|| !hex(&request.request_id,64){return Err("Invalid review request".into());}
    let store=Store::open_goals(config)?;
    let mut registry=load(&store)?;
    let goal=registry.goals.get_mut(id).ok_or("Review unavailable")?;
    let plan=goal.review.as_ref().ok_or("Review unavailable")?;
    let root = client.root.as_path();
    let (_, profiles) = settings.jobs.as_ref().ok_or("Scoped jobs unavailable")?;
    if plan.automatic != fence.is_some() || goal.state!=State::Paused || plan.proof.is_some() || plan.reviewer!=client.id
        || plan.request_id!=request.request_id
        || !plan.binding(goal,client,profiles).is_ok_and(|binding| plan.credential_binding == Some(binding))
        || reviewer(settings,goal,Some(root),&client.id,&plan.profile).is_err() || !plan.operation().eligible(client)
        || validate_root(config, settings, root).is_err()
        || !scoped_root_safe(settings) || plan.current_revision()!=Some(goal.revision) {
        let _=record(&format!("{id}/denied"),AuditPhase::Failure);
        return Err("Review admission denied or stale".into());
    }
    let _owner = owner_guard(config, settings, goal).inspect_err(|_| {
        let _ = record(&format!("{id}/denied"), AuditPhase::Failure);
    })?;
    let _commit = fence.map(|f| f.run.review_commit()).transpose()?;
    if let Some(fence) = fence {
        fence.check(goal, settings)?;
    }
    let jobs=jobs.ok_or("Scoped jobs unavailable")?;
    let operation=plan.operation();
    if plan.dispatching {
        return jobs.scoped_status(&client.id,root,&operation)?
            .ok_or("Review dispatch uncertain; no automatic replay".into());
    }
    goal.review.as_mut().ok_or("Review unavailable")?.dispatching=true;
    goal.revision=goal.revision.checked_add(1).ok_or("Goal revision overflow")?;
    goal.updated_at=crate::http::unix_seconds().max(goal.updated_at);
    publish(&store,&registry,id,&|id,phase|record(&format!("{id}/dispatch"),phase))?;
    if let Some(fence) = fence {
        automatic::crash_at("dispatching");
        fence.check_live()?;
    }
    jobs.scoped_start(client,&operation)
}
