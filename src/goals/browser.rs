//! Opt-in browser continuation. Only identifiers and a fixed goal-ID prompt
//! cross native messaging. Missing acknowledgements never authorize replay.
use super::{Goal, State, decode, is_id, load, resolve_config};
mod bootstrap;
mod organization;
mod outbox;
mod queue;
pub(crate) mod transcript;
mod recovery;
mod related_folders;
use queue::Slot;
use recovery::{Event, Kind, ParkReason};
mod bundle;
pub(crate) mod image_export;
use super::supervisor::{AutonomyAdmission, autonomy_admission};
use mcp_gateway::platform::private_store::Store;
use mcp_gateway::security::audit::{AuditPhase, AuditSink};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_FRAME: usize = 8192;
const MAX_REPLY_FRAME: usize = 64 * 1024;
const MAX_TURNS: u32 = 32;
const MAX_CHATS: usize = 8;
const MAX_HISTORY: usize = 16;
const MAX_SECONDS: u64 = 14_400;
const USAGE: &str = "Usage: veyl goal browser arm GOAL CONVERSATION --turns N --seconds N --confirm [--loop] [--compact-every N] [--ack-uncertain] [--config PATH]\nveyl goal browser prepare GOAL --turns N --seconds N --confirm [--loop] [--compact-every N] [--config PATH]\nveyl goal browser status|stop [CONVERSATION] [--config PATH]\nveyl goal browser rebind OLD_CONVERSATION NEW_CONVERSATION --confirm [--config PATH]\nveyl goal browser bundle DIRECTORY EXTENSION_ID [--config PATH]\nveyl goal browser native [--config PATH]\nArm only after reviewing the exact ChatGPT conversation. Stop does not cancel existing MCP jobs.";

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
enum Delivery {
    Ready,
    Claimed {
        id: String,
        user: String,
        assistant: String,
    },
    Sending {
        id: String,
        user: String,
        assistant: String,
    },
    Delivered {
        id: String,
        user: String,
        assistant: String,
    },
    // A prepared new chat is not yet a conversation. Its registry key is a
    // locally generated ticket. No normal claim/check can use these phases.
    BootstrapReady,
    BootstrapClaimed {
        id: String,
    },
    BootstrapSending {
        id: String,
    },
    BootstrapDelivered {
        id: String,
        user: String,
    },
}

/// Visible labels are advisory provider UI metadata, not account identities.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    model: Option<String>,
    effort: Option<String>,
}
impl Selection {
    fn valid(&self) -> bool {
        self.model.as_ref().is_none_or(|s| {
            !s.is_empty()
                && s.trim() == s
                && s.chars().count() <= 80
                && !s.chars().any(char::is_control)
        }) && self.effort.as_deref().is_none_or(|s| {
            matches!(
                s,
                "none"
                    | "minimal"
                    | "low"
                    | "medium"
                    | "high"
                    | "extra_high"
                    | "instant"
                    | "xhigh"
                    | "max"
                    | "ultra"
                    | "pro"
            )
        })
    }
    fn accepts(&self, observed: &Self) -> bool {
        self.model
            .as_ref()
            .is_none_or(|v| observed.model.as_ref() == Some(v))
            && self
                .effort
                .as_ref()
                .is_none_or(|v| observed.effort.as_ref() == Some(v))
    }
    fn learn(&mut self, observed: Self) {
        if self.model.is_none() {
            self.model = observed.model;
        }
        if self.effort.is_none() {
            self.effort = observed.effort;
        }
    }
    fn empty(&self) -> bool {
        self.model.is_none() && self.effort.is_none()
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Enrollment {
    version: u8,
    goal: String,
    conversation: String,
    policy: String,
    deadline: u64,
    remaining: u32,
    stopped: bool,
    #[serde(default)]
    paused: bool,
    loop_mode: bool,
    revision: u64,
    checkpoint: Option<String>,
    delivery: Delivery,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim_epoch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    compact_every: Option<u32>,
    #[serde(default)]
    since_compact: u32,
    #[serde(default, skip_serializing_if = "Selection::empty")]
    selection: Selection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project_scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slot: Option<Slot>,
    #[serde(default, skip_serializing_if = "organization::Assignment::empty")]
    organization: organization::Assignment,
    #[serde(default, skip_serializing_if = "outbox::Outbox::empty")]
    outbox: outbox::Outbox,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Prepared {},
    ImageExportPoll { conversation: String },
    ImageExportReply { conversation: String, id: String, data: Option<String> },
    Status {
        conversation: String,
    },
    Claim {
        conversation: String,
        user: String,
        assistant: String,
        #[serde(default)]
        fresh_chat_authorized: bool,
        #[serde(default)]
        selection: Selection,
        #[serde(default)]
        project_scope: Option<String>,
    },
    Check {
        conversation: String,
        id: String,
    },
    Ack {
        conversation: String,
        id: String,
        user: String,
    },
    Stop {
        conversation: String,
    },
    RotationRecover {
        conversation: String,
        goal: String,
        id: String,
        user: String,
        prompt_digest: String,
        #[serde(default)]
        project_scope: Option<String>,
    },
    Park {
        conversation: String,
        reason: ParkReason,
    },
    Recovery {
        conversation: String,
        #[serde(default)]
        project_scope: Option<String>,
    },
    RecoverAck {
        conversation: String,
        id: String,
        previous: String,
        assistant: String,
        user: String,
        #[serde(default)]
        project_scope: Option<String>,
    },
    Settled {
        conversation: String,
        user: String,
        assistant: String,
        #[serde(default)]
        project_scope: Option<String>,
    },
    Pause {
        conversation: String,
    },
    Resume {
        conversation: String,
    },
    CaptureTranscript {
        conversation: String,
        turn: transcript::Turn,
        #[serde(default)]
        project_scope: Option<String>,
    },
    PinSelection {
        conversation: String,
        expected_selection: Selection,
        selection: Selection,
        #[serde(default)]
        project_scope: Option<String>,
    },
    Compact {
        conversation: String,
        user: String,
        assistant: String,
        #[serde(default)]
        fresh_chat_authorized: bool,
        #[serde(default)]
        selection: Selection,
        #[serde(default)]
        project_scope: Option<String>,
    },
    Launch {
        conversation: String,
    },
    BootstrapCheck {
        conversation: String,
        id: String,
    },
    BootstrapAck {
        conversation: String,
        id: String,
        destination: String,
        user: String,
        #[serde(default)]
        project_scope: Option<String>,
    },
}

/// Canonical provider Project identity, independent of a display-name suffix.
fn project_scope(slug: &str) -> Option<&str> {
    let id = slug.get(..36)?;
    let tail = slug.get(36..)?;
    if !id.starts_with("g-p-")
        || !is_id(&id[4..])
        || !(tail.is_empty()
            || tail.starts_with('-')
                && tail.len() > 1
                && tail.len() <= 124
                && tail
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    {
        return None;
    }
    Some(id)
}

fn message_id(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                matches!(b, b'0'..=b'9' | b'a'..=b'f')
            }
        })
}
fn sha(value: &[u8]) -> String {
    format!("{:x}", Sha256::digest(value))
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
fn checkpoint(goal: &Goal) -> Option<String> {
    goal.checkpoints
        .last()
        .map(|item| sha(json!(item).to_string().as_bytes()))
}

impl Enrollment {
    fn active(&self, now: u64) -> bool {
        !self.stopped
            && !self.paused
            && self.deadline > now
            && (self.remaining > 0 || self.uncertain())
    }
    fn state(&self) -> &'static str {
        if self.stopped {
            "stopped"
        } else if self.uncertain() {
            "uncertain"
        } else if self.deadline <= crate::http::unix_seconds() || self.remaining == 0 {
            "exhausted"
        } else if self.paused {
            "paused"
        } else if matches!(self.delivery, Delivery::BootstrapReady) {
            "prepared"
        } else {
            "armed"
        }
    }
    fn uncertain(&self) -> bool {
        matches!(
            self.delivery,
            Delivery::Claimed { .. }
                | Delivery::Sending { .. }
                | Delivery::BootstrapClaimed { .. }
                | Delivery::BootstrapSending { .. }
        )
    }
    fn valid(&self) -> bool {
        self.version == 1
            && is_id(&self.goal)
            && message_id(&self.conversation)
            && digest(&self.policy)
            && self.deadline > 0
            && self.remaining <= MAX_TURNS
            && self.revision > 0
            && self.since_compact <= MAX_TURNS
            && self.selection.valid()
            && self.organization.valid()
            && self.outbox.valid(&self.delivery)
            && (self.organization.empty() || self.project_scope.is_some())
            && self
                .project_scope
                .as_deref()
                .is_none_or(|scope| project_scope(scope) == Some(scope))
            && self
                .compact_every
                .is_none_or(|n| (1..=MAX_TURNS).contains(&n))
            && self.checkpoint.as_deref().is_none_or(digest)
            && self.claim_epoch.as_deref().is_none_or(is_id)
            && match &self.delivery {
                Delivery::Ready | Delivery::BootstrapReady => true,
                Delivery::BootstrapClaimed { id } | Delivery::BootstrapSending { id } => is_id(id),
                Delivery::BootstrapDelivered { id, user } => is_id(id) && message_id(user),
                Delivery::Claimed {
                    id,
                    user,
                    assistant,
                }
                | Delivery::Sending {
                    id,
                    user,
                    assistant,
                }
                | Delivery::Delivered {
                    id,
                    user,
                    assistant,
                } => is_id(id) && message_id(user) && message_id(assistant) && user != assistant,
            }
    }
    fn status(&self, status: &str) -> Value {
        let mut result = json!({"ok":true,"status":status,"remaining":self.remaining,"deadline":self.deadline,"paused":self.paused});
        if self.held() {
            result["generation_held"] = json!(true);
        }
        if matches!(self.slot, Some(Slot::Waiting { .. })) {
            result["generation_waiting"] = json!(true);
        }
        if let Some(scope) = &self.project_scope {
            result["project_scope"] = json!(scope);
        }
        if !self.selection.empty() {
            result["selection"] = json!(self.selection);
        }
        result
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserRegistry {
    version: u8,
    #[serde(default = "default_active_limit")]
    active_limit: usize,
    #[serde(default)]
    generation_limit: usize,
    #[serde(default)]
    queue_sequence: u64,
    #[serde(default)]
    event_sequence: u64,
    #[serde(default)]
    timeline: Vec<Event>,
    #[serde(default, skip_serializing_if = "organization::Catalog::empty")]
    group_catalog: organization::Catalog,
    entries: BTreeMap<String, Enrollment>,
    history: Vec<Enrollment>,
}
fn default_active_limit() -> usize {
    MAX_CHATS
}
impl BrowserRegistry {
    fn active_count(&self) -> usize {
        let now = crate::http::unix_seconds();
        self.entries.values().filter(|e| e.active(now)).count()
    }
    fn capacity(&self) -> Value {
        json!({"active":self.active_count(),"active_limit":self.active_limit,"enrolled":self.entries.len(),"enrollment_limit":MAX_CHATS,"generation_limit":self.generation_limit,"generations_held":self.held_count(),"generations_waiting":self.waiting_count()})
    }
    fn valid(&self) -> bool {
        let mut goals = BTreeSet::new();
        self.version == 1
            && (1..=MAX_CHATS).contains(&self.active_limit)
            && self.slots_valid()
            && self.timeline_valid()
            && self.group_catalog.valid()
            && self.entries.len() <= MAX_CHATS
            && self.history.len() <= MAX_HISTORY
            && self
                .entries
                .iter()
                .all(|(id, e)| id == &e.conversation && e.valid() && goals.insert(e.goal.as_str()))
            && self.history.iter().all(|e| e.valid() && e.stopped)
    }
    fn read(store: &Store) -> Result<Self, String> {
        let registry = match store.read_optional()? {
            None => Self {
                version: 1,
                active_limit: default_active_limit(),
                generation_limit: 0,
                queue_sequence: 0,
                event_sequence: 0,
                timeline: Vec::new(),
                group_catalog: organization::Catalog::default(),
                entries: BTreeMap::new(),
                history: Vec::new(),
            },
            // The prior isolated preview used a single entry. Import that
            // record without resetting its deadline, receipt, or budget.
            Some(value) if value.get("entries").is_none() => {
                let e: Enrollment = decode(value)?;
                Self {
                    version: 1,
                    active_limit: default_active_limit(),
                    generation_limit: 0,
                    queue_sequence: 0,
                    event_sequence: 0,
                    timeline: Vec::new(),
                    group_catalog: organization::Catalog::default(),
                        entries: [(e.conversation.clone(), e)].into(),
                    history: Vec::new(),
                }
            }
            Some(value) => decode::<Self>(value)?,
        };
        if !registry.valid() {
            return Err("Invalid browser continuation registry".into());
        }
        Ok(registry)
    }
    fn write(&self, store: &Store) -> Result<(), String> {
        if !self.valid() {
            return Err("Invalid browser continuation transition".into());
        }
        store.write(&json!(self), false)
    }
    fn save(&mut self, store: &Store, e: &Enrollment) -> Result<(), String> {
        self.transition(e)?;
        self.entries.insert(e.conversation.clone(), e.clone());
        self.write(store)
    }
    fn archive(&mut self, e: Enrollment) -> Result<(), String> {
        // Do not silently discard historical unresolved attempts.
        if self.history.len() >= MAX_HISTORY {
            return Err("Browser history is full; retain and review the ledger".into());
        }
        if !e.stopped {
            return Err("Stop the old enrollment first".into());
        }
        self.event(&e, Kind::Archived)?;
        self.history.push(e);
        Ok(())
    }
}

type Policy = (
    crate::http::operator::PolicyFile,
    crate::http::admission::Configuration,
    String,
);
fn policy(config: &Path) -> Result<Policy, String> {
    let policy = crate::http::operator::PolicyFile::try_admit(config)
        .map_err(|_| "Browser policy unavailable")?;
    let settings = policy.snapshot()?;
    crate::http::operator::verify_approvals(&settings)?;
    let digest = sha(&policy.bytes()?);
    Ok((policy, settings, digest))
}
fn record(
    settings: &crate::http::admission::Configuration,
    goal: &str,
    phase: AuditPhase,
) -> Result<(), String> {
    let path = settings
        .audit_log
        .as_ref()
        .ok_or("Browser audit unavailable")?;
    AuditSink::open_with_limits(path, settings.audit_limits)
        .map_err(|_| "Browser audit unavailable")?
        .record_runtime_mode(
            "local_operator",
            &format!("goal_browser/{goal}"),
            "standard",
            phase,
            crate::http::unix_seconds(),
        )
        .map_err(|_| "Browser audit unavailable".into())
}
fn goal_allowed(
    goal: &Goal,
    store: &Store,
    settings: &crate::http::admission::Configuration,
) -> Result<bool, String> {
    if !matches!(goal.state, State::Pending | State::Running)
        || !goal.blockers.is_empty()
        || goal.execution.is_active()
        || goal.execution.is_managed()
        || store.goal_controller_live(&goal.id)?
        || goal.workers.active()
        || goal.execution.awaiting_answer()
        || goal.reported_ready() && !goal.verified()
    {
        return Ok(false);
    }
    // This grants no MCP authority; OAuth tool calls still authenticate
    // independently. A fresh checkpoint is required for every later send.
    if !goal.owner.starts_with("oauth-job-v1-")
        && !settings.clients.iter().any(|c| {
            c.id == goal.owner
                && c.root == goal.workspace
                && !c.is_disabled()
                && c.expires_at > crate::http::unix_seconds()
        })
    {
        return Ok(false);
    }
    if !goal.job_receipts.is_empty() {
        crate::jobs::goal_evidence::verify(
            settings
                .job_state_path()
                .ok_or("Goal evidence store unavailable")?,
            &goal.id,
            &goal.owner,
            &goal.job_receipts,
        )
        .map_err(|_| "Goal evidence authentication unavailable")?;
    }
    Ok(true)
}
fn prompt(goal: &str, id: &str, loop_mode: bool) -> String {
    let instruction = if loop_mode {
        "Continue the next substantial useful improvement within the original approved brief. Do not invent new scope."
    } else {
        "Continue toward the existing acceptance criteria, not a new goal."
    };
    format!(
        "Resume Veyl goal {goal}. {instruction} Call goal_get and goal_next via the already authorized MCP connection, inspect outstanding jobs and relevant project instructions and skills, then execute and verify the remaining work. Save progress and an atomic handoff before ending the turn. Respect pause, cancellation, human approval, independent review, provider limits and safety decisions. Stop if the goal is complete, blocked, or inaccessible; do not replay uncertain effects. Browser continuation receipt: {id}."
    )
}

fn prepared(config: &Path) -> Result<Value, String> {
    let (_guard, settings, digest) = policy(config)?;
    let store = super::runner::open_goal_store(config)?;
    if matches!(autonomy_admission(&store)?, AutonomyAdmission::Disabled) {
        return Ok(
            json!({"ok":true,"status":"prepared_goals","entries":[],"autonomy_disabled":true}),
        );
    }
    let browser = store.goal_browser_records()?;
    let sessions = BrowserRegistry::read(&browser)?;
    let goals = load(&store)?;
    let mut entries = Vec::new();
    for e in sessions.entries.values() {
        if e.stopped
            || e.paused
            || e.remaining == 0
            || e.deadline <= crate::http::unix_seconds()
            || e.policy != digest
            || !matches!(e.delivery, Delivery::BootstrapReady)
        {
            continue;
        }
        let Some(goal) = goals.goals.get(&e.goal) else {
            continue;
        };
        if !goal_allowed(goal, &store, &settings)? {
            continue;
        }
        // Native-host popup is an operator view, not a page-facing capability.
        // Do not include checkpoint text, policy digests or credentials.
        entries.push(json!({"goal_id": e.goal, "ticket":e.conversation,
            "remaining":e.remaining,"deadline":e.deadline}));
    }
    let worker_entries = crate::tools::provider_sessions::prepared_workers(
        config, settings.digest, crate::http::unix_seconds(),
    )?;
    let mut out = json!({"ok":true,"status":"prepared_goals","entries":entries});
    if !worker_entries.is_empty() {
        out["worker_entries"] = json!(worker_entries);
    }
    Ok(out)
}

fn dispatch(config: &Path, req: Request) -> Result<Value, String> {
    let conversation = match &req {
        Request::Prepared {} => return prepared(config),
        Request::ImageExportPoll { conversation } =>
            return image_export::native(config, conversation, None),
        Request::ImageExportReply { conversation, id, data } =>
            return image_export::native(config, conversation, Some((id, data.as_deref()))),
        Request::RotationRecover { conversation, .. } => conversation,
        Request::Status { conversation }
        | Request::Claim { conversation, .. }
        | Request::Check { conversation, .. }
        | Request::Ack { conversation, .. }
        | Request::Stop { conversation }
        | Request::Park { conversation, .. }
        | Request::Recovery { conversation, .. }
        | Request::RecoverAck { conversation, .. }
        | Request::Settled { conversation, .. }
        | Request::Pause { conversation }
        | Request::Resume { conversation }
        | Request::CaptureTranscript { conversation, .. }
        | Request::PinSelection { conversation, .. }
        | Request::Compact { conversation, .. }
        | Request::Launch { conversation }
        | Request::BootstrapCheck { conversation, .. }
        | Request::BootstrapAck { conversation, .. } => conversation,
    };
    if !message_id(conversation) {
        return Err("Invalid conversation ID".into());
    }
    // Stop and acknowledgements do not grant dispatch.
    let admission = if matches!(
        &req,
        Request::Stop { .. }
            | Request::Pause { .. }
            | Request::Settled { .. }
            | Request::RotationRecover { .. }
            | Request::Park { .. }
            | Request::Recovery { .. }
            | Request::RecoverAck { .. }
            | Request::Ack { .. }
            | Request::Status { .. }
            | Request::BootstrapAck { .. }
    ) {
        None
    } else {
        Some(policy(config)?)
    };
    let store = super::runner::open_goal_store(config)?;
    let browser = store.goal_browser_records()?;
    let mut sessions = BrowserRegistry::read(&browser)?;
    if let Request::RotationRecover {
        conversation,
        goal,
        id,
        user,
        prompt_digest,
        project_scope,
    } = &req
    {
        if !is_id(goal)
            || !is_id(id)
            || !message_id(user)
            || !digest(prompt_digest)
            || project_scope
                .as_deref()
                .is_some_and(|scope| self::project_scope(scope) != Some(scope))
        {
            return Err("Invalid rotation recovery proof".into());
        }
        let mut source = sessions
            .entries
            .values()
            .find(|e| {
                e.goal == *goal
                    && e.project_scope == *project_scope
                    && matches!(&e.delivery,Delivery::BootstrapSending{id:expected} if expected==id)
            })
            .cloned()
            .ok_or("No matching authorized rotation receipt")?;
        let expected = format!(
            "{:x}",
            Sha256::digest(prompt(&source.goal, id, source.loop_mode).as_bytes())
        );
        if expected != *prompt_digest {
            return Err("Rotation prompt proof does not match".into());
        }
        return bootstrap::ack(
            &browser,
            &mut sessions,
            &mut source,
            id,
            conversation,
            user,
            true,
        );
    }
    let Some(mut e) = sessions.entries.get(conversation).cloned() else {
        use crate::tools::provider_sessions::{self, agents::BrowserAction};
        let action = match &req {
            Request::Launch { .. } => Some(BrowserAction::Launch),
            Request::BootstrapCheck { id, .. } => Some(BrowserAction::Check(id)),
            Request::BootstrapAck { id, destination, user, project_scope: None, .. } => {
                Some(BrowserAction::Ack { id, destination, user })
            }
            _ => None,
        };
        if let Some(action) = action {
            if !matches!(action, BrowserAction::Ack { .. })
                && matches!(autonomy_admission(&store)?, AutonomyAdmission::Disabled)
            {
                return Err("Browser autonomy disabled".into());
            }
            if let Some(result) = provider_sessions::browser_worker_request(
                config, conversation, action, admission.as_ref().map(|(_, settings, _)| settings.digest),
                crate::http::unix_seconds(),
            )? {
                return Ok(result);
            }
        }
        if let Request::BootstrapAck {
            id,
            destination,
            user,
            project_scope,
            ..
        } = &req
            && let Some(receipt) = bootstrap::acknowledged(
                &sessions,
                conversation,
                id,
                destination,
                user,
                project_scope.as_deref(),
            )
        {
            return Ok(receipt);
        }
        if matches!(&req, Request::Status { .. })
            && sessions.history.iter().any(|old| {
                old.conversation == *conversation
                    && sessions
                        .entries
                        .values()
                        .any(|entry| entry.goal == old.goal)
            })
        {
            return Ok(json!({"ok":true,"status":"goal_moved"}));
        }
        if sessions.entries.is_empty() {
            return Ok(json!({"ok":true,"status":"not_armed"}));
        }
        return Err("Conversation is not enrolled".into());
    };
    let explicit_compact = matches!(&req, Request::Compact { .. });
    let claim_epoch = if matches!(
        &req,
        Request::Claim { .. }
            | Request::Compact { .. }
            | Request::Launch { .. }
            | Request::Check { .. }
            | Request::BootstrapCheck { .. }
    ) {
        match autonomy_admission(&store)? {
            AutonomyAdmission::Disabled => return Ok(e.status("autonomy_disabled")),
            AutonomyAdmission::Enabled(epoch) => {
                if matches!(&req, Request::Check { .. } | Request::BootstrapCheck { .. })
                    && e.uncertain()
                    && e.claim_epoch != epoch
                {
                    return Ok(e.status("autonomy_epoch_changed"));
                }
                epoch
            }
        }
    } else {
        None
    };
    match req {
        Request::ImageExportPoll { .. } | Request::ImageExportReply { .. } =>
            Err("Image request unavailable".into()),
        Request::Prepared {} | Request::RotationRecover { .. } => {
            unreachable!("handled before conversation lookup")
        }
        Request::Park { reason, .. } => {
            sessions.park(&e, reason, &browser)?;
            Ok(e.status("park_recorded"))
        }
        Request::Status { .. } => Ok(e.status(e.state())),
        Request::Recovery { project_scope, .. } => {
            if e.project_scope != project_scope {
                return Err("Recovery project scope changed".into());
            }
            // A fixed prompt can be reconstructed only for an authorized
            // ordinary send. This response is never a dispatch capability.
            if let Delivery::Sending {
                id,
                user,
                assistant,
            } = &e.delivery
            {
                let mut result = e.status("receipt_recovery");
                result["id"] = json!(id);
                result["previous"] = json!(user);
                result["assistant"] = json!(assistant);
                result["prompt"] = json!(e.outbox.prompt(&e.goal, id, e.loop_mode));
                Ok(result)
            } else {
                Ok(e.status("no_recoverable_receipt"))
            }
        }
        Request::RecoverAck {
            id,
            previous,
            assistant,
            user,
            project_scope,
            ..
        } => {
            if e.project_scope != project_scope
                || !is_id(&id)
                || !message_id(&user)
                || user == previous
                || user == assistant
            {
                return Err("Invalid recovery receipt".into());
            }
            if !matches!(&e.delivery,Delivery::Sending{id:expected,user:old,assistant:old_assistant}
                if expected==&id&&old==&previous&&old_assistant==&assistant)
            {
                return Err("Recovery receipt does not match authorized send".into());
            }
            e.delivery = Delivery::Delivered {
                id,
                user,
                assistant,
            };
            e.paused = true;
            sessions.event(&e, Kind::ReceiptRecovered)?;
            // Publish the recovered receipt and pause in one snapshot,
            // without creating another dispatch or changing the budget.
            sessions.entries.insert(e.conversation.clone(), e.clone());
            sessions.write(&browser)?;
            Ok(e.status("receipt_recovered"))
        }
        Request::Settled {
            user,
            assistant,
            project_scope,
            ..
        } => {
            if !message_id(&user)
                || !message_id(&assistant)
                || user == assistant
                || e.project_scope != project_scope
                || !e.settle_matches(&user, &assistant)
            {
                return Err("Settlement does not match the delivered turn".into());
            }
            if e.held() {
                e.slot = None;
                sessions.save(&browser, &e)?;
            }
            Ok(e.status("settled"))
        }

        Request::Pause { .. } => {
            if e.stopped {
                return Ok(e.status("stopped"));
            }
            e.paused = true;
            e.clear_wait();
            sessions.save(&browser, &e)?;
            Ok(e.status(e.state()))
        }
        Request::Resume { .. } => {
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            resume(&store, &browser, &mut sessions, &mut e, &settings, &policy)
        }
        Request::CaptureTranscript { turn, project_scope, .. } => {
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            if e.project_scope != project_scope || e.policy != policy
                || e.state() != "paused" || e.slot.is_some() || e.uncertain()
                || e.deadline <= crate::http::unix_seconds()
            {
                return Err("Transcript capture requires a current, paused enrollment".into());
            }
            let registry = load(&store)?;
            let goal = registry.goals.get(&e.goal).ok_or("Enrolled goal unavailable")?;
            let _owner = super::review::owner_guard(config, &settings, goal)?;
            if !goal_allowed(goal, &store, &settings)? {
                return Err("Enrolled goal is no longer actionable".into());
            }
            transcript::capture(&store, &e, &settings, turn)
        }
        Request::PinSelection {
            expected_selection,
            selection,
            project_scope,
            ..
        } => {
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            if e.project_scope != project_scope {
                return Err("Selection project scope changed".into());
            }
            if e.state() != "paused" || e.slot.is_some() {
                return Ok(e.status("selection_requires_paused"));
            }
            if e.policy != policy {
                return Ok(e.status("policy_changed"));
            }
            if !expected_selection.valid()
                || !selection.valid()
                || selection.empty()
                || e.selection.model.is_some() && selection.model.is_none()
                || e.selection.effort.is_some() && selection.effort.is_none()
            {
                return Err("Visible provider selection is incomplete or invalid".into());
            }
            let registry = load(&store)?;
            let goal = registry
                .goals
                .get(&e.goal)
                .ok_or("Enrolled goal unavailable")?;
            let _owner = super::review::owner_guard(config, &settings, goal)?;
            if !goal_allowed(goal, &store, &settings)? {
                return Ok(e.status("goal_not_actionable"));
            }
            if e.selection == selection {
                return Ok(e.status("selection_pinned"));
            }
            if e.selection != expected_selection {
                return Ok(e.status("selection_conflict"));
            }
            record(&settings, &e.goal, AuditPhase::Intent)?;
            e.selection = selection;
            sessions.save(&browser, &e)?;
            record(&settings, &e.goal, AuditPhase::Success)?;
            Ok(e.status("selection_pinned"))
        }
        Request::Stop { .. } => {
            e.stopped = true;
            e.clear_wait();
            sessions.save(&browser, &e)?;
            Ok(e.status("stopped"))
        }
        Request::Ack { id, user, .. } => {
            if !is_id(&id) || !message_id(&user) {
                return Err("Invalid delivery receipt".into());
            }
            match &e.delivery {
                Delivery::Sending {
                    id: expected,
                    user: previous,
                    assistant,
                } if expected == &id && previous != &user && assistant != &user => {
                    e.delivery = Delivery::Delivered {
                        id,
                        user,
                        assistant: assistant.clone(),
                    };
                    sessions.save(&browser, &e)?;
                    Ok(e.status("acknowledged"))
                }
                Delivery::Delivered {
                    id: expected,
                    user: delivered,
                    ..
                } if expected == &id && delivered == &user => Ok(e.status("acknowledged")),
                _ => Err("Delivery receipt does not match the recorded intent".into()),
            }
        }
        Request::Launch { .. } => {
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            if !matches!(e.delivery, Delivery::BootstrapReady) {
                return Ok(e.status("not_prepared"));
            }
            bootstrap::claim(
                &store,
                &browser,
                &mut sessions,
                &mut e,
                &settings,
                &policy,
                claim_epoch,
            )
        }
        Request::BootstrapCheck { id, .. } => {
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            bootstrap::authorize(
                &store,
                &browser,
                &mut sessions,
                &mut e,
                &settings,
                &policy,
                &id,
            )
        }
        Request::BootstrapAck {
            id,
            destination,
            user,
            project_scope,
            ..
        } => {
            if e.project_scope != project_scope {
                return Err("Bootstrap destination project does not match enrollment".into());
            }
            bootstrap::ack(
                &browser,
                &mut sessions,
                &mut e,
                &id,
                &destination,
                &user,
                false,
            )
        }
        Request::Claim {
            user,
            assistant,
            fresh_chat_authorized,
            selection,
            project_scope: observed_project,
            ..
        }
        | Request::Compact {
            user,
            assistant,
            fresh_chat_authorized,
            selection,
            project_scope: observed_project,
            ..
        } => {
            if !message_id(&user) || !message_id(&assistant) || user == assistant {
                return Err("Invalid observed turn identity".into());
            }
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            if e.stopped {
                return Ok(e.status("stopped"));
            }
            if e.uncertain() {
                return Ok(e.status("uncertain"));
            }
            if e.paused {
                return Ok(e.status("paused"));
            }
            if e.deadline <= crate::http::unix_seconds() || e.remaining == 0 {
                return Ok(e.status("exhausted"));
            }
            if e.policy != policy {
                return Ok(e.status("policy_changed"));
            }
            if matches!(e.delivery, Delivery::BootstrapReady) {
                return Ok(e.status("prepared"));
            }
            let registry = load(&store)?;
            let goal = registry
                .goals
                .get(&e.goal)
                .ok_or("Enrolled goal unavailable")?;
            if !goal_allowed(goal, &store, &settings)? {
                return Ok(e.status("goal_not_actionable"));
            }
            let current = checkpoint(goal);
            if let Delivery::Delivered {
                user: last,
                assistant: old,
                ..
            } = &e.delivery
            {
                if &user != last {
                    e.stopped = true;
                    sessions.save(&browser, &e)?;
                    return Ok(e.status("user_moved"));
                }
                if &assistant == old
                    || goal.revision <= e.revision
                    || current.is_none()
                    || current == e.checkpoint
                {
                    return Ok(e.status("waiting_checkpoint"));
                }
            }
            if let Delivery::BootstrapDelivered { user: last, .. } = &e.delivery {
                if &user != last {
                    e.stopped = true;
                    sessions.save(&browser, &e)?;
                    return Ok(e.status("user_moved"));
                }
                if goal.revision <= e.revision || current.is_none() || current == e.checkpoint {
                    return Ok(e.status("waiting_checkpoint"));
                }
            }
            if observed_project
                .as_deref()
                .is_some_and(|scope| project_scope(scope) != Some(scope))
            {
                return Err("Invalid observed project scope".into());
            }
            if e.project_scope.is_some() && e.project_scope != observed_project {
                return Ok(e.status("project_scope_changed"));
            }
            if !selection.valid() {
                return Err("Invalid visible provider selection".into());
            }
            if !e.selection.accepts(&selection) {
                return Ok(e.status("provider_selection_changed"));
            }
            // Persist learned values only with a successful reservation; a
            // refused preflight must leave the stored enrollment untouched.
            e.selection.learn(selection);
            let automatic_compact = e.compact_every.is_some_and(|n| e.since_compact >= n);
            if e.outbox.stale(goal.revision) {
                return Ok(e.status("outbox_stale"));
            }
            if explicit_compact && e.outbox.queued() {
                return Ok(e.status("outbox_requires_current_chat"));
            }
            if (explicit_compact || automatic_compact) && !e.outbox.queued() {
                if observed_project.is_some() && e.project_scope != observed_project {
                    return Ok(e.status("project_rotation_not_authorized"));
                }
                if current.is_none() {
                    return Ok(e.status("waiting_checkpoint"));
                }
                // The extension preflights its optional origin grant and source
                // tab before claiming. A denied preflight is read-only: no
                // reservation, no receipt, no uncertain delivery to reconcile.
                // The extension still rechecks before any browser side effect.
                if !fresh_chat_authorized {
                    return Ok(e.status("fresh_chat_permission_required"));
                }
                return bootstrap::claim(
                    &store,
                    &browser,
                    &mut sessions,
                    &mut e,
                    &settings,
                    &policy,
                    claim_epoch,
                );
            }
            if let Some(wait) = sessions.reserve_slot(&browser, &mut e)? {
                return Ok(wait);
            }
            let mut nonce = [0u8; 16];
            getrandom::fill(&mut nonce).map_err(|_| "Delivery ID unavailable")?;
            let id = format!("{:032x}", u128::from_le_bytes(nonce));
            e.remaining -= 1;
            e.since_compact = e.since_compact.saturating_add(1).min(MAX_TURNS);
            e.revision = goal.revision;
            e.checkpoint = current;
            e.claim_epoch = claim_epoch;
            e.outbox.reserve(&id, goal.revision)?;
            e.delivery = Delivery::Claimed {
                id: id.clone(),
                user,
                assistant,
            };
            record(&settings, &e.goal, AuditPhase::Intent)?;
            sessions.save(&browser, &e)?;
            record(&settings, &e.goal, AuditPhase::Success)?;
            let mut result = e.status("dispatch");
            result["id"] = json!(id);
            result["prompt"] = json!(e.outbox.prompt(&e.goal, &id, e.loop_mode));
            Ok(result)
        }
        Request::Check { id, .. } => {
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            let registry = load(&store)?;
            let goal = registry
                .goals
                .get(&e.goal)
                .ok_or("Enrolled goal unavailable")?;
            let allowed = !e.stopped
                && !e.paused
                && e.policy == policy
                && e.deadline > crate::http::unix_seconds()
                && goal.revision == e.revision
                && goal_allowed(goal, &store, &settings)?;
            if let Delivery::Claimed {
                id: expected,
                user,
                assistant,
            } = &e.delivery
                && allowed
                && expected == &id
            {
                e.delivery = Delivery::Sending {
                    id,
                    user: user.clone(),
                    assistant: assistant.clone(),
                };
                record(&settings, &e.goal, AuditPhase::Intent)?;
                sessions.save(&browser, &e)?;
                record(&settings, &e.goal, AuditPhase::Success)?;
                return Ok(e.status("authorized"));
            }
            Ok(e.status("denied"))
        }
    }
}

fn resume(
    store: &Store,
    browser: &Store,
    sessions: &mut BrowserRegistry,
    e: &mut Enrollment,
    settings: &crate::http::admission::Configuration,
    policy: &str,
) -> Result<Value, String> {
    if matches!(autonomy_admission(store)?, AutonomyAdmission::Disabled) {
        return Ok(e.status("autonomy_disabled"));
    }
    if !e.paused
        || e.stopped
        || e.uncertain()
        || e.remaining == 0
        || e.deadline <= crate::http::unix_seconds()
    {
        return Ok(e.status(e.state()));
    }
    if e.policy != policy {
        return Ok(e.status("policy_changed"));
    }
    let registry = load(store)?;
    let goal = registry
        .goals
        .get(&e.goal)
        .ok_or("Enrolled goal unavailable")?;
    if !goal_allowed(goal, store, settings)? {
        return Ok(e.status("goal_not_actionable"));
    }
    if sessions.active_count() >= sessions.active_limit {
        return Ok(e.status("active_limit_reached"));
    }
    e.paused = false;
    record(settings, &e.goal, AuditPhase::Intent)?;
    sessions.save(browser, e)?;
    record(settings, &e.goal, AuditPhase::Success)?;
    Ok(e.status(e.state()))
}

fn native(config: &Path) -> Result<(), String> {
    let mut input = std::io::stdin().lock();
    let mut header = [0; 4];
    input
        .read_exact(&mut header)
        .map_err(|_| "Invalid native message header")?;
    let size = u32::from_le_bytes(header) as usize;
    if size == 0 || size > image_export::MAX_FRAME {
        return Err("Native message exceeds limit".into());
    }
    let mut data = vec![0; size];
    input
        .read_exact(&mut data)
        .map_err(|_| "Incomplete native message")?;
    let result = crate::http::operator::parse_unique_json(&data)
        .and_then(decode::<Request>)
        .and_then(|request| {
            if size > MAX_FRAME && !matches!(request, Request::ImageExportReply { .. }) {
                return Err("Native message exceeds limit".into());
            }
            dispatch(config, request)
        })
        .unwrap_or_else(|_| json!({"ok":false,"status":"denied","error":"Browser request refused; inspect the local operator status."}));
    let output = serde_json::to_vec(&result).map_err(|_| "Cannot encode native response")?;
    let length = u32::try_from(output.len()).map_err(|_| "Native response too large")?;
    if output.len() > MAX_REPLY_FRAME {
        return Err("Native response too large".into());
    }
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(&length.to_le_bytes())
        .and_then(|_| stdout.write_all(&output))
        .and_then(|_| stdout.flush())
        .map_err(|_| "Native response unavailable".into())
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    let action = args.first().and_then(|a| a.to_str()).unwrap_or("--help");
    if action == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let mut config = None;
    let mut turns = None;
    let mut seconds = None;
    let mut confirm = false;
    let mut uncertain = false;
    let mut loop_mode = false;
    let mut compact_every = None;
    let mut positional = Vec::new();
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.to_str().ok_or(USAGE)? {
            "--config" if config.is_none() => {
                config = Some(PathBuf::from(rest.next().ok_or(USAGE)?))
            }
            "--turns" if matches!(action, "arm" | "prepare") && turns.is_none() => {
                turns = Some(
                    rest.next()
                        .and_then(|a| a.to_str())
                        .ok_or(USAGE)?
                        .parse::<u32>()
                        .map_err(|_| USAGE)?,
                )
            }
            "--seconds" if matches!(action, "arm" | "prepare") && seconds.is_none() => {
                seconds = Some(
                    rest.next()
                        .and_then(|a| a.to_str())
                        .ok_or(USAGE)?
                        .parse::<u64>()
                        .map_err(|_| USAGE)?,
                )
            }
            "--confirm" if matches!(action, "arm" | "prepare" | "rebind") && !confirm => {
                confirm = true
            }
            "--ack-uncertain" if action == "arm" && !uncertain => uncertain = true,
            "--loop" if matches!(action, "arm" | "prepare") && !loop_mode => loop_mode = true,
            "--compact-every" if matches!(action, "arm" | "prepare") && compact_every.is_none() => {
                compact_every = Some(
                    rest.next()
                        .and_then(|a| a.to_str())
                        .ok_or(USAGE)?
                        .parse::<u32>()
                        .map_err(|_| USAGE)?,
                );
                if !compact_every.is_some_and(|n| (1..=MAX_TURNS).contains(&n)) {
                    return Err(USAGE.into());
                }
            }
            arg if matches!(
                action,
                "arm" | "prepare" | "rebind" | "status" | "stop" | "bundle"
            ) && !arg.starts_with('-') =>
            {
                positional.push(arg)
            }
            _ => return Err(USAGE.into()),
        }
    }
    let config = resolve_config(config)?;
    if action == "native" {
        return native(&config);
    }
    if action == "bundle" {
        let [out, extension] = positional.as_slice() else {
            return Err(USAGE.into());
        };
        println!("{}", bundle::make(&config, Path::new(out), extension)?);
        return Ok(());
    }
    let result = control(
        &config,
        action,
        &positional,
        ControlOptions {
            turns,
            seconds,
            confirm,
            uncertain,
            loop_mode,
            compact_every,
            project_scope: None,
        },
    )?;
    println!("{result}");
    Ok(())
}

#[derive(Default)]
struct ControlOptions {
    turns: Option<u32>,
    seconds: Option<u64>,
    confirm: bool,
    uncertain: bool,
    loop_mode: bool,
    compact_every: Option<u32>,
    project_scope: Option<String>,
}

fn control(
    config: &Path,
    action: &str,
    positional: &[&str],
    options: ControlOptions,
) -> Result<Value, String> {
    let ControlOptions {
        turns,
        seconds,
        confirm,
        uncertain,
        loop_mode,
        compact_every,
        project_scope,
    } = options;
    if compact_every.is_some_and(|n| !(1..=MAX_TURNS).contains(&n)) {
        return Err(USAGE.into());
    }
    let admission = if matches!(action, "arm" | "prepare" | "rebind") {
        Some(policy(config)?)
    } else {
        None
    };
    let store = super::runner::open_goal_store(config)?;
    let browser = store.goal_browser_records()?;
    let mut sessions = BrowserRegistry::read(&browser)?;
    let result = match action {
        "status" => match positional {
            [] if sessions.entries.is_empty() => json!({"status":"not_armed"}),
            [] if sessions.entries.len() == 1 && sessions.history.is_empty() => {
                json!(sessions.entries.values().next())
            }
            [] => json!(sessions),
            [id] if message_id(id) => json!(
                sessions
                    .entries
                    .get(*id)
                    .ok_or("Conversation is not enrolled")?
            ),
            _ => return Err(USAGE.into()),
        },
        "stop" => {
            let ids = match positional {
                [] => sessions.entries.keys().cloned().collect::<Vec<_>>(),
                [id] if message_id(id) => vec![id.to_string()],
                _ => return Err(USAGE.into()),
            };
            for id in ids {
                let mut e = sessions
                    .entries
                    .get(&id)
                    .cloned()
                    .ok_or("Conversation is not enrolled")?;
                e.stopped = true;
                e.clear_wait();
                sessions.transition(&e)?;
                sessions.entries.insert(id, e);
            }
            sessions.write(&browser)?;
            json!({"status":"stopped"})
        }
        "arm" | "prepare" => {
            let preparing = action == "prepare";
            let ticket;
            let (id, conversation) = match positional {
                [id] if preparing => {
                    ticket = bootstrap::ticket()?;
                    (*id, ticket.as_str())
                }
                [id, conversation] if !preparing => (*id, *conversation),
                _ => return Err(USAGE.into()),
            };
            let turns = turns.filter(|v| (1..=MAX_TURNS).contains(v)).ok_or(USAGE)?;
            let seconds = seconds
                .filter(|v| (60..=MAX_SECONDS).contains(v))
                .ok_or(USAGE)?;
            if !confirm || !is_id(id) || !message_id(conversation) {
                return Err(USAGE.into());
            }
            let conflicts: Vec<_> = sessions
                .entries
                .iter()
                .filter(|(key, e)| key.as_str() == conversation || e.goal == id)
                .map(|(key, _)| key.clone())
                .collect();
            for key in conflicts {
                let old = sessions
                    .entries
                    .remove(&key)
                    .ok_or("Enrollment unavailable")?;
                if old.held() {
                    return Err("Reconcile the previous generation slot before rearming".into());
                }
                if !old.stopped {
                    return Err("Stop the previous browser enrollment first".into());
                }
                if old.uncertain() && !uncertain {
                    return Err("Inspect the uncertain browser send before explicit --ack-uncertain rearming".into());
                }
                let mut old = old;
                old.clear_wait();
                sessions.archive(old)?;
            }
            if sessions.active_count() >= sessions.active_limit {
                return Err(
                    "Active browser chat limit reached; pause or stop another enrollment".into(),
                );
            }
            if sessions.entries.len() >= MAX_CHATS {
                return Err("Browser conversation capacity exhausted".into());
            }
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            let registry = load(&store)?;
            let goal = registry.goals.get(id).ok_or("Enrolled goal unavailable")?;
            if !goal_allowed(goal, &store, &settings)? {
                return Err("Goal is not available for client continuation".into());
            }
            let organization = if project_scope.is_some() {
                organization::Assignment::rearmed(
                    sessions
                        .history
                        .iter()
                        .filter(|e| e.goal == id && e.conversation == conversation)
                        .map(|e| &e.organization),
                )?
            } else {
                organization::Assignment::default()
            };
            let e = Enrollment {
                version: 1,
                goal: id.to_string(),
                conversation: conversation.to_string(),
                policy,
                deadline: crate::http::unix_seconds()
                    .checked_add(seconds)
                    .ok_or("Invalid deadline")?,
                remaining: turns,
                stopped: false,
                paused: false,
                loop_mode,
                revision: goal.revision,
                checkpoint: checkpoint(goal),
                delivery: if preparing {
                    Delivery::BootstrapReady
                } else {
                    Delivery::Ready
                },
                claim_epoch: None,
                compact_every,
                since_compact: 0,
                selection: Selection::default(),
                project_scope,
                slot: None,
                organization,
                outbox: outbox::Outbox::rearmed(sessions.history.iter()
                    .filter(|row|row.goal==id).map(|row|&row.outbox))?,
            };
            record(&settings, &e.goal, AuditPhase::Intent)?;
            sessions.save(&browser, &e)?;
            record(&settings, &e.goal, AuditPhase::Success)?;
            if preparing {
                let mut result = e.status("prepared");
                result["ticket"] = json!(e.conversation);
                result
            } else {
                e.status("armed")
            }
        }
        "rebind" => {
            let [old, new] = positional else {
                return Err(USAGE.into());
            };
            if !confirm
                || old == new
                || !message_id(old)
                || !message_id(new)
                || sessions.entries.contains_key(*new)
            {
                return Err("Explicit new, unenrolled conversation required".into());
            }
            let previous = sessions
                .entries
                .remove(*old)
                .ok_or("Conversation is not enrolled")?;
            if previous.project_scope.is_some() {
                return Err("Project-scoped enrollment cannot be rebound by bare UUID; stop and explicitly re-enroll".into());
            }
            if previous.held() {
                return Err("Reconcile the previous generation slot before rebinding".into());
            }
            if !previous.stopped
                || previous.uncertain()
                || matches!(previous.delivery, Delivery::BootstrapReady)
                || previous.remaining == 0
                || previous.deadline <= crate::http::unix_seconds()
            {
                return Err("Stop and reconcile the old conversation with remaining budget before rebinding".into());
            }
            let Some((_guard, settings, policy)) = admission else {
                return Err("Browser admission unavailable".into());
            };
            let registry = load(&store)?;
            let goal = registry
                .goals
                .get(&previous.goal)
                .ok_or("Enrolled goal unavailable")?;
            if policy != previous.policy
                || !goal_allowed(goal, &store, &settings)?
                || checkpoint(goal).is_none()
            {
                return Err(
                    "Current policy, actionable goal and durable checkpoint required".into(),
                );
            }
            let mut previous = previous;
            previous.clear_wait();
            let mut next = previous.clone();
            next.conversation = new.to_string();
            if sessions.active_count() >= sessions.active_limit {
                return Err("Active browser chat limit reached".into());
            }
            next.stopped = false;
            next.paused = false;
            next.revision = goal.revision;
            next.checkpoint = checkpoint(goal);
            next.outbox.reset()?;
            next.delivery = Delivery::Ready;
            next.since_compact = 0;
            sessions.archive(previous)?;
            record(&settings, &next.goal, AuditPhase::Intent)?;
            sessions.save(&browser, &next)?;
            record(&settings, &next.goal, AuditPhase::Success)?;
            next.status("armed")
        }
        _ => return Err(USAGE.into()),
    };
    Ok(result)
}

/// Dashboard surface excludes execution paths, shell arguments, uncertain
/// overrides and native sends. Related folder choices use approved roots.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum DashboardAction {
    Organize(organization::Request),
    Outbox(outbox::Request),
    OrganizationOverview {},
    GroupCatalog(organization::CatalogRequest),
    RelatedFolders { project_scope: String },
    UpdateRelatedFolders(related_folders::Update),
    Status {
        goal_id: String,
    },
    Events {
        goal_id: String,
        after: String,
        limit: usize,
    },
    Arm {
        goal_id: String,
        conversation: String,
        turns: u32,
        seconds: u64,
        compact_every: Option<u32>,
        confirm: bool,
    },
    Prepare {
        goal_id: String,
        turns: u32,
        seconds: u64,
        compact_every: Option<u32>,
        confirm: bool,
    },
    Stop {
        goal_id: String,
        confirm: bool,
    },
    Pause {
        goal_id: String,
        confirm: bool,
    },
    Resume {
        goal_id: String,
        confirm: bool,
    },
    Capacity {},
    SetGenerationLimit {
        generation_limit: usize,
        confirm: bool,
    },
    ReleaseGeneration {
        goal_id: String,
        confirm: bool,
    },
    SetCapacity {
        active_limit: usize,
        confirm: bool,
    },
}

// The dashboard may enroll a project conversation from its exact HTTPS URL.
// No arbitrary URL, query, fragment, redirect or cross-project navigation.
fn dashboard_conversation(raw: &str) -> Result<(&str, Option<&str>), String> {
    if message_id(raw) {
        return Ok((raw, None));
    }
    let path = raw
        .strip_prefix("https://chatgpt.com/")
        .ok_or("Invalid ChatGPT conversation URL")?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let parts: Vec<_> = path.split('/').collect();
    match parts.as_slice() {
        ["c", id] if message_id(id) => Ok((id, None)),
        ["g", project, "c", id]
            if message_id(id)
                && project.strip_prefix("g-").is_some_and(|slug| {
                    !slug.is_empty()
                        && slug.len() <= 160
                        && slug
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                }) =>
        {
            Ok((id, Some(project)))
        }
        _ => Err("Invalid ChatGPT conversation URL".into()),
    }
}

pub(super) fn session_timeline(
    store: &Store,
    goal: &str,
    timeline: &mut super::sessions::Timeline,
) -> Result<(), String> {
    let records = store.goal_browser_records()?;
    BrowserRegistry::read(&records)?.append_session_timeline(goal, timeline);
    Ok(())
}

// Called while the caller owns the goal registry lock.
pub(super) fn session_summary(store: &Store, goal: &str, limit: usize) -> Result<Value,String> {
    let browser=store.goal_browser_records()?;
    let sessions=BrowserRegistry::read(&browser)?;
    let project=|row:&Enrollment|json!({"revision":row.revision.to_string(),
        "status":row.state(),"remaining":row.remaining,"project_scope":row.project_scope,
        "generation_held":row.held()});
    let current=sessions.entries.values().find(|row|row.goal==goal).map(project);
    let archived=sessions.history.iter().rev().filter(|row|row.goal==goal);
    let total=archived.clone().count();
    let history:Vec<_>=archived.take(limit).map(project).collect();
    // Cursor replay is the authoritative source for ordered transitions.
    let events=sessions.event_page(goal,0,limit)?;
    Ok(json!({"current":current,"archived_retained":total,
        "archived_recent":history,"events":events}))
}

pub(crate) fn dashboard(config: &Path, value: Value) -> Result<Value, String> {
    let action = decode::<DashboardAction>(value)?;
    let resuming = matches!(&action, DashboardAction::Resume { .. });
    let limit = match &action {
        DashboardAction::SetCapacity {
            active_limit,
            confirm,
        } => Some((*active_limit, *confirm)),
        _ => None,
    };
    match action {
        DashboardAction::Outbox(request) => outbox::change(config,request),
        DashboardAction::Organize(request) => organization::apply(config, request),
        DashboardAction::OrganizationOverview {} => organization::overview(config),
        DashboardAction::GroupCatalog(request) => organization::apply_catalog(config, request),
        DashboardAction::RelatedFolders { project_scope } => related_folders::read(config, &project_scope),
        DashboardAction::UpdateRelatedFolders(request) => related_folders::update(config, request),
        DashboardAction::Events { goal_id, after, limit } => {
            if !is_id(&goal_id) || after.len() > 20
                || after.is_empty() || !after.bytes().all(|b| b.is_ascii_digit())
                || (after.len() > 1 && after.starts_with('0'))
            {
                return Err("Invalid event cursor or goal identity".into());
            }
            let after = after.parse::<u64>().map_err(|_| "Invalid event cursor")?;
            let store = super::runner::open_goal_store(config)?;
            let goals = load(&store)?;
            if !goals.goals.contains_key(&goal_id) {
                return Err("Goal unavailable".into());
            }
            let browser = store.goal_browser_records()?;
            BrowserRegistry::read(&browser)?.event_page(&goal_id, after, limit)
        }
        DashboardAction::Status { goal_id } => {
            if !is_id(&goal_id) {
                return Err("Invalid goal ID".into());
            }
            let store = super::runner::open_goal_store(config)?;
            let goals = load(&store)?;
            if !goals.goals.contains_key(&goal_id) {
                return Err("Goal unavailable".into());
            }
            let browser = store.goal_browser_records()?;
            let sessions = BrowserRegistry::read(&browser)?;
            let Some(e) = sessions.entries.values().find(|e| e.goal == goal_id) else {
                return Ok(json!({"status":"not_armed"}));
            };
            let status = e.state();
            // Only the paired local operator can see the current conversation
            // or prepared ticket. Never expose policy hashes or delivery IDs.
            let mut result = e.status(status);
            result["conversation"] = json!(e.conversation);
            result["recovery"] = sessions.recovery_view(e);
            if e.project_scope.is_some() {
                result["organization"] = e.organization.view();
            }
            if status == "prepared" {
                result["ticket"] = json!(e.conversation);
            }
            let goal=goals.goals.get(&goal_id).ok_or("Goal unavailable")?;
            result["outbox"]=e.outbox.view(e,goal.revision);
            Ok(result)
        }
        DashboardAction::Arm {
            goal_id,
            conversation,
            turns,
            seconds,
            compact_every,
            confirm,
        } => {
            let (conversation, project) = dashboard_conversation(&conversation)?;
            let scope = project.and_then(project_scope).map(str::to_owned);
            if project.is_some() && scope.is_none() && compact_every.is_some() {
                return Err("Project rotation requires a canonical project ID; disable rotation for unrecognized routes".into());
            }
            control(
                config,
                "arm",
                &[&goal_id, conversation],
                ControlOptions {
                    turns: Some(turns),
                    seconds: Some(seconds),
                    compact_every,
                    confirm,
                    project_scope: scope,
                    ..Default::default()
                },
            )
        }
        DashboardAction::Prepare {
            goal_id,
            turns,
            seconds,
            compact_every,
            confirm,
        } => control(
            config,
            "prepare",
            &[&goal_id],
            ControlOptions {
                turns: Some(turns),
                seconds: Some(seconds),
                compact_every,
                confirm,
                ..Default::default()
            },
        ),
        DashboardAction::SetGenerationLimit {
            generation_limit,
            confirm,
        } => {
            let store = super::runner::open_goal_store(config)?;
            let browser = store.goal_browser_records()?;
            let mut sessions = BrowserRegistry::read(&browser)?;
            if !confirm || generation_limit > MAX_CHATS || generation_limit < sessions.held_count()
            {
                return Err("Confirm generation limit 0..8, not below held slots".into());
            }
            // Enabling an opt-in queue does not pretend to count older
            // provider generations. Require no untracked delivered/uncertain
            // enrollments that might still be active.
            if generation_limit > 0
                && sessions.generation_limit == 0
                && sessions
                    .entries
                    .values()
                    .any(|e| !matches!(e.delivery, Delivery::Ready | Delivery::BootstrapReady))
            {
                return Err("Enable generation tracking before the first automatic send; existing receipts require review".into());
            }
            sessions.generation_limit = generation_limit;
            if generation_limit == 0 {
                for e in sessions.entries.values_mut() {
                    e.clear_wait();
                }
            }
            sessions.write(&browser)?;
            Ok(sessions.capacity())
        }
        DashboardAction::ReleaseGeneration { goal_id, confirm } => {
            if !confirm || !is_id(&goal_id) {
                return Err("Explicit generation reconciliation confirmation required".into());
            }
            let store = super::runner::open_goal_store(config)?;
            let browser = store.goal_browser_records()?;
            let mut sessions = BrowserRegistry::read(&browser)?;
            let mut e = sessions
                .entries
                .values()
                .find(|e| e.goal == goal_id)
                .cloned()
                .ok_or("Goal is not enrolled")?;
            if !e.held() || (!e.stopped && !e.paused && e.deadline > crate::http::unix_seconds()) {
                return Err(
                    "Pause or stop first, inspect the provider, and confirm no generation remains"
                        .into(),
                );
            }
            e.slot = None;
            sessions.event(&e, Kind::Reconciled)?;
            sessions.entries.insert(e.conversation.clone(), e.clone());
            sessions.write(&browser)?;
            Ok(e.status(e.state()))
        }
        DashboardAction::Capacity {} | DashboardAction::SetCapacity { .. } => {
            let store = super::runner::open_goal_store(config)?;
            let browser = store.goal_browser_records()?;
            let mut sessions = BrowserRegistry::read(&browser)?;
            if let Some((active_limit, confirm)) = limit {
                if !confirm
                    || !(1..=MAX_CHATS).contains(&active_limit)
                    || active_limit < sessions.active_count()
                {
                    return Err("Confirm a limit of 1..8 not below the current active count; pause another enrollment first".into());
                }
                sessions.active_limit = active_limit;
                sessions.write(&browser)?;
            }
            Ok(sessions.capacity())
        }
        DashboardAction::Pause { goal_id, confirm }
        | DashboardAction::Resume { goal_id, confirm } => {
            if !confirm || !is_id(&goal_id) {
                return Err("Explicit browser control confirmation required".into());
            }
            let admission = if resuming {
                Some(policy(config)?)
            } else {
                None
            };
            let store = super::runner::open_goal_store(config)?;
            let browser = store.goal_browser_records()?;
            let mut sessions = BrowserRegistry::read(&browser)?;
            let mut e = sessions
                .entries
                .values()
                .find(|e| e.goal == goal_id)
                .cloned()
                .ok_or("Goal is not enrolled")?;
            if let Some((_guard, settings, policy)) = admission {
                resume(&store, &browser, &mut sessions, &mut e, &settings, &policy)
            } else {
                if !e.stopped {
                    e.paused = true;
                    e.clear_wait();
                    sessions.save(&browser, &e)?;
                }
                Ok(e.status(e.state()))
            }
        }
        DashboardAction::Stop { goal_id, confirm } => {
            if !confirm || !is_id(&goal_id) {
                return Err("Explicit goal stop confirmation required".into());
            }
            let store = super::runner::open_goal_store(config)?;
            let browser = store.goal_browser_records()?;
            let mut sessions = BrowserRegistry::read(&browser)?;
            let mut e = sessions
                .entries
                .values()
                .find(|e| e.goal == goal_id)
                .cloned()
                .ok_or("Goal is not enrolled")?;
            e.stopped = true;
            e.clear_wait();
            sessions.save(&browser, &e)?;
            Ok(json!({"status":"stopped"}))
        }
    }
}


/// The independent attestor hashes the exact provider conversation UUID.
pub(super) fn signed_conversation_goal(
    store: &Store,
    conversation: &[u8; 32],
    policy_digest: &[u8; 32],
) -> Result<Option<String>, String> {
    let browser = store.goal_browser_records()?;
    let sessions = BrowserRegistry::read(&browser)?;
    let now = crate::http::unix_seconds();
    Ok(sessions.entries.values().find(|entry| {
        !entry.stopped && now < entry.deadline
            && mcp_gateway::core::credential::decode_sha256(&entry.policy)
                .is_ok_and(|digest| &digest == policy_digest)
            && !matches!(entry.delivery, Delivery::BootstrapReady
                | Delivery::BootstrapClaimed { .. } | Delivery::BootstrapSending { .. }
                | Delivery::BootstrapDelivered { .. })
            && Sha256::digest(entry.conversation.as_bytes()).as_slice() == conversation
    }).map(|entry| entry.goal.clone()))
}
