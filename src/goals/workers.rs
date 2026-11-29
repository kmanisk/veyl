//! Durable, separately authenticated worker mailbox. Offers convey context,
//! not permission to run jobs or inherit the owner's native authority.
use super::*;
use crate::http::admission::{Client, Configuration};
use crate::http::operator::{PolicyFile, verify_approvals};
use mcp_gateway::security::audit::AuditSink;
use mcp_gateway::security::policy::ExecutionMode;
use std::ffi::OsString;

const MAX_ACTIVE: usize = 3;
const MAX_RETAINED: usize = 12;
const USAGE: &str = "Usage: veyl goal worker offer ID REVISION CLIENT MESSAGE --confirm-offer [--config PATH]";

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase { Offered, Claimed, Acknowledged, Cancelled }

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    sequence: u64,
    worker: String,
    binding: String,
    message: String,
    phase: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result: Option<String>,
}

impl Offer {
    fn active(&self) -> bool { matches!(self.phase, Phase::Offered | Phase::Claimed) }
    fn valid(&self) -> bool {
        self.sequence > 0 && text(&self.worker, 128) && hex(&self.binding, 64)
            && text(&self.message, 1024)
            && self.claim.as_ref().is_none_or(|s| hex(s, 32))
            && self.result.as_ref().is_none_or(|s| text(s, 1024))
            && match self.phase {
                Phase::Offered => self.claim.is_none() && self.result.is_none(),
                Phase::Claimed => self.claim.is_some() && self.result.is_none(),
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
            phase: Phase::Offered, claim: None, result: None });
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
fn binding(goal: &Goal, worker: &Client, seq: u64) -> String {
    format!("{:x}", Sha256::digest(json!([
        "veyl-worker-inbox-v1", goal.id, goal.owner, goal.workspace, worker.id, seq,
        worker.credential_digest()
    ]).to_string().as_bytes()))
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    let mut words = args.iter().map(|s| s.to_str().ok_or(USAGE));
    if words.next().ok_or(USAGE)?? != "offer" { return Err(USAGE.into()); }
    let id = words.next().ok_or(USAGE)??;
    let revision: u64 = words.next().ok_or(USAGE)??.parse().map_err(|_| USAGE)?;
    let worker_id = words.next().ok_or(USAGE)??;
    let message = words.next().ok_or(USAGE)??;
    if !is_id(id) || revision == 0 || !text(message, 1024) { return Err(USAGE.into()); }
    let (mut config, mut confirm) = (None, false);
    while let Some(word) = words.next() {
        match word? {
            "--config" if config.is_none() => config = Some(PathBuf::from(words.next().ok_or(USAGE)??)),
            "--confirm-offer" if !confirm => confirm = true,
            _ => return Err(USAGE.into()),
        }
    }
    if !confirm { return Err("Explicit --confirm-offer required".into()); }
    let config = resolve_config(config)?;
    let policy = PolicyFile::lock(&config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let audit = AuditSink::open_with_limits(settings.audit_log.as_ref().ok_or("Worker audit unavailable")?,
        settings.audit_limits).map_err(|_| "Worker audit unavailable")?;
    let store = Store::open_goals(&config)?;
    let mut registry = load(&store)?;
    let goal = registry.goals.get_mut(id).ok_or("Goal unavailable")?;
    if goal.revision != revision || !running(goal.state) || goal.execution.is_active() {
        return Err("Worker offer requires exact active goal revision and no local iteration".into());
    }
    if !settings.clients.iter().any(|c| c.id == goal.owner && c.root == goal.workspace
        && !c.is_disabled() && c.expires_at > crate::http::unix_seconds()) {
        return Err("Goal owner unavailable".into());
    }
    let worker = settings.clients.iter().find(|c| c.id == worker_id && eligible(c, goal))
        .ok_or("Choose a distinct enabled static Standard worker with matching workspace and explicit inbox grant")?;
    let seq = goal.workers.sequence.checked_add(1).ok_or("Worker sequence exhausted")?;
    let key = binding(goal, worker, seq);
    goal.workers.offer(worker_id, key, message.into())?;
    goal.revision = revision.checked_add(1).ok_or("Goal revision overflow")?;
    goal.updated_at = crate::http::unix_seconds().max(goal.updated_at);
    publish(&store, &registry, id, &|id, phase| audit.record_runtime_mode(
        "local_operator", &format!("goal_worker_offer/{id}/{seq}"), "standard",
        phase, crate::http::unix_seconds()).is_ok())?;
    println!("{}", json!({"goal_id":id,"sequence":seq,"revision":revision+1,"worker":worker_id}));
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Poll { goal_id: String, sequence: u64 },
    Ack { goal_id: String, sequence: u64, claim: String, result: String },
}

pub(crate) fn call(
    config: &Path, settings: &Configuration, worker: &Client, args: Value,
    record: impl Fn(&str, AuditPhase) -> bool,
) -> Result<Value, String> {
    let request: Request = decode(args)?;
    let (id, seq) = match &request {
        Request::Poll { goal_id, sequence } | Request::Ack { goal_id, sequence, .. } => (goal_id, *sequence),
    };
    const DENIED: &str = "Worker offer unavailable or stale";
    if !is_id(id) || seq == 0 { return Err(DENIED.into()); }
    let store = Store::open_goals(config)?;
    let mut registry = load(&store)?;
    let goal = registry.goals.get_mut(id).ok_or(DENIED)?;
    if !eligible(worker, goal) || !running(goal.state) || goal.execution.is_active()
        || !settings.clients.iter().any(|c| c.id == goal.owner && c.root == goal.workspace
            && !c.is_disabled() && c.expires_at > crate::http::unix_seconds())
    { return Err(DENIED.into()); }
    let key = binding(goal, worker, seq);
    let offer = goal.workers.offers.iter_mut().find(|o| o.sequence == seq
        && o.worker == worker.id && o.binding == key).ok_or(DENIED)?;
    let mut changed = false;
    match request {
        Request::Poll { .. } => {
            if offer.phase == Phase::Offered {
                let mut nonce = [0u8; 16];
                getrandom::fill(&mut nonce).map_err(|_| "Cannot generate worker claim")?;
                offer.claim = Some(nonce.iter().map(|b| format!("{b:02x}")).collect());
                offer.phase = Phase::Claimed;
                changed = true;
            } else if offer.phase != Phase::Claimed {
                return Err(DENIED.into());
            }
        }
        Request::Ack { ref claim, ref result, .. } => {
            if !hex(claim, 32) || !text(result, 1024) || offer.claim.as_ref() != Some(claim) {
                return Err(DENIED.into());
            }
            if offer.phase == Phase::Claimed {
                offer.phase = Phase::Acknowledged;
                offer.result = Some(result.clone());
                changed = true;
            } else if offer.phase != Phase::Acknowledged || offer.result.as_ref() != Some(result) {
                return Err(DENIED.into());
            }
        }
    }
    let response = json!({"goal_id":id,"sequence":seq,"phase":offer.phase,
        "claim":offer.claim,"message":offer.message,"reported_result":offer.result});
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
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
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
