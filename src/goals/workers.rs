//! Durable, separately authenticated worker mailbox. Offers convey context,
//! not permission to run jobs or inherit the owner's native authority.
use super::*;
use crate::http::admission::{Client, Configuration};
use crate::http::operator::{PolicyFile, verify_approvals};
use mcp_gateway::security::audit::AuditSink;
use mcp_gateway::security::policy::ExecutionMode;
use std::ffi::OsString;
use crate::jobs::{Jobs, ScopedOperation, review_snapshot, scoped_root_safe};

mod families;
pub(super) use families::Families;

const MAX_ACTIVE: usize = 3;
const MAX_RETAINED: usize = 12;
const MAX_DISCOVERY: usize = 32;
const USAGE: &str = "Usage: veyl goal worker offer ID REVISION CLIENT MESSAGE [--profile PROFILE] [--follow-up SEQUENCE] --confirm-offer [--config PATH]\n       veyl goal worker cancel ID REVISION SEQUENCE --confirm-cancel [--config PATH]";

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase { Offered, Claimed, Dispatching, Acknowledged, Cancelled }

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    sequence: u64,
    worker: String,
    binding: String,
    message: String,
    phase: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow_up_of: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    operation: Option<ScopedOperation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proof: Option<WorkerProof>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WorkerProof { job_id:String, receipt_sha256:String }

impl Offer {
    fn active(&self) -> bool { matches!(self.phase, Phase::Offered | Phase::Claimed | Phase::Dispatching) }
    fn can_cancel(&self) -> bool { matches!(self.phase, Phase::Offered | Phase::Claimed) }
    fn valid(&self) -> bool {
        self.sequence > 0 && text(&self.worker, 128) && hex(&self.binding, 64)
            && self.follow_up_of.is_none_or(|seq| seq > 0 && seq < self.sequence)
            && text(&self.message, 1024)
            && self.claim.as_ref().is_none_or(|s| hex(s, 32))
            && self.result.as_ref().is_none_or(|s| text(s, 1024))
            && self.operation.as_ref().is_none_or(|o|o.valid() && !o.read_only)
            && self.proof.as_ref().is_none_or(|p|is_id(&p.job_id) && hex(&p.receipt_sha256,64))
            && (self.proof.is_some() == (self.operation.is_some() && self.phase==Phase::Acknowledged))
            && match self.phase {
                Phase::Offered => self.claim.is_none() && self.result.is_none(),
                Phase::Claimed => self.claim.is_some() && self.result.is_none(),
                Phase::Dispatching => self.operation.is_some() && self.claim.is_some() && self.result.is_none(),
                Phase::Acknowledged => self.claim.is_some() && self.result.is_some(),
                Phase::Cancelled => self.result.is_none(),
            }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Inbox {
    sequence: u64,
    offers: Vec<Offer>,
}

impl Inbox {
    pub(super) fn session_summary(&self, limit: usize) -> Value {
        let recent:Vec<_>=self.offers.iter().rev().take(limit).map(|row|json!({
            "sequence":row.sequence.to_string(),"worker":row.worker,"phase":row.phase,
            "follow_up_of":row.follow_up_of.map(|seq|seq.to_string()),
            "has_profile":row.operation.is_some(),"has_retained_proof":row.proof.is_some(),
        })).collect();
        json!({"high_watermark":self.sequence.to_string(),"retained":self.offers.len(),
            "active":self.offers.iter().filter(|row|row.active()).count(),"recent":recent})
    }

    pub(super) fn release_published_pins(&self, mut release: impl FnMut(&str,&str,&ScopedOperation,&str)->std::io::Result<()>) -> std::io::Result<()> {
        let mut outcome=Ok(());
        for offer in &self.offers {
            if let (Some(op),Some(proof))=(&offer.operation,&offer.proof)
                && let Err(error)=release(&offer.worker,&proof.job_id,op,&proof.receipt_sha256) {
                outcome=Err(error);
            }
        }
        outcome
    }
    pub(super) fn is_empty(&self) -> bool { self.sequence == 0 && self.offers.is_empty() }
    pub(super) fn active(&self) -> bool { self.offers.iter().any(Offer::active) }
    pub(super) fn valid(&self, owner: &str, state: State) -> bool {
        self.offers.len() <= MAX_RETAINED
            && self.offers.last().map_or(0, |o| o.sequence) == self.sequence
            && self.offers.windows(2).all(|w| w[0].sequence < w[1].sequence)
            && self.offers.iter().all(|o| o.valid() && o.worker != owner)
            && self.offers.iter().filter(|o| o.active()).count() <= MAX_ACTIVE
            && (!self.active() || running(state))
            && self.offers.iter().filter(|o| o.active()).all(|o|
                self.offers.iter().filter(|other| other.active() && other.worker == o.worker).count() == 1)
    }
    pub(super) fn stop_if_needed(&mut self, state: State) {
        if !running(state) {
            for offer in self.offers.iter_mut().filter(|o| o.active()) {
                offer.phase = Phase::Cancelled;
            }
        }
    }
    fn offer(&mut self, worker: &str, binding: String, message: String) -> Result<u64, String> {
        if self.offers.iter().filter(|o| o.active()).count() >= MAX_ACTIVE
            || self.offers.iter().any(|o| o.active() && o.worker == worker)
        { return Err("Worker inbox capacity reached or worker already has an active offer".into()); }
        let sequence = self.sequence.checked_add(1).ok_or("Worker sequence exhausted")?;
        if self.offers.len() == MAX_RETAINED {
            let index = self.offers.iter().position(|o| !o.active()).ok_or("Worker inbox full")?;
            self.offers.remove(index);
        }
        self.sequence = sequence;
        self.offers.push(Offer { sequence, worker: worker.into(), binding, message,
            phase: Phase::Offered, follow_up_of: None, claim: None, result: None, operation:None, proof:None });
        Ok(sequence)
    }
}

fn running(state: State) -> bool { matches!(state, State::Pending | State::Running) }
fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
fn eligible(client: &Client, goal: &Goal) -> bool {
    client.id != goal.owner && client.root == goal.workspace && !client.is_disabled()
        && client.expires_at > crate::http::unix_seconds()
        && client.mode == ExecutionMode::Standard && client.extra_roots.is_empty()
        && client.job_extra_roots.is_empty() && client.tools.contains(&Tool::WorkerInbox)
}
fn can_offer(goal: &Goal) -> bool {
    running(goal.state) && !goal.execution.is_active()
}
fn binding(goal: &Goal, worker: &Client, seq: u64) -> String {
    format!("{:x}", Sha256::digest(json!([
        "veyl-worker-inbox-v1", goal.id, goal.owner, goal.workspace, worker.id, seq,
        worker.credential_digest()
    ]).to_string().as_bytes()))
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    let mut words = args.iter().map(|s| s.to_str().ok_or(USAGE));
    let action = words.next().ok_or(USAGE)??;
    let id = words.next().ok_or(USAGE)??;
    let revision: u64 = words.next().ok_or(USAGE)??.parse().map_err(|_| USAGE)?;
    if action == "cancel" {
        let sequence = words.next().ok_or(USAGE)??.parse().map_err(|_| USAGE)?;
        let (mut config, mut confirm) = (None, false);
        while let Some(word) = words.next() {
            match word? {
                "--config" if config.is_none() => config = Some(PathBuf::from(words.next().ok_or(USAGE)??)),
                "--confirm-cancel" if !confirm => confirm = true,
                _ => return Err(USAGE.into()),
            }
        }
        let result = cancel_control(&resolve_config(config)?, id, revision, sequence, confirm)?;
        println!("{result}");
        return Ok(());
    }
    if action != "offer" { return Err(USAGE.into()); }
    let worker_id = words.next().ok_or(USAGE)??;
    let message = words.next().ok_or(USAGE)??;
    if !is_id(id) || revision == 0 || !text(message, 1024) { return Err(USAGE.into()); }
    let (mut config, mut confirm, mut profile, mut follow_up_of) = (None, false, None, None);
    while let Some(word) = words.next() {
        match word? {
            "--config" if config.is_none() => config = Some(PathBuf::from(words.next().ok_or(USAGE)??)),
            "--confirm-offer" if !confirm => confirm = true,
            "--profile" if profile.is_none() => profile=Some(words.next().ok_or(USAGE)??),
            "--follow-up" if follow_up_of.is_none() => follow_up_of=Some(words.next().ok_or(USAGE)??.parse().map_err(|_| USAGE)?),
            _ => return Err(USAGE.into()),
        }
    }
    let config = resolve_config(config)?;
    let result = offer_control(&config, OfferInput {
        id, revision, worker_id, message, profile, follow_up_of, confirm,
    })?;
    println!("{result}");
    Ok(())
}

struct OfferInput<'a> {
    id: &'a str,
    revision: u64,
    worker_id: &'a str,
    message: &'a str,
    profile: Option<&'a str>,
    follow_up_of: Option<u64>,
    confirm: bool,
}

fn offer_control(config: &Path, input: OfferInput<'_>) -> Result<Value, String> {
    offer_control_routed(config, input, None)
}

fn offer_control_routed(config: &Path, input: OfferInput<'_>, family: Option<(&str,u64)>) -> Result<Value, String> {
    let OfferInput {id,revision,worker_id,message,profile,follow_up_of,confirm}=input;
    if !confirm { return Err("Explicit worker offer confirmation required".into()); }
    if !is_id(id) || revision==0 || !text(worker_id,128) || !text(message,1024) {
        return Err("Invalid worker offer".into());
    }
    let policy = PolicyFile::lock(config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let audit = AuditSink::open_with_limits(settings.audit_log.as_ref().ok_or("Worker audit unavailable")?,
        settings.audit_limits).map_err(|_| "Worker audit unavailable")?;
    let store = super::runner::open_goal_store(config)?;
    let mut registry = load(&store)?;
    let goal = registry.goals.get(id).ok_or("Goal unavailable")?;
    if goal.revision != revision || !can_offer(goal) {
        return Err("Worker offer requires exact active goal revision and no local iteration".into());
    }
    let worker = if let Some((name,catalog_revision))=family {
        registry.worker_families.choose(&registry,goal,&settings,name,catalog_revision)?
    } else {
        settings.clients.iter().find(|c| c.id == worker_id && eligible(c, goal))
            .ok_or("Choose a distinct enabled static Standard worker with matching workspace and explicit inbox grant")?
    };
    if !registry.worker_families.admit(&registry,goal,worker) {
        return Err("Worker family scope, credential or capacity unavailable".into());
    }
    let worker_id=worker.id.as_str();
    let goal=registry.goals.get_mut(id).ok_or("Goal unavailable")?;
    // Keep the existing policy snapshot and owner's OAuth admission guard
    // through publication. The worker keeps its own independent credential.
    let _owner = super::review::owner_guard(config, &settings, goal)?;
    // A follow-up is lineage, not reuse of a claim or a job authorization.
    // The immediately previous assignment to this worker must have been
    // acknowledged under its current credential and the same goal/owner.
    if let Some(previous) = follow_up_of {
        let prior = goal.workers.offers.iter().rev().find(|o| o.worker == worker.id);
        if !prior.is_some_and(|o| o.sequence == previous &&
            o.phase == Phase::Acknowledged && o.binding == binding(goal, worker, previous)) {
            return Err("Follow-up requires the latest acknowledged assignment to this worker under its current credential".into());
        }
    }
    let seq = goal.workers.sequence.checked_add(1).ok_or("Worker sequence exhausted")?;
    let key = binding(goal, worker, seq);
    let operation=if let Some(name)=profile {
        if !scoped_root_safe(&settings){return Err("Private snapshot overlaps configured Standard roots".into());}
        let (_,profiles)=settings.jobs.as_ref().ok_or("Jobs unavailable")?;
        let spec=profiles.review_profile(name).ok_or("Bounded configured worker profile required")?;
        let (commit,tree)=review_snapshot(&goal.workspace).map_err(|_|"Worker offer requires clean Git workspace")?;
        let request_id=format!("{:x}",Sha256::digest(json!(["veyl-worker-dispatch-v1",key,spec,commit,tree]).to_string().as_bytes()));
        let op=ScopedOperation{request_id,commit,tree,profile:spec,read_only:false};
        if !op.eligible(worker){return Err("Worker needs explicit bounded Standard job grant".into());}
        Some(op)
    }else{None};
    // Never evict a durable acknowledgement while its receipt still needs
    // reconciliation. No job-store scan is needed for context-only offers.
    if goal.workers.offers.len()==MAX_RETAINED {
        goal.workers.release_published_pins(|owner,id,op,digest| {
            let (path,_)=settings.jobs.as_ref().ok_or_else(||std::io::Error::other("Jobs unavailable"))?;
            crate::jobs::release_review_pin(path,owner,id,op,digest)
        }).map_err(|_|"Worker receipt pin reconciliation required before eviction")?;
    }
    goal.workers.offer(worker_id, key, message.into())?;
    let offer = goal.workers.offers.last_mut().ok_or("Offer unavailable")?;
    offer.operation=operation;
    offer.follow_up_of=follow_up_of;
    goal.revision = revision.checked_add(1).ok_or("Goal revision overflow")?;
    goal.updated_at = crate::http::unix_seconds().max(goal.updated_at);
    publish(&store, &registry, id, &|id, phase| audit.record_runtime_mode(
        "local_operator", &format!("goal_worker_offer/{id}/{seq}"), "standard",
        phase, crate::http::unix_seconds()).is_ok())?;
    let mut result = json!({"goal_id":id,"sequence":seq,"revision":revision+1,"worker":worker_id});
    if let Some(previous) = follow_up_of { result["follow_up_of"] = json!(previous); }
    Ok(result)
}

fn cancel_control(
    config: &Path, id: &str, revision: u64, sequence: u64, confirm: bool,
) -> Result<Value, String> {
    if !confirm { return Err("Explicit worker cancellation confirmation required".into()); }
    if !is_id(id) || revision == 0 || sequence == 0 { return Err("Invalid worker cancellation".into()); }
    let policy = PolicyFile::lock(config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let audit = AuditSink::open_with_limits(
        settings.audit_log.as_ref().ok_or("Worker audit unavailable")?, settings.audit_limits,
    ).map_err(|_| "Worker audit unavailable")?;
    let store = super::runner::open_goal_store(config)?;
    let mut registry = load(&store)?;
    let goal = registry.goals.get_mut(id).ok_or("Goal unavailable")?;
    if goal.revision != revision { return Err("Worker cancellation requires exact goal revision".into()); }
    let offer = goal.workers.offers.iter_mut().find(|offer| offer.sequence == sequence)
        .ok_or("Worker offer unavailable")?;
    if !offer.can_cancel() { return Err("Only offered or claimed work can be cancelled here".into()); }
    let next = revision.checked_add(1).ok_or("Goal revision overflow")?;
    offer.phase = Phase::Cancelled;
    offer.claim = None;
    goal.revision = next;
    goal.updated_at = crate::http::unix_seconds().max(goal.updated_at);
    publish(&store, &registry, id, &|id, phase| audit.record_runtime_mode(
        "local_operator", &format!("goal_worker_cancel/{id}/{sequence}"), "standard",
        phase, crate::http::unix_seconds(),
    ).is_ok())?;
    Ok(json!({"goal_id":id,"sequence":sequence,"revision":next,"status":"cancelled"}))
}

#[derive(Deserialize)]
#[serde(tag="action",rename_all="snake_case",deny_unknown_fields)]
enum DashboardRequest {
    Status { goal_id:String },
    Offer { goal_id:String, revision:u64, worker:String, message:String, profile:Option<String>, follow_up_of:Option<u64>, confirm:bool },
    Cancel { goal_id: String, revision: u64, sequence: u64, confirm: bool },
    FamilyChange { goal_id:String, catalog_revision:u64, change:families::Change, confirm:bool },
    FamilyOffer { goal_id:String, revision:u64, family:String, catalog_revision:u64,
        message:String, profile:Option<String>, confirm:bool },
}
pub(crate) fn dashboard(config:&Path, value:Value)->Result<Value,String> {
    match decode::<DashboardRequest>(value)? {
        DashboardRequest::Offer {goal_id,revision,worker,message,profile,follow_up_of,confirm} =>
            offer_control(config,OfferInput{id:&goal_id,revision,worker_id:&worker,message:&message,profile:profile.as_deref(),follow_up_of,confirm}),
        DashboardRequest::Cancel { goal_id, revision, sequence, confirm } =>
            cancel_control(config, &goal_id, revision, sequence, confirm),
        DashboardRequest::FamilyChange {goal_id,catalog_revision,change,confirm} =>
            families::change(config,&goal_id,catalog_revision,change,confirm),
        DashboardRequest::FamilyOffer {goal_id,revision,family,catalog_revision,message,profile,confirm} =>
            offer_control_routed(config,OfferInput{id:&goal_id,revision,worker_id:"family",
                message:&message,profile:profile.as_deref(),follow_up_of:None,confirm},
                Some((&family,catalog_revision))),
        DashboardRequest::Status {goal_id} => {
            if !is_id(&goal_id) {return Err("Invalid goal ID".into());}
            let policy=PolicyFile::lock(config,false)?;
            let settings=policy.snapshot()?;
            verify_approvals(&settings)?;
            let store = super::runner::open_goal_store(config)?;
            let registry=load(&store)?;
            let goal=registry.goals.get(&goal_id).ok_or("Goal unavailable")?;
            let capacity=MAX_ACTIVE.saturating_sub(goal.workers.offers.iter().filter(|o|o.active()).count());
            let available = capacity > 0 && can_offer(goal)
                && super::review::owner_guard(config, &settings, goal).is_ok();
            let workers:Vec<_>=settings.clients.iter().filter(|c|eligible(c,goal)
                && registry.worker_families.admit(&registry,goal,c)
                && !goal.workers.offers.iter().any(|o|o.active()&&o.worker==c.id))
                .take(64).map(|c|json!({"id":c.id})).collect();
            let offers: Vec<_> = goal.workers.offers.iter().rev().map(|offer| {
                let mut entry = json!({"sequence":offer.sequence,"worker":offer.worker,"phase":offer.phase});
                if let Some(previous) = offer.follow_up_of { entry["follow_up_of"] = json!(previous); }
                entry
            }).collect();
            Ok(json!({"goal_id":goal_id,"revision":goal.revision,"available":available,"capacity":capacity,
                "workers":workers,"offers":offers,
                "families":registry.worker_families.view(&registry,goal,&settings)}))
        }
    }
}

// Only the actual authenticated worker can see its own actionable offers.
// No context, claim token, profile content or credential digest is disclosed
// until the existing atomic Poll transition admits that exact offer.
fn actionable<'a>(config:&Path,registry:&'a Registry,settings:&Configuration,worker:&Client)
    ->Vec<(&'a Goal,&'a Offer)> {
    let mut entries=Vec::new();
    for goal in registry.goals.values() {
        if !eligible(worker,goal)||!can_offer(goal){continue;}
        if let Some(offer) = goal.workers.offers.iter().find(|offer|
            offer.active() && offer.worker == worker.id
                && offer.binding == binding(goal, worker, offer.sequence))
            && super::review::owner_guard(config, settings, goal).is_ok()
        {
            entries.push((goal, offer));
        }
    }
    // Reconcile existing admissions before offering new work. BTreeMap
    // iteration plus monotonic sequence gives stable ordering for ties.
    entries.sort_by_key(|(_,o)|match o.phase {Phase::Dispatching=>0,Phase::Claimed=>1,_=>2});
    entries
}

// A single metadata projection keeps discovery and history free of claims,
// context, operation details, results, and credential bindings.
fn offer_metadata(goal: &Goal, offer: &Offer) -> Value {
    let mut entry = json!({"goal_id":goal.id,"sequence":offer.sequence,
        "phase":offer.phase,"has_profile":offer.operation.is_some()});
    if let Some(previous) = offer.follow_up_of { entry["follow_up_of"] = json!(previous); }
    entry
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Discover {},
    History { goal_id: String },
    Next {},
    Poll { goal_id: String, sequence: u64 },
    Dispatch { goal_id:String, sequence:u64, claim:String },
    Ack { goal_id: String, sequence: u64, claim: String, result: String },
}

pub(crate) fn call(
    config: &Path, settings: &Configuration, worker: &Client, args: Value,
    jobs:Option<&Jobs>,
    record: impl Fn(&str, AuditPhase) -> bool,
) -> Result<Value, String> {
    let request: Request = decode(args)?;
    let store = super::runner::open_goal_store(config)?;
    let mut registry = load(&store)?;
    let request=match request {
        Request::Discover {} => {
            let entries=actionable(config,&registry,settings,worker);
            let result:Vec<_>=entries.iter().take(MAX_DISCOVERY)
                .map(|(g,o)| offer_metadata(g,o)).collect();
            if !record("discover",AuditPhase::Intent)||!record("discover",AuditPhase::Success){
                return Err("Worker inbox audit unavailable".into());
            }
            return Ok(json!({"status":"discovered","entries":result,"more":entries.len()>MAX_DISCOVERY}));
        }
        Request::History { goal_id } => {
            if !is_id(&goal_id) { return Err("Invalid goal ID".into()); }
            let mut entries = Vec::new();
            // Metadata stays available after a goal stops. Eligibility and
            // the owner admission guard still gate access through audit.
            super::retention::include_archive(&store, &mut registry, &goal_id)?;
            let admitted = registry.goals.get(&goal_id)
                .filter(|g| eligible(worker,g))
                .and_then(|g| super::review::owner_guard(config,settings,g).ok()
                    .map(|guard| (g,guard)));
            if let Some((goal,_guard)) = admitted {
                entries.extend(goal.workers.offers.iter().filter(|o|
                    o.worker == worker.id && o.binding == binding(goal,worker,o.sequence))
                    .map(|o| offer_metadata(goal,o)));
                if !record("history",AuditPhase::Intent)||!record("history",AuditPhase::Success){
                    return Err("Worker inbox audit unavailable".into());
                }
                return Ok(json!({"status":"history","entries":entries}));
            }
            if !record("history",AuditPhase::Intent)||!record("history",AuditPhase::Success){
                return Err("Worker inbox audit unavailable".into());
            }
            return Ok(json!({"status":"history","entries":entries}));
        }
        Request::Next {} => {
            let entries=actionable(config,&registry,settings,worker);
            if let Some((g,o))=entries.first(){
                Request::Poll{goal_id:g.id.clone(),sequence:o.sequence}
            }else{
                if !record("next/empty",AuditPhase::Intent)||!record("next/empty",AuditPhase::Success){
                    return Err("Worker inbox audit unavailable".into());
                }
                return Ok(json!({"status":"empty"}));
            }
        }
        request=>request,
    };
    let (id, seq) = match &request {
        Request::Poll { goal_id, sequence } | Request::Ack { goal_id, sequence, .. }
        | Request::Dispatch {goal_id,sequence,..} => (goal_id,*sequence),
        Request::Discover {}|Request::Next {}|Request::History {..}=>unreachable!("handled before offer admission"),
    };
    const DENIED: &str = "Worker offer unavailable or stale";
    if !is_id(id) || seq == 0 { return Err(DENIED.into()); }
    let goal = registry.goals.get_mut(id).ok_or(DENIED)?;
    if !eligible(worker, goal) || !can_offer(goal)
    { let _=record(&format!("{id}/{seq}/denied"),AuditPhase::Failure); return Err(DENIED.into()); }
    let _owner = super::review::owner_guard(config, settings, goal).map_err(|_| {
        let _ = record(&format!("{id}/{seq}/denied"), AuditPhase::Failure);
        DENIED
    })?;
    let key = binding(goal, worker, seq);
    let offer = goal.workers.offers.iter_mut().find(|o| o.sequence == seq
        && o.worker == worker.id && o.binding == key).ok_or_else(|| {
            let _=record(&format!("{id}/{seq}/denied"),AuditPhase::Failure); DENIED
        })?;
    if let Request::Dispatch {ref claim,..}=request {
        if offer.claim.as_ref()!=Some(claim) || !matches!(offer.phase,Phase::Claimed|Phase::Dispatching) {
            let _=record(&format!("{id}/{seq}/denied"),AuditPhase::Failure);
            return Err(DENIED.into());
        }
        let operation=offer.operation.as_ref().ok_or("Context-only offer cannot dispatch jobs")?;
        if !operation.eligible(worker) || !scoped_root_safe(settings){return Err(DENIED.into());}
        let jobs=jobs.ok_or("Scoped jobs unavailable")?;
        if offer.phase==Phase::Dispatching {
            return jobs.scoped_status(&worker.id,&goal.workspace,operation)?
                .ok_or("Scoped dispatch uncertain; no automatic replay".into());
        }
        let operation=operation.clone();
        offer.phase=Phase::Dispatching;
        goal.revision=goal.revision.checked_add(1).ok_or("Goal revision overflow")?;
        goal.updated_at=crate::http::unix_seconds().max(goal.updated_at);
        publish(&store,&registry,id,&|id,phase|record(&format!("{id}/{seq}/dispatch"),phase))?;
        // The goal-store lock is retained through receipt publication. A
        // repeated request only reconciles; no persisted dispatch can relaunch.
        return jobs.scoped_start(worker,&operation);
    }
    let mut changed = false;
    let mut release=None;
    match request {
        Request::Poll { .. } => {
            if offer.phase == Phase::Offered {
                let mut nonce = [0u8; 16];
                getrandom::fill(&mut nonce).map_err(|_| "Cannot generate worker claim")?;
                offer.claim = Some(format!("{:032x}",u128::from_be_bytes(nonce)));
                offer.phase = Phase::Claimed;
                changed = true;
            } else if !matches!(offer.phase,Phase::Claimed|Phase::Dispatching) {
                return Err(DENIED.into());
            }
        }
        Request::Ack { ref claim, ref result, .. } => {
            if !hex(claim, 32) || !text(result, 1024) || offer.claim.as_ref() != Some(claim) {
                return Err(DENIED.into());
            }
            if offer.phase == Phase::Dispatching {
                let operation=offer.operation.as_ref().ok_or(DENIED)?;
                let jobs=jobs.ok_or("Scoped jobs unavailable")?;
                let status=jobs.scoped_status(&worker.id,&goal.workspace,operation)?
                    .ok_or("Scoped dispatch uncertain; no automatic replay")?;
                if status["state"]!="completed" || status["exit_code"]!=0
                    || status["worktree_cleaned"]!=true || status["resource_ceilings"]["cpu_percent"]!=operation.profile.cpu_percent
                    || status["resource_ceilings"]["memory_bytes"]!=operation.profile.memory_bytes {
                    return Err("Scoped job has no verified successful terminal receipt".into());
                }
                let job_id=status["job_id"].as_str().ok_or(DENIED)?.to_owned();
                let receipt_sha256=status["receipt_sha256"].as_str().ok_or(DENIED)?.to_owned();
                offer.proof=Some(WorkerProof{job_id:job_id.clone(),receipt_sha256});
                release=Some((job_id,operation.clone(),offer.proof.as_ref().ok_or(DENIED)?.receipt_sha256.clone()));
                offer.phase=Phase::Acknowledged;
                offer.result=Some(result.clone());
                changed=true;
            } else if offer.phase == Phase::Claimed && offer.operation.is_none() {
                offer.phase = Phase::Acknowledged;
                offer.result = Some(result.clone());
                changed = true;
            } else if offer.phase != Phase::Acknowledged || offer.result.as_ref() != Some(result) {
                return Err(DENIED.into());
            } else if let (Some(op),Some(proof))=(&offer.operation,&offer.proof) {
                release=Some((proof.job_id.clone(),op.clone(),proof.receipt_sha256.clone()));
            }
        }
        Request::Dispatch {..}|Request::Discover {}|Request::Next {}|Request::History {..} => unreachable!(),
    }
    let mut response = json!({"goal_id":id,"sequence":seq,"phase":offer.phase,
        "claim":offer.claim,"message":offer.message,"reported_result":offer.result,
        "operation":offer.operation,"proof":offer.proof});
    if let Some(previous) = offer.follow_up_of { response["follow_up_of"] = json!(previous); }
    if changed {
        goal.revision = goal.revision.checked_add(1).ok_or("Goal revision overflow")?;
        goal.updated_at = crate::http::unix_seconds().max(goal.updated_at);
        publish(&store, &registry, id, &|id, phase| record(&format!("{id}/{seq}"), phase))?;
    } else {
        let key = format!("{id}/{seq}/replay");
        if !record(&key, AuditPhase::Intent) || !record(&key, AuditPhase::Success) {
            return Err("Worker inbox audit unavailable".into());
        }
    }
    if let Some((job_id,op,digest))=release && let Some(jobs)=jobs {
        #[cfg(feature="test-hooks")]
        if std::env::var_os("VEYL_TEST_SCOPED_PIN_CRASH").as_deref()==Some(std::ffi::OsStr::new("worker")) {
            let _=rustix::process::kill_process(rustix::process::getpid(),rustix::process::Signal::KILL);
        }
        // The ACK is already durable. Retry on replay or gateway recovery.
        let _=jobs.release_scoped_pin(&worker.id,&job_id,&op,&digest);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_control_paths_wait_for_transient_goal_lock_and_preserve_revision_fence() {
        use std::os::unix::fs::PermissionsExt;
        use std::sync::{Arc, Barrier};

        let dir = std::env::temp_dir().join(format!(
            "veyl-worker-race-{}-{}",
            std::process::id(),
            crate::http::unix_seconds()
        ));
        let state_dir = dir.join("state");
        let workspace = dir.join("workspace");
        let audit_path = state_dir.join("audit.log");
        let config = state_dir.join("clients.json");
        std::fs::create_dir_all(&state_dir).unwrap();
        std::fs::create_dir_all(&workspace).unwrap();
        std::fs::set_permissions(&state_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let owner_secret = "11".repeat(32);
        let worker_secret = "22".repeat(32);
        let policy_doc = json!({
            "policy_version": 4,
            "audit_log": audit_path,
            "clients": [
                {
                    "id": "owner",
                    "root": workspace,
                    "mode": "standard",
                    "disabled": false,
                    "token_sha256": format!("{:x}", Sha256::digest(owner_secret.as_bytes())),
                    "expires_at_unix_seconds": 2_100_000_000_u64,
                    "tools": ["goal_create", "goal_get", "goal_update"]
                },
                {
                    "id": "worker",
                    "root": workspace,
                    "mode": "standard",
                    "disabled": false,
                    "token_sha256": format!("{:x}", Sha256::digest(worker_secret.as_bytes())),
                    "expires_at_unix_seconds": 2_100_000_000_u64,
                    "tools": ["worker_inbox"]
                }
            ]
        });
        std::fs::write(&config, policy_doc.to_string()).unwrap();
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o600)).unwrap();

        let policy = PolicyFile::lock(&config, false).unwrap();
        let settings = policy.snapshot().unwrap();
        let audit = AuditSink::open_with_limits(&audit_path, settings.audit_limits).unwrap();
        let owner = Owner { id: "owner", workspace: &workspace };
        let goal = super::execute(
            &config,
            Some(&owner),
            Tool::GoalCreate,
            json!({
                "request_id": "worker-contention-1",
                "description": "Verify deterministic lock serialization",
                "acceptance_criteria": [{"description": "Preserve winning revision"}]
            }),
            |id, phase| {
                audit
                    .record_runtime_mode("local_operator", &format!("goal_create/{id}"), "standard", phase, crate::http::unix_seconds())
                    .is_ok()
            },
            None,
            |_, _| false,
        ).unwrap();
        let goal_id = goal["id"].as_str().unwrap().to_owned();
        let rev1 = goal["revision"].as_u64().unwrap();
        let offered = offer_control(
            &config,
            OfferInput {
                id: &goal_id,
                revision: rev1,
                worker_id: "worker",
                message: "First offer",
                profile: None,
                follow_up_of: None,
                confirm: true,
            },
        ).unwrap();
        let offer_rev = offered["revision"].as_u64().unwrap();
        let offer_seq = offered["sequence"].as_u64().unwrap();
        drop(policy);

        // Winner A: worker_inbox claim holds the goal store lock across publication;
        // cancel_control must wait via open_goal_store and fail on exact revision,
        // never on "State in use or lock unavailable".
        let worker_client = settings.clients.iter().find(|c| c.id == "worker").unwrap();
        let audit_shared = Arc::new(std::sync::Mutex::new(audit));
        let entered = Arc::new(Barrier::new(2));
        // Acquire the fixture's writer lock with the same bounded wait that
        // the application uses. The assertions below still require the stale
        // revision error and the final test still holds the lock past the bound.
        {
            let store = super::super::runner::open_goal_store(&config).unwrap();
            let mut registry = load(&store).unwrap();
            std::thread::scope(|scope| {
                let config_ref = &config;
                let gid_ref = &goal_id;
                let entered_ref = &entered;
                let cancel_handle = scope.spawn(move || {
                    entered_ref.wait();
                    cancel_control(config_ref, gid_ref, offer_rev, offer_seq, true)
                });
                entered.wait();
                std::thread::sleep(std::time::Duration::from_millis(60));
                let g = registry.goals.get_mut(&goal_id).unwrap();
                let o = g.workers.offers.iter_mut().find(|o| o.sequence == offer_seq).unwrap();
                o.phase = Phase::Claimed;
                o.claim = Some("aa".repeat(16));
                g.revision = offer_rev + 1;
                publish(&store, &registry, &goal_id, &|_, _| true).unwrap();
                drop(store);
                let err = cancel_handle.join().unwrap().unwrap_err();
                assert_eq!(err, "Worker cancellation requires exact goal revision");
            });
        }

        // Offer seq 2 after cancelling seq 1 from current revision.
        let cur_rev = offer_rev + 1;
        let cancelled = cancel_control(&config, &goal_id, cur_rev, offer_seq, true).unwrap();
        let offer2 = offer_control(
            &config,
            OfferInput {
                id: &goal_id,
                revision: cancelled["revision"].as_u64().unwrap(),
                worker_id: "worker",
                message: "Second offer",
                profile: None,
                follow_up_of: None,
                confirm: true,
            },
        ).unwrap();
        let rev2 = offer2["revision"].as_u64().unwrap();
        let seq2 = offer2["sequence"].as_u64().unwrap();

        // Winner B: cancel_control holds the goal store lock across publication;
        // worker_inbox next must wait via open_goal_store and return empty,
        // never fail with "State in use or lock unavailable".
        {
            let store = super::super::runner::open_goal_store(&config).unwrap();
            let mut registry = load(&store).unwrap();
            std::thread::scope(|scope| {
                let config_ref = &config;
                let settings_ref = &settings;
                let worker_ref = worker_client;
                let audit_ref = &audit_shared;
                let entered_ref = &entered;
                let next_handle = scope.spawn(move || {
                    entered_ref.wait();
                    call(
                        config_ref,
                        settings_ref,
                        worker_ref,
                        json!({"action": "next"}),
                        None,
                        |id, phase| {
                            audit_ref.lock().unwrap().record_runtime_mode(
                                "worker",
                                &format!("worker_inbox/{id}"),
                                "standard",
                                phase,
                                crate::http::unix_seconds(),
                            ).is_ok()
                        },
                    )
                });
                entered.wait();
                std::thread::sleep(std::time::Duration::from_millis(60));
                let g = registry.goals.get_mut(&goal_id).unwrap();
                let o = g.workers.offers.iter_mut().find(|o| o.sequence == seq2).unwrap();
                o.phase = Phase::Cancelled;
                o.claim = None;
                g.revision = rev2 + 1;
                publish(&store, &registry, &goal_id, &|_, _| true).unwrap();
                drop(store);
                let reply = next_handle.join().unwrap().unwrap();
                assert_eq!(reply["status"], "empty");
            });
        }

        // Bounded lock failure: if the goal store remains locked past the 500ms retry
        // window, cancel_control still fails boundedly rather than blocking forever.
        {
            let _held = Store::open_goals(&config).unwrap();
            let err = cancel_control(&config, &goal_id, rev2 + 1, seq2, true).unwrap_err();
            assert_eq!(err, "State in use or lock unavailable");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bounded_distinct_workers_and_monotonic_offers() {
        let mut inbox = Inbox::default();
        for worker in ["one", "two", "three"] {
            inbox.offer(worker, "a".repeat(64), "task".into()).unwrap();
        }
        assert!(inbox.offer("four", "b".repeat(64), "task".into()).is_err());
        assert!(inbox.valid("owner", State::Running));
        inbox.stop_if_needed(State::Paused);
        assert!(!inbox.active());
        for _ in 0..20 {
            inbox.offer("one", "b".repeat(64), "task".into()).unwrap();
            inbox.stop_if_needed(State::Paused);
        }
        assert_eq!(inbox.sequence, 23);
        assert_eq!(inbox.offers.len(), MAX_RETAINED);
        assert!(inbox.valid("owner", State::Paused));
    }
}
