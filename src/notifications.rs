//! Opt-in phone delivery and local operator controls.
mod delivery;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use hyper::Uri;
use mcp_gateway::platform::private_store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::{admission::Configuration, operator::PolicyFile, unix_seconds};
use crate::tools::{provider_sessions, registry::Tool};

const COOLDOWN: u64 = 120;
const HOURLY_CAP: usize = 20;
const HOUR: u64 = 3600;
const USAGE: &str = "Usage: veyl notifications status [--config PATH] | configure --confirm [--config PATH] (settings JSON from stdin) | test --confirm [--config PATH] | remote status|pause|resume|stop|deny [ID [REVISION]] --confirm [--config PATH]";
static ACTIVE_DELIVERIES: AtomicUsize = AtomicUsize::new(0);
static LAST_OPERATOR_ACTIVITY: AtomicU64 = AtomicU64::new(0);

#[derive(Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    enabled: bool,
    privacy_redaction: bool,
    quiet_hours: QuietHours,
    ntfy: Ntfy,
    telegram: Telegram,
    needs_you: bool,
    failures: bool,
    finished_after_minutes: Option<u32>,
    only_when_away: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            privacy_redaction: true,
            quiet_hours: QuietHours::default(),
            ntfy: Ntfy::default(),
            telegram: Telegram::default(),
            needs_you: true,
            failures: true,
            finished_after_minutes: Some(5),
            only_when_away: false,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct QuietHours {
    enabled: bool,
    start: String,
    end: String,
}

impl Default for QuietHours {
    fn default() -> Self {
        Self {
            enabled: false,
            start: "22:00".into(),
            end: "07:00".into(),
        }
    }
}

impl QuietHours {
    fn parse(value: &str) -> Result<jiff::civil::Time, &'static str> {
        if value.len() == 5
            && value.as_bytes()[2] == b':'
            && value
                .bytes()
                .enumerate()
                .all(|(i, b)| i == 2 || b.is_ascii_digit())
        {
            value
                .parse()
                .map_err(|_| "NOTIFICATIONS_INVALID_QUIET_HOURS")
        } else {
            Err("NOTIFICATIONS_INVALID_QUIET_HOURS")
        }
    }

    fn contains(&self, now: jiff::civil::Time) -> Result<bool, &'static str> {
        let (start, end) = (Self::parse(&self.start)?, Self::parse(&self.end)?);
        Ok(self.enabled
            && if start < end {
                start <= now && now < end
            } else {
                now >= start || now < end
            })
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Ntfy {
    enabled: bool,
    server: String,
    topic: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Telegram {
    enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    chat_id: Option<i64>,
}

impl Settings {
    fn validate(&self) -> Result<(), &'static str> {
        QuietHours::parse(&self.quiet_hours.start)?;
        QuietHours::parse(&self.quiet_hours.end)?;
        let ntfy = &self.ntfy;
        if ntfy.server.len() > 512
            || ntfy.topic.len() > 64
            || !ntfy
                .topic
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || ntfy.enabled && (ntfy.server.is_empty() || ntfy.topic.is_empty())
            || ntfy.token.as_ref().is_some_and(|s| !valid_token(s))
            || self.telegram.token.as_ref().is_some_and(|s| {
                !valid_token(s)
                    || !s.split_once(':').is_some_and(|(id, key)| {
                        !id.is_empty()
                            && id.bytes().all(|b| b.is_ascii_digit())
                            && !key.is_empty()
                            && key
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    })
            })
            || self.telegram.enabled
                && (self.telegram.token.is_none() || self.telegram.chat_id.is_none_or(|id| id == 0))
            || self
                .finished_after_minutes
                .is_some_and(|minutes| minutes > 1440)
        {
            return Err("NOTIFICATIONS_INVALID_SETTINGS");
        }
        if !ntfy.server.is_empty() {
            delivery::server(&ntfy.server, ntfy.token.is_some())?;
        }
        Ok(())
    }

    fn view(&self) -> Value {
        json!({
            "enabled": self.enabled, "privacy_redaction": self.privacy_redaction,
            "quiet_hours": self.quiet_hours,
            "ntfy": {"enabled": self.ntfy.enabled, "server": self.ntfy.server,
                     "topic": self.ntfy.topic, "has_token": self.ntfy.token.is_some()},
            "telegram": {"enabled": self.telegram.enabled, "has_token": self.telegram.token.is_some()},
            "needs_you": self.needs_you, "failures": self.failures,
            "finished_after_minutes": self.finished_after_minutes,
            "only_when_away": self.only_when_away
        })
    }
}

fn valid_token(token: &str) -> bool {
    !token.is_empty() && token.len() <= 512 && token.bytes().all(|b| b.is_ascii_graphic())
}

#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    NeedsYou,
    Failure,
    Finished,
    Test,
}

impl Kind {
    fn notice(self) -> &'static str {
        match self {
            Self::NeedsYou => "A Veyl session needs your attention.",
            Self::Failure => "A Veyl operation failed.",
            Self::Finished => "A Veyl operation finished.",
            Self::Test => "Veyl notification delivery works.",
        }
    }
}

pub(crate) struct Event {
    pub kind: Kind,
    pub session: String,
    pub elapsed: Option<u64>,
    pub detail: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Sent {
    kind: Kind,
    session: String,
    at: u64,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    settings: Settings,
    recent: Vec<Sent>,
    sent: u64,
    failed: u64,
    last_status: Option<String>,
}

impl State {
    fn open(config: &Path) -> Result<(Store, Self), String> {
        let start = Instant::now();
        let store = loop {
            match Store::open_notifications(config) {
                Err(error)
                    if error == "State in use or lock unavailable"
                        && start.elapsed() < Duration::from_secs(6) =>
                {
                    std::thread::sleep(Duration::from_millis(25));
                }
                result => break result?,
            }
        };
        let state = store
            .read_optional()?
            .map(serde_json::from_value::<Self>)
            .transpose()
            .map_err(|_| "NOTIFICATIONS_INVALID_STATE")?
            .unwrap_or_default();
        state.settings.validate()?;
        Ok((store, state))
    }

    fn save(&self, store: &Store) -> Result<(), String> {
        store.write(
            &serde_json::to_value(self).map_err(|_| "NOTIFICATIONS_INVALID_STATE")?,
            false,
        )
    }

    fn view(&self) -> Value {
        let now = unix_seconds();
        json!({
            "settings": self.settings.view(),
            "quiet_hours": self.settings.quiet_hours,
            "privacy_redaction": self.settings.privacy_redaction,
            "delivery": {"sent": self.sent, "failed": self.failed,
                "last_status": self.last_status, "hourly_cap": HOURLY_CAP,
                "cooldown_seconds": COOLDOWN,
                "sent_last_hour": self.recent.iter().filter(|s| now.saturating_sub(s.at) < HOUR).count()}
        })
    }

    fn skip(&self, event: &Event, now: u64) -> Result<Option<&'static str>, String> {
        let s = &self.settings;
        if event.kind == Kind::Test {
            return Ok(None);
        }
        let result = if !s.enabled || !(s.ntfy.enabled || s.telegram.enabled) {
            "off"
        } else if (event.kind == Kind::NeedsYou && !s.needs_you)
            || (event.kind == Kind::Failure && !s.failures)
            || (event.kind == Kind::Finished && s.finished_after_minutes.is_none())
        {
            "kind_off"
        } else if event.kind == Kind::Finished
            && s.finished_after_minutes.is_some_and(|minutes| {
                minutes != 0
                    && event
                        .elapsed
                        .is_none_or(|elapsed| elapsed < u64::from(minutes) * 60)
            })
        {
            "short_turn"
        } else if s.quiet_hours.contains(jiff::Zoned::now().time())? {
            "quiet_hours"
        } else if s.only_when_away && operator_active(now) {
            "operator_active"
        } else if self.recent.iter().any(|sent| {
            sent.kind == event.kind
                && sent.session == event.session
                && now.saturating_sub(sent.at) < COOLDOWN
        }) {
            "cooldown"
        } else if self.recent.len() >= HOURLY_CAP {
            "hourly_cap"
        } else {
            return Ok(None);
        };
        Ok(Some(result))
    }
}

fn operator_active(now: u64) -> bool {
    let idle = || -> Option<bool> {
        let mut query = Command::new("/usr/bin/loginctl")
            .args([
                "show-user",
                &rustix::process::geteuid().as_raw().to_string(),
                "--property=IdleHint",
                "--value",
                "--no-pager",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            if query.try_wait().ok()?.is_some() {
                let output = query.wait_with_output().ok()?;
                return match output.stdout.as_slice() {
                    b"yes\n" if output.status.success() => Some(true),
                    b"no\n" if output.status.success() => Some(false),
                    _ => None,
                };
            }
            if Instant::now() >= deadline {
                let _ = query.kill();
                let _ = query.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    };
    idle().map_or_else(
        || now.saturating_sub(LAST_OPERATOR_ACTIVITY.load(Ordering::Relaxed)) < 300,
        |idle| !idle,
    )
}

pub(crate) fn note_local_activity() {
    LAST_OPERATOR_ACTIVITY.store(unix_seconds(), Ordering::Relaxed);
}

fn configured(config: &Path) -> bool {
    config.file_name().is_some_and(|name| {
        let mut dir = std::ffi::OsString::from(".");
        dir.push(name);
        dir.push(".notifications");
        config
            .with_file_name(dir)
            .join("notifications.json")
            .is_file()
    })
}

pub(crate) fn deliver_before_exit(config: &Path, event: Event) {
    if configured(config) {
        let _ = deliver(config, event);
    }
}

pub(crate) fn enqueue(config: &Path, event: Event) {
    // Ordinary disabled installations have no notification directory.
    if !configured(config) {
        return;
    }
    if ACTIVE_DELIVERIES
        .try_update(Ordering::AcqRel, Ordering::Acquire, |active| {
            (active < 8).then_some(active + 1)
        })
        .is_err()
    {
        return;
    }
    let config = config.to_owned();
    if std::thread::Builder::new()
        .name("veyl-notification".into())
        .spawn(move || {
            let _ = deliver(&config, event);
            ACTIVE_DELIVERIES.fetch_sub(1, Ordering::Release);
        })
        .is_err()
    {
        ACTIVE_DELIVERIES.fetch_sub(1, Ordering::Release);
    }
}

pub(crate) fn deliver(config: &Path, event: Event) -> Result<Value, String> {
    let (store, mut state) = State::open(config)?;
    let now = unix_seconds();
    state
        .recent
        .retain(|sent| now.saturating_sub(sent.at) < HOUR);
    let status = if let Some(reason) = state.skip(&event, now)? {
        reason
    } else {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "NOTIFICATIONS_DELIVERY_UNAVAILABLE")?;
        let settings = &state.settings;
        let mut message = event.kind.notice().to_owned();
        if !settings.privacy_redaction
            && let Some(detail) = &event.detail
        {
            let mut detail = detail.clone();
            for token in [
                settings.ntfy.token.as_deref(),
                settings.telegram.token.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                detail = detail.replace(token, "[redacted]");
            }
            message.push(' ');
            message.extend(
                detail
                    .chars()
                    .take(240)
                    .map(|c| if c.is_control() { ' ' } else { c }),
            );
        }
        let delivered = runtime.block_on(async {
            let mut sent = false;
            if settings.ntfy.enabled || event.kind == Kind::Test && !settings.ntfy.topic.is_empty() {
                let target = delivery::server(&settings.ntfy.server, settings.ntfy.token.is_some())?;
                let body = json!({"topic":settings.ntfy.topic,"title":"Veyl","message":message,
                    "priority": if matches!(event.kind, Kind::Failure | Kind::NeedsYou) { 4 } else { 3 }});
                sent = delivery::post(target, settings.ntfy.token.as_deref(), body.to_string()).await;
            }
            if settings.telegram.enabled
                && let (Some(token), Some(chat_id)) = (&settings.telegram.token, settings.telegram.chat_id)
            {
                let target: Uri = format!("https://api.telegram.org/bot{token}/sendMessage").parse()
                    .map_err(|_| "NOTIFICATIONS_INVALID_SETTINGS")?;
                sent |= delivery::post(target, None, json!({"chat_id":chat_id,"text":message}).to_string()).await;
            }
            Ok::<_, &'static str>(sent)
        })?;
        if delivered {
            state.sent = state.sent.saturating_add(1);
            if event.kind != Kind::Test {
                state.recent.push(Sent {
                    kind: event.kind,
                    session: event.session,
                    at: unix_seconds(),
                });
            }
            "sent"
        } else {
            state.failed = state.failed.saturating_add(1);
            "delivery_failed"
        }
    };
    if status != "off" {
        state.last_status = Some(status.to_owned());
        state.save(&store)?;
    }
    if status == "delivery_failed" && event.kind == Kind::Test {
        return Err("NOTIFICATIONS_DELIVERY_FAILED".into());
    }
    Ok(json!({"status": status}))
}

fn status(config: &Path) -> Result<Value, String> {
    let (lock, state) = State::open(config)?;
    let mut result = state.view();
    drop(lock);
    result["pending_human_requests"] = json!(provider_sessions::list_human_requests_summary(
        config,
        unix_seconds()
    )?);
    Ok(result)
}

fn configure(config: &Path, patch: &Value) -> Result<Value, String> {
    let (store, mut state) = State::open(config)?;
    let mut settings =
        serde_json::to_value(&state.settings).map_err(|_| "NOTIFICATIONS_INVALID_STATE")?;
    let fields = patch.as_object().ok_or("NOTIFICATIONS_INVALID_SETTINGS")?;
    for (name, value) in fields {
        if matches!(name.as_str(), "ntfy" | "quiet_hours" | "telegram") {
            let section = settings[name]
                .as_object_mut()
                .ok_or("NOTIFICATIONS_INVALID_SETTINGS")?;
            section.extend(
                value
                    .as_object()
                    .ok_or("NOTIFICATIONS_INVALID_SETTINGS")?
                    .clone(),
            );
        } else {
            settings[name] = value.clone();
        }
    }
    state.settings =
        serde_json::from_value(settings).map_err(|_| "NOTIFICATIONS_INVALID_SETTINGS")?;
    state.settings.validate()?;
    state.save(&store)?;
    Ok(state.view())
}

pub(crate) fn get(config: &Path) -> Result<Value, String> {
    status(config)
}

pub(crate) fn action(
    config: &Path,
    settings: &Configuration,
    data: Value,
    jobs: Option<&crate::jobs::Jobs>,
) -> Result<Value, String> {
    if data["confirm"] != true {
        return Err("NOTIFICATIONS_CONFIRM_REQUIRED".into());
    }
    let fields = data.as_object().ok_or("NOTIFICATIONS_INVALID_ACTION")?;
    let action = data["action"].as_str();
    let command = if action == Some("remote") {
        data["command"].as_str()
    } else {
        action
    };
    let command_fields: &[&str] = match command {
        Some("configure") if action == command => &["settings"],
        Some("test") if action == command => &[],
        Some("status") => &["goal_id"],
        Some("pause" | "resume" | "stop") => &["goal_id", "revision"],
        Some("deny") => &["request_id", "client", "session_id"],
        _ => return Err("NOTIFICATIONS_INVALID_ACTION".into()),
    };
    if fields.keys().any(|key| {
        !matches!(key.as_str(), "action" | "confirm")
            && !(key == "command" && action == Some("remote"))
            && !command_fields.contains(&key.as_str())
    }) {
        return Err("NOTIFICATIONS_INVALID_ACTION".into());
    }
    match action {
        Some("configure") => configure(config, &data["settings"]),
        Some("test") => deliver(
            config,
            Event {
                kind: Kind::Test,
                session: String::new(),
                elapsed: None,
                detail: None,
            },
        ),
        Some("remote") => remote(config, settings, &data, data["command"].as_str(), jobs),
        Some(cmd @ ("status" | "pause" | "resume" | "stop" | "deny")) => {
            remote(config, settings, &data, Some(cmd), jobs)
        }
        _ => Err("NOTIFICATIONS_INVALID_ACTION".into()),
    }
}

fn remote(
    config: &Path,
    settings: &Configuration,
    data: &Value,
    command: Option<&str>,
    jobs: Option<&crate::jobs::Jobs>,
) -> Result<Value, String> {
    let id = data["goal_id"].as_str();
    let tool = match command {
        Some("status") if id.is_none() => return status(config),
        Some("status") => Tool::GoalGet,
        Some("pause") => Tool::GoalPause,
        Some("resume") => Tool::GoalResume,
        Some("stop") => Tool::GoalCancel,
        Some("deny") => {
            let request = data["request_id"]
                .as_str()
                .ok_or("NOTIFICATIONS_REQUEST_REQUIRED")?;
            let optional_scope = |key: &str| match data.get(key) {
                None => Ok(None),
                Some(value) => value
                    .as_str()
                    .map(Some)
                    .ok_or("NOTIFICATIONS_INVALID_SCOPE"),
            };
            return provider_sessions::deny_human_request_remote(
                config,
                request,
                optional_scope("client")?,
                optional_scope("session_id")?,
                unix_seconds(),
                rustix::process::geteuid().as_raw(),
            );
        }
        _ => return Err("NOTIFICATIONS_INVALID_ACTION".into()),
    };
    let id = id.ok_or("NOTIFICATIONS_GOAL_REQUIRED")?;
    let args = if tool == Tool::GoalGet {
        json!({"goal_id": id})
    } else {
        let revision = data["revision"]
            .as_u64()
            .ok_or("NOTIFICATIONS_REVISION_REQUIRED")?;
        json!({"goal_id": id, "revision": revision})
    };
    let result = crate::goals::operator_call(config, settings, None, tool, args)?;
    if matches!(tool, Tool::GoalPause | Tool::GoalCancel)
        && result["execution"]["active"].is_object()
    {
        if let Some(jobs) = jobs {
            crate::goals::stop_active_runner(jobs, tool, &result)?;
        } else {
            let (path, profiles) = settings
                .jobs
                .as_ref()
                .ok_or("NOTIFICATIONS_JOBS_UNAVAILABLE")?;
            let audit = settings
                .audit_log
                .as_ref()
                .ok_or("NOTIFICATIONS_JOBS_UNAVAILABLE")?;
            let jobs =
                crate::jobs::Jobs::open(path, profiles.clone(), audit, settings.audit_limits)?;
            crate::goals::stop_active_runner(&jobs, tool, &result)?;
        }
    }
    Ok(json!({"goal_id":result["id"],"revision":result["revision"],"state":result["state"]}))
}

pub(crate) fn cli(args: &[String]) -> Result<(), String> {
    let (command, args) = args.split_first().ok_or(USAGE)?;
    if matches!(command.as_str(), "help" | "--help") && args.is_empty() {
        println!("{USAGE}");
        return Ok(());
    }
    let mut config = None;
    let mut confirm = false;
    let mut positionals = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" if config.is_none() => {
                config = Some(PathBuf::from(args.next().ok_or(USAGE)?))
            }
            "--confirm" if !confirm => confirm = true,
            value if !value.starts_with('-') => positionals.push(value),
            _ => return Err(USAGE.into()),
        }
    }
    let config = match config {
        Some(config) => config,
        None => {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or("NOTIFICATIONS_CONFIG_REQUIRED")?;
            crate::unified::config_path(&home)
        }
    };
    if command != "status" && !confirm {
        return Err("NOTIFICATIONS_CONFIRM_REQUIRED".into());
    }
    let uid = rustix::process::geteuid().as_raw();
    if uid == 0 || rustix::process::getuid().as_raw() != uid {
        return Err("NOTIFICATIONS_LOCAL_OPERATOR_REQUIRED".into());
    }
    let policy = PolicyFile::try_admit(&config).map_err(|_| "NOTIFICATIONS_POLICY_UNAVAILABLE")?;
    let settings = policy
        .snapshot()
        .map_err(|_| "NOTIFICATIONS_POLICY_UNAVAILABLE")?;
    let data = match (command.as_str(), positionals.as_slice()) {
        ("status", []) => {
            println!("{}", get(&config)?);
            return Ok(());
        }
        ("test", []) => json!({"action":"test","confirm":true}),
        ("configure", []) => {
            let mut bytes = Vec::new();
            std::io::stdin()
                .take(8193)
                .read_to_end(&mut bytes)
                .map_err(|_| "NOTIFICATIONS_INVALID_SETTINGS")?;
            if bytes.len() > 8192 {
                return Err("NOTIFICATIONS_INVALID_SETTINGS".into());
            }
            let fields = crate::http::operator::parse_unique_json(&bytes)
                .map_err(|_| "NOTIFICATIONS_INVALID_SETTINGS")?;
            json!({"action":"configure","confirm":true,"settings":fields})
        }
        ("remote", ["status"]) => json!({"action":"status","confirm":true}),
        ("remote", ["status", id]) => json!({"action":"status","confirm":true,"goal_id":id}),
        ("remote", ["deny", id]) => json!({"action":"deny","confirm":true,"request_id":id}),
        ("remote", [cmd @ ("pause" | "resume" | "stop"), id, revision]) => {
            let revision = revision
                .parse::<u64>()
                .map_err(|_| "NOTIFICATIONS_REVISION_REQUIRED")?;
            json!({"action":cmd,"confirm":true,"goal_id":id,"revision":revision})
        }
        _ => return Err(USAGE.into()),
    };
    println!("{}", action(&config, &settings, data, None)?);
    Ok(())
}
