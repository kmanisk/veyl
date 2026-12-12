//! Independent CoS provider-worker lifecycle (`agents` tool).
//! Workers keep durable reusable identities across sleep/wake cycles until the
//! 400,000-token context ceiling is reached. Identity is proven only from
//! verified provider session evidence or explicit local operator/companion
//! binding, never from model-supplied credentials.

use super::{Error, Id, Record, Registry, hex};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(crate) const WORKER_CONTEXT_CEILING_TOKENS: u64 = 400_000;
const MAX_RUNS: usize = 32;
const MAX_FAMILY_SLOTS: usize = 8;
const MAX_AGENT_QUEUE: usize = 200;
const MAX_AGENT_TEXT: usize = 4000;
const MAX_AGENT_LABEL: usize = 60;
const MAX_MODEL_CHARS: usize = 80;
const LAUNCH_TTL_SECONDS: u64 = 3600;
const REASONING_EFFORTS: [&str; 9] = [
    "pro", "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AgentState {
    Invited,
    Active,
    Sleeping,
    Waking,
    Finished,
    Failed,
}

impl AgentState {
    fn occupies_slot(self) -> bool {
        matches!(self, Self::Invited | Self::Active | Self::Waking)
    }

    fn is_over(self) -> bool {
        matches!(self, Self::Finished | Self::Failed)
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Invited => "invited",
            Self::Active => "active",
            Self::Sleeping => "sleeping",
            Self::Waking => "waking",
            Self::Finished => "finished",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AgentInboxMessage {
    pub(crate) id: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from_run_id: Option<String>,
    pub(crate) sent_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) acked_at: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AgentWorker {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) task: String,
    pub(crate) brief: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reasoning_effort: Option<String>,
    pub(crate) state: AgentState,
    pub(crate) revivable: bool,
    pub(crate) context_tokens: u64,
    pub(crate) launch_ticket: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    browser_launch: Option<BrowserLaunch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bound_client: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bound_conversation: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bound_conversation_uuid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) inbox: Vec<AgentInboxMessage>,
    pub(crate) created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) finished_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    finished_turn: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AgentRun {
    pub(crate) run_id: String,
    pub(crate) prime_owner: Id,
    pub(crate) prime_client: Id,
    pub(crate) prime_authorization: Id,
    pub(crate) prime_conversation: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    policy: Option<Id>,
    pub(crate) workspace: String,
    pub(crate) max_workers: usize,
    pub(crate) next_worker_seq: u32,
    pub(crate) created_at: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) prime_inbox: Vec<AgentInboxMessage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) workers: Vec<AgentWorker>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserLaunch {
    ticket: String,
    deadline: u64,
    #[serde(default)]
    destination: Option<String>,
    phase: LaunchPhase,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LaunchPhase {
    Ready,
    Claimed {
        id: String,
    },
    Sending {
        id: String,
    },
    Delivered {
        id: String,
        destination: String,
        user: String,
    },
}

impl BrowserLaunch {
    fn new(ticket: String, now: u64, destination: Option<String>) -> Self {
        Self {
            ticket,
            deadline: now.saturating_add(LAUNCH_TTL_SECONDS),
            destination,
            phase: LaunchPhase::Ready,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum BrowserAction<'a> {
    Launch,
    Check(&'a str),
    Ack {
        id: &'a str,
        destination: &'a str,
        user: &'a str,
    },
}

#[derive(Clone, Copy)]
pub(crate) enum AgentsCommand<'a> {
    Status {
        run_id: Option<&'a str>,
    },
    Spawn {
        run_id: Option<&'a str>,
        context: Option<&'a str>,
        workers: &'a [Value],
        max_workers: usize,
        workspace: &'a str,
    },
    Message {
        run_id: Option<&'a str>,
        target_run_id: Option<&'a str>,
        to: Option<&'a str>,
        text: Option<&'a str>,
        messages: Option<&'a [Value]>,
    },
    Finish {
        run_id: Option<&'a str>,
        result: &'a str,
    },
}

#[derive(Clone, Copy)]
struct ParsedWorkerSpec<'a> {
    label: Option<&'a str>,
    task: &'a str,
    model: Option<&'a str>,
    reasoning_effort: Option<&'a str>,
}

#[derive(Clone, Copy)]
struct ParsedMessageItem<'a> {
    to: &'a str,
    text: &'a str,
    label: Option<&'a str>,
}

pub(super) fn valid_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                matches!(b, b'0'..=b'9' | b'a'..=b'f')
            }
        })
}

fn valid_model_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_MODEL_CHARS
        && value
            .bytes()
            .all(|b| matches!(b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

fn valid_reasoning_effort(value: &str) -> bool {
    REASONING_EFFORTS.contains(&value)
}

fn random_uuid() -> Result<String, Error> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| Error::Storage)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = format!("{:032x}", u128::from_be_bytes(bytes));
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn random_msg_id() -> Result<String, Error> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|_| Error::Storage)?;
    Ok(format!("msg-{:016x}", u64::from_be_bytes(bytes)))
}

fn estimate_tokens(text: &str) -> u64 {
    ((text.len() as u64).saturating_add(3)) / 4
}

fn build_brief(context: Option<&str>, task: &str) -> String {
    match context.map(str::trim).filter(|c| !c.is_empty()) {
        Some(ctx) => format!("[Shared Context]\n{ctx}\n\n[Worker Task]\n{task}"),
        None => task.to_owned(),
    }
}

pub(crate) fn valid_runs(runs: &[AgentRun]) -> bool {
    if runs.len() > MAX_RUNS {
        return false;
    }
    for (idx, run) in runs.iter().enumerate() {
        if !valid_uuid(&run.run_id)
            || run.workspace.is_empty()
            || !(1..=MAX_FAMILY_SLOTS).contains(&run.max_workers)
            || run.prime_inbox.len() > MAX_AGENT_QUEUE
            || runs[..idx].iter().any(|prev| prev.run_id == run.run_id)
        {
            return false;
        }
        let mut worker_ids = std::collections::BTreeSet::new();
        for worker in &run.workers {
            if worker.id.is_empty()
                || worker.id.len() > 40
                || worker.label.is_empty()
                || worker.label.chars().count() > MAX_AGENT_LABEL
                || worker.task.is_empty()
                || worker.task.chars().count() > MAX_AGENT_TEXT
                || worker
                    .model
                    .as_deref()
                    .is_some_and(|m| !valid_model_slug(m))
                || worker
                    .reasoning_effort
                    .as_deref()
                    .is_some_and(|e| !valid_reasoning_effort(e))
                || !valid_uuid(&worker.launch_ticket)
                || worker.inbox.len() > MAX_AGENT_QUEUE
                || worker
                    .result
                    .as_ref()
                    .is_some_and(|r| r.is_empty() || r.chars().count() > MAX_AGENT_TEXT)
                || !worker_ids.insert(&worker.id)
            {
                return false;
            }
        }
    }
    true
}

pub(crate) fn parse_agents_command<'a>(
    args: &'a Value,
    workspace: &'a str,
    max_workers: usize,
) -> Result<AgentsCommand<'a>, Error> {
    let map = args.as_object().ok_or(Error::InvalidArguments)?;
    let action = map
        .get("action")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidArguments)?;

    for key in map.keys() {
        if !matches!(
            key.as_str(),
            "action"
                | "run_id"
                | "context"
                | "workers"
                | "messages"
                | "to"
                | "target_run_id"
                | "text"
                | "result"
        ) {
            return Err(Error::InvalidArguments);
        }
    }

    let run_id = match map.get("run_id") {
        None => None,
        Some(v) => {
            let s = v.as_str().ok_or(Error::InvalidArguments)?;
            if !valid_uuid(s) {
                return Err(Error::InvalidArguments);
            }
            Some(s)
        }
    };

    match action {
        "status" => {
            if map
                .keys()
                .any(|k| !matches!(k.as_str(), "action" | "run_id"))
            {
                return Err(Error::InvalidArguments);
            }
            Ok(AgentsCommand::Status { run_id })
        }
        "spawn" => {
            if map.keys().any(|k| {
                matches!(
                    k.as_str(),
                    "messages" | "to" | "target_run_id" | "text" | "result"
                )
            }) {
                return Err(Error::InvalidArguments);
            }
            let context = match map.get("context") {
                None => None,
                Some(v) => {
                    let s = v.as_str().ok_or(Error::InvalidArguments)?;
                    if s.chars().count() > MAX_AGENT_TEXT {
                        return Err(Error::InvalidArguments);
                    }
                    Some(s)
                }
            };
            let workers = map
                .get("workers")
                .and_then(Value::as_array)
                .filter(|arr| (1..=MAX_FAMILY_SLOTS).contains(&arr.len()))
                .ok_or(Error::InvalidArguments)?;
            for worker in workers {
                parse_worker_spec(worker)?;
            }
            Ok(AgentsCommand::Spawn {
                run_id,
                context,
                workers: workers.as_slice(),
                max_workers: max_workers.clamp(1, MAX_FAMILY_SLOTS),
                workspace,
            })
        }
        "message" => {
            if map
                .keys()
                .any(|k| matches!(k.as_str(), "context" | "workers" | "result"))
            {
                return Err(Error::InvalidArguments);
            }
            let target_run_id = match map.get("target_run_id") {
                None => None,
                Some(v) => {
                    let s = v
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && s.len() <= 36)
                        .ok_or(Error::InvalidArguments)?;
                    Some(s)
                }
            };
            let to = match map.get("to") {
                None => None,
                Some(v) => {
                    let s = v
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && s.len() <= 40)
                        .ok_or(Error::InvalidArguments)?;
                    Some(s)
                }
            };
            let text = match map.get("text") {
                None => None,
                Some(v) => {
                    let s = v
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && s.chars().count() <= MAX_AGENT_TEXT)
                        .ok_or(Error::InvalidArguments)?;
                    Some(s)
                }
            };
            let messages = match map.get("messages") {
                None => None,
                Some(v) => {
                    let arr = v
                        .as_array()
                        .filter(|arr| (1..=16).contains(&arr.len()))
                        .ok_or(Error::InvalidArguments)?;
                    for item in arr {
                        parse_message_item(item)?;
                    }
                    Some(arr.as_slice())
                }
            };

            if target_run_id.is_some() {
                if messages.is_some() || to.is_some_and(|dest| dest != "prime") || text.is_none() {
                    return Err(Error::InvalidArguments);
                }
            } else {
                let has_batch = messages.is_some();
                let has_single = to.is_some() || text.is_some();
                if has_batch && has_single {
                    return Err(Error::InvalidArguments);
                }
                if !has_batch && (to.is_none() || text.is_none()) {
                    return Err(Error::InvalidArguments);
                }
            }
            Ok(AgentsCommand::Message {
                run_id,
                target_run_id,
                to,
                text,
                messages,
            })
        }
        "finish" => {
            if map.keys().any(|k| {
                matches!(
                    k.as_str(),
                    "context" | "workers" | "messages" | "to" | "target_run_id" | "text"
                )
            }) {
                return Err(Error::InvalidArguments);
            }
            let result = map
                .get("result")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.chars().count() <= MAX_AGENT_TEXT)
                .ok_or(Error::InvalidArguments)?;
            Ok(AgentsCommand::Finish { run_id, result })
        }
        _ => Err(Error::InvalidArguments),
    }
}

fn parse_worker_spec(value: &Value) -> Result<ParsedWorkerSpec<'_>, Error> {
    let obj = value.as_object().ok_or(Error::InvalidArguments)?;
    for key in obj.keys() {
        if !matches!(
            key.as_str(),
            "label" | "task" | "model" | "reasoning_effort"
        ) {
            return Err(Error::InvalidArguments);
        }
    }
    let task = obj
        .get("task")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= MAX_AGENT_TEXT)
        .ok_or(Error::InvalidArguments)?;
    let label = match obj.get("label") {
        None => None,
        Some(v) => {
            let s = v
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.chars().count() <= MAX_AGENT_LABEL)
                .ok_or(Error::InvalidArguments)?;
            Some(s)
        }
    };
    let model = match obj.get("model") {
        None => None,
        Some(v) => {
            let s = v.as_str().ok_or(Error::InvalidArguments)?;
            if !valid_model_slug(s) {
                return Err(Error::InvalidArguments);
            }
            Some(s)
        }
    };
    let reasoning_effort = match obj.get("reasoning_effort") {
        None => None,
        Some(v) => {
            let s = v.as_str().ok_or(Error::InvalidArguments)?;
            if !valid_reasoning_effort(s) {
                return Err(Error::InvalidArguments);
            }
            Some(s)
        }
    };
    Ok(ParsedWorkerSpec {
        label,
        task,
        model,
        reasoning_effort,
    })
}

fn parse_message_item(value: &Value) -> Result<ParsedMessageItem<'_>, Error> {
    let obj = value.as_object().ok_or(Error::InvalidArguments)?;
    for key in obj.keys() {
        if !matches!(key.as_str(), "to" | "text" | "label") {
            return Err(Error::InvalidArguments);
        }
    }
    let to = obj
        .get("to")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 40)
        .ok_or(Error::InvalidArguments)?;
    let text = obj
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= MAX_AGENT_TEXT)
        .ok_or(Error::InvalidArguments)?;
    let label = match obj.get("label") {
        None => None,
        Some(v) => {
            let s = v
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.chars().count() <= MAX_AGENT_LABEL)
                .ok_or(Error::InvalidArguments)?;
            Some(s)
        }
    };
    Ok(ParsedMessageItem { to, text, label })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CallerRole {
    Prime,
    Worker(usize),
}

fn owns_prime(record: &Record, run: &AgentRun) -> bool {
    record.owner == run.prime_owner
        && record.client == run.prime_client
        && record.authorization == run.prime_authorization
}

fn worker_matches_caller(record: &Record, run: &AgentRun, worker: &AgentWorker) -> bool {
    let Some(conv) = worker.bound_conversation else {
        return false;
    };
    if record.conversation != conv {
        return false;
    }
    if let Some(bound_client) = worker.bound_client {
        record.client == bound_client
    } else {
        record.client == run.prime_client && record.authorization == run.prime_authorization
    }
}

fn resolve_caller_in_run(record: &Record, run: &AgentRun) -> Option<CallerRole> {
    if owns_prime(record, run) {
        return Some(CallerRole::Prime);
    }
    run.workers
        .iter()
        .position(|w| worker_matches_caller(record, run, w))
        .map(CallerRole::Worker)
}

fn caller_runs(registry: &Registry, index: usize) -> Vec<(usize, CallerRole)> {
    let record = &registry.sessions[index];
    registry
        .runs
        .iter()
        .enumerate()
        .filter(|(_, run)| {
            registry.sessions.iter().any(|prime| {
                owns_prime(prime, run)
                    && prime.revoked_at.is_none()
                    && prime.provider == record.provider
                    && prime.key_id == record.key_id
            })
        })
        .filter_map(|(i, run)| resolve_caller_in_run(record, run).map(|role| (i, role)))
        .collect()
}

fn free_slots(run: &AgentRun) -> usize {
    let busy = run
        .workers
        .iter()
        .filter(|w| w.state.occupies_slot())
        .count();
    run.max_workers.saturating_sub(busy)
}

fn session_rows(registry: &Registry, index: usize) -> Vec<Value> {
    let r = &registry.sessions[index];
    registry
        .sessions
        .iter()
        .filter(|s| s.client == r.client && s.authorization == r.authorization)
        .map(|s| {
            json!({
                "session_id": hex(&s.owner),
                "current": s.owner == r.owner,
                "state": if s.revoked_at.is_some() {
                    "revoked"
                } else if s.completion.is_some() {
                    "finished"
                } else if s.pending.is_some() {
                    "handoff_pending"
                } else {
                    "active"
                },
                "turn_number": s.turn_number,
                "request_number": s.request_number,
            })
        })
        .collect()
}

fn agent_views(run: &AgentRun) -> Vec<Value> {
    let mut rows = Vec::with_capacity(1 + run.workers.len());
    rows.push(json!({
        "id": "prime",
        "role": "prime",
        "label": "Prime",
        "model": null,
        "reasoning_effort": null,
        "state": "active",
        "revivable": false,
        "waiting": run.prime_inbox.iter().filter(|m| m.acked_at.is_none()).count(),
        "context_tokens": 0,
        "result": null,
    }));
    for w in &run.workers {
        rows.push(json!({
            "id": w.id,
            "role": "worker",
            "label": w.label,
            "model": w.model,
            "reasoning_effort": w.reasoning_effort,
            "state": w.state.as_str(),
            "revivable": w.revivable,
            "waiting": w.inbox.iter().filter(|m| m.acked_at.is_none()).count(),
            "context_tokens": w.context_tokens,
            "launch_ticket": w.launch_ticket,
            "result": w.result,
        }));
    }
    rows
}

fn drain_unacked(inbox: &mut Vec<AgentInboxMessage>, now: u64) -> Vec<Value> {
    let mut out = Vec::new();
    for msg in inbox.iter_mut() {
        if msg.acked_at.is_none() {
            msg.acked_at = Some(now);
            let mut row = json!({
                "id": msg.id,
                "from": msg.from,
                "to": msg.to,
                "text": msg.text,
                "sent_at": msg.sent_at,
            });
            if let Some(from_run) = &msg.from_run_id {
                row["from_run_id"] = json!(from_run);
            }
            out.push(row);
        }
    }
    inbox.clear();
    out
}

pub(super) fn execute(
    registry: &mut Registry,
    index: usize,
    cmd: AgentsCommand<'_>,
    policy: Id,
    now: u64,
) -> Result<Value, Error> {
    match cmd {
        AgentsCommand::Status { run_id } => {
            let sessions = session_rows(registry, index);
            let matches = caller_runs(registry, index);
            let selected = if let Some(requested) = run_id {
                let Some(pos) = registry.runs.iter().position(|r| r.run_id == requested) else {
                    return Err(Error::AccessDenied);
                };
                let Some((_, role)) = matches.iter().copied().find(|(i, _)| *i == pos) else {
                    return Err(Error::AccessDenied);
                };
                Some((pos, role))
            } else if matches.len() == 1 {
                Some(matches[0])
            } else {
                None
            };

            let Some((run_idx, role)) = selected else {
                let available_runs: Vec<_> = matches
                    .iter()
                    .map(|(i, _)| json!({"run_id": registry.runs[*i].run_id}))
                    .collect();
                let mut reply = json!({
                    "action": "status",
                    "delegation_enabled": false,
                    "sessions": sessions,
                    "run_id": null,
                    "self": null,
                    "free_worker_slots": MAX_FAMILY_SLOTS,
                    "agents": [],
                });
                if available_runs.len() > 1 {
                    reply["available_runs"] = json!(available_runs);
                }
                return Ok(reply);
            };

            let (self_id, inbox_items) = {
                let run = &mut registry.runs[run_idx];
                match role {
                    CallerRole::Prime => {
                        let items = drain_unacked(&mut run.prime_inbox, now);
                        ("prime".to_owned(), items)
                    }
                    CallerRole::Worker(w_idx) => {
                        let worker = &mut run.workers[w_idx];
                        if worker.state == AgentState::Waking
                            && worker
                                .finished_turn
                                .is_none_or(|turn| registry.sessions[index].turn_number > turn)
                            || (worker.state == AgentState::Invited
                                && worker.bound_conversation.is_some())
                        {
                            worker.state = AgentState::Active;
                        }
                        let items = if worker.state == AgentState::Waking {
                            Vec::new()
                        } else {
                            drain_unacked(&mut worker.inbox, now)
                        };
                        (worker.id.clone(), items)
                    }
                }
            };
            let run = &registry.runs[run_idx];
            let mut reply = json!({
                "action": "status",
                "delegation_enabled": false,
                "sessions": sessions,
                "run_id": run.run_id,
                "self": self_id,
                "free_worker_slots": free_slots(run),
                "max_workers": run.max_workers,
                "agents": agent_views(run),
            });
            if !inbox_items.is_empty() {
                reply["inbox"] = json!(inbox_items);
            }
            Ok(reply)
        }
        AgentsCommand::Spawn {
            run_id,
            context,
            workers,
            max_workers,
            workspace,
        } => {
            let record = &registry.sessions[index];
            let matches = caller_runs(registry, index);
            if matches
                .iter()
                .any(|(_, role)| matches!(role, CallerRole::Worker(_)))
            {
                return Err(Error::AccessDenied);
            }
            let prime_matches: Vec<usize> = matches
                .into_iter()
                .filter_map(|(i, role)| matches!(role, CallerRole::Prime).then_some(i))
                .collect();

            let (run_idx, became_prime) = if let Some(requested) = run_id {
                let Some(pos) = registry.runs.iter().position(|r| r.run_id == requested) else {
                    return Err(Error::AccessDenied);
                };
                if !owns_prime(&registry.sessions[index], &registry.runs[pos]) {
                    return Err(Error::AccessDenied);
                }
                (pos, false)
            } else if prime_matches.len() == 1 {
                (prime_matches[0], false)
            } else if prime_matches.len() > 1 {
                return Err(Error::InvalidArguments);
            } else {
                if registry.runs.len() >= MAX_RUNS {
                    return Err(Error::Capacity);
                }
                let new_run_id = random_uuid()?;
                registry.runs.push(AgentRun {
                    run_id: new_run_id,
                    prime_owner: record.owner,
                    prime_client: record.client,
                    prime_authorization: record.authorization,
                    prime_conversation: record.conversation,
                    policy: Some(policy),
                    workspace: workspace.to_owned(),
                    max_workers: max_workers.clamp(1, MAX_FAMILY_SLOTS),
                    next_worker_seq: 1,
                    created_at: now,
                    prime_inbox: Vec::new(),
                    workers: Vec::new(),
                });
                (registry.runs.len() - 1, true)
            };

            let run = &registry.runs[run_idx];
            let specs = workers
                .iter()
                .map(parse_worker_spec)
                .collect::<Result<Vec<_>, _>>()?;
            if let Some(existing) = matching_spawn(run, context, &specs) {
                return Ok(json!({
                    "action":"spawn","run_id":run.run_id,"self":"prime","became_prime":false,
                    "free_worker_slots":free_slots(run),"workers":existing,
                }));
            }
            if free_slots(run) < specs.len() {
                return Err(Error::Capacity);
            }

            let mut next_seq = run.next_worker_seq;
            let mut created_workers = Vec::with_capacity(specs.len());
            let mut created_views = Vec::with_capacity(specs.len());

            for spec in specs {
                let worker_id = format!("worker-{next_seq}");
                next_seq = next_seq.checked_add(1).ok_or(Error::Capacity)?;
                let ticket = random_uuid()?;
                let msg_id = random_msg_id()?;
                let brief = build_brief(context, spec.task);
                let label = spec.label.unwrap_or(&worker_id).to_owned();
                let tokens = estimate_tokens(&brief);
                created_views.push(json!({
                    "id": worker_id,
                    "label": label,
                    "state": AgentState::Invited.as_str(),
                    "model": spec.model,
                    "reasoning_effort": spec.reasoning_effort,
                    "launch_ticket": ticket,
                }));
                created_workers.push(AgentWorker {
                    id: worker_id.clone(),
                    label,
                    task: spec.task.to_owned(),
                    brief: brief.clone(),
                    model: spec.model.map(str::to_owned),
                    reasoning_effort: spec.reasoning_effort.map(str::to_owned),
                    state: AgentState::Invited,
                    revivable: true,
                    context_tokens: tokens,
                    browser_launch: Some(BrowserLaunch::new(ticket.clone(), now, None)),
                    launch_ticket: ticket,
                    bound_client: None,
                    bound_conversation: None,
                    bound_conversation_uuid: None,
                    result: None,
                    inbox: vec![AgentInboxMessage {
                        id: msg_id,
                        from: "prime".to_owned(),
                        to: worker_id,
                        text: brief,
                        from_run_id: None,
                        sent_at: now,
                        acked_at: None,
                    }],
                    created_at: now,
                    finished_at: None,
                    finished_turn: None,
                });
            }

            let run = &mut registry.runs[run_idx];
            run.next_worker_seq = next_seq;
            run.workers.extend(created_workers);
            let free_after = free_slots(run);

            Ok(json!({
                "action": "spawn",
                "run_id": run.run_id,
                "self": "prime",
                "became_prime": became_prime,
                "free_worker_slots": free_after,
                "workers": created_views,
            }))
        }
        AgentsCommand::Message {
            run_id,
            target_run_id,
            to,
            text,
            messages,
        } => {
            let matches = caller_runs(registry, index);
            let select_run = |requested: Option<&str>| -> Result<(usize, CallerRole), Error> {
                if let Some(id) = requested {
                    let pos = registry
                        .runs
                        .iter()
                        .position(|r| r.run_id == id)
                        .ok_or(Error::AccessDenied)?;
                    matches
                        .iter()
                        .copied()
                        .find(|(i, _)| *i == pos)
                        .ok_or(Error::AccessDenied)
                } else if matches.len() == 1 {
                    Ok(matches[0])
                } else {
                    Err(Error::AccessDenied)
                }
            };

            let (run_idx, role) = select_run(run_id)?;

            if let Some(target_id) = target_run_id {
                if role != CallerRole::Prime {
                    return Err(Error::AccessDenied);
                }
                let text = text.ok_or(Error::InvalidArguments)?;
                let target_idx = registry
                    .runs
                    .iter()
                    .position(|r| r.run_id == target_id)
                    .ok_or(Error::AccessDenied)?;
                if target_idx == run_idx {
                    return Err(Error::InvalidArguments);
                }
                let caller = &registry.sessions[index];
                let source_run_id = registry.runs[run_idx].run_id.clone();
                let target = &mut registry.runs[target_idx];
                if target.prime_client != caller.client
                    || target.prime_authorization != caller.authorization
                {
                    return Err(Error::AccessDenied);
                }
                if target.prime_inbox.len() >= MAX_AGENT_QUEUE {
                    return Err(Error::Capacity);
                }
                let msg_id = random_msg_id()?;
                target.prime_inbox.push(AgentInboxMessage {
                    id: msg_id,
                    from: "prime".to_owned(),
                    to: "prime".to_owned(),
                    text: text.to_owned(),
                    from_run_id: Some(source_run_id.clone()),
                    sent_at: now,
                    acked_at: None,
                });
                return Ok(json!({
                    "action": "message",
                    "run_id": source_run_id,
                    "target_run_id": target.run_id,
                    "queued": [{"to": "prime"}],
                }));
            }

            let items: Vec<ParsedMessageItem<'_>> = if let Some(batch) = messages {
                let mut out = Vec::with_capacity(batch.len());
                for item in batch {
                    out.push(parse_message_item(item)?);
                }
                out
            } else {
                vec![ParsedMessageItem {
                    to: to.ok_or(Error::InvalidArguments)?,
                    text: text.ok_or(Error::InvalidArguments)?,
                    label: None,
                }]
            };

            let run = &registry.runs[run_idx];
            let from_id = match role {
                CallerRole::Prime => "prime".to_owned(),
                CallerRole::Worker(w_idx) => {
                    let sender = &run.workers[w_idx];
                    if sender.state.is_over() || sender.state == AgentState::Sleeping {
                        return Err(Error::Finished);
                    }
                    sender.id.clone()
                }
            };

            // Pre-validate every item in the batch before mutating any state (all-or-nothing).
            let mut prime_adds = 0usize;
            let mut worker_adds: std::collections::BTreeMap<usize, usize> =
                std::collections::BTreeMap::new();
            let mut wake_labels: std::collections::BTreeMap<usize, String> =
                std::collections::BTreeMap::new();
            let mut wake_set: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();

            for item in &items {
                match role {
                    CallerRole::Worker(_) => {
                        if item.to != "prime" || item.label.is_some() {
                            return Err(Error::AccessDenied);
                        }
                        prime_adds += 1;
                        if run.prime_inbox.len().saturating_add(prime_adds) > MAX_AGENT_QUEUE {
                            return Err(Error::Capacity);
                        }
                    }
                    CallerRole::Prime => {
                        if item.to == "prime" {
                            return Err(Error::InvalidArguments);
                        }
                        let w_idx = run
                            .workers
                            .iter()
                            .position(|w| w.id == item.to)
                            .ok_or(Error::InvalidArguments)?;
                        let target = &run.workers[w_idx];
                        if target.state.is_over() {
                            return Err(Error::Finished);
                        }
                        if target.state == AgentState::Waking {
                            return Err(Error::PendingHandoff);
                        }
                        if target.state == AgentState::Sleeping {
                            if !target.revivable
                                || target.context_tokens >= WORKER_CONTEXT_CEILING_TOKENS
                            {
                                return Err(Error::Finished);
                            }
                            wake_set.insert(w_idx);
                            if let Some(new_label) = item.label {
                                if let Some(prev) = wake_labels.get(&w_idx)
                                    && prev != new_label
                                {
                                    return Err(Error::InvalidArguments);
                                }
                                wake_labels.insert(w_idx, new_label.to_owned());
                            }
                        } else if item.label.is_some() {
                            return Err(Error::InvalidArguments);
                        }
                        let count = worker_adds.entry(w_idx).or_insert(0);
                        *count += 1;
                        if target.inbox.len().saturating_add(*count) > MAX_AGENT_QUEUE {
                            return Err(Error::Capacity);
                        }
                    }
                }
            }

            if wake_set.len() > free_slots(run) {
                return Err(Error::Capacity);
            }

            // Generate all message IDs before mutating state so Storage errors cannot partially apply.
            let mut msg_ids = Vec::with_capacity(items.len());
            for _ in &items {
                msg_ids.push(random_msg_id()?);
            }

            let run = &mut registry.runs[run_idx];
            if let CallerRole::Worker(w_idx) = role {
                let sender = &mut run.workers[w_idx];
                if sender.state == AgentState::Waking
                    || (sender.state == AgentState::Invited && sender.bound_conversation.is_some())
                {
                    sender.state = AgentState::Active;
                }
            }
            let mut queued_view = Vec::with_capacity(items.len());
            let mut waking_ids = Vec::with_capacity(wake_set.len());

            for &w_idx in &wake_set {
                let worker = &mut run.workers[w_idx];
                worker.state = AgentState::Waking;
                worker.finished_at = None;
                worker.browser_launch = worker
                    .bound_conversation_uuid
                    .as_ref()
                    .map(|destination| {
                        random_uuid().map(|ticket| {
                            BrowserLaunch::new(ticket, now, Some(destination.clone()))
                        })
                    })
                    .transpose()?;
                if let Some(new_label) = wake_labels.get(&w_idx) {
                    worker.label = new_label.clone();
                }
                waking_ids.push(worker.id.clone());
            }

            for (item, msg_id) in items.iter().zip(msg_ids) {
                let msg = AgentInboxMessage {
                    id: msg_id,
                    from: from_id.clone(),
                    to: item.to.to_owned(),
                    text: item.text.to_owned(),
                    from_run_id: None,
                    sent_at: now,
                    acked_at: None,
                };
                if item.to == "prime" {
                    run.prime_inbox.push(msg);
                } else {
                    let w_idx = run
                        .workers
                        .iter()
                        .position(|w| w.id == item.to)
                        .ok_or(Error::InvalidArguments)?;
                    let worker = &mut run.workers[w_idx];
                    worker.context_tokens = worker
                        .context_tokens
                        .saturating_add(estimate_tokens(item.text));
                    worker.inbox.push(msg);
                }
                queued_view.push(json!({"to": item.to}));
            }

            Ok(json!({
                "action": "message",
                "run_id": run.run_id,
                "queued": queued_view,
                "waking": waking_ids,
                "free_worker_slots": free_slots(run),
            }))
        }
        AgentsCommand::Finish { run_id, result } => {
            let matches = caller_runs(registry, index);
            let (run_idx, role) = if let Some(id) = run_id {
                let pos = registry
                    .runs
                    .iter()
                    .position(|r| r.run_id == id)
                    .ok_or(Error::AccessDenied)?;
                matches
                    .iter()
                    .copied()
                    .find(|(i, _)| *i == pos)
                    .ok_or(Error::AccessDenied)?
            } else if matches.len() == 1 {
                matches[0]
            } else {
                return Err(Error::AccessDenied);
            };

            let CallerRole::Worker(w_idx) = role else {
                return Err(Error::AccessDenied);
            };

            let run = &mut registry.runs[run_idx];
            let worker = &run.workers[w_idx];
            if matches!(
                worker.state,
                AgentState::Sleeping | AgentState::Finished | AgentState::Failed
            ) {
                return Ok(json!({
                    "action": "finish",
                    "run_id": run.run_id,
                    "self": worker.id,
                    "state": worker.state.as_str(),
                    "revivable": worker.revivable,
                    "repeat": true,
                }));
            }
            let turn = registry.sessions[index].turn_number;
            if worker.finished_turn.is_some_and(|prior| prior >= turn) {
                return Err(Error::PendingHandoff);
            }
            if run.prime_inbox.len() >= MAX_AGENT_QUEUE {
                return Err(Error::Capacity);
            }
            let msg_id = random_msg_id()?;

            let worker = &mut run.workers[w_idx];
            worker.context_tokens = worker
                .context_tokens
                .saturating_add(estimate_tokens(result));
            let reached_ceiling = worker.context_tokens >= WORKER_CONTEXT_CEILING_TOKENS;
            worker.state = if reached_ceiling {
                AgentState::Finished
            } else {
                AgentState::Sleeping
            };
            worker.revivable = !reached_ceiling;
            worker.result = Some(result.to_owned());
            worker.browser_launch = None;
            worker.finished_at = Some(now);
            worker.finished_turn = Some(turn);
            let worker_id = worker.id.clone();
            let final_state = worker.state.as_str();
            let revivable = worker.revivable;
            let context_tokens = worker.context_tokens;

            run.prime_inbox.push(AgentInboxMessage {
                id: msg_id,
                from: worker_id.clone(),
                to: "prime".to_owned(),
                text: result.to_owned(),
                from_run_id: None,
                sent_at: now,
                acked_at: None,
            });

            Ok(json!({
                "action": "finish",
                "run_id": run.run_id,
                "self": worker_id,
                "state": final_state,
                "revivable": revivable,
                "context_tokens": context_tokens,
                "repeat": false,
                "free_worker_slots": free_slots(run),
            }))
        }
    }
}

pub(super) fn bind_worker_conversation(
    registry: &mut Registry,
    run_id: &str,
    worker_id: &str,
    conversation_id: Id,
    conversation_uuid: Option<&str>,
    client_id: Option<Id>,
) -> Result<Value, Error> {
    if registry.runs.iter().any(|run| {
        run.prime_conversation == conversation_id
            || run.workers.iter().any(|worker| {
                worker.bound_conversation == Some(conversation_id)
                    && (run.run_id != run_id || worker.id != worker_id)
            })
    }) {
        return Err(Error::AccessDenied);
    }
    let run = registry
        .runs
        .iter_mut()
        .find(|r| r.run_id == run_id)
        .ok_or(Error::AccessDenied)?;
    let worker = run
        .workers
        .iter_mut()
        .find(|w| w.id == worker_id)
        .ok_or(Error::InvalidArguments)?;
    if worker.state.is_over() {
        return Err(Error::Finished);
    }
    if worker.bound_conversation.is_some() && worker.bound_conversation != Some(conversation_id) {
        return Err(Error::AccessDenied);
    }
    if let Some(client) = client_id
        && worker.bound_client.is_some()
        && worker.bound_client != Some(client)
    {
        return Err(Error::AccessDenied);
    }
    worker.bound_conversation = Some(conversation_id);
    if let Some(uuid) = conversation_uuid {
        worker.bound_conversation_uuid = Some(uuid.to_owned());
    }
    if let Some(client) = client_id {
        worker.bound_client = Some(client);
    }
    if matches!(worker.state, AgentState::Invited | AgentState::Waking) {
        if worker
            .browser_launch
            .as_ref()
            .is_some_and(|launch| matches!(launch.phase, LaunchPhase::Sending { .. }))
        {
            return Err(Error::PendingHandoff);
        }
        worker.browser_launch = None;
        worker.state = AgentState::Active;
    }
    Ok(json!({
        "run_id": run.run_id,
        "worker": worker.id,
        "state": worker.state.as_str(),
        "bound_conversation": hex(&conversation_id),
        "bound_conversation_uuid": worker.bound_conversation_uuid,
    }))
}

pub(super) fn set_run_max_workers(
    registry: &mut Registry,
    run_id: &str,
    limit: usize,
) -> Result<Value, Error> {
    if !(1..=MAX_FAMILY_SLOTS).contains(&limit) {
        return Err(Error::InvalidArguments);
    }
    let run = registry
        .runs
        .iter_mut()
        .find(|r| r.run_id == run_id)
        .ok_or(Error::AccessDenied)?;
    let busy = run
        .workers
        .iter()
        .filter(|w| w.state.occupies_slot())
        .count();
    if limit < busy {
        return Err(Error::Capacity);
    }
    run.max_workers = limit;
    Ok(json!({
        "run_id": run.run_id,
        "max_workers": run.max_workers,
        "free_worker_slots": free_slots(run),
    }))
}

pub(super) fn record_worker_context(
    registry: &mut Registry,
    run_id: &str,
    worker_id: &str,
    tokens: u64,
) -> Result<Value, Error> {
    let run = registry
        .runs
        .iter_mut()
        .find(|r| r.run_id == run_id)
        .ok_or(Error::AccessDenied)?;
    let worker = run
        .workers
        .iter_mut()
        .find(|w| w.id == worker_id)
        .ok_or(Error::InvalidArguments)?;
    worker.context_tokens = worker.context_tokens.max(tokens);
    if worker.state == AgentState::Sleeping && tokens >= WORKER_CONTEXT_CEILING_TOKENS {
        worker.state = AgentState::Finished;
        worker.revivable = false;
    }
    Ok(json!({
        "run_id": run.run_id,
        "worker": worker.id,
        "context_tokens": worker.context_tokens,
        "state": worker.state.as_str(),
        "revivable": worker.revivable,
    }))
}

pub(crate) fn conversation_digest(destination_uuid: &str) -> Id {
    Sha256::digest(destination_uuid.as_bytes()).into()
}

fn matching_spawn(
    run: &AgentRun,
    context: Option<&str>,
    specs: &[ParsedWorkerSpec<'_>],
) -> Option<Vec<Value>> {
    let mut taken = std::collections::BTreeSet::new();
    specs
        .iter()
        .map(|spec| {
            let brief = build_brief(context, spec.task);
            let worker = run.workers.iter().find(|worker| {
                worker.state.occupies_slot()
                    && !taken.contains(&worker.id)
                    && worker.brief == brief
                    && worker.label == spec.label.unwrap_or(&worker.id)
                    && worker.model.as_deref() == spec.model
                    && worker.reasoning_effort.as_deref() == spec.reasoning_effort
            })?;
            taken.insert(&worker.id);
            Some(
                json!({"id":worker.id,"label":worker.label,"state":worker.state.as_str(),
            "model":worker.model,"reasoning_effort":worker.reasoning_effort,
            "launch_ticket":worker.launch_ticket}),
            )
        })
        .collect()
}

pub(super) fn expire_launches(registry: &mut Registry, now: u64) {
    for worker in registry.runs.iter_mut().flat_map(|run| &mut run.workers) {
        if worker.browser_launch.as_ref().is_some_and(|launch| {
            launch.deadline <= now
                && matches!(
                    launch.phase,
                    LaunchPhase::Ready | LaunchPhase::Claimed { .. }
                )
        }) {
            worker.browser_launch = None;
            match worker.state {
                AgentState::Invited => {
                    worker.state = AgentState::Failed;
                    worker.revivable = false;
                }
                AgentState::Waking => worker.state = AgentState::Sleeping,
                _ => {}
            }
        }
    }
}

pub(super) fn is_worker(registry: &Registry, index: usize) -> bool {
    caller_runs(registry, index)
        .iter()
        .any(|(_, role)| matches!(role, CallerRole::Worker(_)))
}

fn run_is_live(sessions: &[Record], run: &AgentRun) -> bool {
    sessions.iter().any(|session| {
        owns_prime(session, run) && session.revoked_at.is_none() && session.completion.is_none()
    })
}

pub(super) fn prepared_workers(registry: &Registry, policy: Id, now: u64) -> Vec<Value> {
    registry.runs.iter().filter(|run| run.policy == Some(policy) && run_is_live(&registry.sessions, run))
        .flat_map(|run| run.workers.iter().filter_map(move |worker| {
            let launch = worker.browser_launch.as_ref()?;
            (launch.deadline > now && matches!(launch.phase, LaunchPhase::Ready)
                && matches!(worker.state, AgentState::Invited | AgentState::Waking)).then(|| {
                json!({"ticket":launch.ticket,"run_id":run.run_id,"worker_id":worker.id,
                    "label":worker.label,"model":worker.model,"reasoning_effort":worker.reasoning_effort,
                    "deadline":launch.deadline,"wake":launch.destination.is_some()})
            })
        })).take(32).collect()
}

pub(super) fn browser_request(
    registry: &mut Registry,
    ticket: &str,
    action: BrowserAction<'_>,
    policy: Option<Id>,
    now: u64,
) -> Result<Option<Value>, Error> {
    let Some((run_index, worker_index)) =
        registry.runs.iter().enumerate().find_map(|(index, run)| {
            run.workers
                .iter()
                .position(|worker| {
                    worker
                        .browser_launch
                        .as_ref()
                        .is_some_and(|launch| launch.ticket == ticket)
                })
                .map(|worker| (index, worker))
        })
    else {
        return Ok(None);
    };
    if !run_is_live(&registry.sessions, &registry.runs[run_index])
        || !matches!(action, BrowserAction::Ack { .. })
            && (policy.is_none() || policy != registry.runs[run_index].policy)
    {
        return Err(Error::AccessDenied);
    }
    if let BrowserAction::Ack { destination, .. } = action {
        let digest = conversation_digest(destination);
        if registry.runs.iter().enumerate().any(|(i, run)| {
            run.prime_conversation == digest
                || run.workers.iter().enumerate().any(|(w, worker)| {
                    (i != run_index || w != worker_index)
                        && worker.bound_conversation == Some(digest)
                })
        }) {
            return Err(Error::AccessDenied);
        }
    }
    let run = &mut registry.runs[run_index];
    let worker = &mut run.workers[worker_index];
    let launch = worker.browser_launch.as_mut().ok_or(Error::AccessDenied)?;
    let result = match action {
        BrowserAction::Launch => {
            if launch.deadline <= now
                || !matches!(launch.phase, LaunchPhase::Ready)
                || !matches!(worker.state, AgentState::Invited | AgentState::Waking)
            {
                return Err(Error::AccessDenied);
            }
            let id = mcp_gateway::core::session::random_id::<16>().map_err(|_| Error::Storage)?;
            let prompt = if launch.destination.is_some() {
                let message = worker
                    .inbox
                    .iter()
                    .find(|item| item.acked_at.is_none())
                    .ok_or(Error::AccessDenied)?;
                format!(
                    "{}\n\nCheck agents status for the full inbox, then report your result with agents action=finish.",
                    message.text
                )
            } else {
                format!(
                    "{}\n\nWhen finished, call agents action=finish with a concise result report.",
                    worker.brief
                )
            };
            let prompt = format!("{prompt}\n\nBrowser continuation receipt: {id}.");
            launch.phase = LaunchPhase::Claimed { id: id.clone() };
            json!({"ok":true,"status":"bootstrap_dispatch","kind":"worker","id":id,
                "prompt":prompt,"deadline":launch.deadline,"worker_id":worker.id,"run_id":run.run_id,
                "model":worker.model,"reasoning_effort":worker.reasoning_effort,
                "destination":launch.destination})
        }
        BrowserAction::Check(id) => {
            if launch.deadline <= now
                || !matches!(&launch.phase, LaunchPhase::Claimed { id: expected } if id == expected)
                || !matches!(worker.state, AgentState::Invited | AgentState::Waking)
            {
                return Err(Error::AccessDenied);
            }
            launch.phase = LaunchPhase::Sending { id: id.to_owned() };
            json!({"ok":true,"status":"authorized"})
        }
        BrowserAction::Ack {
            id,
            destination,
            user,
        } => {
            let conversation = conversation_digest(destination);
            if !valid_uuid(destination)
                || !valid_uuid(user)
                || launch
                    .destination
                    .as_deref()
                    .is_some_and(|expected| destination != expected)
                || worker
                    .bound_conversation
                    .is_some_and(|expected| conversation != expected)
            {
                return Err(Error::AccessDenied);
            }
            match &launch.phase {
                LaunchPhase::Sending { id: expected } if id == expected => {
                    worker.bound_conversation = Some(conversation);
                    worker.bound_conversation_uuid = Some(destination.to_owned());
                    worker.state = AgentState::Active;
                    launch.phase = LaunchPhase::Delivered {
                        id: id.to_owned(),
                        destination: destination.to_owned(),
                        user: user.to_owned(),
                    };
                }
                LaunchPhase::Delivered {
                    id: expected,
                    destination: prior,
                    user: prior_user,
                } if id == expected && destination == prior && user == prior_user => {}
                _ => return Err(Error::AccessDenied),
            }
            json!({"ok":true,"status":"acknowledged","kind":"worker",
                "run_id":run.run_id,"worker_id":worker.id,"destination":destination})
        }
    };
    Ok(Some(result))
}
