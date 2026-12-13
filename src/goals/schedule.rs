//! Local operator-owned schedule. No daemon or remote authority.
//! Claim durably before preparing a runner; an ambiguous claim never replays.
use super::supervisor::{AutonomyAdmission, Signal, Supervisor, autonomy_admission};
use super::*;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

const USAGE: &str = "Usage: veyl goal schedule list|due|tick-next|wait-next|get ID|create ID --runner PATH --at UNIX_SECONDS --confirm-schedule|tick ID|cancel ID --confirm-cancel [--config PATH]\ncreate options: --iterations N --seconds N --retries N --grace N [--every SECONDS --count N --missed skip]";
const MAX_DELAY: u64 = 366 * 24 * 60 * 60;
const MAX_GRACE: u64 = 86400;
const MIN_INTERVAL: u64 = 2;
pub(super) const AUTONOMY_CHANGED: &str = "Scheduled autonomy disabled or changed";

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Recurrence {
    interval: u64,
    remaining: u64,
    missed: MissedPolicy,
    occurrence: Option<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum MissedPolicy {
    Skip,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Pending,
    Claimed,
    Finished,
    Held,
    Missed,
    Cancelled,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Schedule {
    goal_id: String,
    owner: String,
    workspace: PathBuf,
    goal_revision: u64,
    grant_revision: String,
    runner: PathBuf,
    digest: String,
    iterations: u32,
    seconds: u64,
    retries: u32,
    at: u64,
    expires_at: u64,
    state: Status,
    claimed_at: Option<u64>,
    finished_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recurrence: Option<Recurrence>,
}

impl Schedule {
    fn valid(&self, id: &str) -> bool {
        self.goal_id == id
            && is_id(id)
            && self.goal_revision > 0
            && !self.owner.is_empty()
            && self.owner.len() <= 256
            && self.workspace.is_absolute()
            && self.runner.is_absolute()
            && !self.grant_revision.is_empty()
            && self.grant_revision.len() <= 256
            && self.digest.len() == 64
            && self
                .digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && (1..=MAX_ITERATIONS).contains(&self.iterations)
            && (1..=MAX_SECONDS).contains(&self.seconds)
            && self.retries <= 5
            && self.at > 0
            && self
                .expires_at
                .checked_sub(self.at)
                .is_some_and(|v| (1..=MAX_GRACE).contains(&v))
            && self.recurrence.as_ref().is_none_or(|r| {
                (MIN_INTERVAL..=MAX_DELAY).contains(&r.interval)
                    && (1..=MAX_GOALS as u64).contains(&r.remaining)
                    && self.expires_at - self.at < r.interval
                    && match self.state {
                        Status::Claimed | Status::Finished | Status::Held => {
                            r.occurrence.as_deref().is_some_and(is_id)
                        }
                        _ => r.occurrence.is_none(),
                    }
            })
            && match self.state {
                Status::Pending => self.claimed_at.is_none() && self.finished_at.is_none(),
                Status::Claimed => {
                    self.claimed_at
                        .is_some_and(|t| (self.at..=self.expires_at).contains(&t))
                        && self.finished_at.is_none()
                }
                Status::Finished | Status::Held => self.claimed_at.is_some_and(|t| {
                    (self.at..=self.expires_at).contains(&t)
                        && self.finished_at.is_some_and(|end| end >= t)
                }),
                Status::Missed => {
                    self.claimed_at.is_none()
                        && self.finished_at.is_some_and(|t| t > self.expires_at)
                }
                Status::Cancelled => {
                    self.claimed_at.is_none() && self.finished_at.is_some_and(|t| t > 0)
                }
            }
    }

    // Consume the current slot and, after downtime, all slots whose grace
    // windows ended. Advance from the approved anchor, never the tick time.
    fn advance(&mut self, now: u64) -> Result<(), String> {
        let Some(recurrence) = &mut self.recurrence else {
            return Ok(());
        };
        let consumed = match recurrence.missed {
            MissedPolicy::Skip => now
                .saturating_sub(self.expires_at)
                .div_ceil(recurrence.interval)
                .max(1),
        };
        if consumed >= recurrence.remaining {
            recurrence.remaining = 1;
            return Ok(());
        }
        let offset = consumed
            .checked_mul(recurrence.interval)
            .ok_or("Recurring schedule time overflow")?;
        self.at = self
            .at
            .checked_add(offset)
            .ok_or("Recurring schedule time overflow")?;
        self.expires_at = self
            .expires_at
            .checked_add(offset)
            .ok_or("Recurring schedule time overflow")?;
        recurrence.remaining -= consumed;
        recurrence.occurrence = None;
        self.state = Status::Pending;
        self.claimed_at = None;
        self.finished_at = None;
        Ok(())
    }

    fn options(&self) -> Options {
        Options {
            runner: self.runner.clone(),
            digest: self.digest.clone(),
            iterations: self.iterations,
            seconds: self.seconds,
            retries: self.retries,
            expected_grant: Some(self.grant_revision.clone()),
        }
    }

    fn matches(&self, goal: &Goal) -> bool {
        goal.id == self.goal_id
            && goal.owner == self.owner
            && goal.workspace == self.workspace
            && goal.revision == self.goal_revision
            && eligible_goal(goal)
    }
}

fn eligible_goal(goal: &Goal) -> bool {
    goal.state == State::Pending
        && goal.execution.is_empty()
        && !goal.workers.active()
        && goal.blockers.is_empty()
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Schedules {
    version: u8,
    records: BTreeMap<String, Schedule>,
}

impl Schedules {
    fn next_pending(&self) -> Option<&Schedule> {
        self.records
            .values()
            .filter(|row| row.state == Status::Pending)
            .min_by(|a, b| (a.at, &a.goal_id).cmp(&(b.at, &b.goal_id)))
    }
}

fn read_schedules(store: &Store) -> Result<(Schedules, bool), String> {
    let data = store.read_optional()?;
    let initial = data.is_none();
    let records = data
        .map(decode::<Schedules>)
        .transpose()?
        .unwrap_or_else(|| Schedules {
            version: 1,
            records: BTreeMap::new(),
        });
    if records.version != 1
        || records.records.len() > MAX_GOALS
        || records.records.iter().any(|(id, record)| !record.valid(id))
    {
        return Err("Invalid schedule registry".into());
    }
    Ok((records, initial))
}

fn audit_for(settings: &crate::http::admission::Configuration) -> Result<AuditSink, String> {
    AuditSink::open_with_limits(
        settings
            .audit_log
            .as_ref()
            .ok_or("Schedules require audit")?,
        settings.audit_limits,
    )
    .map_err(|_| "Schedule audit unavailable".into())
}

fn publish_schedule(
    store: &Store,
    registry: &Schedules,
    initial: bool,
    audit: &AuditSink,
    id: &str,
    action: &str,
    now: u64,
) -> Result<(), String> {
    if registry.records.len() > MAX_GOALS || registry.records.iter().any(|(id, r)| !r.valid(id)) {
        return Err("Invalid schedule transition".into());
    }
    // This registry is not understood by older readers. Hold the same
    // nonblocking native update lock through durable schedule publication.
    let floor = crate::update_cli::PersistentStateFence::lock()?;
    if registry
        .records
        .values()
        .any(|row| row.recurrence.is_some())
    {
        floor.publish_recurring_schedule()?;
    } else {
        floor.publish_goal_schedule()?;
    }
    let operation = format!("goal_schedule_{action}/{id}");
    let record =
        |phase| audit.record_runtime_mode("local_operator", &operation, "standard", phase, now);
    record(AuditPhase::Intent).map_err(|_| "Schedule audit intent unavailable")?;
    if let Err(error) = store.write(
        &serde_json::to_value(registry).map_err(|_| "Cannot encode schedule")?,
        initial,
    ) {
        let _ = record(AuditPhase::Uncertain);
        return Err(error);
    }
    record(AuditPhase::Success)
        .map_err(|_| "Schedule publication uncertain; inspect before retry".into())
}

fn print(value: &impl Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string(value).map_err(|_| "Cannot encode schedule response")?
    );
    Ok(())
}

fn cancel_pending(schedule: &mut Schedule, now: u64) -> Result<(), String> {
    if schedule.state != Status::Pending {
        return Err(
            "Only a pending occurrence can be cancelled; inspect the goal for active work".into(),
        );
    }
    schedule.state = Status::Cancelled;
    schedule.finished_at = Some(now);
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum DashboardRequest {
    Inspect {
        goal_id: String,
    },
    Cancel {
        goal_id: String,
        expected: String,
        confirm: bool,
    },
}

fn schedule_token(schedule: &Schedule) -> Result<String, String> {
    let encoded = serde_json::to_vec(schedule).map_err(|_| "Cannot encode schedule snapshot")?;
    Ok(format!("{:x}", Sha256::digest(encoded)))
}

fn dashboard_view(schedule: Option<&Schedule>) -> Result<Value, String> {
    let Some(schedule) = schedule else {
        return Ok(json!({"scheduled":false}));
    };
    let pending = schedule.state == Status::Pending;
    Ok(json!({
        "scheduled":true,
        "state":schedule.state,
        "at":schedule.at,
        "expires_at":schedule.expires_at,
        "recurrence":schedule.recurrence.as_ref().map(|repeat| json!({
            "remaining":repeat.remaining,
            "interval":repeat.interval,
            "missed":repeat.missed
        })),
        "token":pending.then(|| schedule_token(schedule)).transpose()?
    }))
}

pub(crate) fn dashboard(config: &Path, value: Value) -> Result<Value, String> {
    let request: DashboardRequest = decode(value)?;
    let id = match &request {
        DashboardRequest::Inspect { goal_id } | DashboardRequest::Cancel { goal_id, .. } => goal_id,
    };
    if !is_id(id) {
        return Err("Exact goal identity required".into());
    }
    let policy = PolicyFile::lock(config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let store = Store::open_goal_schedules(config)?;
    let (mut registry, initial) = read_schedules(&store)?;
    if let DashboardRequest::Cancel {
        expected, confirm, ..
    } = &request
    {
        let now = crate::http::unix_seconds();
        if !confirm || now == 0 {
            return Err("Explicit schedule confirmation and a valid clock required".into());
        }
        let row = registry.records.get_mut(id).ok_or("Schedule unavailable")?;
        if schedule_token(row)? != *expected {
            return Err("Schedule changed; inspect the current occurrence".into());
        }
        cancel_pending(row, now)?;
        publish_schedule(
            &store,
            &registry,
            initial,
            &audit_for(&settings)?,
            id,
            "cancel",
            now,
        )?;
    }
    dashboard_view(registry.records.get(id))
}

#[derive(Default)]
struct Arguments {
    config: Option<PathBuf>,
    runner: Option<PathBuf>,
    at: Option<u64>,
    iterations: Option<u32>,
    seconds: Option<u64>,
    retries: Option<u32>,
    grace: Option<u64>,
    every: Option<u64>,
    count: Option<u64>,
    missed: Option<MissedPolicy>,
    confirm_schedule: bool,
    confirm_cancel: bool,
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    if args.is_empty() || args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let action = args[0].to_str().ok_or(USAGE)?;
    let (id, rest) = if matches!(action, "list" | "due" | "tick-next" | "wait-next") {
        ("", &args[1..])
    } else {
        let id = args
            .get(1)
            .and_then(|a| a.to_str())
            .filter(|a| is_id(a))
            .ok_or(USAGE)?;
        (id, &args[2..])
    };
    let mut opts = Arguments::default();
    let mut flags = rest.iter();
    while let Some(arg) = flags.next() {
        match arg.to_str().ok_or(USAGE)? {
            "--config" if opts.config.is_none() => {
                opts.config = Some(PathBuf::from(flags.next().ok_or(USAGE)?))
            }
            "--runner" if action == "create" && opts.runner.is_none() => {
                opts.runner = Some(PathBuf::from(flags.next().ok_or(USAGE)?))
            }
            "--at" if action == "create" && opts.at.is_none() => {
                opts.at = Some(number(flags.next(), 1, u64::MAX)?)
            }
            "--iterations" if action == "create" && opts.iterations.is_none() => {
                opts.iterations = Some(number(flags.next(), 1, MAX_ITERATIONS.into())? as u32)
            }
            "--seconds" if action == "create" && opts.seconds.is_none() => {
                opts.seconds = Some(number(flags.next(), 1, MAX_SECONDS)?)
            }
            "--retries" if action == "create" && opts.retries.is_none() => {
                opts.retries = Some(number(flags.next(), 0, 5)? as u32)
            }
            "--grace" if action == "create" && opts.grace.is_none() => {
                opts.grace = Some(number(flags.next(), 1, MAX_GRACE)?)
            }
            "--every" if action == "create" && opts.every.is_none() => {
                opts.every = Some(number(flags.next(), MIN_INTERVAL, MAX_DELAY)?)
            }
            "--count" if action == "create" && opts.count.is_none() => {
                opts.count = Some(number(flags.next(), 2, MAX_GOALS as u64)?)
            }
            "--missed" if action == "create" && opts.missed.is_none() => {
                if flags.next().and_then(|s| s.to_str()) != Some("skip") {
                    return Err(USAGE.into());
                }
                opts.missed = Some(MissedPolicy::Skip);
            }
            "--confirm-schedule" if action == "create" && !opts.confirm_schedule => {
                opts.confirm_schedule = true
            }
            "--confirm-cancel" if action == "cancel" && !opts.confirm_cancel => {
                opts.confirm_cancel = true
            }
            _ => return Err(USAGE.into()),
        }
    }
    let config = resolve_config(opts.config.take())?;
    let mut now = crate::http::unix_seconds();
    if now == 0 {
        return Err("Schedule clock unavailable".into());
    }
    let mut policy = PolicyFile::lock(&config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let mut audit = audit_for(&settings)?;

    if action == "create" {
        if !opts.confirm_schedule {
            return Err("Explicit --confirm-schedule required for future host execution and possible model charges".into());
        }
        let at = opts.at.ok_or(USAGE)?;
        if at < now || at - now > MAX_DELAY {
            return Err("Schedule time must be within the next 366 days".into());
        }
        let grace = opts.grace.unwrap_or(3600);
        let recurrence = match (opts.every, opts.count, opts.missed) {
            (None, None, None) => None,
            (Some(interval), Some(remaining), Some(missed)) if grace < interval => {
                if interval * (remaining - 1) > MAX_DELAY - (at - now) {
                    return Err("Last recurring occurrence must be within the next 366 days".into());
                }
                Some(Recurrence { interval, remaining, missed, occurrence: None })
            }
            _ => return Err("Recurrence requires --every, --count, --missed skip and grace shorter than the interval".into()),
        };
        let expires_at = at.checked_add(grace).ok_or("Schedule time overflow")?;
        let (runner, digest) = identify(&opts.runner.ok_or(USAGE)?)?;
        let goals = load(&Store::open_goals(&config)?)?;
        let goal = get(&goals, id, None)?;
        if !eligible_goal(goal) || (recurrence.is_some() && goal.revision != 1) {
            return Err("Only a fresh pending goal can be scheduled".into());
        }
        let client = eligible_client(goal, &settings)?;
        let schedule = Schedule {
            goal_id: goal.id.clone(),
            owner: goal.owner.clone(),
            workspace: goal.workspace.clone(),
            goal_revision: goal.revision,
            grant_revision: client.yolo_revision.clone().ok_or("Missing runner grant")?,
            runner,
            digest,
            iterations: opts.iterations.unwrap_or(1),
            seconds: opts.seconds.unwrap_or(900),
            retries: opts.retries.unwrap_or(0),
            at,
            expires_at,
            state: Status::Pending,
            claimed_at: None,
            finished_at: None,
            recurrence,
        };
        let store = Store::open_goal_schedules(&config)?;
        let (mut registry, initial) = read_schedules(&store)?;
        if registry.records.contains_key(id) {
            return Err("Schedule already exists; occurrence cannot be recreated".into());
        }
        registry.records.insert(id.to_owned(), schedule);
        publish_schedule(&store, &registry, initial, &audit, id, "create", now)?;
        return print(registry.records.get(id).ok_or("Schedule unavailable")?);
    }

    drop(settings);
    let mut deadline_guard = None;
    let (goal_store, store, mut registry, initial) = loop {
        let goal_store = if action == "wait-next" {
            open_goal_store(&config)?
        } else {
            Store::open_goals(&config)?
        };
        let store = goal_store.goal_schedule_records()?;
        let (registry, initial) = read_schedules(&store)?;
        if action != "wait-next" {
            break (goal_store, store, registry, initial);
        }
        let Some(next) = registry.next_pending() else {
            return print(&serde_json::json!({"state":"idle"}));
        };
        if deadline_guard.is_none() {
            deadline_guard = Some(store.goal_schedule_wait_guard()?);
        }
        now = crate::http::unix_seconds();
        if now == 0 {
            return Err("Schedule clock unavailable".into());
        }
        if next.at <= now {
            // Keep this snapshot and its locks through the normal claim.
            break (goal_store, store, registry, initial);
        }
        if autonomy_admission(&goal_store)? == AutonomyAdmission::Disabled {
            return Err("Autonomy disabled by operator".into());
        }
        let deadline = next.at;
        // Arm while locked so a schedule or autonomy publication cannot be lost.
        let watch = supervisor::watch_progress(None, &config)?;
        drop(registry);
        drop(store);
        drop(goal_store);
        drop(audit);
        drop(policy);
        supervisor::wait_for_deadline(&watch, deadline)?;
        policy = PolicyFile::lock(&config, false)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        audit = audit_for(&settings)?;
    };
    if action == "list" {
        return print(&registry.records);
    }
    if action == "due" {
        let mut rows: Vec<_> = registry
            .records
            .values()
            .filter(|s| s.state == Status::Pending && s.at <= now)
            .collect();
        rows.sort_unstable_by(|a, b| (a.at, &a.goal_id).cmp(&(b.at, &b.goal_id)));
        return print(&rows);
    }
    // A timer invocation consumes at most one occurrence. Expired pending
    // rows are included so their durable missed transition is not lost.
    let selected;
    let (action, id) = if matches!(action, "tick-next" | "wait-next") {
        let Some(row) = registry.next_pending().filter(|row| row.at <= now) else {
            return print(&serde_json::json!({"state":"idle"}));
        };
        selected = row.goal_id.clone();
        ("tick", selected.as_str())
    } else {
        (action, id)
    };
    let schedule = registry.records.get_mut(id).ok_or("Schedule unavailable")?;
    match action {
        "get" => print(schedule),
        "cancel" => {
            if !opts.confirm_cancel {
                return Err("Explicit --confirm-cancel required".into());
            }
            cancel_pending(schedule, now)?;
            publish_schedule(&store, &registry, initial, &audit, id, "cancel", now)?;
            print(registry.records.get(id).ok_or("Schedule unavailable")?)
        }
        "tick" => {
            if schedule.state == Status::Claimed || schedule.state == Status::Held {
                return Err("Schedule occurrence held; inspect goal and job receipts; automatic replay refused".into());
            }
            if schedule.state != Status::Pending || now < schedule.at {
                return print(schedule);
            }
            if now > schedule.expires_at {
                schedule.state = Status::Missed;
                schedule.finished_at = Some(now);
                schedule.advance(now)?;
                publish_schedule(&store, &registry, initial, &audit, id, "missed", now)?;
                return print(registry.records.get(id).ok_or("Schedule unavailable")?);
            }
            let (claimed, admission) =
                claim_pending(&goal_store, &store, &mut registry, initial, &audit, id, now)?;
            drop(store);
            drop(goal_store);
            drop(policy);
            finish_claim(&config, id, &claimed, admission, None, &audit)
        }
        _ => Err(USAGE.into()),
    }
}

fn claim_pending(
    goal_store: &Store,
    store: &Store,
    registry: &mut Schedules,
    initial: bool,
    audit: &AuditSink,
    id: &str,
    now: u64,
) -> Result<(Schedule, AutonomyAdmission), String> {
    let admission = autonomy_admission(goal_store)?;
    if admission == AutonomyAdmission::Disabled {
        return Err("Autonomy disabled by operator".into());
    }
    let schedule = registry.records.get_mut(id).ok_or("Schedule unavailable")?;
    if let Some(recurrence) = &mut schedule.recurrence {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|_| "Cannot allocate occurrence identity")?;
        recurrence.occurrence = Some(format!("{:032x}", u128::from_be_bytes(nonce)));
    }
    schedule.state = Status::Claimed;
    schedule.claimed_at = Some(now);
    let claimed = schedule.clone();
    publish_schedule(store, registry, initial, audit, id, "claim", now)?;
    Ok((claimed, admission))
}

fn open_schedule_store_bounded(config: &Path) -> Result<Store, String> {
    for _ in 0..25 {
        match Store::open_goal_schedules(config) {
            Err(error) if error == "State in use or lock unavailable" => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            result => return result,
        }
    }
    Store::open_goal_schedules(config)
}

fn finish_claim(
    config: &Path,
    id: &str,
    claimed: &Schedule,
    admission: AutonomyAdmission,
    signal: Option<Arc<Signal>>,
    audit: &AuditSink,
) -> Result<(), String> {
    let now = claimed.claimed_at.unwrap_or_else(crate::http::unix_seconds);
    #[cfg(feature = "test-hooks")]
    crash_at("claimed")?;
    let result = dispatch_claim(config, claimed, admission, signal, audit);
    #[cfg(feature = "test-hooks")]
    if claimed.recurrence.is_some() && result.is_ok() {
        crash_at("dispatched")?;
    }
    let store = open_schedule_store_bounded(config)?;
    let (mut registry, initial) = read_schedules(&store)?;
    let row = registry
        .records
        .get_mut(id)
        .ok_or("Claimed schedule unavailable")?;
    if row.state != Status::Claimed || row.claimed_at != claimed.claimed_at {
        return Err("Schedule claim changed; inspect goal receipts".into());
    }
    row.state = if result.is_ok() {
        Status::Finished
    } else {
        Status::Held
    };
    let finished = crate::http::unix_seconds().max(now);
    row.finished_at = Some(finished);
    if result.is_ok() {
        row.advance(finished)?;
    }
    publish_schedule(
        &store,
        &registry,
        initial,
        audit,
        id,
        "outcome",
        crate::http::unix_seconds().max(now),
    )?;
    result
}

pub(super) fn gateway_scheduler_loop(
    config: &Path,
    supervisor: &Supervisor,
    _deadline_guard: OwnedFd,
    wake: &OwnedFd,
    stop: &AtomicBool,
) {
    let mut workers: Vec<std::thread::JoinHandle<()>> = Vec::new();
    let mut buf = [0_u8; 8];
    while !stop.load(Ordering::Acquire) {
        while rustix::io::read(wake, &mut buf).is_ok() {}
        let mut idx = 0;
        while idx < workers.len() {
            if workers[idx].is_finished() {
                let handle = workers.swap_remove(idx);
                let _ = handle.join();
            } else {
                idx += 1;
            }
        }
        // Register before reading the queue: an earlier occurrence
        // published between the snapshot and poll must wake this loop.
        let Ok(watch) = supervisor::watch_progress(None, config) else {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        };
        match gateway_scheduler_step(config, supervisor, &mut workers) {
            Ok(Some(deadline)) => {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                if supervisor::wait_for_deadline_or_wake(&watch, deadline, Some(wake)).is_err() {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
            }
            Ok(None) => {}
            Err(err) => {
                eprintln!("Gateway schedule dispatcher paused: {err}");
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }
    for handle in workers {
        let _ = handle.join();
    }
}

fn gateway_scheduler_step(
    config: &Path,
    supervisor: &Supervisor,
    workers: &mut Vec<std::thread::JoinHandle<()>>,
) -> Result<Option<Option<u64>>, String> {
    if supervisor.is_disabled_or_shutting_down() {
        return Ok(Some(None));
    }
    // Never acquire the supervisor mutex while holding policy/goal
    // locks. Operator toggles take the mutex before durable publication.
    let id = {
        let policy = PolicyFile::lock(config, false)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        let audit = audit_for(&settings)?;
        let goal_store = open_goal_store(config)?;
        if autonomy_admission(&goal_store)? == AutonomyAdmission::Disabled {
            return Ok(Some(None));
        }
        let store = goal_store.goal_schedule_records()?;
        let (mut registry, initial) = read_schedules(&store)?;
        let Some(next) = registry.next_pending() else {
            return Ok(Some(None));
        };
        let now = crate::http::unix_seconds();
        if now == 0 {
            return Err("Schedule clock unavailable".into());
        }
        if now < next.at {
            return Ok(Some(Some(next.at)));
        }
        let id = next.goal_id.clone();
        if now > next.expires_at {
            let row = registry.records.get_mut(&id).ok_or("Schedule unavailable")?;
            row.state = Status::Missed;
            row.finished_at = Some(now);
            row.advance(now)?;
            publish_schedule(&store, &registry, initial, &audit, &id, "missed", now)?;
            return Ok(None);
        }
        id
    };
    let Ok(slot) = supervisor.schedule_slot(&id) else {
        // Slot::drop or an operator action wakes us. The watch already
        // covers any concurrent schedule mutation.
        return Ok(Some(None));
    };
    // Re-read under the durable lock after reserving capacity. The
    // earlier snapshot grants no claim, and dropping a rejected slot
    // must happen only after all durable locks have been released.
    let claim = {
        let policy = PolicyFile::lock(config, false)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        let audit = audit_for(&settings)?;
        let goal_store = open_goal_store(config)?;
        let store = goal_store.goal_schedule_records()?;
        let (mut registry, initial) = read_schedules(&store)?;
        let now = crate::http::unix_seconds();
        let admission = autonomy_admission(&goal_store)?;
        if !slot.admits_schedule(&admission)
            || !registry.next_pending().is_some_and(|next| {
                next.goal_id == id && now >= next.at && now <= next.expires_at
            })
        {
            None
        } else {
            let (claimed, admission) =
                claim_pending(&goal_store, &store, &mut registry, initial, &audit, &id, now)?;
            Some((claimed, admission, audit))
        }
    };
    let Some((claimed, admission, audit)) = claim else {
        return Ok(None);
    };
    let signal = Some(slot.signal.clone());
    let thread_cfg = config.to_owned();
    workers.push(std::thread::spawn(move || {
        let _slot = slot;
        if let Err(err) = finish_claim(&thread_cfg, &id, &claimed, admission, signal, &audit) {
            eprintln!("Scheduled goal run held: {err}");
        }
    }));
    Ok(None)
}

fn dispatch_claim(
    config: &Path,
    schedule: &Schedule,
    admission: AutonomyAdmission,
    signal: Option<Arc<Signal>>,
    audit: &AuditSink,
) -> Result<(), String> {
    let Some(recurrence) = &schedule.recurrence else {
        return run_claim(config, schedule, admission, signal);
    };
    let nonce = recurrence
        .occurrence
        .as_deref()
        .ok_or("Occurrence identity unavailable")?;
    let policy = PolicyFile::lock(config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let store = Store::open_goals(config)?;
    if !admission.still_enabled(&store)? {
        return Err(AUTONOMY_CHANGED.into());
    }
    let mut goals = load(&store)?;
    let template = get(&goals, &schedule.goal_id, None)?;
    if !schedule.matches(template) {
        return Err("Recurring goal template changed".into());
    }
    let options = schedule.options();
    options.check_grant(eligible_client(template, &settings)?)?;
    if identify(&options.runner)? != (options.runner, options.digest) {
        return Err("Scheduled runner changed".into());
    }
    let now = crate::http::unix_seconds();
    if !(schedule.at..=schedule.expires_at).contains(&now) {
        return Err("Schedule admission window ended".into());
    }
    let request = decode(serde_json::json!({
        "request_id": format!("recurrence-{}-{nonce}", schedule.goal_id),
        "description": template.description,
        "acceptance_criteria": template.acceptance_criteria,
        "roadmap": template.roadmap,
        "require_review": template.require_review,
    }))?;
    let created = create_goal(
        &store,
        &mut goals,
        &Owner {
            id: &schedule.owner,
            workspace: &schedule.workspace,
        },
        request,
        settings.job_state_path(),
        &|goal, phase| {
            audit
                .record_runtime_mode(
                    "local_operator",
                    &format!(
                        "goal_schedule_occurrence/{}/{nonce}/{goal}",
                        schedule.goal_id
                    ),
                    "standard",
                    phase,
                    now,
                )
                .is_ok()
        },
    )?;
    let mut occurrence = schedule.clone();
    occurrence.goal_id = created["id"]
        .as_str()
        .filter(|id| is_id(id))
        .ok_or("Created goal identity unavailable")?
        .to_owned();
    occurrence.goal_revision = 1;
    drop(store);
    drop(policy);
    #[cfg(feature = "test-hooks")]
    crash_at("created")?;
    run_claim(config, &occurrence, admission, signal)
}

#[cfg(feature = "test-hooks")]
fn crash_at(boundary: &str) -> Result<(), String> {
    if std::env::var("VEYL_TEST_SCHEDULE_CRASH").as_deref() == Ok(boundary) {
        rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL)
            .map_err(|_| "Schedule crash hook failed")?;
        return Err("Schedule crash hook unexpectedly returned".into());
    }
    Ok(())
}

fn run_claim(
    config: &Path,
    schedule: &Schedule,
    admission: AutonomyAdmission,
    signal: Option<Arc<Signal>>,
) -> Result<(), String> {
    let mut controller = Controller::open(config, &schedule.goal_id)?;
    let options = schedule.options();
    if identify(&options.runner)? != (options.runner.clone(), options.digest.clone()) {
        return Err("Scheduled runner changed".into());
    }
    let goal = controller.read()?;
    if !schedule.matches(&goal) {
        return Err("Scheduled goal changed or is no longer pending".into());
    }
    {
        let (_policy, settings) = controller.authority()?;
        options.check_grant(eligible_client(&goal, &settings)?)?;
        let now = crate::http::unix_seconds();
        if now < schedule.at || now > schedule.expires_at {
            return Err("Schedule admission window ended".into());
        }
        let store = controller.open_store()?;
        if !admission.still_enabled(&store)? {
            return Err(AUTONOMY_CHANGED.into());
        }
        // change_locked increments revision before invoking the closure. Require
        // the exact approved prior revision; do not implicitly resume a pause.
        controller.change_locked(&store, "schedule_prepare", |current| {
            if current.revision
                != schedule
                    .goal_revision
                    .checked_add(1)
                    .ok_or("Goal revision overflow")?
                || current.owner != schedule.owner
                || current.workspace != schedule.workspace
                || !eligible_goal(current)
            {
                return Err("Scheduled goal changed before admission".into());
            }
            current.execution.budget = Some(Budget {
                runner: options.runner.clone(),
                digest: options.digest.clone(),
                deadline: now
                    .checked_add(options.seconds)
                    .ok_or("Schedule deadline overflow")?,
                through: options.iterations,
                retries: options.retries,
                failures: 0,
                stagnant: 0,
                managed: None,
            });
            current.state = State::Running;
            Ok(())
        })?;
    }
    // Existing signed durable job runner, cancellation and dispatch fencing.
    controller.scheduled_admission = Some(admission);
    controller.scheduled_signal = signal;
    controller.run(&options, false)?;
    if schedule.recurrence.is_some() {
        let final_goal = controller.read()?;
        if final_goal.state == State::Cancelled || !final_goal.execution.recurrence_may_continue() {
            return Err(
                "Recurring schedule held after an unsuccessful or uncertain goal outcome".into(),
            );
        }
    }
    Ok(())
}
