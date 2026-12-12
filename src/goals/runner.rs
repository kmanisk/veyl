//! Explicit foreground controller. Each reasoning turn is a signed durable job.
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use mcp_gateway::security::audit::AuditSink;
use mcp_gateway::security::policy::ExecutionMode;
use rustix::fd::OwnedFd;

use super::*;
use crate::http::operator::{PolicyFile, verify_approvals};
use crate::jobs::{JobPolicy, Jobs};

#[path = "schedule.rs"]
mod schedule;
pub(crate) use schedule::dashboard as schedule_dashboard;

#[path = "supervisor.rs"]
pub(crate) mod supervisor;

pub(super) fn schedule_cli(args: &[OsString]) -> Result<(), String> {
    schedule::cli(args)
}

const USAGE: &str = "Usage: veyl goal run|retry ID --runner ABSOLUTE_PATH --confirm-runner [--iterations N] [--seconds N] [--retries N] [--config PATH]";
const MAX_ITERATIONS: u32 = 16;
const MAX_SECONDS: u64 = 86_400;
const MAX_OUTPUT: usize = 16_384;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Execution {
    #[serde(default)]
    history: Vec<Iteration>,
    active: Option<Active>,
    budget: Option<Budget>,
    stop_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    human_request: Option<HumanRequest>,
}

pub(super) const HUMAN_BLOCKER: &str = "Awaiting operator answer";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HumanRequest {
    id: String,
    question: String,
    generation: u64,
    iteration: u32,
    answer: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HumanQuestion {
    question: String,
}

fn human_text(value: &str) -> bool {
    text(value, 1024) && !value.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Iteration {
    number: u32,
    started_at: u64,
    ended_at: u64,
    job_id: Option<String>,
    outcome: String,
    detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    continuation: Option<Continuation>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Active {
    number: u32,
    started_at: u64,
    job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    continuation: Option<Continuation>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Prepared,
    Claimed,
    Dispatching,
    Uncertain,
    Confirmed,
    Failed,
    Cancelled,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Continuation {
    phase: Phase,
    request_id: String,
    generation: u64,
    argv_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    receipt_binding: Option<String>,
}

impl Continuation {
    fn valid(&self, terminal: bool) -> bool {
        self.generation > 0
            && self.receipt_binding.as_ref().is_none_or(|s| s.len() == 64
                && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
            && self.request_id.len() == 64
            && self.argv_sha256.len() == 64
            && [&self.request_id, &self.argv_sha256].iter().all(|s|
                s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
            && if terminal {
                matches!(self.phase, Phase::Confirmed | Phase::Failed | Phase::Cancelled | Phase::Uncertain)
            } else {
                matches!(self.phase, Phase::Prepared | Phase::Claimed | Phase::Dispatching | Phase::Uncertain)
            }
    }
}

fn argv_hash(argv: &[String]) -> String {
    let mut hash = Sha256::new();
    for arg in argv {
        hash.update((arg.len() as u64).to_be_bytes());
        hash.update(arg.as_bytes());
    }
    format!("{:x}", hash.finalize())
}

// Actual process death is enabled only in dedicated fixture builds.
fn crash_at(_stage: &str) {
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_CONTINUATION_CRASH").as_deref() == Ok(_stage) {
        let _ = rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

// Deterministic race fixture. No stop hook is compiled into release builds.
fn stop_at(_stage: &str) {
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_CONTINUATION_STOP").as_deref() == Ok(_stage) {
        let _ = rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::STOP);
    }
}

impl Active {
    fn same_operation(&self, other: &Self) -> bool {
        self.number == other.number
            && match (&self.continuation, &other.continuation) {
                (Some(a), Some(b)) => a.generation == b.generation
                    && a.request_id == b.request_id && a.argv_sha256 == b.argv_sha256
                    && a.receipt_binding == b.receipt_binding,
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Budget {
    runner: PathBuf,
    digest: String,
    deadline: u64,
    through: u32,
    retries: u32,
    failures: u32,
    stagnant: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    managed: Option<ManagedAuthorization>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ManagedAuthorization {
    generation: u64,
    grant: String,
    credential: String,
    epoch: String,
    boot_id: String,
    boot_deadline: u64,
    resume_on_restart: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    confined: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    review: Option<ManagedReview>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ManagedReview {
    selection: review::automatic::Selection,
    binding: String,
    ready_revision: Option<u64>,
}

impl ManagedAuthorization {
    fn valid(&self) -> bool {
        self.generation > 0 && !self.grant.is_empty() && self.grant.len() <= 256
            && self.credential.len() == 64
            && self.credential.bytes().all(|b| b.is_ascii_hexdigit())
            && is_id(&self.epoch) && self.boot_id.len() == 36 && self.boot_deadline > 0
            && self.review.as_ref().is_none_or(|review| {
                review.selection.valid() && review.binding.len() == 64
                    && review.ready_revision.is_none_or(|revision| revision > self.generation)
            })
    }
}

fn credential_binding(client: &crate::http::admission::Client) -> String {
    format!("{:x}", Sha256::digest(json!([
        "veyl-managed-goal-principal-v1", client.id, client.root, client.credential_digest()
    ]).to_string().as_bytes()))
}

impl Execution {
    pub(super) fn session_timeline(&self, timeline: &mut super::sessions::Timeline) {
        use super::sessions::Source;

        for turn in &self.history {
            let sequence = 2 * u64::from(turn.number);
            timeline.push(turn.started_at, Source::Native, sequence - 1, json!("iteration_started"));
            timeline.push(turn.ended_at, Source::Native, sequence, json!("iteration_finished"));
        }
        if let Some(turn) = &self.active {
            let sequence = 2 * u64::from(turn.number) - 1;
            timeline.push(turn.started_at, Source::Native, sequence, json!("iteration_started"));
        }
    }

    pub(super) fn session_summary(&self, limit: usize) -> Value {
        let recent: Vec<_> = self.history.iter().rev().take(limit).map(|turn| {
            json!({"number":turn.number,"started_at":turn.started_at,
                "ended_at":turn.ended_at,"job_id":turn.job_id,"outcome":turn.outcome,
                "phase":turn.continuation.as_ref().map(|row|row.phase)})
        }).collect();
        let active = self.active.as_ref().map(|turn|json!({
            "number":turn.number,"started_at":turn.started_at,"job_id":turn.job_id,
            "phase":turn.continuation.as_ref().map(|row|row.phase)
        }));
        json!({"total":self.history.len(),"recent":recent,"active":active,
            "managed":self.is_managed(),"awaiting_answer":self.awaiting_answer()})
    }

    pub(super) fn is_empty(&self) -> bool {
        self.history.is_empty()
            && self.active.is_none()
            && self.budget.is_none()
            && self.stop_reason.is_none()
            && self.human_request.is_none()
    }

    pub(super) fn awaiting_answer(&self) -> bool {
        self.human_request.as_ref().is_some_and(|r| r.answer.is_none())
    }

    pub(super) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(super) fn count(&self) -> u32 {
        self.history.last().map_or(0, |turn| turn.number)
    }

    pub(super) fn resume_paused_iteration(&mut self) {
        if self
            .history
            .last()
            .is_some_and(|turn| turn.outcome == "paused")
        {
            self.stop_reason = None;
        }
    }

    pub(super) fn recurrence_may_continue(&self) -> bool {
        self.active.is_none()
            && self.history.last().is_some_and(|last| {
                matches!(last.outcome.as_str(), "progress" | "completed")
            })
    }

    pub(super) fn is_managed(&self) -> bool {
        self.budget.as_ref().is_some_and(|b| b.managed.is_some())
    }

    pub(super) fn automatic_review_pending(&self, revision: u64) -> bool {
        self.budget.as_ref().and_then(|budget| budget.managed.as_ref())
            .and_then(|auth| auth.review.as_ref())
            .and_then(|review| review.ready_revision) == Some(revision)
    }

    pub(super) fn review_owner_authorized(
        &self, goal: &Goal, settings: &crate::http::admission::Configuration,
        run: &supervisor::ManagedRun, config: &Path,
    ) -> bool {
        self.budget.as_ref().and_then(|budget| budget.managed.as_ref()).is_some_and(|auth| {
            auth.generation == run.generation && auth.epoch == run.epoch
                && managed_client(goal, settings, config, auth.confined).is_ok_and(|(client, grant)| {
                    grant == auth.grant && credential_binding(client) == auth.credential
                })
        })
    }

    pub(super) fn controller_deadline(&self) -> Option<u64> {
        self.budget.as_ref().map(|budget| budget.deadline)
    }

    pub(super) fn controller_budget_live(&self) -> bool {
        self.budget.as_ref().is_some_and(|budget| budget.deadline > crate::http::unix_seconds()
            && budget.managed.as_ref().is_none_or(|managed| {
                supervisor::boot_id().ok().as_ref() == Some(&managed.boot_id)
                    && supervisor::boot_seconds() < managed.boot_deadline
            }))
    }

    pub(super) fn controller_generation(&self) -> Option<u64> {
        self.budget.as_ref().and_then(|b| b.managed.as_ref()).map(|m| m.generation)
            .or_else(|| self.active.as_ref().and_then(|turn| {
                turn.continuation.as_ref().map(|continuation| continuation.generation)
            }))
    }

    pub(super) fn stop_reason(&self) -> Option<&str> {
        self.stop_reason.as_deref()
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if self.human_request.as_ref().is_some_and(|r|
            !is_id(&r.id) || !human_text(&r.question) || r.generation == 0 || r.iteration == 0
                || r.iteration > self.count() || r.answer.as_deref().is_some_and(|a| !human_text(a))
                || r.answer.is_none() && (!self.is_managed() || self.is_active()))
            || self.history.len() > MAX_ITERATIONS as usize
            || self.history.iter().any(|turn| {
                turn.number == 0
                    || turn.continuation.as_ref().is_some_and(|c| !c.valid(true)
                        || c.phase == Phase::Uncertain && turn.outcome != "interrupted")
                    || turn.started_at > turn.ended_at
                    || turn.job_id.as_deref().is_some_and(|id| !is_id(id))
                    || !matches!(
                        turn.outcome.as_str(),
                        "progress"
                            | "failed"
                            | "blocked"
                            | "timed_out"
                            | "interrupted"
                            | "cancelled"
                            | "paused"
                            | "completed"
                    )
                    || !text(&turn.detail, 1024)
            })
            || self
                .history
                .windows(2)
                .any(|w| w[0].number.checked_add(1) != Some(w[1].number))
            || self.active.as_ref().is_some_and(|turn| {
                self.count().checked_add(1) != Some(turn.number)
                    || turn.continuation.as_ref().is_some_and(|c| !c.valid(false)
                        || matches!(c.phase, Phase::Prepared | Phase::Claimed) && turn.job_id.is_some())
                    || turn.job_id.as_deref().is_some_and(|id| !is_id(id))
                    || self.budget.is_none()
            })
            || self.budget.as_ref().is_some_and(|budget| {
                !budget.runner.is_absolute()
                    || budget.digest.len() != 64
                    || budget.deadline == 0
                    || budget.through < self.count()
                    || budget.retries > 5
                    || budget.failures > budget.retries + 1
                    || budget.stagnant > 3
                    || budget.managed.as_ref().is_some_and(|m| !m.valid())
            })
            || self
                .stop_reason
                .as_deref()
                .is_some_and(|reason| !text(reason, 1024))
        {
            return Err("Invalid goal execution history".into());
        }
        Ok(())
    }
}

struct Options {
    runner: PathBuf,
    digest: String,
    iterations: u32,
    seconds: u64,
    retries: u32,
    expected_grant: Option<String>,
}

impl Options {
    fn check_grant(&self, client: &crate::http::admission::Client) -> Result<(), String> {
        if self.expected_grant.as_ref().is_some_and(|revision| client.yolo_revision.as_ref() != Some(revision)) {
            return Err("Scheduled runner authorization changed".into());
        }
        Ok(())
    }
}

// Adapters prepare a single bounded model turn; all adapters must go
// through the existing signed job admission and reconciliation path.
trait ModelRunner {
    fn prepare_turn(&self, context: &str) -> Result<Vec<String>, String>;
}

impl ModelRunner for Options {
    fn prepare_turn(&self, context: &str) -> Result<Vec<String>, String> {
        if identify(&self.runner)? != (self.runner.clone(), self.digest.clone()) {
            return Err("Runner changed before launch".into());
        }
        let mut argv = vec![self.runner.to_str().ok_or("Runner path must be UTF-8")?.to_owned()];
        argv.extend(chunks(context));
        Ok(argv)
    }
}

pub(super) struct Controller<'a> {
    pub(super) config: &'a Path,
    pub(super) goal_id: &'a str,
    pub(super) audit: AuditSink,
    pub(super) jobs: Jobs,
    pub(super) job_path: PathBuf,
    _guard: OwnedFd,
    managed: Option<supervisor::ManagedRun>,
    scheduled_admission: Option<supervisor::AutonomyAdmission>,
    scheduled_signal: Option<Arc<supervisor::Signal>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    progress: String,
    #[serde(default)]
    roadmap: Option<Vec<Task>>,
    #[serde(default)]
    acceptance_criteria: Option<Vec<Criterion>>,
    #[serde(default)]
    blockers: Option<Vec<String>>,
    #[serde(default)]
    decisions: Option<Vec<String>>,
    #[serde(default)]
    findings: Option<Vec<String>>,
    #[serde(default)]
    evidence: Option<Vec<String>>,
    checkpoint: Option<Checkpoint>,
    #[serde(default)]
    human_request: Option<HumanQuestion>,
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    let retry = args[0] == "retry";
    let id = args
        .get(1)
        .and_then(|id| id.to_str())
        .filter(|id| is_id(id))
        .ok_or(USAGE)?;
    let (mut runner, mut config) = (None, None);
    let (mut iterations, mut seconds, mut retries) = (None, None, None);
    let mut confirmed = false;
    let mut flags = args[2..].iter();
    while let Some(arg) = flags.next() {
        match arg.to_str().ok_or(USAGE)? {
            "--runner" if runner.is_none() => {
                runner = Some(PathBuf::from(flags.next().ok_or(USAGE)?))
            }
            "--config" if config.is_none() => {
                config = Some(PathBuf::from(flags.next().ok_or(USAGE)?))
            }
            "--confirm-runner" if !confirmed => confirmed = true,
            "--iterations" if iterations.is_none() => {
                iterations = Some(number(flags.next(), 1, MAX_ITERATIONS.into())? as u32)
            }
            "--seconds" if seconds.is_none() => {
                seconds = Some(number(flags.next(), 1, MAX_SECONDS)?)
            }
            "--retries" if retries.is_none() => retries = Some(number(flags.next(), 0, 5)? as u32),
            _ => return Err(USAGE.into()),
        }
    }
    if !confirmed {
        return Err(
            "Explicit --confirm-runner required for host execution and possible model charges"
                .into(),
        );
    }
    let (runner, digest) = identify(&runner.ok_or(USAGE)?)?;
    let options = Options {
        runner,
        digest,
        iterations: iterations.unwrap_or(8),
        seconds: seconds.unwrap_or(900),
        retries: retries.unwrap_or(2),
        expected_grant: None,
    };
    let config = resolve_config(config)?;
    let controller = Controller::open(&config, id)?;
    controller.run(&options, retry)
}

fn number(arg: Option<&OsString>, min: u64, max: u64) -> Result<u64, String> {
    arg.and_then(|arg| arg.to_str())
        .and_then(|n| n.parse().ok())
        .filter(|n| (min..=max).contains(n))
        .ok_or(USAGE.into())
}

pub(super) fn abandon_cli(args: &[OsString]) -> Result<(), String> {
    const ABANDON: &str = "Usage: veyl goal abandon-continuation ID --revision N --generation N --confirm-abandon [--config PATH]";
    let id = args.first().and_then(|v| v.to_str()).filter(|v| is_id(v)).ok_or(ABANDON)?;
    let (mut revision, mut generation, mut config, mut confirmed) = (None, None, None, false);
    let mut flags = args[1..].iter();
    while let Some(arg) = flags.next() {
        match arg.to_str() {
            Some("--revision") if revision.is_none() => revision = Some(number(flags.next(), 1, u64::MAX)?),
            Some("--generation") if generation.is_none() => generation = Some(number(flags.next(), 1, u64::MAX)?),
            Some("--config") if config.is_none() => config = Some(PathBuf::from(flags.next().ok_or(ABANDON)?)),
            Some("--confirm-abandon") if !confirmed => confirmed = true,
            _ => return Err(ABANDON.into()),
        }
    }
    if !confirmed {
        return Err("Explicit confirmation required: abandonment does not prove execution did not happen".into());
    }
    let config = resolve_config(config)?;
    let controller = Controller::open(&config, id)?;
    controller.abandon(revision.ok_or(ABANDON)?, generation.ok_or(ABANDON)?)
}

fn identify(path: &Path) -> Result<(PathBuf, String), String> {
    use std::{io::Read, os::unix::fs::MetadataExt};
    if !path.is_absolute() {
        return Err("Runner requires an explicit absolute executable path".into());
    }
    let path = path
        .canonicalize()
        .map_err(|_| "Runner executable unavailable")?;
    let file = std::fs::File::open(&path).map_err(|_| "Runner executable unavailable")?;
    let metadata = file.metadata().map_err(|_| "Runner metadata unavailable")?;
    let uid = rustix::process::geteuid().as_raw();
    if !metadata.is_file()
        || !matches!(metadata.uid(), 0) && metadata.uid() != uid
        || metadata.mode() & 0o6022 != 0
        || metadata.mode() & 0o100 == 0
        || metadata.len() > 64 * 1024 * 1024
    {
        return Err("Runner must be an executable owned by the operator or root and cannot grant elevated privileges".into());
    }
    let mut file = file.take(64 * 1024 * 1024 + 1);
    let mut hasher = Sha256::new();
    if std::io::copy(&mut file, &mut hasher).map_err(|_| "Cannot hash runner")? != metadata.len() {
        return Err("Runner executable changed while being read".into());
    }
    Ok((path, format!("{:x}", hasher.finalize())))
}

pub(super) fn open_goal_store(config: &Path) -> Result<Store, String> {
    for _ in 0..25 {
        match Store::open_goals(config) {
            Err(error) if error == "State in use or lock unavailable" => {
                std::thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
    Store::open_goals(config)
}

impl<'a> Controller<'a> {
    fn open(config: &'a Path, goal_id: &'a str) -> Result<Self, String> {
        let guard = {
            let store = open_goal_store(config)?;
            get(&load(&store)?, goal_id, None)?;
            store.goal_run_guard(goal_id)?
        };
        let policy = PolicyFile::lock(config, false)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        let audit_path = settings
            .audit_log
            .as_ref()
            .ok_or("Goals require an audit ledger")?;
        let (job_path, profiles) = settings
            .jobs
            .as_ref()
            .ok_or("Goals require configured jobs")?;
        Ok(Self {
            config,
            goal_id,
            job_path: job_path.clone(),
            _guard: guard,
            managed: None,
            scheduled_admission: None,
            scheduled_signal: None,
            jobs: Jobs::open(
                job_path,
                profiles.clone(),
                audit_path,
                settings.audit_limits,
            )?,
            audit: AuditSink::open_with_limits(audit_path, settings.audit_limits)
                .map_err(|_| "Goal audit unavailable")?,
        })
    }

    fn open_store(&self) -> Result<Store, String> {
        open_goal_store(self.config)
    }

    fn print_goal(&self) -> Result<(), String> {
        let store = self.open_store()?;
        let registry = load(&store)?;
        let goal = registry.goals.get(self.goal_id).ok_or("Goal unavailable")?;
        let view = goal.with_liveness(&store, json!(goal));
        println!("{}", serde_json::to_string_pretty(&view).map_err(|_| "Cannot encode goal response")?);
        Ok(())
    }

    fn read(&self) -> Result<Goal, String> {
        self.read_locked(&self.open_store()?)
    }

    fn read_locked(&self, store: &Store) -> Result<Goal, String> {
        let mut registry = load(store)?;
        registry
            .goals
            .remove(self.goal_id)
            .ok_or("Goal unavailable".into())
    }

    fn change(
        &self,
        action: &str,
        change: impl FnOnce(&mut Goal) -> Result<(), String>,
    ) -> Result<(), String> {
        let store = self.open_store()?;
        self.change_locked(&store, action, change)
    }

    fn change_locked(
        &self,
        store: &Store,
        action: &str,
        change: impl FnOnce(&mut Goal) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut registry = load(store)?;
        let goal = registry
            .goals
            .get_mut(self.goal_id)
            .ok_or("Goal unavailable")?;
        goal.review = None;
        goal.updated_at = crate::http::unix_seconds().max(goal.updated_at);
        goal.revision = goal
            .revision
            .checked_add(1)
            .ok_or("Invalid goal revision")?;
        change(goal)?;
        goal.workers.stop_if_needed(goal.state);
        publish(store, &registry, self.goal_id, &|id, phase| {
            self.audit
                .record_runtime_mode(
                    "local_operator",
                    &format!("goal_{action}/{id}"),
                    "standard",
                    phase,
                    crate::http::unix_seconds(),
                )
                .is_ok()
        })?;
        Ok(())
    }

    fn scheduled_stop_reason(&self, store: &Store) -> Option<&'static str> {
        match self.scheduled_admission.as_ref()?.still_enabled(store) {
            Ok(true) => None,
            Ok(false) => Some(schedule::AUTONOMY_CHANGED),
            Err(_) => Some("Scheduled autonomy settings unavailable"),
        }
    }

    fn run(&self, options: &Options, retry: bool) -> Result<(), String> {
        let initial = self.read()?;
        self.check_managed(&initial)?;
        if initial.workers.active() {
            return Err("Worker offers own this goal; acknowledge them or pause before local execution".into());
        }
        self.release_completed_pins(&initial);
        if matches!(initial.state, State::Completed | State::Cancelled)
            && !initial.execution.is_active()
        {
            return Err("Goal is already terminal".into());
        }
        if retry && initial.execution.is_active() {
            return Err("Reconcile the active iteration with goal run before retrying".into());
        }
        if !initial.execution.is_active() && (retry || initial.execution.budget.is_none()) {
            let (_policy, settings) = self.authority()?;
            options.check_grant(eligible_client(&initial, &settings)?)?;
            self.change(if retry { "retry" } else { "run" }, |goal| {
                if matches!(goal.state, State::Completed | State::Cancelled)
                    || !goal.blockers.is_empty()
                {
                    return Err("Resolve the goal's blockers before starting another run".into());
                }
                goal.execution.budget = Some(Budget {
                    runner: options.runner.clone(),
                    digest: options.digest.clone(),
                    deadline: crate::http::unix_seconds().saturating_add(options.seconds),
                    through: goal
                        .execution
                        .count()
                        .checked_add(options.iterations)
                        .ok_or("Iteration counter overflow")?,
                    retries: options.retries,
                    failures: 0,
                    stagnant: 0,
                    managed: None,
                });
                goal.execution.stop_reason = None;
                goal.completed_at = None;
                goal.state = State::Running;
                Ok(())
            })?;
        }

        let mut schedule_stopped = None;
        loop {
            let goal = {
                let store = self.open_store()?;
                let goal = self.read_locked(&store)?;
                if goal.state == State::Running
                    && let Some(reason) = self.scheduled_stop_reason(&store)
                {
                    self.change_locked(&store, "schedule_stop", |current| {
                        current.state = State::Paused;
                        current.execution.stop_reason = Some(reason.into());
                        Ok(())
                    })?;
                    schedule_stopped = Some(reason);
                    continue;
                }
                goal
            };
            self.check_managed(&goal)?;
            if let Some(run) = &self.managed {
                if run.shutdown_requested() {
                    return Err("Gateway stopped; reconcile the existing managed run before continuing".into());
                }
                if run.stop_requested() && goal.state == State::Running {
                    self.stop("Autonomy disabled by operator")?;
                    continue;
                }
            }
            if let Some(signal) = &self.scheduled_signal {
                if signal.shutdown_requested() {
                    return Err("Gateway stopped; reconcile the existing scheduled run before continuing".into());
                }
                if signal.stop_requested() && goal.state == State::Running {
                    self.stop(schedule::AUTONOMY_CHANGED)?;
                    continue;
                }
            }
            if let Some(active) = &goal.execution.active {
                self.reconcile(&goal, active)?;
                continue;
            }
            if let Some(reason) = schedule_stopped {
                return Err(reason.into());
            }
            if goal.state == State::Paused && review::automatic::pending(&goal)
                && let Some(run) = &self.managed
                && let Some(budget) = &goal.execution.budget
                && let Some(review) = budget.managed.as_ref().and_then(|auth| auth.review.as_ref())
            {
                return review::automatic::reconcile(self, run, &review.selection,
                    &review.binding, budget.deadline, &goal);
            }
            if goal.state != State::Running || goal.execution.stop_reason.is_some() {
                return if self.managed.is_some() { Ok(()) } else { self.print_goal() };
            }
            let budget = goal
                .execution
                .budget
                .as_ref()
                .ok_or("Goal run has no budget")?;
            if budget.runner != options.runner || budget.digest != options.digest {
                return Err("Runner changed. Authorize it with goal retry and a new budget".into());
            }
            let now = crate::http::unix_seconds();
            if goal.execution.count() >= budget.through
                || now >= budget.deadline
                || self.managed.as_ref().is_some_and(|r| r.expired())
                || goal.jobs.len() >= 32
            {
                self.stop("Execution budget reached")?;
                continue;
            }
            if let Some(run) = &self.managed
                && budget.failures > 0
                && let Some(last) = goal.execution.history.last() {
                let retry_at = last.ended_at.saturating_add(1_u64 << budget.failures.min(4));
                if now < retry_at {
                    let wake = supervisor::watch_progress(None, self.config)?;
                    let current = self.read()?;
                    if current.revision == goal.revision {
                        run.wait(&wake, retry_at.min(budget.deadline), false, false)?;
                    }
                    continue;
                }
            }
            let context = match context(&goal) {
                Ok(context) => context,
                Err(reason) => {
                    // No iteration intent has been published or job admitted yet.
                    // Keep the full stored context; never silently truncate it.
                    self.stop(&reason)?;
                    continue;
                }
            };
            let (policy, settings) = self.authority()?;
            let confined = budget.managed.as_ref().is_some_and(|m| m.confined);
            let client = if let Some(managed) = &budget.managed {
                let (client, grant) = managed_client(&goal, &settings, self.config, confined)?;
                if grant != managed.grant || credential_binding(client) != managed.credential {
                    return Err("Managed goal authority changed; explicit authorization required".into());
                }
                client
            } else { eligible_client(&goal, &settings)? };
            options.check_grant(client)?;
            if confined {
                confined_runner(&options.runner, &goal.workspace)?;
                self.jobs.confined_goal_preflight(client.job_root.as_ref().ok_or("Goal workspace unavailable")?)?;
            }

            let timeout = (budget.deadline - now).min(client.job_runtime_limit_seconds);
            let timeout = if confined { timeout.min(crate::jobs::SHORT_RUNTIME_MAX) } else { timeout };
            let timeout = self.managed.as_ref().map_or(timeout, |r| timeout.min(r.remaining()));
            if timeout == 0 {
                self.stop("Execution budget reached")?;
                continue;
            }
            let authority = client.yolo_revision.as_deref().map(|rev| (self.config, rev));
            let confined_authority = if confined {
                Some(crate::jobs::ConfinedAuthority::new(self.config, &policy, &goal.owner, &goal.workspace, client.expires_at)?)
            } else { None };
            let binding = crate::jobs::goal_binding(authority, confined_authority.as_ref(), timeout,
                client.job_cpu_percent_limit, client.job_memory_bytes_limit,
                MAX_OUTPUT.min(client.job_output_limit_bytes));
            let mut argv = options.prepare_turn(&context)?;
            // env receives an absolute, digest-checked workspace executable, not shell text.
            if confined { argv.insert(0, "/usr/bin/env".into()); }
            let argv_sha256 = argv_hash(&argv);
            let generation = goal.revision.checked_add(1).ok_or("Goal revision overflow")?;
            let number = goal.execution.count().checked_add(1).ok_or("Iteration overflow")?;
            let request = format!("{:x}", Sha256::digest(json!([
                "veyl-continuation-v1", goal.owner, goal.workspace, goal.id, number,
                generation, options.digest, argv_sha256, binding
            ]).to_string().as_bytes()));
            let active = Active {
                number,
                started_at: now,
                job_id: None,
                continuation: Some(Continuation {
                    phase: Phase::Prepared, request_id: request.clone(), generation, argv_sha256,
                    receipt_binding: Some(binding.clone()),
                }),
            };
            self.change("iteration_start", |current| {
                if current.state != State::Running || current.revision != goal.revision + 1
                    || current.workers.active() {
                    return Err("Goal changed before iteration admission".into());
                }
                current.execution.active = Some(active.clone());
                Ok(())
            })?;
            crash_at("prepared");
            self.advance_phase(number, generation, Phase::Prepared, Phase::Claimed)?;
            crash_at("claimed");
            stop_at("claimed");
            // Keep the same lock used by HTTP/local goal lifecycle mutations
            // through short job admission, never through child execution.
            let fence = self.begin_dispatch(&goal, &active)?;
            crash_at("dispatching");
            stop_at("dispatching");
            // Native workers revalidate their exact native grant at spawn.
            // Confined Standard admission holds the policy through the short
            // signed job publication, never through child execution.
            let policy = confined.then_some(policy);
            let job_policy = JobPolicy {
                scoped_operation: None,
                goal_binding: Some(&binding),
                confined_authority: confined_authority.as_ref(),
                oauth_family: false,
                oauth_bounded_workspace: false,
                yolo: false,
                session: None,
                native_authority: client
                    .yolo_revision
                    .as_deref()
                    .map(|rev| (self.config, rev)),
                oauth: None,
                full: !confined,
                job_runtime_limit_seconds: client.job_runtime_limit_seconds,
                native_default_timeout: client.native_default_timeout,
                job_cpu_percent_limit: client.job_cpu_percent_limit,
                job_memory_bytes_limit: client.job_memory_bytes_limit,
                job_output_limit_bytes: client.job_output_limit_bytes,
                job_retention_count: client.job_retention_count,
                broad: None,
                workspace_mounts: confined.then_some(&[]),
            };
            let mut args = json!({"argv":argv, "timeout_seconds":timeout, "wait_seconds":0,
                "max_output_bytes":MAX_OUTPUT.min(client.job_output_limit_bytes), "request_id":request});
            if confined {
                args["cpu_percent"] = json!(client.job_cpu_percent_limit);
                args["memory_bytes"] = json!(client.job_memory_bytes_limit);
            }
            let result = self.jobs.call(
                Tool::TaskRun,
                Some(&args),
                &goal.owner,
                client
                    .job_root
                    .as_ref()
                    .ok_or("Goal workspace unavailable")?,
                job_policy,
            );
            drop(policy);
            drop(fence);
            if result["isError"] == false {
                crash_at("launched");
                let job: Value = serde_json::from_str(
                    result["content"][0]["text"]
                        .as_str()
                        .ok_or("Invalid job response")?,
                )
                .map_err(|_| "Invalid job response")?;
                self.attach(
                    &active,
                    job["job_id"]
                        .as_str()
                        .filter(|id| is_id(id))
                        .ok_or("Invalid job receipt")?,
                )?;
            } else {
                // A launch error can occur after spawn. Reconcile by request
                // before allowing a new attempt or reporting a policy error.
                eprintln!(
                    "Goal iteration requires reconciliation: {}",
                    result["content"][0]["text"]
                        .as_str()
                        .unwrap_or("job unavailable")
                );
            }
        }
    }

    fn check_managed(&self, goal: &Goal) -> Result<(), String> {
        let stored = goal.execution.budget.as_ref().and_then(|b| b.managed.as_ref());
        match (&self.managed, stored) {
            (None, None) => Ok(()),
            (Some(run), Some(auth)) if run.generation == auth.generation
                && goal.require_review => Ok(()),
            _ => Err("Managed goal requires its explicitly authorized supervisor generation".into()),
        }
    }

    fn prepare_managed(
        &mut self,
        request: &supervisor::Start,
        mut run: supervisor::ManagedRun,
    ) -> Result<Options, String> {
        let initial = self.read()?;
        if initial.revision != request.revision || initial.state.terminal()
            || !initial.require_review || initial.workers.active()
            || (!initial.blockers.is_empty() && request.answer.is_none())
            || initial.execution.awaiting_answer() != request.answer.is_some() {
            return Err("Managed execution requires exact goal revision, resolved blockers, and independent review".into());
        }
        let (_policy, settings) = self.authority()?;
        let confined = request.confirm_confined_runner;
        let (client, grant) = managed_client(&initial, &settings, self.config, confined)?;
        let credential = credential_binding(client);
        let (runner, digest) = identify(&request.runner)?;
        if runner != request.runner || digest != request.runner_sha256 {
            return Err("Approved runner identity changed".into());
        }
        if confined {
            confined_runner(&runner, &initial.workspace)?;
            if !request.recover {
                self.jobs.confined_goal_preflight(client.job_root.as_ref().ok_or("Goal workspace unavailable")?)?;
            }
        }
        let options = Options {
            runner, digest, iterations: request.iterations, seconds: request.seconds,
            retries: request.retries, expected_grant: (!confined).then(|| grant.clone()),
        };
        if request.recover {
            let budget = initial.execution.budget.as_ref().ok_or("No managed budget to recover")?;
            let auth = budget.managed.as_ref().ok_or("No managed generation to recover")?;
            if !(matches!(initial.state, State::Running | State::Paused) || request.answer.is_some() && initial.state == State::Blocked)
                || budget.runner != options.runner || budget.digest != options.digest
                || auth.confined != confined || auth.grant != grant || auth.credential != credential {
                return Err("Managed recovery authorization or state changed".into());
            }
            run.generation = auth.generation;
            // An operator disable/enable cycle or reboot invalidates new
            // dispatch under the old authorization. Explicit recovery can
            // still reconcile the previously admitted signed turn.
            run.boot_deadline = auth.boot_deadline;
            if supervisor::boot_id()? != auth.boot_id {
                run.boot_deadline = supervisor::boot_seconds();
                run.request_stop();
            }
            if let Some(answer) = &request.answer {
                if auth.epoch != run.epoch || run.expired() || run.stop_requested()
                    || run.shutdown_requested() || crate::http::unix_seconds() >= budget.deadline
                    || initial.execution.count() >= budget.through
                    || initial.execution.is_active() || initial.blockers != [HUMAN_BLOCKER] {
                    return Err("Original managed authorization or remaining budget unavailable".into());
                }
                let generation = auth.generation;
                self.change("human_answer", |goal| {
                    if goal.revision != request.revision.checked_add(1).ok_or("Revision overflow")?
                        || !matches!(goal.state, State::Blocked | State::Paused)
                        || goal.blockers != [HUMAN_BLOCKER] || goal.execution.is_active()
                        || run.expired() || run.stop_requested() || run.shutdown_requested()
                        || crate::http::unix_seconds() >= budget.deadline {
                        return Err("Human request changed before answer".into());
                    }
                    let pending = goal.execution.human_request.as_mut()
                        .filter(|r| r.answer.is_none() && r.id == answer.request_id && r.generation == generation)
                        .ok_or("Human request unavailable or already answered")?;
                    pending.answer = Some(answer.text.clone());
                    goal.blockers.clear();
                    goal.state = State::Running;
                    goal.execution.stop_reason = None;
                    Ok(())
                })?;
            } else if auth.epoch != run.epoch || (initial.state != State::Running
                && !review::automatic::pending(&initial)) {
                run.request_stop();
            }
        } else {
            if initial.execution.is_active() || initial.reported_ready() {
                return Err("Reconcile the existing iteration or complete independent review first".into());
            }
            let review = request.auto_review.as_ref().map(|selection| {
                Ok::<_, String>(ManagedReview {
                    selection: selection.clone(),
                    binding: selection.authorize(self.config, &settings, &initial)?,
                    ready_revision: None,
                })
            }).transpose()?;
            let generation = initial.revision.checked_add(1).ok_or("Goal revision overflow")?;
            let boot_id = supervisor::boot_id()?;
            run.boot_deadline = supervisor::boot_seconds().checked_add(options.seconds)
                .ok_or("Autonomy monotonic deadline overflow")?;
            self.change("autonomy_start", |goal| {
                if goal.revision != generation || goal.state.terminal()
                    || goal.execution.is_active() || goal.workers.active()
                    || !goal.require_review || (!goal.blockers.is_empty() && request.answer.is_none()) {
                    return Err("Goal changed before autonomy admission".into());
                }
                if run.stop_requested() || run.shutdown_requested() {
                    return Err("Autonomy admission stopped".into());
                }
                if let Some(answer) = &request.answer {
                    if !matches!(goal.state, State::Blocked | State::Paused) || goal.blockers != [HUMAN_BLOCKER] {
                        return Err("Pending human question changed".into());
                    }
                    let pending = goal.execution.human_request.as_mut()
                        .filter(|r| r.answer.is_none() && r.id == answer.request_id)
                        .ok_or("Human request unavailable or already answered")?;
                    pending.answer = Some(answer.text.clone());
                    goal.blockers.clear();
                } else {
                    // A fresh run with no pending question must not carry
                    // an unrelated answer from an old generation.
                    goal.execution.human_request = None;
                }
                goal.execution.budget = Some(Budget {
                    runner: options.runner.clone(), digest: options.digest.clone(),
                    deadline: crate::http::unix_seconds().checked_add(options.seconds)
                        .ok_or("Autonomy deadline overflow")?,
                    through: goal.execution.count().checked_add(options.iterations)
                        .ok_or("Iteration counter overflow")?,
                    retries: options.retries, failures: 0, stagnant: 0,
                    managed: Some(ManagedAuthorization {
                        generation, grant, credential, epoch: run.epoch.clone(), boot_id,
                        boot_deadline: run.boot_deadline, resume_on_restart: request.resume_on_restart, confined, review,
                    }),
                });
                goal.execution.stop_reason = None;
                goal.completed_at = None;
                goal.state = State::Running;
                Ok(())
            })?;
            run.generation = generation;
        }
        self.managed = Some(run);
        Ok(options)
    }

    pub(super) fn authority(&self) -> Result<(PolicyFile, crate::http::admission::Configuration), String> {
        let policy = PolicyFile::lock(self.config, false)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        if settings.job_state_path() != Some(&self.job_path) {
            return Err("Job state changed while the controller was active".into());
        }
        Ok((policy, settings))
    }

    fn request(&self, number: u32) -> String {
        format!("goal-{}-{number}", self.goal_id)
    }

    fn advance_phase(&self, number: u32, generation: u64, from: Phase, to: Phase)
        -> Result<(), String>
    {
        self.change("continuation_phase", |goal| {
            if goal.state != State::Running {
                return Err("Goal stopped before dispatch".into());
            }
            let continuation = goal.execution.active.as_mut()
                .filter(|active| active.number == number)
                .and_then(|active| active.continuation.as_mut())
                .filter(|c| c.generation == generation && c.phase == from)
                .ok_or("Continuation generation or phase changed")?;
            continuation.phase = to;
            Ok(())
        })
    }

    fn begin_dispatch(&self, source: &Goal, expected: &Active) -> Result<Store, String> {
        let generation = expected.continuation.as_ref().ok_or("Missing continuation fence")?.generation;
        let store = self.open_store()?;
        let stopped = self.scheduled_stop_reason(&store);
        let admitted = self.change_locked(&store, "dispatch_fence", |goal| {
            self.check_managed(goal)?;
            if self.managed.as_ref().is_some_and(|r| r.stop_requested() || r.shutdown_requested() || r.expired()) {
                return Err("Managed controller stopped before dispatch".into());
            }
            if goal.owner != source.owner || goal.workspace != source.workspace
                || goal.state != State::Running
                || goal.workers.active()
                || generation.checked_add(2) != Some(goal.revision) {
                return Err("Dispatch fence rejected stale or stopped goal".into());
            }
            let c = goal.execution.active.as_mut()
                .filter(|a| a.same_operation(expected))
                .and_then(|a| a.continuation.as_mut())
                .filter(|c| c.phase == Phase::Claimed)
                .ok_or("Dispatch fence rejected stale operation")?;
            if let Some(reason) = stopped {
                goal.state = State::Paused;
                goal.execution.stop_reason = Some(reason.into());
            } else {
                c.phase = Phase::Dispatching;
            }
            Ok(())
        });
        if let Err(error) = admitted.and_then(|()| stopped.map_or(Ok(()), |reason| Err(reason.into()))) {
            // Denials and uncertain publications never proceed to job admission.
            let _ = self.audit.record_runtime_mode("local_operator",
                &format!("goal_dispatch_fence_denied/{}", self.goal_id), "standard",
                AuditPhase::Failure, crate::http::unix_seconds());
            return Err(error);
        }
        Ok(store)
    }

    fn abandon(&self, revision: u64, generation: u64) -> Result<(), String> {
        let goal = self.read()?;
        if goal.revision != revision {
            return Err("Goal revision changed".into());
        }
        let active = goal.execution.active.as_ref().ok_or("No active continuation")?;
        let c = active.continuation.as_ref()
            .filter(|c| c.phase == Phase::Uncertain && c.generation == generation)
            .ok_or("Only the exact uncertain generation may be abandoned")?;
        if let Some(id) = self.jobs.find_goal_request(
            &goal.owner, &c.request_id, &goal.workspace, &c.argv_sha256, c.receipt_binding.as_deref(),
        )? {
            let status = self.jobs.owned_tool(Tool::JobStatus, &id, &goal.owner, &serde_json::Map::new())
                .map_err(|_| "Cannot inspect known job before abandonment")?;
            if status["recovery"].is_string() ||
                !matches!(status["state"].as_str(), Some("interrupted" | "lost" | "uncertain")) {
                return Err("Known job receipt can still be reconciled; use goal run".into());
            }
        }
        self.change("continuation_abandon", |goal| {
            if goal.revision != revision.checked_add(1).ok_or("Goal revision overflow")? {
                return Err("Goal revision changed".into());
            }
            let active = goal.execution.active.take()
                .filter(|a| a.continuation.as_ref().is_some_and(|c|
                    c.generation == generation && c.phase == Phase::Uncertain))
                .ok_or("Continuation changed")?;
            if goal.execution.history.len() == MAX_ITERATIONS as usize {
                goal.execution.history.remove(0);
            }
            goal.execution.history.push(Iteration {
                number: active.number, started_at: active.started_at, ended_at: goal.updated_at,
                job_id: active.job_id, outcome: "interrupted".into(),
                detail: "Operator abandoned uncertain operation; execution not disproved".into(),
                continuation: active.continuation,
            });
            goal.execution.stop_reason = Some("Operator abandoned uncertain operation; no automatic replay".into());
            if goal.state == State::Cancelled {
                goal.completed_at = Some(goal.updated_at);
            } else {
                goal.state = State::Paused;
            }
            Ok(())
        })?;
        self.print_goal()
    }

    fn hold_uncertain(&self, active: &Active, detail: &str) -> Result<(), String> {
        if let Some(expected) = &active.continuation {
            if expected.phase != Phase::Uncertain {
                self.change("continuation_uncertain", |goal| {
                    let c = goal.execution.active.as_mut()
                        .filter(|turn| turn.same_operation(active))
                        .and_then(|turn| turn.continuation.as_mut())
                        .filter(|c| c.generation == expected.generation && c.phase == Phase::Dispatching)
                        .ok_or("Continuation changed before reconciliation")?;
                    c.phase = Phase::Uncertain;
                    Ok(())
                })?;
            }
            return Err(format!("{detail}. Continuation held; no automatic replay"));
        }
        // Old active records lack the exact payload binding. Retain their
        // active intent rather than treating absent evidence as a failed job.
        Err(format!("{detail}. Legacy active intent retained; no automatic replay"))
    }

    fn attach(&self, expected: &Active, id: &str) -> Result<(), String> {
        self.change("iteration_link", |goal| {
            let active = goal
                .execution
                .active
                .as_mut()
                .filter(|turn| turn.same_operation(expected))
                .ok_or("Goal iteration changed")?;
            if active.job_id.as_deref().is_some_and(|job| job != id) {
                return Err("Goal iteration job changed".into());
            }
            active.job_id = Some(id.to_owned());
            if !goal.jobs.iter().any(|job| job == id) {
                goal.jobs.push(id.to_owned());
            }
            Ok(())
        })
    }

    fn reconcile(&self, goal: &Goal, active: &Active) -> Result<(), String> {
        if active.continuation.as_ref().is_some_and(|c|
            matches!(c.phase, Phase::Prepared | Phase::Claimed)) {
            return self.finish(active, "interrupted",
                "Prepared continuation stopped before dispatch; explicit retry is safe", None);
        }
        let id = if let Some(c) = &active.continuation {
            match self.jobs.find_goal_request(&goal.owner, &c.request_id, &goal.workspace, &c.argv_sha256, c.receipt_binding.as_deref()) {
                Ok(id) if active.job_id.is_none() || active.job_id == id => id,
                _ => return self.hold_uncertain(active, "Receipt binding or lookup unavailable"),
            }
        } else {
            match &active.job_id {
                Some(id) => Some(id.clone()),
                None => self.jobs.find_request(&goal.owner, &self.request(active.number))?,
            }
        };
        let Some(id) = id else {
            return self.hold_uncertain(active, "Job delivery uncertain");
        };
        if active.job_id.is_none() {
            return self.attach(active, &id);
        }
        // Arm before inspecting the receipt, so a publication between the
        // status read and blocking wait cannot be lost.
        let wake = if self.managed.is_some() || self.scheduled_admission.is_some() {
            let wake = supervisor::watch_progress(Some((&self.job_path, &id)), self.config)?;
            let store = self.open_store()?;
            if self.read_locked(&store)?.revision != goal.revision
                || (goal.state == State::Running && self.scheduled_stop_reason(&store).is_some())
            {
                return Ok(());
            }
            Some(wake)
        } else {
            None
        };
        let arguments = serde_json::Map::new();
        let status = match self
            .jobs
            .owned_tool(Tool::JobStatus, &id, &goal.owner, &arguments)
        {
            Ok(status) => status,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return self.hold_uncertain(active, "Job receipt unavailable");
            }
            Err(_) => {
                return Err(
                    "Cannot read the active job. Reconnect without starting another iteration"
                        .into(),
                );
            }
        };
        let state = status["state"].as_str().ok_or("Invalid job state")?;
        let revoked = goal.execution.budget.as_ref().and_then(|b| b.managed.as_ref()).is_some_and(|auth| {
            auth.confined && !self.authority().is_ok_and(|(_policy, settings)| {
                managed_client(goal, &settings, self.config, true).is_ok_and(|(client, grant)| {
                    grant == auth.grant && credential_binding(client) == auth.credential
                })
            })
        });
        if revoked && goal.state == State::Running {
            self.stop("Confined principal authorization changed")?;
            return Ok(());
        }
        let goal_stopped = revoked || matches!(goal.state, State::Paused | State::Cancelled);
        let now = crate::http::unix_seconds();
        let deadline = goal
            .execution
            .budget
            .as_ref()
            .ok_or("Goal run has no budget")?
            .deadline;
        let deadline_reached = now >= deadline || self.managed.as_ref().is_some_and(|r| r.expired());
        if matches!(state, "starting" | "queued" | "running") || status["recovery"].is_string() {
            if now > deadline.saturating_add(10)
                || self.managed.as_ref().is_some_and(|r| r.past_grace()) {
                return Err("Iteration deadline passed with an active receipt. Inspect the linked job before retrying".into());
            }
            if goal_stopped || deadline_reached {
                if let Some(run) = &self.managed { run.begin_cancel(); }
                self.jobs
                    .owned_tool(Tool::JobCancel, &id, &goal.owner, &arguments)
                    .map_err(|_| "Job cancellation uncertain. Reconnect to reconcile")?;
            }
            let grace = goal_stopped || deadline_reached;
            let until = if grace { deadline.saturating_add(11) } else { deadline };
            if let (Some(run), Some(wake)) = (&self.managed, &wake) {
                // A bounded deadline is the only timer. Receipt and goal
                // publication or the controller stop event wake this wait.
                // A policy expiry is also an admission deadline for confined jobs.
                let until = if !grace && goal.execution.budget.as_ref()
                    .and_then(|b| b.managed.as_ref()).is_some_and(|a| a.confined) {
                    self.authority().ok().and_then(|(_, settings)| {
                        settings.clients.iter().find(|c| c.id == goal.owner).map(|c| c.expires_at)
                    }).map_or(now, |expiry| until.min(expiry))
                } else { until };
                run.wait(wake, until, goal_stopped, grace)?;
            } else if let (Some(signal), Some(wake)) = (&self.scheduled_signal, &wake) {
                supervisor::wait_for_receipt_or_signal(wake, until, signal)?;
            } else if let Some(wake) = wake {
                supervisor::wait_for_receipt(&wake, until)?;
            } else {
                std::thread::sleep(Duration::from_secs(1));
            }
            return Ok(());
        }
        // A recovery marker means the durable runner is still reconciling.
        // Only classify terminal ambiguity after that recovery has settled.
        if matches!(state, "interrupted" | "lost" | "uncertain") {
            return self.hold_uncertain(active, "Job execution outcome uncertain");
        }
        if !goal_stopped && (state == "timed_out" || state == "canceled" && deadline_reached) {
            return self.finish(
                active,
                "timed_out",
                "An iteration reached its execution time limit",
                None,
            );
        }
        if goal_stopped || matches!(state, "interrupted" | "canceled" | "lost" | "uncertain") {
            let outcome = match goal.state {
                State::Paused => "paused",
                State::Cancelled => "cancelled",
                _ => "interrupted",
            };
            return self.finish(
                active,
                outcome,
                "Iteration stopped. Inspect the linked job and workspace",
                None,
            );
        }
        if status["exit_code"] != 0 {
            return self.finish(
                active,
                "failed",
                "Runner exited unsuccessfully. Inspect the linked job logs",
                None,
            );
        }
        let (output,truncated)=match self.jobs.verified_stdout(&goal.owner,&id,MAX_OUTPUT) {
            Ok(value)=>value,
            Err(_)=>return self.hold_uncertain(active,"Iteration output digest or receipt unavailable"),
        };
        if truncated || output.len() >= MAX_OUTPUT {
            return self.finish(
                active,
                "failed",
                "Runner output exceeded the iteration limit",
                None,
            );
        }
        let response: Response =
            match crate::http::operator::parse_unique_json(&output).and_then(decode) {
                Ok(response) => response,
                Err(_) => {
                    return self.finish(
                        active,
                        "failed",
                        "Runner did not return one valid result object",
                        None,
                    );
                }
            };
        crash_at("before_confirm");
        let result = self.finish(
            active,
            "progress",
            "Recorded the runner result",
            Some(response),
        );
        if result
            .as_ref()
            .is_err_and(|error| error.starts_with("Invalid runner result:"))
        {
            return self.finish(
                active,
                "failed",
                "Runner result violates the goal contract. Inspect the linked logs",
                None,
            );
        }
        result
    }

    fn finish(
        &self,
        expected: &Active,
        mut outcome: &str,
        detail: &str,
        result: Option<Response>,
    ) -> Result<(), String> {
        let mut captured_local_receipts = false;
        self.change("iteration_finish", |goal| {
            let active = goal
                .execution
                .active
                .take()
                .filter(|turn| turn.same_operation(expected))
                .ok_or("Goal iteration changed")?;
            if goal.state == State::Paused {
                outcome = "paused";
            }
            if goal.state == State::Cancelled {
                outcome = "cancelled";
            }
            if self.managed.is_none() && matches!(outcome, "progress" | "failed") {
                // Preserve finished turns before ordinary receipt retention can
                // evict them. The runner has its own pin for the active turn.
                crate::jobs::goal_evidence::prepare(
                    &self.job_path,
                    &goal.id,
                    &goal.owner,
                    &goal.jobs,
                    &mut goal.job_receipts,
                    &goal.jobs,
                    true,
                )
                .map_err(|_| "Goal evidence capture unavailable; inspect linked receipts")?;
                captured_local_receipts = true;
            }
            let mut advanced = false;
            if outcome == "progress"
                && let Some(result) = result
            {
                let before = achievement(goal);
                let mut result = result;
                if let Some(question) = result.human_request.take() {
                    let generation = self.managed.as_ref().ok_or("Human questions require managed execution")?.generation;
                    if !human_text(&question.question) || result.blockers.as_ref().is_some_and(|b| !b.is_empty()) {
                        return Err("Invalid human question or mixed blockers".into());
                    }
                    let id = mcp_gateway::core::session::random_id::<16>().map_err(|_| "Human request identity unavailable")?;
                    goal.execution.human_request = Some(HumanRequest {
                        id, question: question.question, generation, iteration: active.number, answer: None,
                    });
                    result.blockers = Some(vec![HUMAN_BLOCKER.into()]);
                }
                apply(goal, result).map_err(|error| format!("Invalid runner result: {error}"))?;
                advanced = achievement(goal) != before;
                if !goal.blockers.is_empty() {
                    outcome = "blocked";
                    goal.state = State::Blocked;
                } else if !goal.roadmap.is_empty() && goal.verified() {
                    goal.active_task = None;
                    if goal.all_linked_jobs_captured() {
                        outcome = "completed";
                        goal.state = State::Completed;
                        goal.completed_at = Some(goal.updated_at);
                    } else {
                        goal.state = State::Paused;
                        goal.execution.stop_reason = Some(LINKED_JOB_EVIDENCE_REQUIRED.into());
                    }
                } else if goal.require_review && !goal.roadmap.is_empty() && goal.reported_ready() {
                    goal.state = State::Paused;
                    goal.active_task = None;
                    goal.execution.stop_reason = Some("Independent review required".into());
                    if let Some(review) = goal.execution.budget.as_mut()
                        .and_then(|budget| budget.managed.as_mut())
                        .and_then(|auth| auth.review.as_mut())
                    {
                        review.ready_revision = Some(goal.revision);
                    }
                }
            }
            let budget = goal
                .execution
                .budget
                .as_mut()
                .ok_or("Goal run has no budget")?;
            budget.failures = if outcome == "failed" {
                budget.failures + 1
            } else {
                0
            };
            budget.stagnant = if outcome == "progress" && !advanced {
                budget.stagnant + 1
            } else {
                0
            };
            let stop = match outcome {
                "failed" if budget.failures > budget.retries => {
                    Some("Runner retry budget exhausted")
                }
                "progress" if goal.state == State::Running && budget.stagnant >= 3 => {
                    Some("Three iterations made no verifiable progress")
                }
                "timed_out" | "interrupted" | "paused" | "cancelled" => Some(detail),
                "blocked" => Some("Runner reported a blocker"),
                "completed" => Some("Acceptance criteria and roadmap recorded"),
                _ => None,
            };
            if let Some(reason) = stop {
                goal.execution.stop_reason = Some(reason.into());
                if goal.state == State::Running {
                    goal.state = State::Paused;
                }
            }
            if goal.state == State::Cancelled {
                goal.completed_at = Some(goal.updated_at);
            }
            if goal.execution.history.len() == MAX_ITERATIONS as usize {
                goal.execution.history.remove(0);
            }
            goal.execution.history.push(Iteration {
                number: active.number,
                started_at: active.started_at,
                ended_at: goal.updated_at,
                job_id: active.job_id,
                outcome: outcome.into(),
                detail: detail.into(),
                continuation: active.continuation.map(|mut c| {
                    c.phase = if matches!(c.phase, Phase::Prepared | Phase::Claimed)
                        || matches!(outcome, "paused" | "cancelled") {
                        Phase::Cancelled
                    } else if matches!(outcome, "failed" | "timed_out") {
                        Phase::Failed
                    } else {
                        Phase::Confirmed
                    };
                    c
                }),
            });
            if self.managed.is_some() {
                crate::jobs::goal_evidence::prepare(&self.job_path, &goal.id, &goal.owner,
                    &goal.jobs, &mut goal.job_receipts, &goal.jobs, goal.state.terminal())
                    .map_err(|_| "Managed receipt capture unavailable")?;
                if let Some(id) = goal.execution.history.last().and_then(|turn| turn.job_id.as_ref())
                    && !goal.job_receipts.contains_key(id) {
                    return Err("Managed turn has no authenticated terminal receipt evidence".into());
                }
            }
            goal.validate()
                .map_err(|error| format!("Invalid runner result: {error}"))?;
            let encoded = serde_json::to_vec(goal).map_err(|_| "Cannot encode result")?;
            if encoded.len() > 48_000 {
                return Err("Invalid runner result: goal exceeds 48 KB".into());
            }
            Ok(())
        })?;
        // Durable terminal history precedes release. A crash here leaks a
        // conservative pin, never deletes an unconfirmed result.
        crash_at("after_confirm");
        let goal = self.read()?;
        if (self.managed.is_some() || captured_local_receipts) && crate::jobs::goal_evidence::release(
            &self.job_path, &goal.id, &goal.owner, &[], &goal.jobs,
            &goal.job_receipts, goal.state.terminal()).is_err() {
            eprintln!("Linked goal evidence pin retained");
        }
        self.release_completed_pins(&goal);
        if let Some(turn) = goal.execution.history.last() {
            use crate::notifications::{Event, Kind};
            let kind = match turn.outcome.as_str() {
                "completed" => Some(Kind::Finished),
                "failed" | "timed_out" => Some(Kind::Failure),
                _ => None,
            };
            if let Some(kind) = kind {
                crate::notifications::deliver_before_exit(self.config, Event {
                    kind,
                    session: goal.id.clone(),
                    elapsed: Some(turn.ended_at.saturating_sub(turn.started_at)),
                    detail: Some(goal.description.clone()),
                });
            }
        }
        Ok(())
    }

    fn release_completed_pins(&self, goal: &Goal) {
        for turn in &goal.execution.history {
            if let (Some(id), Some(c)) = (&turn.job_id, &turn.continuation)
                && c.phase != Phase::Uncertain
                && let Some(binding) = &c.receipt_binding
                && self.jobs.release_goal_pin(&goal.owner, id, &c.request_id, binding).is_err()
            {
                // Fail closed: an idle/receipt check failure leaves retention
                // protection in place. Retried on next controller entry.
                eprintln!("Goal receipt pin retained; reconciliation may be required");
            }
        }
    }

    fn stop(&self, reason: &str) -> Result<(), String> {
        self.change("budget_stop", |goal| {
            if goal.state == State::Running {
                goal.state = State::Paused;
                goal.execution.stop_reason = Some(reason.into());
            }
            Ok(())
        })
    }
}

fn managed_grants(client: &crate::http::admission::Client) -> bool {
    [Tool::TaskRun, Tool::GoalGet, Tool::GoalUpdate].into_iter().all(|tool| {
        client.tools.contains(&tool) && client.actions.contains(&tool.action())
            && !client.denied_actions.contains(&tool.action())
    })
}

fn confined_runner(runner: &Path, workspace: &Path) -> Result<(), String> {
    // env treats strings containing '=' as environment assignments.
    // Never allow an approved executable path to be parsed as an assignment.
    if runner == workspace || !runner.starts_with(workspace)
        || runner.to_str().is_none_or(|p| p.contains('=') || p.chars().any(char::is_control) || p.len() > 192)
    {
        return Err("Confined runner requires an absolute workspace executable path without '=' or control characters (at most 192 bytes)".into());
    }
    Ok(())
}

// A confined run belongs to an explicitly provisioned static Standard
// principal. The model process receives no MCP credential, only bounded JSON
// and an offline, kernel-confined workspace. Native approval is not inherited.
fn managed_client<'a>(
    goal: &Goal, settings: &'a crate::http::admission::Configuration,
    config: &Path, confined: bool,
) -> Result<(&'a crate::http::admission::Client, String), String> {
    if !confined {
        let client = eligible_client(goal, settings)?;
        if !managed_grants(client) {
            return Err("Managed runner requires the owner's existing task-run and goal grants".into());
        }
        return Ok((client, client.yolo_revision.clone().ok_or("Native grant unavailable")?));
    }
    let client = settings.clients.iter().find(|c| c.id == goal.owner
        && c.id.starts_with("veyl-model-") && c.root == goal.workspace
        && c.mode == ExecutionMode::Standard && !c.is_disabled()
        && c.expires_at > crate::http::unix_seconds()
        && c.yolo_revision.is_none() && !c.native_tool_preset
        && c.job_root.is_some() && c.extra_roots.is_empty() && c.job_extra_roots.is_empty()
        && c.skills.is_empty() && c.upstreams.servers.is_empty()
        && c.tools.iter().all(|tool| matches!(tool, Tool::GoalCreate | Tool::GoalGet |
            Tool::GoalList | Tool::GoalUpdate | Tool::GoalCheckpoint | Tool::GoalNext |
            Tool::GoalPause | Tool::GoalResume | Tool::GoalCancel | Tool::GoalComplete |
            Tool::JobStatus | Tool::JobLogs | Tool::JobWait | Tool::JobCancel | Tool::ListJobs))
        && [Tool::GoalGet, Tool::GoalUpdate, Tool::JobStatus].iter().all(|tool|
            c.tools.contains(tool) && c.actions.contains(&tool.action())
                && !c.denied_actions.contains(&tool.action()))
        && (10..=100).contains(&c.job_cpu_percent_limit)
        && (16*1024*1024..=256*1024*1024).contains(&c.job_memory_bytes_limit)
    ).ok_or("Confined autonomy requires a dedicated veyl-model- Standard goal owner with bounded grants")?;
    crate::protected_paths::validate_path(&client.root)?;
    if !crate::protected_paths::cos_workspace_allowed(&client.root, config, settings) {
        return Err("Confined workspace overlaps protected state".into());
    }
    use std::os::unix::fs::MetadataExt;
    let metadata = std::fs::metadata(&client.root).map_err(|_| "Confined workspace unavailable")?;
    let mut tools: Vec<_> = client.tools.iter().map(|t| t.name()).collect();
    tools.sort_unstable();
    let grant = format!("{:x}", Sha256::digest(json!([
        "veyl-confined-model-v1", client.id, client.root, metadata.dev(), metadata.ino(),
        client.expires_at, tools, client.job_runtime_limit_seconds, client.job_cpu_percent_limit,
        client.job_memory_bytes_limit, client.job_output_limit_bytes
    ]).to_string().as_bytes()));
    Ok((client, grant))
}

fn eligible_client<'a>(
    goal: &Goal,
    settings: &'a crate::http::admission::Configuration,
) -> Result<&'a crate::http::admission::Client, String> {
    let now = crate::http::unix_seconds();
    settings
        .clients
        .iter()
        .find(|client| {
            client.id == goal.owner
                && client.root == goal.workspace
                && !client.is_disabled()
                && client.expires_at > now
                && client.mode == ExecutionMode::Yolo
                && client.yolo_revision.is_some()
                && client.job_root.is_some()
        })
        .ok_or(
            "Automatic runs require an enabled, unexpired static YOLO owner with job access".into(),
        )
}

fn achievement(goal: &Goal) -> (usize, usize, bool) {
    fn done(tasks: &[Task]) -> usize {
        tasks
            .iter()
            .map(|task| usize::from(task.completed) + done(&task.subtasks))
            .sum()
    }
    (
        done(&goal.roadmap),
        goal.acceptance_criteria
            .iter()
            .filter(|criterion| criterion.evidence.is_some())
            .count(),
        !goal.roadmap.is_empty(),
    )
}

fn apply(goal: &mut Goal, result: Response) -> Result<(), String> {
    fn keeps_completed(old: &[Task], new: &[Task]) -> bool {
        old.iter().all(|task| {
            (!task.completed
                || find_task(new, &task.id).is_some_and(|current| {
                    current.completed && current.description == task.description
                }))
                && keeps_completed(&task.subtasks, new)
        })
    }
    if !text(&result.progress, 2048)
        || result
            .roadmap
            .as_ref()
            .is_some_and(|roadmap| !keeps_completed(&goal.roadmap, roadmap))
        || result.acceptance_criteria.as_ref().is_some_and(|criteria| {
            criteria.len() != goal.acceptance_criteria.len()
                || criteria
                    .iter()
                    .zip(&goal.acceptance_criteria)
                    .any(|(new, old)| {
                        new.description != old.description
                            || old.evidence.is_some() && new.evidence.is_none()
                    })
        })
    {
        return Err("Keep the acceptance criteria and completed work".into());
    }
    apply_update(
        goal,
        Update {
            goal_id: goal.id.clone(),
            revision: goal.revision,
            state: None,
            acceptance_criteria: result.acceptance_criteria,
            roadmap: result.roadmap,
            active_task: None,
            progress: Some(result.progress),
            decisions: result.decisions,
            findings: result.findings,
            blockers: result.blockers,
            evidence: result.evidence,
            jobs: None,
            handoff: None,
        },
        &|_, _| false,
    )?;
    goal.active_task = next_task(&goal.roadmap).map(|task| task.id.clone());
    if let Some(handoff) = result.checkpoint {
        if !handoff.valid() || !handoff.jobs.iter().all(|job| goal.jobs.contains(job)) {
            return Err("Checkpoint references an unavailable job or exceeds the limits".into());
        }
        if goal.checkpoints.len() == 12 {
            goal.checkpoints.remove(0);
        }
        goal.checkpoints.push(SavedCheckpoint {
            at: goal.updated_at,
            handoff,
        });
    }
    Ok(())
}

pub(super) fn cancel_active(jobs: &Jobs, goal: &Value) -> Result<(), String> {
    let Some(number) = goal["execution"]["active"]["number"].as_u64() else {
        return Ok(());
    };
    let goal_id = goal["id"]
        .as_str()
        .filter(|id| is_id(id))
        .ok_or("Invalid goal ID")?;
    let owner = goal["owner"].as_str().ok_or("Invalid goal owner")?;
    let typed = decode_goal_view(goal.clone())?;
    let active = typed.execution.active.as_ref().ok_or("Active goal unavailable")?;
    let job_id = if let Some(c) = &active.continuation {
        if matches!(c.phase, Phase::Prepared | Phase::Claimed) {
            return Ok(());
        }
        let found = jobs.find_goal_request(owner, &c.request_id, &typed.workspace, &c.argv_sha256, c.receipt_binding.as_deref())?;
        if active.job_id.is_some() && active.job_id != found {
            return Err("Goal receipt changed; cancellation uncertain".into());
        }
        found
    } else { match goal["execution"]["active"]["job_id"].as_str() {
        Some(id) => Some(id.to_owned()),
        None => jobs.find_request(owner, &format!("goal-{goal_id}-{number}"))?,
    }};
    if let Some(id) = job_id {
        jobs.owned_tool(Tool::JobCancel, &id, owner, &serde_json::Map::new())
            .map_err(
                |_| "Goal stop was saved. Check the active job before retrying cancellation",
            )?;
    }
    Ok(())
}

fn context(goal: &Goal) -> Result<String, String> {
    let text = json!({
        "protocol": "veyl-goal-turn-v1", "goal_id": goal.id, "objective": goal.description,
        "iteration": goal.execution.count() + 1, "acceptance_criteria": goal.acceptance_criteria,
        "roadmap": goal.roadmap, "active_task": goal.active_task, "progress": goal.progress,
        "checkpoint": goal.checkpoints.last(), "recent_iteration": goal.execution.history.last(),
        "decisions": goal.decisions, "findings": goal.findings,
        "blockers": goal.blockers, "evidence": goal.evidence,
        "require_review": goal.require_review,
        "human_request": goal.execution.human_request,
    })
    .to_string();
    if text.len() > 8_000 {
        return Err(
            "The runner handoff exceeds 8 KB. Condense goal context before an explicit retry".into(),
        );
    }
    Ok(text)
}

fn chunks(mut context: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    while !context.is_empty() {
        let at = context.floor_char_boundary(context.len().min(1024));
        let (chunk, remainder) = context.split_at(at);
        chunks.push(chunk.to_owned());
        context = remainder;
    }
    chunks
}
