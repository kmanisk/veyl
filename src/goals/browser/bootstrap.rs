//! Durable new-chat bootstrap. The source stays reserved until an exact
//! destination acknowledgement is observed. A missing receipt never retries.
use super::*;
use crate::http::admission::Configuration;

pub(super) fn ticket() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Bootstrap ticket unavailable")?;
    let hex = format!("{:032x}", u128::from_le_bytes(bytes));
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn eligible(
    e: &Enrollment,
    store: &Store,
    settings: &Configuration,
    policy: &str,
) -> Result<Option<(u64, Option<String>)>, String> {
    if e.stopped || e.paused || e.policy != policy || e.deadline <= crate::http::unix_seconds() {
        return Ok(None);
    }
    let registry = load(store)?;
    let goal = registry
        .goals
        .get(&e.goal)
        .ok_or("Enrolled goal unavailable")?;
    if !goal_allowed(goal, store, settings)? {
        return Ok(None);
    }
    Ok(Some((goal.revision, checkpoint(goal))))
}

pub(super) fn claim(
    store: &Store,
    browser: &Store,
    sessions: &mut BrowserRegistry,
    e: &mut Enrollment,
    settings: &Configuration,
    policy: &str,
    claim_epoch: Option<String>,
) -> Result<Value, String> {
    if e.uncertain() {
        return Ok(e.status("uncertain"));
    }
    if e.paused {
        return Ok(e.status("paused"));
    }
    if e.remaining == 0 {
        return Ok(e.status("exhausted"));
    }
    if sessions.history.len() >= MAX_HISTORY {
        return Ok(e.status("history_full"));
    }
    let Some((revision, checkpoint)) = eligible(e, store, settings, policy)? else {
        return Ok(e.status("goal_not_actionable"));
    };
    if let Some(wait) = sessions.reserve_slot(browser, e)? {
        return Ok(wait);
    }
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|_| "Delivery ID unavailable")?;
    let id = format!("{:032x}", u128::from_le_bytes(nonce));
    e.remaining -= 1;
    e.revision = revision;
    e.checkpoint = checkpoint;
    e.claim_epoch = claim_epoch;
    if e.outbox.queued() {
        return Err("Queued input must stay in its current conversation".into());
    }
    e.outbox.reset()?;
    e.delivery = Delivery::BootstrapClaimed { id: id.clone() };
    record(settings, &e.goal, AuditPhase::Intent)?;
    sessions.save(browser, e)?;
    record(settings, &e.goal, AuditPhase::Success)?;
    let mut result = e.status("bootstrap_dispatch");
    result["id"] = json!(id);
    result["prompt"] = json!(prompt(&e.goal, &id, e.loop_mode));
    Ok(result)
}

pub(super) fn authorize(
    store: &Store,
    browser: &Store,
    sessions: &mut BrowserRegistry,
    e: &mut Enrollment,
    settings: &Configuration,
    policy: &str,
    id: &str,
) -> Result<Value, String> {
    if !matches!(&e.delivery, Delivery::BootstrapClaimed {id: expected} if expected == id) {
        return Ok(e.status("denied"));
    }
    if !eligible(e, store, settings, policy)?
        .is_some_and(|(revision, checkpoint)| revision == e.revision && checkpoint == e.checkpoint)
    {
        return Ok(e.status("denied"));
    }
    e.delivery = Delivery::BootstrapSending { id: id.to_owned() };
    record(settings, &e.goal, AuditPhase::Intent)?;
    sessions.save(browser, e)?;
    record(settings, &e.goal, AuditPhase::Success)?;
    Ok(e.status("authorized"))
}

pub(super) fn acknowledged(
    sessions: &BrowserRegistry,
    source: &str,
    id: &str,
    destination: &str,
    user: &str,
    project_scope: Option<&str>,
) -> Option<Value> {
    let current = sessions.entries.get(destination)?;
    let old = sessions.history.iter().find(|old| {
        old.conversation == source
            && old.goal == current.goal
            && matches!(&old.delivery, Delivery::BootstrapSending {id: expected} if expected == id)
    })?;
    if current.project_scope.as_deref() != project_scope
        || old.project_scope != current.project_scope
        || old.conversation == destination
        || !matches!(&current.delivery,
        Delivery::BootstrapDelivered {id: expected, user: delivered} if expected == id && delivered == user)
    {
        return None;
    }
    Some(current.status("acknowledged"))
}

pub(super) fn ack(
    browser: &Store,
    sessions: &mut BrowserRegistry,
    e: &mut Enrollment,
    id: &str,
    destination: &str,
    user: &str,
    recover: bool,
) -> Result<Value, String> {
    if !message_id(destination)
        || !message_id(user)
        || destination == e.conversation
        || !matches!(&e.delivery, Delivery::BootstrapSending {id: expected} if expected == id)
        || sessions.entries.contains_key(destination)
        || sessions
            .history
            .iter()
            .any(|entry| entry.conversation == destination)
    {
        return Err("Bootstrap destination or receipt does not match intent".into());
    }
    let mut previous = e.clone();
    previous.stopped = true;
    previous.slot = None;
    sessions.archive(previous)?;
    sessions.entries.remove(&e.conversation);
    e.conversation = destination.to_owned();
    e.delivery = Delivery::BootstrapDelivered {
        id: id.to_owned(),
        user: user.to_owned(),
    };
    e.since_compact = 0;
    if recover {
        e.paused = true;
        sessions.event(e, Kind::RotationRecovered)?;
        sessions.entries.insert(e.conversation.clone(), e.clone());
        sessions.write(browser)?;
        Ok(e.status("rotation_recovered"))
    } else {
        sessions.save(browser, e)?;
        Ok(e.status("acknowledged"))
    }
}
