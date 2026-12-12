//! Durable, provider-authenticated local session identity and one-time handoff.
//! The signed brief is context only. A cursor is never sufficient authority:
//! the replacement transport must also present fresh trusted provider evidence.
use super::{child_dir, fail, private_dir, read_private, recover_stages};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use mcp_gateway::{
    core::provider_turn::{Claims, Id, VerifiedTurn},
    security::linux_fs::{open_absolute_dir, publish_new},
};
use rustix::{
    fd::OwnedFd,
    fs::{self, AtFlags, Dir, FlockOperation, Mode, OFlags},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Write},
    path::Path,
};
use subtle::ConstantTimeEq;

#[path = "provider_requests.rs"]
mod human;
#[path = "provider_agents.rs"]
pub(crate) mod agents;
use crate::tools::MutationRoot;

const MAX_SESSIONS: usize = 128;
const MAX_HISTORY: usize = 64;
const MAX_RETIRED: usize = 32;
const MAX_BRIEF: usize = 48_000;
const MAX_RECORD: usize = 2 * 1024 * 1024;
const HANDOFF_TTL: u64 = 600;
const RECOVERY_TTL: u64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Error {
    Storage,
    Unverified,
    ProviderMismatch,
    AccessDenied,
    InvalidCursor,
    InvalidArguments,
    PendingHandoff,
    Capacity,
    CommandBusy,
    Finished,
    Revoked,
}
impl Error {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Storage => "PROVIDER_SESSION_STORAGE_UNAVAILABLE",
            Self::Unverified => "PROVIDER_TURN_UNVERIFIED",
            Self::ProviderMismatch => "PROVIDER_MISMATCH",
            Self::AccessDenied => "SESSION_ACCESS_DENIED",
            Self::InvalidCursor => "CONTINUATION_INVALID",
            Self::InvalidArguments => "CONTINUATION_INVALID_ARGUMENTS",
            Self::PendingHandoff => "CONTINUATION_PENDING",
            Self::Capacity => "PROVIDER_SESSION_CAPACITY",
            Self::CommandBusy => "PROVIDER_COMMAND_ACTIVE",
            Self::Finished => "SESSION_FINISHED",
            Self::Revoked => "SESSION_REVOKED",
        }
    }
}
impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    version: u8,
    sessions: Vec<Record>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    runs: Vec<agents::AgentRun>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    owner: Id,
    client: Id,
    authorization: Id,
    provider: Id,
    key_id: Id,
    transport: [u8; 24],
    conversation: Id,
    retired: Vec<Id>,
    retired_transports: Vec<[u8; 24]>,
    generation: u64,
    turn: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_started_at: Option<u64>,
    turn_number: u64,
    request_number: u64,
    history_chain: Id,
    history: Vec<Event>,
    pending: Option<Handoff>,
    last_handoff: Option<Handoff>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plan: Option<Plan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    completion: Option<Completion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    usage: Option<Usage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    human_requests: Vec<human::Request>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revoked_at: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    #[serde(skip_serializing_if = "Option::is_none")]
    explanation: Option<String>,
    plan: Vec<Step>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    step: String,
    status: StepStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum StepStatus {
    Pending,
    InProgress,
    Completed,
}

impl Plan {
    fn parse(args: &Value) -> Result<Self, Error> {
        let valid_optional = |v: &Value, key| v.get(key).is_none_or(Value::is_string);
        if !valid_optional(args, "explanation") || !args.get("plan").and_then(Value::as_array)
            .is_some_and(|steps| steps.len() <= 12 && steps.iter().all(|s| valid_optional(s, "details"))) {
            return Err(Error::InvalidArguments);
        }
        let mut plan = Self::deserialize(args).map_err(|_| Error::InvalidArguments)?;
        if let Some(explanation) = &mut plan.explanation {
            *explanation = explanation.trim().to_owned();
        }
        for step in &mut plan.plan {
            step.step = step.step.trim().to_owned();
            if let Some(details) = &mut step.details {
                *details = details.trim().to_owned();
            }
        }
        if !plan.valid() {
            return Err(Error::InvalidArguments);
        }
        Ok(plan)
    }

    fn valid(&self) -> bool {
        self.explanation.as_ref().is_none_or(|s| s.len() <= 1000)
            && self.plan.len() <= 12
            && self.plan.iter().filter(|s| s.status == StepStatus::InProgress).count() <= 1
            && self.plan.iter().all(|s| !s.step.is_empty() && s.step.len() <= 160
                && s.details.as_ref().is_none_or(|d| d.len() <= 2000))
            && self.plan.iter().map(|s| s.step.len() + s.details.as_ref().map_or(0, String::len)).sum::<usize>() <= 12000
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Completion {
    summary: String,
    finished_at: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Usage {
    tool_calls: u64,
    argument_bytes: u64,
    result_bytes: u64,
    recorded_results: u64,
}

impl Usage {
    fn admission(&mut self, bytes: u64) -> Result<(), Error> {
        self.tool_calls = self.tool_calls.checked_add(1).ok_or(Error::Capacity)?;
        self.argument_bytes = self.argument_bytes.checked_add(bytes).ok_or(Error::Capacity)?;
        Ok(())
    }

    fn result(&mut self, bytes: u64) -> Result<(), Error> {
        self.result_bytes = self.result_bytes.checked_add(bytes).ok_or(Error::Capacity)?;
        self.recorded_results = self.recorded_results.checked_add(1).ok_or(Error::Capacity)?;
        Ok(())
    }

    fn total(&mut self, other: &Self) -> Result<(), Error> {
        self.tool_calls = self.tool_calls.checked_add(other.tool_calls).ok_or(Error::Capacity)?;
        self.argument_bytes = self.argument_bytes.checked_add(other.argument_bytes).ok_or(Error::Capacity)?;
        self.result_bytes = self.result_bytes.checked_add(other.result_bytes).ok_or(Error::Capacity)?;
        self.recorded_results = self.recorded_results.checked_add(other.recorded_results).ok_or(Error::Capacity)?;
        Ok(())
    }
}

/// Count serialized JSON without allocating an additional copy of large results.
pub(crate) fn json_bytes(value: &Value) -> Result<u64, Error> {
    #[derive(Default)]
    struct Count(u64);
    impl Write for Count {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.checked_add(bytes.len() as u64).ok_or_else(fail)?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> { Ok(()) }
    }
    let mut count = Count::default();
    serde_json::to_writer(&mut count, value).map_err(|_| Error::Storage)?;
    Ok(count.0)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    turn: u64,
    request: u64,
    digest: Id,
    outcome: Outcome,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Admitted,
    Success,
    Failure,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Handoff {
    nonce: [u8; 16],
    expires_at: u64,
    conversation: Id,
    turn: u64,
    request: u64,
    history_chain: Id,
    brief: String,
}

impl Record {
    fn new(proof: &VerifiedTurn) -> Self {
        let c = proof.claims();
        Self {
            owner: proof.owner_digest(),
            client: c.binding.client,
            authorization: c.binding.authorization,
            provider: c.provider,
            key_id: proof.key_id(),
            transport: c.binding.session,
            conversation: c.conversation,
            retired: Vec::new(),
            retired_transports: Vec::new(),
            generation: 1,
            turn: c.turn,
            turn_started_at: None,
            turn_number: 0,
            request_number: 0,
            history_chain: [0; 32],
            history: Vec::new(),
            pending: None,
            last_handoff: None,
            plan: None,
            completion: None,
            usage: None,
            human_requests: Vec::new(),
            revoked_at: None,
        }
    }
    fn identity(&self, proof: &VerifiedTurn) -> Result<(), Error> {
        let c = proof.claims();
        if self.client != c.binding.client || self.authorization != c.binding.authorization {
            return Err(Error::AccessDenied);
        }
        if self.provider != c.provider || self.key_id != proof.key_id() {
            return Err(Error::ProviderMismatch);
        }
        if self.revoked_at.is_some() {
            return Err(Error::Revoked);
        }
        Ok(())
    }
    fn advance(&mut self, c: &Claims, rebind: bool, now: u64) -> Result<(), Error> {
        if self.request_number.checked_add(1) != Some(c.request_number) {
            return Err(Error::Unverified);
        }
        if self.turn_number == 0 {
            if c.turn_number != 1 {
                return Err(Error::Unverified);
            }
        } else if c.turn_number == self.turn_number && !rebind {
            if c.turn != self.turn {
                return Err(Error::Unverified);
            }
        } else if self.turn_number.checked_add(1) != Some(c.turn_number) || self.turn == c.turn {
            return Err(Error::Unverified);
        }
        if self.turn_number != c.turn_number {
            self.turn_started_at = Some(now);
        }
        self.turn = c.turn;
        self.turn_number = c.turn_number;
        self.request_number = c.request_number;
        let mut hash = Sha256::new();
        hash.update(b"VEYL-PROVIDER-HISTORY-V1\0");
        hash.update(self.history_chain);
        hash.update(c.turn_number.to_be_bytes());
        hash.update(c.request_number.to_be_bytes());
        hash.update(c.request_sha256);
        self.history_chain = hash.finalize().into();
        if self.history.len() == MAX_HISTORY {
            self.history.remove(0);
        }
        self.history.push(Event {
            turn: c.turn_number,
            request: c.request_number,
            digest: c.request_sha256,
            outcome: Outcome::Admitted,
        });
        Ok(())
    }
    fn outcome(&mut self, success: bool) {
        if let Some(last) = self.history.last_mut() {
            last.outcome = if success {
                Outcome::Success
            } else {
                Outcome::Failure
            };
        }
    }
    fn expired(&mut self, now: u64) {
        if self.pending.as_ref().is_some_and(|p| p.expires_at <= now) {
            self.pending = None;
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Control<'a> {
    Status,
    Compact(&'a str),
    Resume(&'a str),
    Recover(&'a str),
    Abort,
    Plan(&'a Value),
    Finish(&'a str),
    Usage,
    Agents(agents::AgentsCommand<'a>),
    HumanCreate(&'a Value, &'a MutationRoot, &'a dyn Fn(&str)->bool),
    HumanStatus(&'a str, &'a MutationRoot, &'a dyn Fn(&str)->bool),
}
impl<'a> Control<'a> {
    pub(crate) fn session_tool(
        tool: crate::tools::registry::Tool,
        args: Option<&'a Value>,
        root: &'a MutationRoot,
        allowed: &'a dyn Fn(&str) -> bool,
        max_workers: usize,
        workspace: &'a str,
    ) -> Result<Self, Error> {
        use crate::tools::registry::Tool;
        let args = args.ok_or(Error::InvalidArguments)?;
        let map = args.as_object().ok_or(Error::InvalidArguments)?;
        match tool {
            Tool::CosUpdatePlan => Ok(Self::Plan(args)),
            Tool::CosSessionFinish if map.len() == 1 => {
                let summary = map.get("summary").and_then(Value::as_str).map(str::trim)
                    .filter(|s| !s.is_empty() && s.len() <= 1000).ok_or(Error::InvalidArguments)?;
                Ok(Self::Finish(summary))
            }
            Tool::CosUsage if map.is_empty() => Ok(Self::Usage),
            Tool::CosAskUser => Ok(Self::HumanCreate(args,root,allowed)),
            Tool::CosUserRequestStatus if map.len() == 1 => {
                let id=map.get("id").and_then(Value::as_str).filter(|s|human::valid_id(s)).ok_or(Error::InvalidArguments)?;
                Ok(Self::HumanStatus(id,root,allowed))
            }
            Tool::CosAgents => Ok(Self::Agents(agents::parse_agents_command(args, workspace, max_workers)?)),
            _ => Err(Error::InvalidArguments),
        }
    }

    fn after_finish(self) -> bool {
        matches!(
            self,
            Self::Usage
                | Self::Agents(agents::AgentsCommand::Status { .. })
                | Self::Status
                | Self::Recover(_)
                | Self::HumanStatus(..)
        )
    }

    pub(crate) fn parse(args: &'a Value) -> Result<Option<Self>, Error> {
        let Some(map) = args.as_object() else {
            return Err(Error::InvalidArguments);
        };
        let action = map.get("action").and_then(Value::as_str);
        let confirmed = map.get("confirm") == Some(&Value::Bool(true));
        let control = match action {
            Some("session_status") => {
                if map.len() == 1 {
                    Self::Status
                } else {
                    return Err(Error::InvalidArguments);
                }
            }
            Some("compact_session") => {
                let brief = map
                    .get("brief")
                    .and_then(Value::as_str)
                    .filter(|s| s.len() <= MAX_BRIEF && s.trim().chars().count() >= 200)
                    .ok_or(Error::InvalidArguments)?;
                if map.len() != 3 || !confirmed {
                    return Err(Error::InvalidArguments);
                }
                Self::Compact(brief)
            }
            Some("resume_session" | "recover_session") => {
                let cursor = map
                    .get("cursor")
                    .and_then(Value::as_str)
                    .ok_or(Error::InvalidArguments)?;
                if map.len() != 3 || !confirmed {
                    return Err(Error::InvalidArguments);
                }
                if action == Some("resume_session") {
                    Self::Resume(cursor)
                } else {
                    Self::Recover(cursor)
                }
            }
            Some("abort_session_handoff") => {
                if map.len() != 2 || !confirmed {
                    return Err(Error::InvalidArguments);
                }
                Self::Abort
            }
            _ => return Ok(None),
        };
        Ok(Some(control))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    payload: String,
    mac: Id,
}
struct Storage {
    directory: OwnedFd,
    key: Id,
}

impl Storage {
    fn open(config: &Path) -> Result<Self, Error> {
        let parent = open_absolute_dir(config.parent().ok_or_else(fail)?)?;
        private_dir(&parent)?;
        let base = child_dir(&parent, "timeshift")?;
        let namespace = child_dir(&base, &super::checksum(config.to_str().ok_or_else(fail)?))?;
        let directory = child_dir(&namespace, "provider-sessions")?;
        fs::flock(&directory, FlockOperation::NonBlockingLockExclusive).map_err(io::Error::from)?;
        recover_stages(&directory)?;
        let (key, initial) = match read_private(&directory, "key", 32) {
            Ok(key) => (key.try_into().map_err(|_| Error::Storage)?, false),
            Err(e) if e.raw_os_error() == Some(rustix::io::Errno::NOENT.raw_os_error()) => {
                if Dir::read_from(&directory)
                    .map_err(io::Error::from)?
                    .any(|entry| {
                        entry.map_or(true, |e| !matches!(e.file_name().to_bytes(), b"." | b".."))
                    })
                {
                    return Err(Error::Storage);
                }
                let mut key = [0; 32];
                getrandom::fill(&mut key).map_err(|_| Error::Storage)?;
                publish_new(&directory, OsStr::new("key"), &key)?;
                (key, true)
            }
            Err(_) => return Err(Error::Storage),
        };
        let store = Self { directory, key };
        if initial {
            store.save(
                &Registry {
                    version: 1,
                    sessions: Vec::new(),
                    runs: Vec::new(),
                },
                true,
                false,
                false,
            )?;
        }
        Ok(store)
    }
    fn mac(&self, domain: &[u8], data: &[u8]) -> Id {
        let mut h = Sha256::new();
        h.update(domain);
        h.update(data);
        crate::jobs::store::hmac(&self.key, &h.finalize())
    }
    fn load(&self) -> Result<Registry, Error> {
        let bytes = read_private(&self.directory, "sessions.json", MAX_RECORD)?;
        let envelope: Envelope = serde_json::from_slice(&bytes).map_err(|_| Error::Storage)?;
        let mac = self.mac(b"VEYL-PROVIDER-REGISTRY-V1\0", envelope.payload.as_bytes());
        if !bool::from(mac.ct_eq(&envelope.mac)) {
            return Err(Error::Storage);
        }
        let registry: Registry =
            serde_json::from_str(&envelope.payload).map_err(|_| Error::Storage)?;
        if registry.version != 1
            || registry.sessions.len() > MAX_SESSIONS
            || !agents::valid_runs(&registry.runs)
            || registry.sessions.iter().any(|r| {
                r.generation == 0
                    || r.turn_number == 0
                    || r.request_number == 0
                    || r.history.len() > MAX_HISTORY
                    || r.retired.len() > MAX_RETIRED
                    || !human::valid_records(&r.human_requests)
                    || r.plan.as_ref().is_some_and(|p| !p.valid())
                    || r.completion.as_ref().is_some_and(|c| c.summary.is_empty() || c.summary.len() > 1000 || c.finished_at == 0 || r.pending.is_some())
                    || r.usage.as_ref().is_some_and(|u| u.tool_calls > r.request_number || u.recorded_results > u.tool_calls)
                    || r.revoked_at.is_some_and(|at| at == 0 || r.pending.is_some())
                    || r.retired_transports.len() > MAX_SESSIONS
                    || r.history.last().is_none_or(|event| {
                        event.request != r.request_number || event.turn != r.turn_number
                    })
                    || r.pending
                        .as_ref()
                        .is_some_and(|p| p.brief.len() > MAX_BRIEF)
                    || r.last_handoff
                        .as_ref()
                        .is_some_and(|p| p.brief.len() > MAX_BRIEF)
            })
        {
            return Err(Error::Storage);
        }
        Ok(registry)
    }
    fn save(&self, registry: &Registry, initial: bool, _session_control: bool, _human_control: bool) -> Result<(), Error> {
        let payload = serde_json::to_string(registry).map_err(|_| Error::Storage)?;
        let mac = self.mac(b"VEYL-PROVIDER-REGISTRY-V1\0", payload.as_bytes());
        let bytes = serde_json::to_vec(&Envelope { payload, mac }).map_err(|_| Error::Storage)?;
        if bytes.len() > MAX_RECORD {
            return Err(Error::Capacity);
        }
        if initial {
            return publish_new(&self.directory, OsStr::new("sessions.json"), &bytes)
                .map_err(Error::from);
        }
        // State and sequence become authoritative only after durable replace.
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(|_| Error::Storage)?;
        let stage = format!(".mcp-publish-{:032x}", u128::from_le_bytes(nonce));
        let fd = fs::openat(
            &self.directory,
            stage.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(io::Error::from)?;
        let result = (|| -> io::Result<()> {
            let mut file = File::from(fd);
            fs::fchmod(&file, Mode::from_raw_mode(0o600))?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            #[cfg(feature = "test-hooks")]
            if _session_control { crash_session_at("after_stage"); }
            #[cfg(feature = "test-hooks")]
            if _human_control { crash_human_at("after_stage"); }
            fs::renameat(
                &self.directory,
                stage.as_str(),
                &self.directory,
                "sessions.json",
            )?;
            fs::fsync(&self.directory)?;
            #[cfg(feature = "test-hooks")]
            if _session_control { crash_session_at("after_publish"); }
            #[cfg(feature = "test-hooks")]
            if _human_control { crash_human_at("after_publish"); }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::unlinkat(&self.directory, stage.as_str(), AtFlags::empty());
        }
        result.map_err(Error::from)
    }
    fn cursor(&self, record: &Record, kind: u8, expires: u64, nonce: [u8; 16]) -> String {
        let mut wire = [0u8; 97];
        wire[0] = kind;
        wire[1..33].copy_from_slice(&record.owner);
        wire[33..41].copy_from_slice(&record.generation.to_be_bytes());
        wire[41..49].copy_from_slice(&expires.to_be_bytes());
        wire[49..65].copy_from_slice(&nonce);
        let mac = self.mac(b"VEYL-PROVIDER-CONTINUATION-V1\0", &wire[..65]);
        wire[65..].copy_from_slice(&mac);
        URL_SAFE_NO_PAD.encode(wire)
    }
    fn decode_cursor(&self, raw: &str, kind: u8, now: u64) -> Result<Cursor, Error> {
        if raw.len() != 130 {
            return Err(Error::InvalidCursor);
        }
        let wire = URL_SAFE_NO_PAD
            .decode(raw)
            .map_err(|_| Error::InvalidCursor)?;
        if wire.len() != 97
            || wire[0] != kind
            || !bool::from(
                self.mac(b"VEYL-PROVIDER-CONTINUATION-V1\0", &wire[..65])
                    .as_slice()
                    .ct_eq(&wire[65..]),
            )
        {
            return Err(Error::InvalidCursor);
        }
        let generation =
            u64::from_be_bytes(wire[33..41].try_into().map_err(|_| Error::InvalidCursor)?);
        let expires =
            u64::from_be_bytes(wire[41..49].try_into().map_err(|_| Error::InvalidCursor)?);
        if expires <= now {
            return Err(Error::InvalidCursor);
        }
        Ok(Cursor {
            owner: wire[1..33].try_into().map_err(|_| Error::InvalidCursor)?,
            generation,
            expires,
            nonce: wire[49..65].try_into().map_err(|_| Error::InvalidCursor)?,
        })
    }
}
#[cfg(feature = "test-hooks")]
fn crash_session_at(point: &str) {
    if std::env::var("VEYL_TEST_PROVIDER_SESSION_CRASH").as_deref() == Ok(point) {
        let _ = rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}
#[cfg(feature = "test-hooks")]
fn crash_human_at(point: &str) {
    if std::env::var("VEYL_TEST_HUMAN_REQUEST_CRASH").as_deref() == Ok(point) {
        let _ = rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}
struct Cursor {
    owner: Id,
    generation: u64,
    expires: u64,
    nonce: [u8; 16],
}

pub(crate) struct Lease {
    storage: Storage,
    registry: Registry,
    index: usize,
    control_reply: Option<Value>,
    notification: Option<crate::notifications::Event>,
}
impl Lease {
    pub(crate) fn owner(&self) -> Id {
        self.registry.sessions[self.index].owner
    }
    pub(crate) fn take_reply(&mut self) -> Option<Value> {
        self.control_reply.take()
    }
    pub(crate) fn take_notification(&mut self) -> Option<crate::notifications::Event> {
        self.notification.take()
    }
    pub(crate) fn finish(mut self, success: bool, result: Option<&Value>) -> Result<(), Error> {
        let r = &mut self.registry.sessions[self.index];
        r.outcome(success);
        if let (Some(usage), Some(result)) = (&mut r.usage, result) {
            usage.result(json_bytes(result)?)?;
        }
        self.storage.save(&self.registry, false, false, false)
    }
}

fn occupied(registry: &Registry, proof: &VerifiedTurn, except: Option<usize>) -> bool {
    let c = proof.claims();
    registry.sessions.iter().enumerate().any(|(i, r)| {
        Some(i) != except
            && (r.transport == c.binding.session
                || r.retired_transports.contains(&c.binding.session)
                || r.client == c.binding.client
                    && r.provider == c.provider
                    && (r.conversation == c.conversation || r.retired.contains(&c.conversation)))
    })
}

fn status(storage: &Storage, r: &Record, now: u64) -> Value {
    let recovery = storage.cursor(r, 2, now.saturating_add(RECOVERY_TTL), [0; 16]);
    let handoff = r
        .pending
        .as_ref()
        .map(|p| storage.cursor(r, 1, p.expires_at, p.nonce));
    let mut result = json!({"session_id":hex(&r.owner),"provider_id":hex(&r.provider),
        "conversation_id":hex(&r.conversation),"generation":r.generation,
        "turn_number":r.turn_number,"request_number":r.request_number,
        "history_sha256":hex(&r.history_chain),"history":r.history,
        "recovery_cursor":recovery,"continuation_cursor":handoff,
        "brief":r.last_handoff.as_ref().map(|h|h.brief.as_str()),
        "handoff":r.last_handoff.as_ref().map(|h|json!({"source_conversation":hex(&h.conversation),"source_turn":h.turn,"source_request":h.request,"history_sha256":hex(&h.history_chain)})),"context_only":true});
    if let Some(plan) = &r.plan { result["plan"] = json!(plan); }
    if let Some(completion) = &r.completion { result["completion"] = json!(completion); }
    result
}
fn hex(id: &Id) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for byte in id {
        let _ = write!(result, "{byte:02x}");
    }
    result
}

fn usage_report(registry: &Registry, index: usize) -> Result<Value, Error> {
    let r = &registry.sessions[index];
    let mut total = Usage::default();
    let mut sessions = 0;
    for own in registry.sessions.iter().filter(|s| s.client == r.client && s.authorization == r.authorization) {
        sessions += 1;
        if let Some(usage) = &own.usage {
            total.total(usage)?;
        }
    }
    Ok(json!({"unit":"bytes","source":"gateway signed tool calls, compact JSON arguments and results",
        "provider_tokens":null,"provider_quota":null,"session_id":hex(&r.owner),
        "session":r.usage,"client":total,"client_sessions":sessions,
        "turn_number":r.turn_number,"request_number":r.request_number,
        "limits":{"registry_sessions":MAX_SESSIONS,"registry_bytes":MAX_RECORD,"plan_steps":12,"plan_bytes":12000,
            "provider_evidence_seconds":mcp_gateway::core::provider_turn::MAX_VALIDITY_SECONDS}}))
}

pub(crate) fn prepared_workers(config: &Path, policy: Id, now: u64) -> Result<Vec<Value>, String> {
    if !registry_exists(config) {
        return Ok(Vec::new());
    }
    let storage = Storage::open(config).map_err(|e| e.code())?;
    let registry = storage.load().map_err(|e| e.code())?;
    Ok(agents::prepared_workers(&registry, policy, now))
}

fn registry_exists(config: &Path) -> bool {
    config.to_str().zip(config.parent()).is_some_and(|(name, parent)| {
        parent.join("timeshift").join(super::checksum(name)).join("provider-sessions").is_dir()
    })
}

pub(crate) fn browser_worker_request(
    config: &Path, ticket: &str, action: agents::BrowserAction<'_>, policy: Option<Id>, now: u64,
) -> Result<Option<Value>, String> {
    if !registry_exists(config) {
        return Ok(None);
    }
    let storage = Storage::open(config).map_err(|e| e.code())?;
    let mut registry = storage.load().map_err(|e| e.code())?;
    let result = agents::browser_request(&mut registry, ticket, action, policy, now).map_err(|e| e.code())?;
    if result.is_some() {
        storage.save(&registry, false, false, false).map_err(|e| e.code())?;
    }
    Ok(result)
}

pub(crate) fn list_human_requests_summary(config: &Path, now: u64) -> Result<Vec<Value>, String> {
    if !registry_exists(config) {
        return Ok(Vec::new());
    }
    let storage = Storage::open(config).map_err(|e| e.code())?;
    let mut registry = storage.load().map_err(|e| e.code())?;
    if expire_humans(&mut registry, now) {
        storage.save(&registry, false, false, true).map_err(|e| e.code())?;
    }
    let rows = registry
        .sessions
        .iter()
        .filter(|r| r.revoked_at.is_none())
        .flat_map(|r| {
            r.human_requests.iter().filter(|request| request.state == human::RequestState::Pending).map(move |request| {
                json!({
                    "client": hex(&r.client),
                    "session_id": hex(&r.owner),
                    "id": request.id,
                    "state": request.state,
                })
            })
        })
        .collect();
    Ok(rows)
}

pub(crate) fn deny_human_request_remote(
    config: &Path,
    request_id: &str,
    client_hex: Option<&str>,
    session_hex: Option<&str>,
    now: u64,
    uid: u32,
) -> Result<Value, String> {
    let storage = Storage::open(config).map_err(|e| e.code())?;
    let mut registry = storage.load().map_err(|e| e.code())?;
    if expire_humans(&mut registry, now) {
        storage.save(&registry, false, false, true).map_err(|e| e.code())?;
    }
    let mut matched = Vec::new();
    for (s_idx, r) in registry.sessions.iter().enumerate() {
        if let Some(c) = client_hex && hex(&r.client) != c {
            continue;
        }
        if let Some(s) = session_hex && hex(&r.owner) != s {
            continue;
        }
        if let Some(r_idx) = r.human_requests.iter().position(|req| req.id == request_id) {
            matched.push((s_idx, r_idx));
        }
    }
    if matched.len() != 1 {
        return Err(Error::AccessDenied.code().into());
    }
    let (s_idx, r_idx) = matched[0];
    let record = &mut registry.sessions[s_idx];
    if record.revoked_at.is_some() {
        return Err(Error::Revoked.code().into());
    }
    let client_out = hex(&record.client);
    let session_out = hex(&record.owner);
    let request = &mut record.human_requests[r_idx];
    request.resolve(human::RequestState::Denied, now, uid).map_err(|e| e.code())?;
    storage.save(&registry, false, false, true).map_err(|e| e.code())?;
    Ok(json!({
        "id": request_id,
        "client": client_out,
        "session_id": session_out,
        "state": "denied",
        "executes": false,
    }))
}

pub(crate) fn begin(
    config: &Path,
    proof: &VerifiedTurn,
    control: Option<Control<'_>>,
    now: u64,
    policy_digest: Id,
    argument_bytes: Option<u64>,
    before_publish: impl FnOnce(Id) -> Result<(), Error>,
) -> Result<Lease, Error> {
    let storage = Storage::open(config)?;
    let mut registry = storage.load()?;
    expire_humans(&mut registry, now);
    agents::expire_launches(&mut registry, now);
    let c = proof.claims();
    let index = match control {
        Some(Control::Resume(raw) | Control::Recover(raw)) => {
            let compact = matches!(control, Some(Control::Resume(_)));
            let cursor = storage.decode_cursor(raw, if compact { 1 } else { 2 }, now)?;
            let index = registry
                .sessions
                .iter()
                .position(|r| r.owner == cursor.owner)
                .ok_or(Error::InvalidCursor)?;
            let r = &registry.sessions[index];
            r.identity(proof)?;
            if r.completion.is_some() && compact { return Err(Error::Finished); }
            if r.generation != cursor.generation
                || r.transport == c.binding.session
                || r.retired_transports.contains(&c.binding.session)
                || r.retired_transports.len() >= MAX_SESSIONS
                || occupied(&registry, proof, Some(index))
            {
                return Err(Error::InvalidCursor);
            }
            let r = &mut registry.sessions[index];
            r.expired(now);
            if compact {
                let pending = r.pending.as_ref().ok_or(Error::InvalidCursor)?;
                if pending.nonce != cursor.nonce
                    || pending.expires_at != cursor.expires
                    || r.conversation == c.conversation
                    || r.retired.contains(&c.conversation)
                    || r.retired.len() >= MAX_RETIRED
                {
                    return Err(Error::InvalidCursor);
                }
            } else if cursor.nonce != [0; 16]
                || r.pending.is_some()
                || r.conversation != c.conversation
            {
                return Err(Error::InvalidCursor);
            }
            r.advance(c, true, now)?;
            if compact {
                r.retired.push(r.conversation);
                r.last_handoff = r.pending.take();
            }
            r.retired_transports.push(r.transport);
            r.transport = c.binding.session;
            r.conversation = c.conversation;
            r.generation = r.generation.checked_add(1).ok_or(Error::Capacity)?;
            index
        }
        _ => {
            let index = if let Some(index) = registry
                .sessions
                .iter()
                .position(|r| r.transport == c.binding.session)
            {
                index
            } else {
                if c.request_number != 1 || c.turn_number != 1 || occupied(&registry, proof, None) {
                    return Err(Error::Unverified);
                }
                if registry.sessions.len() >= MAX_SESSIONS {
                    return Err(Error::Capacity);
                }
                if matches!(control, Some(Control::Compact(_) | Control::Abort)) {
                    return Err(Error::InvalidArguments);
                }
                registry.sessions.push(Record::new(proof));
                registry.sessions.len() - 1
            };
            let r = &mut registry.sessions[index];
            r.identity(proof).map_err(|error| match error {
                Error::Revoked => Error::Revoked,
                _ => Error::Unverified,
            })?;
            if r.conversation != c.conversation {
                return Err(Error::Unverified);
            }
            r.expired(now);
            if r.completion.is_some() && !control.is_some_and(Control::after_finish) {
                return Err(Error::Finished);
            }
            if r.pending.is_some()
                && !matches!(
                    control,
                    Some(
                        Control::Status
                            | Control::Abort
                            | Control::Usage
                            | Control::Agents(agents::AgentsCommand::Status { .. })
                            | Control::HumanStatus(..)
                    )
                )
            {
                return Err(Error::PendingHandoff);
            }
            r.advance(c, false, now)?;
            index
        }
    };
    if matches!(control, Some(Control::Compact(_))) && agents::is_worker(&registry, index) {
        return Err(Error::AccessDenied);
    }
    let r = &mut registry.sessions[index];
    if let Some(bytes) = argument_bytes {
        r.usage.get_or_insert_with(Usage::default).admission(bytes)?;
    }
    use crate::notifications::{Event as Notice, Kind};
    let mut notification = None;
    let control_reply = if let Some(control) = control {
        let mut human_reply = None;
        let mut agent_reply = None;
        match control {
            Control::Compact(brief) => {
                let mut nonce = [0u8; 16];
                getrandom::fill(&mut nonce).map_err(|_| Error::Storage)?;
                r.pending = Some(Handoff {
                    nonce,
                    expires_at: now.saturating_add(HANDOFF_TTL),
                    conversation: r.conversation,
                    turn: r.turn_number,
                    request: r.request_number,
                    history_chain: r.history_chain,
                    brief: brief.to_owned(),
                });
            }
            Control::Abort => {
                if r.pending.take().is_none() {
                    return Err(Error::InvalidArguments);
                }
            }
            Control::Plan(args) => { r.plan = Some(Plan::parse(args)?); }
            Control::Finish(summary) => {
                if r.completion.is_none() {
                    notification = Some(Notice { kind: Kind::Finished, session: hex(&r.owner),
                        elapsed: r.turn_started_at.map(|start| now.saturating_sub(start)),
                        detail: Some(summary.to_owned()) });
                }
                r.completion = Some(Completion { summary: summary.to_owned(), finished_at: now });
            }
            Control::HumanCreate(args,root,allowed) => {
                let previous = r.human_requests.len();
                let request=human::create(&mut r.human_requests,args,root,allowed,now)?;
                human_reply=Some(request.view(root,allowed));
                if r.human_requests.len() > previous {
                    notification = Some(Notice { kind: Kind::NeedsYou, session: hex(&r.owner),
                        elapsed: None, detail: None });
                }
            }
            Control::HumanStatus(id,root,allowed) => {
                let request=r.human_requests.iter().find(|row|row.id==id).ok_or(Error::AccessDenied)?;
                human_reply=Some(request.view(root,allowed));
            }
            Control::Agents(cmd) => {
                agent_reply = Some(agents::execute(&mut registry, index, cmd, policy_digest, now)?);
            }
            Control::Status | Control::Resume(_) | Control::Recover(_) | Control::Usage => {}
        }
        registry.sessions[index].outcome(true);
        let reply = if let Some(reply) = human_reply {
            reply
        } else if let Some(reply) = agent_reply {
            reply
        } else {
            match control {
                Control::Usage => usage_report(&registry, index)?,
                _ => status(&storage, &registry.sessions[index], now),
            }
        };
        if let Some(usage) = &mut registry.sessions[index].usage {
            let output = crate::tools::registry::tool_text(false, &reply.to_string());
            usage.result(json_bytes(&output)?)?;
        }
        Some(reply)
    } else {
        None
    };
    // The callback executes under the durable registry lock, only after
    // exact proof/sequence/control validation and before publishing the turn.
    before_publish(registry.sessions[index].owner)?;
    storage.save(&registry, false, matches!(control, Some(Control::Plan(_) | Control::Finish(_))), matches!(control, Some(Control::HumanCreate(..)|Control::HumanStatus(..))))?;
    Ok(Lease {
        storage,
        registry,
        index,
        control_reply,
        notification,
    })
}


fn expire_humans(registry: &mut Registry, now: u64) -> bool {
    let mut changed=false;
    for record in &mut registry.sessions {
        for request in &mut record.human_requests {
            changed |= request.expire(now);
        }
    }
    changed
}

pub(crate) fn recover_human_requests(config:&Path,now:u64)->Result<(),Error>{
    let storage=Storage::open(config)?;
    let mut registry=storage.load()?;
    if expire_humans(&mut registry,now) { storage.save(&registry,false,false,true)?; }
    Ok(())
}

// Local-only revocation; the registry lock linearizes it against signed
// admission and outcome publication. Keep the record (and all old transport
// and conversation identities) as a tombstone, never recycle the session.
pub(crate) fn session_operator_cli(args: &[String]) -> Result<(), String> {
    use mcp_gateway::security::audit::{AuditPhase, AuditSink};
    const USAGE: &str = "Usage: veyl provider-sessions list|runs --config ABSOLUTE_PATH | revoke --client CLIENT_SHA256 --session SESSION_ID --generation N --confirm --config ABSOLUTE_PATH | bind-worker --run-id UUID --worker WORKER_ID (--conversation HEX64 | --conversation-uuid UUID) [--client-id CLIENT_ID] --confirm --config ABSOLUTE_PATH | set-max-workers --run-id UUID --limit N --confirm --config ABSOLUTE_PATH | record-context --run-id UUID --worker WORKER_ID --tokens N --confirm --config ABSOLUTE_PATH";
    let (action, rest) = args.split_first().ok_or(USAGE)?;
    if matches!(action.as_str(), "--help" | "help") && rest.is_empty() {
        println!("{USAGE}");
        return Ok(());
    }
    let mut values = std::collections::BTreeMap::new();
    let mut confirm = false;
    let mut args = rest.iter();
    while let Some(key) = args.next() {
        if key == "--confirm" {
            if confirm {
                return Err(USAGE.into());
            }
            confirm = true;
            continue;
        }
        if !matches!(
            key.as_str(),
            "--config"
                | "--client"
                | "--client-id"
                | "--session"
                | "--generation"
                | "--run-id"
                | "--worker"
                | "--conversation"
                | "--conversation-uuid"
                | "--limit"
                | "--tokens"
        ) || values
            .insert(key.as_str(), args.next().ok_or(USAGE)?.as_str())
            .is_some()
        {
            return Err(USAGE.into());
        }
    }
    let listing = action == "list" && values.len() == 1 && !confirm;
    let listing_runs = action == "runs" && values.len() == 1 && !confirm;
    let revoking = action == "revoke" && values.len() == 4 && confirm;
    let binding_worker = action == "bind-worker" && confirm;
    let setting_limit = action == "set-max-workers" && confirm;
    let recording_ctx = action == "record-context" && confirm;
    if !listing && !listing_runs && !revoking && !binding_worker && !setting_limit && !recording_ctx {
        return Err(USAGE.into());
    }
    let config = Path::new(values.get("--config").ok_or(USAGE)?);
    let uid = rustix::process::geteuid().as_raw();
    if uid == 0 || rustix::process::getuid().as_raw() != uid {
        return Err("Local unprivileged operator required".into());
    }
    let floor = if revoking {
        Some(crate::update_cli::PersistentStateFence::lock()?)
    } else {
        None
    };
    let guard = crate::http::operator::PolicyFile::try_admit(config)
        .map_err(|_| "Private authorization storage unavailable")?;
    let settings = guard.snapshot()?;
    let storage = Storage::open(guard.path()).map_err(|e| e.code())?;
    let mut registry = storage.load().map_err(|e| e.code())?;
    let view = |record: &Record| json!({
        "client":hex(&record.client), "session_id":hex(&record.owner),
        "provider_id":hex(&record.provider), "generation":record.generation,
        "revoked_at":record.revoked_at,
        "state":if record.revoked_at.is_some() {"revoked"} else if record.completion.is_some() {"finished"} else if record.pending.is_some() {"handoff_pending"} else {"active"},
    });
    if listing {
        let sessions: Vec<_> = registry.sessions.iter().map(view).collect();
        println!("{}", json!({"sessions":sessions}));
        return Ok(());
    }
    if listing_runs {
        let runs: Vec<_> = registry
            .runs
            .iter()
            .map(|r| {
                let workers: Vec<_> = r
                    .workers
                    .iter()
                    .map(|w| {
                        json!({
                            "id": w.id,
                            "label": w.label,
                            "model": w.model,
                            "reasoning_effort": w.reasoning_effort,
                            "state": w.state,
                            "revivable": w.revivable,
                            "context_tokens": w.context_tokens,
                            "launch_ticket": w.launch_ticket,
                            "bound_conversation": w.bound_conversation.as_ref().map(hex),
                            "bound_conversation_uuid": w.bound_conversation_uuid,
                        })
                    })
                    .collect();
                json!({
                    "run_id": r.run_id,
                    "max_workers": r.max_workers,
                    "workspace": r.workspace,
                    "workers": workers,
                })
            })
            .collect();
        println!("{}", json!({"runs": runs}));
        return Ok(());
    }
    if binding_worker {
        let run_id = values.get("--run-id").ok_or(USAGE)?;
        let worker_id = values.get("--worker").ok_or(USAGE)?;
        let conv_hex = values.get("--conversation");
        let conv_uuid = values.get("--conversation-uuid");
        let (conv_id, uuid_opt) = match (conv_hex, conv_uuid) {
            (Some(h), None) => (mcp_gateway::core::credential::decode_sha256(h)?, None),
            (None, Some(u)) if agents::valid_uuid(u) => (agents::conversation_digest(u), Some(*u)),
            _ => return Err(USAGE.into()),
        };
        let client_id = if let Some(cid) = values.get("--client-id") {
            let run = registry
                .runs
                .iter()
                .find(|r| r.run_id == *run_id)
                .ok_or(Error::AccessDenied.code())?;
            let client = settings
                .clients
                .iter()
                .find(|c| c.id == *cid && !c.is_disabled())
                .ok_or("Unknown or disabled client")?;
            if client.root.to_string_lossy() != run.workspace {
                return Err("Worker client workspace does not match run workspace".into());
            }
            Some(Sha256::digest(client.id.as_bytes()).into())
        } else {
            None
        };
        let reply = agents::bind_worker_conversation(
            &mut registry,
            run_id,
            worker_id,
            conv_id,
            uuid_opt,
            client_id,
        )
        .map_err(|e| e.code())?;
        storage.save(&registry, false, false, false).map_err(|e| e.code())?;
        println!("{reply}");
        return Ok(());
    }
    if setting_limit {
        let run_id = values.get("--run-id").ok_or(USAGE)?;
        let limit = values
            .get("--limit")
            .ok_or(USAGE)?
            .parse::<usize>()
            .map_err(|_| "Invalid worker limit")?;
        let reply = agents::set_run_max_workers(&mut registry, run_id, limit).map_err(|e| e.code())?;
        storage.save(&registry, false, false, false).map_err(|e| e.code())?;
        println!("{reply}");
        return Ok(());
    }
    if recording_ctx {
        let run_id = values.get("--run-id").ok_or(USAGE)?;
        let worker_id = values.get("--worker").ok_or(USAGE)?;
        let tokens = values
            .get("--tokens")
            .ok_or(USAGE)?
            .parse::<u64>()
            .map_err(|_| "Invalid token count")?;
        let reply = agents::record_worker_context(&mut registry, run_id, worker_id, tokens)
            .map_err(|e| e.code())?;
        storage.save(&registry, false, false, false).map_err(|e| e.code())?;
        println!("{reply}");
        return Ok(());
    }
    let client = mcp_gateway::core::credential::decode_sha256(values.get("--client").ok_or(USAGE)?)?;
    let session = mcp_gateway::core::credential::decode_sha256(values.get("--session").ok_or(USAGE)?)?;
    let generation = values.get("--generation").ok_or(USAGE)?.parse::<u64>()
        .map_err(|_| "Invalid provider session generation")?;
    let index = registry.sessions.iter().position(|r| r.client == client && r.owner == session)
        .ok_or(Error::AccessDenied.code())?;
    let record = &mut registry.sessions[index];
    if record.generation != generation {
        return Err("Provider session generation changed; inspect before revoking".into());
    }
    let floor = floor.ok_or(USAGE)?;
    if record.revoked_at.is_some() {
        // An explicitly reaffirmed preview tombstone also requires the fence.
        floor.publish_revocation()?;
        // Idempotent state inspection, not a second registry mutation or audit claim.
        println!("{}", view(record));
        return Ok(());
    }
    let now = crate::http::unix_seconds();
    if now == 0 {
        return Err("Clock unavailable".into());
    }
    let audit = settings.audit_log.as_ref().ok_or("Provider session audit required")?;
    let sink = AuditSink::open_with_limits(audit, settings.audit_limits)
        .map_err(|_| "Provider session audit unavailable")?;
    let operation = format!("provider_session_revoke/{}", hex(&session));
    let audit = |phase| sink.record_runtime_mode("local_operator", &operation, "standard", phase, now);
    audit(AuditPhase::Intent).map_err(|_| "Provider session revocation intent unavailable")?;
    // Commit the compatibility fence before publishing bytes that a previous
    // reader cannot parse. A crash here may leave a conservative fence.
    if let Err(error) = floor.publish_revocation() {
        let _ = audit(AuditPhase::Uncertain);
        return Err(format!("Provider session revocation not applied: {error}"));
    }
    #[cfg(feature = "test-hooks")]
    crash_session_at("revocation_after_floor");
    record.pending = None;
    record.revoked_at = Some(now);
    if storage.save(&registry, false, true, false).is_err() {
        let _ = audit(AuditPhase::Uncertain);
        return Err("Provider session revocation publication uncertain; inspect local state".into());
    }
    audit(AuditPhase::Success).map_err(|_| "Provider session revoked; audit outcome unavailable")?;
    println!("{}", view(&registry.sessions[index]));
    Ok(())
}

/// Local operator channel: no MCP route, no bearer authorization, no execution.
pub(crate) fn operator_cli(args:&[String])->Result<(),String>{
    const USAGE:&str="usage: veyl human-requests list --config ABSOLUTE_PATH | resolve --client CLIENT_SHA256 --session SESSION_ID --id REQUEST_ID --decision approved|denied|cancelled --confirm --config ABSOLUTE_PATH";
    let (action, rest)=args.split_first().ok_or(USAGE)?;
    if action=="help" || action=="--help" { println!("{USAGE}"); return Ok(()); }
    let mut values=std::collections::BTreeMap::new();
    let mut confirm=false;
    let mut i=0;
    while i<rest.len() {
        let key=rest[i].as_str();
        if key=="--confirm" {
            if confirm {return Err(USAGE.into());}
            confirm=true;i+=1;continue;
        }
        if !matches!(key,"--config"|"--client"|"--session"|"--id"|"--decision") {return Err(USAGE.into());}
        let value=rest.get(i+1).ok_or(USAGE)?.as_str();
        if values.insert(key,value).is_some() {return Err(USAGE.into());}
        i+=2;
    }
    let config=Path::new(values.get("--config").ok_or(USAGE)?);
    let uid=rustix::process::geteuid().as_raw();
    if uid==0 || rustix::process::getuid().as_raw()!=uid {return Err("Local unprivileged operator required".into());}
    let guard=crate::http::operator::PolicyFile::try_admit(config).map_err(|_|"Private authorization storage unavailable")?;
    let _settings=guard.snapshot()?;
    let storage=Storage::open(config).map_err(|e|e.code())?;
    let mut registry=storage.load().map_err(|e|e.code())?;
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"Clock unavailable")?.as_secs();
    if expire_humans(&mut registry,now) {storage.save(&registry,false,false,true).map_err(|e|e.code())?;}
    if action=="list" && values.len()==1 && !confirm {
        let rows:Vec<_>=registry.sessions.iter().flat_map(|r|r.human_requests.iter().map(move |request|
            json!({"client":hex(&r.client),"session_id":hex(&r.owner),"request":request}))).collect();
        println!("{}",json!({"requests":rows,"executes":false}));
        return Ok(());
    }
    if action!="resolve" || values.len()!=5 || !confirm {return Err(USAGE.into());}
    let client=values.get("--client").ok_or(USAGE)?;
    let session=values.get("--session").ok_or(USAGE)?;
    let id=values.get("--id").ok_or(USAGE)?;
    let decision=human::RequestState::operator(values.get("--decision").ok_or(USAGE)?).map_err(|e|e.code())?;
    let record=registry.sessions.iter_mut().find(|r|hex(&r.client)==*client && hex(&r.owner)==*session).ok_or("SESSION_ACCESS_DENIED")?;
    if record.revoked_at.is_some() { return Err(Error::Revoked.code().into()); }
    let request=record.human_requests.iter_mut().find(|r|r.id==*id).ok_or("SESSION_ACCESS_DENIED")?;
    request.resolve(decision,now,uid).map_err(|e|e.code())?;
    storage.save(&registry,false,false,true).map_err(|e|e.code())?;
    println!("{}",json!({"id":id,"state":decision,"executes":false}));
    Ok(())
}

#[cfg(test)]
mod plan_tests {
    use super::*;

    #[test]
    fn strict_plan_bounds_and_status() {
        let good = json!({"plan":[{"step":" a ","status":"in_progress"},{"step":"b","status":"pending","details":" c "}]});
        let plan = Plan::parse(&good).unwrap();
        assert_eq!(serde_json::to_value(&plan).unwrap()["plan"][0]["step"], "a");
        assert_eq!(serde_json::to_value(&plan).unwrap()["plan"][1]["details"], "c");
        for bad in [
            json!({"plan":[{"step":"a","status":"working"}]}),
            json!({"plan":[{"step":"a","status":"in_progress"},{"step":"b","status":"in_progress"}]}),
            json!({"plan":[{"step":" ","status":"pending"}]}),
            json!({"plan":[{"step":"a","status":"pending","details":null}]}),
            json!({"plan":[],"session_id":"foreign"}),
            json!({"plan":[{"step":"a".repeat(161),"status":"pending"}]}),
            json!({"plan":(0..7).map(|_|json!({"step":"a","status":"pending","details":"x".repeat(2000)})).collect::<Vec<_>>()})
        ] {
            assert!(matches!(Plan::parse(&bad),Err(Error::InvalidArguments)), "{bad}");
        }
        assert!(Plan::parse(&json!({"plan":[]})).is_ok());
    }

    #[test]
    fn usage_counts_utf8_json_bytes() {
        let mut usage=Usage::default();
        usage.admission(json_bytes(&json!({"x":"é"})).unwrap()).unwrap();
        usage.result(json_bytes(&json!("ok")).unwrap()).unwrap();
        assert_eq!((usage.tool_calls,usage.argument_bytes,usage.result_bytes,usage.recorded_results),(1,10,4,1));
        usage.tool_calls=u64::MAX;
        assert!(matches!(usage.admission(1), Err(Error::Capacity)));
    }
}
