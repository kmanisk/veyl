//! Dedicated ephemeral command custody. No durable job-store entries.
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use mcp_gateway::security::audit::AuditPhase;
use crate::tools::{mutation::MutationAudit, registry::tool_text};
use crate::upstream::Cancellation;
use super::{JobRoot, Jobs, cos_worker::{self, Exit, Launch}, invalid, logs, process};

const MAX_SESSIONS: usize = 32;
const PER_CLIENT: usize = 4;
const IDLE: Duration = Duration::from_secs(30);
const MAX_OUTPUT: usize = 1024 * 1024;

type Result<T> = std::result::Result<T, &'static str>;
const UNAVAILABLE: &str = "EXEC_SESSION_UNAVAILABLE";
const BAD_ARGS: &str = "INVALID_ARGUMENTS";
const FAILED: &str = "EXEC_UNAVAILABLE";

pub(crate) fn error(code: &'static str) -> Value {
    tool_text(true, &json!({"code":code,"message":match code {
        UNAVAILABLE => "Command session is unavailable; do not rerun solely because its ID is unavailable",
        "EXEC_SESSION_OWNER_MISMATCH" => "Command session belongs to another caller",
        "EXEC_INPUT_BUSY" => "Previous input has not been delivered",
        "EXEC_SESSION_BUSY" => "Another call is polling this session",
        "EXEC_STDIN_CLOSED" => "Non-PTY command stdin is closed; use tty=true for interactive input",
        "PATH_DENIED" => "Working directory is outside the approved descriptor-contained workspace",
        "EXEC_CAPACITY" => "Command session capacity reached",
        "EXEC_CANCELLED" => "Command request cancelled before launch",
        "PROVIDER_TURN_UNVERIFIED" => "Verified provider turn required",
        "PROVIDER_CAPTURE_FAILED" => "Durable pre-turn capture unavailable",
        BAD_ARGS => "Invalid command arguments",
        _ => "Command execution or supervision unavailable",
    }}).to_string())
}

#[derive(Clone)]
pub(crate) struct Owner {
    pub client: String,
    pub transport: String,
    pub turn: Option<[u8; 32]>,
    pub fence_owner: Option<[u8; 32]>,
    pub revision: [u8; 32],
}

impl Owner {
    fn same(&self, other: &Self) -> bool {
        self.client == other.client && self.transport == other.transport &&
            self.turn == other.turn && self.fence_owner == other.fence_owner && self.revision == other.revision
    }
}

pub(crate) struct Prepared {
    launch: Launch,
    yield_ms: u64,
    output_cap: usize,
}

fn integer(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_f64().filter(|n| n.is_finite() && *n >= 0.0 &&
        *n <= u32::MAX as f64 && n.fract() == 0.0).map(|n| n as u64))
}

fn number(args: &serde_json::Map<String, Value>, key: &str, default: u64) -> Result<u64> {
    match args.get(key) {
        None => Ok(default),
        Some(v) => integer(v).filter(|n| *n <= u32::MAX as u64).ok_or(BAD_ARGS),
    }
}

fn shell_quote(s: &str) -> String {
    let mut result = String::with_capacity(s.len() + 2);
    result.push('\'');
    for part in s.split_inclusive('\'') {
        if let Some(prefix) = part.strip_suffix('\'') {
            result.push_str(prefix);
            result.push_str("'\\''");
        } else { result.push_str(part); }
    }
    result.push('\'');
    result
}

impl Prepared {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn parse(args: Option<&Value>, root: &JobRoot, runtime: u64, cpu: u64,
        memory: u64, output: usize, expires_at: u64) -> Result<Self> {
        let a = args.and_then(Value::as_object).ok_or(BAD_ARGS)?;
        if a.keys().any(|key| !matches!(key.as_str(),
            "cmd" | "cmds" | "workdir" | "tty" | "yield_time_ms" | "max_output_tokens" | "shell" | "login")) {
            return Err(BAD_ARGS);
        }
        let shell = match a.get("shell") {
            None => "/usr/bin/bash",
            Some(Value::String(s)) => match s.as_str() {
                "bash" | "/bin/bash" | "/usr/bin/bash" => "/usr/bin/bash",
                "sh" | "/bin/sh" | "/usr/bin/sh" => "/usr/bin/sh",
                _ => return Err("SHELL_NOT_FOUND"),
            },
            _ => return Err(BAD_ARGS),
        };
        let boolean = |key: &str, default: bool| -> Result<bool> {
            match a.get(key) { None => Ok(default), Some(v) => v.as_bool().ok_or(BAD_ARGS) }
        };
        let script = match (a.get("cmd"), a.get("cmds")) {
            (Some(Value::String(s)), None) => s.clone(),
            (None, Some(Value::Array(commands))) if (1..=20).contains(&commands.len()) => {
                let mut script = String::from("veyl_rc=0\n");
                for command in commands {
                    let s = command.as_str().ok_or(BAD_ARGS)?;
                    if s.len() > cos_worker::MAX_COMMAND || s.contains('\0') { return Err(BAD_ARGS); }
                    script.push_str(shell);
                    script.push_str(" -c ");
                    script.push_str(&shell_quote(s));
                    script.push_str("\nveyl_code=$?; if [ \"$veyl_rc\" -eq 0 ]; then veyl_rc=$veyl_code; fi\n");
                    if script.len() > cos_worker::MAX_COMMAND { return Err(BAD_ARGS); }
                }
                script.push_str("exit \"$veyl_rc\"\n");
                script
            }
            _ => return Err(BAD_ARGS),
        };
        if script.len() > cos_worker::MAX_COMMAND || script.contains('\0') { return Err(BAD_ARGS); }
        let workdir = match a.get("workdir") { None => ".", Some(v) => v.as_str().ok_or(BAD_ARGS)? };
        let cwd = cos_worker::relative_cwd(root.identity(), workdir).map_err(|_| "PATH_DENIED")?;
        let yield_ms = number(a, "yield_time_ms", 10_000)?.clamp(250, 30_000);
        let _ = number(a, "max_output_tokens", 10_000)?; // CoS deliberately ignores this field.
        let wall_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| FAILED)?.as_millis();
        let remaining = u128::from(expires_at) * 1000;
        // Reserve a small margin for pre-spawn checking and scheduler jitter.
        let remaining = remaining.checked_sub(wall_ms + 250).ok_or("PROVIDER_TURN_UNVERIFIED")?;
        let budget = (runtime.min(300).saturating_mul(1000)).min(remaining.min(u64::MAX as u128) as u64);
        if budget < 100 || cpu == 0 || memory == 0 || output == 0 { return Err(FAILED); }
        Ok(Self {
            launch: Launch { root: root.identity().clone(), policy: PathBuf::new(), cwd, shell: shell.to_owned(), script,
                login: boolean("login", true)?, tty: boolean("tty", false)?,
                deadline_ms: cos_worker::monotonic_ms().saturating_add(budget),
                scope_id: super::random_hex().map_err(|_| FAILED)?, cpu, memory },
            yield_ms, output_cap: output.min(MAX_OUTPUT),
        })
    }
}

pub(crate) struct Input<'a> { pub id: i32, pub chars: &'a str, pub yield_ms: u64 }
impl<'a> Input<'a> {
    pub(crate) fn parse(args: Option<&'a Value>) -> Result<Self> {
        let a = args.and_then(Value::as_object).ok_or(BAD_ARGS)?;
        if a.keys().any(|key| !matches!(key.as_str(),
            "session_id" | "chars" | "yield_time_ms" | "max_output_tokens")) { return Err(BAD_ARGS); }
        let id = a.get("session_id").and_then(|v| v.as_i64().and_then(|n| i32::try_from(n).ok())
            .or_else(|| v.as_f64().filter(|n| n.is_finite() && n.fract()==0.0 &&
                *n >= i32::MIN as f64 && *n <= i32::MAX as f64).map(|n| n as i32))).ok_or(BAD_ARGS)?;
        let chars = match a.get("chars") { None => "", Some(v) => v.as_str().ok_or(BAD_ARGS)? };
        if chars.len() > cos_worker::MAX_INPUT { return Err(BAD_ARGS); }
        let _ = number(a, "max_output_tokens", 10_000)?;
        let yield_ms = number(a, "yield_time_ms", 250)?.clamp(if chars.is_empty() { 5000 } else { 250 }, 30_000);
        Ok(Self { id, chars, yield_ms })
    }
}

struct Capture {
    bytes: Vec<u8>,
    observed: u64,
}
impl Capture {
    fn new() -> Self { Self { bytes: Vec::new(), observed: 0 } }
    fn append(&mut self, input: &[u8], cap: usize) {
        self.observed = self.observed.saturating_add(input.len() as u64);
        let retain = cap.saturating_sub(self.bytes.len()).min(input.len());
        self.bytes.extend_from_slice(&input[..retain]);
    }
    fn take(&mut self) -> (String, u64) {
        let omitted = self.observed.saturating_sub(self.bytes.len() as u64);
        self.observed = 0;
        // Keep allocation bounded; lossy conversion has at most 3x expansion.
        (String::from_utf8_lossy(&std::mem::take(&mut self.bytes)).into_owned(), omitted)
    }
}

struct Completion { exit: Exit, integrity: &'static str, audit_ok: bool }
struct Shared {
    stdout: Capture,
    stderr: Capture,
    input: Option<Vec<u8>>,
    input_busy: bool,
    stop: bool,
    last_poll: Instant,
    polling: bool,
    consumed: bool,
    uncertain: bool,
    request: String,
    completion: Option<Completion>,
}
impl Shared {
    fn new(request: String) -> Self {
        Self { stdout: Capture::new(), stderr: Capture::new(), input: None, input_busy: false,
            stop: false, last_poll: Instant::now(), polling: false, consumed: false, uncertain: false,
            request, completion: None }
    }
}

struct Session {
    id: i32,
    owner: Owner,
    root: PathBuf,
    tty: bool,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    worker: Mutex<Option<JoinHandle<()>>>,
}
impl Session {
    fn stop(&self) -> bool {
        if let Ok(mut s) = self.shared.0.lock() { s.stop = true; self.shared.1.notify_all(); }
        self.worker.lock().is_ok_and(|mut worker| worker.take().is_none_or(|t| t.join().is_ok()))
            && self.shared.0.lock().is_ok_and(|s| !s.uncertain)
    }
    fn prune(&self) -> bool {
        self.shared.0.lock().is_ok_and(|s| !s.uncertain && (s.consumed ||
            s.completion.is_some() && s.last_poll.elapsed() >= IDLE))
    }
    fn response(&self, chars: &str, ms: u64, request: &str, cancellation: Option<&Cancellation>) -> Result<Value> {
        let start = Instant::now();
        let mut state = self.shared.0.lock().map_err(|_| FAILED)?;
        if state.consumed || state.last_poll.elapsed() >= IDLE { return Err(UNAVAILABLE); }
        if state.polling { return Err("EXEC_SESSION_BUSY"); }
        if cancellation.is_some_and(|c| c.check().is_err()) {
            state.stop = true;
        } else if !chars.is_empty() {
            if state.completion.is_some() || state.stop { return Err(UNAVAILABLE); }
            if chars == "\u{3}" { state.stop = true; }
            else {
                if !self.tty { return Err("EXEC_STDIN_CLOSED"); }
                if state.input_busy { return Err("EXEC_INPUT_BUSY"); }
                state.input_busy = true;
                state.input = Some(chars.as_bytes().to_vec());
            }
        }
        state.polling = true;
        state.request = request.to_owned();
        state.last_poll = start;
        let deadline = start + Duration::from_millis(ms);
        let mut cancel_deadline = None;
        while state.completion.is_none() {
            if cancellation.is_some_and(|c| c.check().is_err()) {
                state.stop = true;
                cancel_deadline.get_or_insert_with(|| Instant::now() + Duration::from_secs(4));
            }
            let remaining = cancel_deadline.unwrap_or(deadline).saturating_duration_since(Instant::now());
            if remaining.is_zero() { break; }
            (state, _) = self.shared.1.wait_timeout(state, remaining.min(Duration::from_millis(25))).map_err(|_| FAILED)?;
        }
        state.polling = false;
        state.last_poll = Instant::now();
        if cancel_deadline.is_some() && state.completion.is_none() {
            return Err("EXEC_OUTCOME_UNCERTAIN");
        }
        let (stdout, stdout_omitted) = state.stdout.take();
        let (stderr, stderr_omitted) = state.stderr.take();
        let mut output = String::with_capacity(stdout.len() + stderr.len() + 64);
        output.push_str(&stdout); output.push_str(&stderr);
        let omitted = stdout_omitted.saturating_add(stderr_omitted);
        if omitted > 0 { use std::fmt::Write; let _ = write!(output,"\n... {omitted} bytes omitted ..."); }
        let id = super::random_hex().map_err(|_| FAILED)?;
        let mut body = json!({"chunk_id":&id[..6],"wall_time_seconds":start.elapsed().as_secs_f64(),
            "output":output,"stdout":stdout,"stderr":stderr,
            "stdout_truncated":stdout_omitted>0,"stderr_truncated":stderr_omitted>0,
            "output_truncated":omitted>0,"output_omitted_bytes":omitted});
        let mut is_error = false;
        if let Some(completion) = state.completion.take() {
            state.consumed = true;
            if let Some(code) = completion.exit.code { body["exit_code"] = json!(code); }
            body["signal"] = json!(completion.exit.signal);
            body["termination_reason"] = json!(completion.exit.reason);
            is_error = state.uncertain;
            body["git_integrity"] = json!(completion.integrity);
            if completion.integrity != "unchanged" {
                body["supplemental_context"] = json!("Git metadata changed or could not be verified. Whole-project checkpoint recovery does not restore Git metadata.");
            }
            if !completion.audit_ok { return Err("EXEC_OUTCOME_UNCERTAIN"); }
        } else {
            body["session_id"] = json!(self.id);
        }
        let text = body["output"].as_str().unwrap_or_default();
        Ok(json!({"content":[{"type":"text","text":text}],"structuredContent":body,"isError":is_error}))
    }
}
impl Drop for Session { fn drop(&mut self) { let _ = self.stop(); } }

struct Running {
    child: Child,
    control: UnixStream,
    waited: bool,
    _lifetime: std::os::fd::OwnedFd,
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.control.shutdown(Shutdown::Both);
        if !self.waited {
            let until = Instant::now() + Duration::from_secs(3);
            loop {
                match self.child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < until => thread::sleep(process::TICK),
                    _ => { let _ = self.child.kill(); let _ = self.child.wait(); break; }
                }
            }
        }
    }
}

fn drain(pipe: &mut impl Read, capture: &mut Capture, cap: usize) -> io::Result<bool> {
    let mut buf = [0; 8192];
    for _ in 0..8 {
        match pipe.read(&mut buf) {
            Ok(0) => return Ok(true),
            Ok(n) => capture.append(&buf[..n], cap),
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}

struct Monitor {
    owner: Owner,
    root: super::config::RootIdentity,
    before: [u8; 32],
    policy: PathBuf,
    audit: Arc<MutationAudit>,
    cap: usize,
    deadline: u64,
}
impl Monitor {
    fn run(self, mut child: Running, shared: Arc<(Mutex<Shared>, Condvar)>) {
        let result = self.supervise(&mut child, &shared.0).unwrap_or(Exit {
            code: None, signal: None, reason: "uncertain".into(),
        });
        // Drop joins the scope launcher even after an I/O failure. The
        // control socket is closed first so the worker can kill and reap.
        drop(child);
        let integrity = match cos_worker::git_fingerprint(&self.root) {
            Ok(current) if current == self.before => "unchanged",
            Ok(_) => "changed",
            Err(_) => "unverified",
        };
        let phase = if result.reason == "exited" && result.code == Some(0) { AuditPhase::Success }
            else if result.reason == "uncertain" { AuditPhase::Uncertain } else { AuditPhase::Failure };
        let mut audit_ok = true;
        if integrity != "unchanged" {
            audit_ok &= self.audit.record_runtime_mode(&self.owner.client, "cos_exec_git_integrity", "standard", AuditPhase::Uncertain);
        }
        audit_ok &= self.audit.record_activity_mode(&self.owner.client, "cos_exec_command", "standard", phase);
        if let Ok(mut s) = shared.0.lock() {
            s.uncertain = result.reason == "uncertain" || !audit_ok;
            s.completion = Some(Completion { exit: result, integrity, audit_ok });
            shared.1.notify_all();
        }
    }

    fn supervise(&self, child: &mut Running, shared: &Mutex<Shared>) -> io::Result<Exit> {
        let mut stdout = child.child.stdout.take().ok_or_else(invalid)?;
        let mut stderr = child.child.stderr.take().ok_or_else(invalid)?;
        logs::nonblocking(&stdout)?;
        logs::nonblocking(&stderr)?;
        let mut pending = Vec::new();
        let mut sent = 0;
        let mut report = Vec::with_capacity(128);
        let mut stopping = None;
        let mut check_policy = Instant::now();
        loop {
            let mut s = shared.lock().map_err(|_| invalid())?;
            let cap = self.cap / 2;
            drain(&mut stdout, &mut s.stdout, cap)?;
            drain(&mut stderr, &mut s.stderr, self.cap - cap)?;
            if stopping.is_none() && (s.stop || !s.polling && s.last_poll.elapsed() >= IDLE
                || cos_worker::monotonic_ms() >= self.deadline.saturating_add(250)) {
                child.control.shutdown(Shutdown::Write)?;
                stopping = Some(Instant::now() + Duration::from_secs(3));
            }
            if stopping.is_some_and(|deadline| Instant::now() >= deadline) { return Err(invalid()); }
            if stopping.is_none() && pending.is_empty() && let Some(input) = s.input.take() {
                pending = input; sent = 0;
            }
            if stopping.is_none() && !pending.is_empty() {
                match child.control.write(&pending[sent..]) {
                    Ok(0) => return Err(invalid()),
                    Ok(n) => {
                        sent += n;
                        if sent == pending.len() { pending.clear(); s.input_busy = false; }
                    }
                    Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => (),
                    Err(e) => return Err(e),
                }
            }
            drop(s);
            if stopping.is_none() && Instant::now() >= check_policy {
                check_policy = Instant::now() + Duration::from_millis(250);
                if crate::http::operator::PolicyFile::input_snapshot(&self.policy, &self.owner.revision).is_err()
                    || self.root.handle().is_err() || !self.audit.available() {
                    child.control.shutdown(Shutdown::Write)?;
                    stopping = Some(Instant::now() + Duration::from_secs(3));
                }
            }
            let mut buf = [0; 256];
            match child.control.read(&mut buf) {
                Ok(n) => {
                    if report.len() + n > 1024 { return Err(invalid()); }
                    report.extend_from_slice(&buf[..n]);
                }
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => (),
                Err(e) => return Err(e),
            }
            if child.child.try_wait()?.is_some() {
                child.waited = true;
                // Worker reports only after workload and adopted descendants
                // are reaped. Drain the finite remaining pipe data.
                let until = Instant::now() + Duration::from_millis(250);
                loop {
                    let mut s = shared.lock().map_err(|_| invalid())?;
                    let a = drain(&mut stdout, &mut s.stdout, cap)?;
                    let b = drain(&mut stderr, &mut s.stderr, self.cap - cap)?;
                    drop(s);
                    if a && b { break; }
                    if Instant::now() >= until { return Err(invalid()); }
                    thread::sleep(process::TICK);
                }
                (&mut child.control).take(1025 - report.len() as u64).read_to_end(&mut report)?;
                return serde_json::from_slice(&report).map_err(io::Error::other);
            }
            thread::sleep(process::TICK);
        }
    }
}

#[derive(Default)]
pub(crate) struct Sessions {
    admission: Mutex<()>,
    registry: Mutex<Registry>,
}
#[derive(Default)]
struct Registry {
    closing: bool,
    sessions: Vec<Arc<Session>>,
}
impl Sessions {
    pub(crate) fn admission(&self) -> Result<MutexGuard<'_, ()>> {
        self.admission.lock().map_err(|_| FAILED)
    }
    pub(crate) fn quiesce(&self, root: &Path, owner: &Owner, keep_turn: bool) -> bool {
        self.registry.lock().is_ok_and(|mut registry| {
            let overlaps = |s: &Session| s.root.starts_with(root) || root.starts_with(&s.root);
            let belongs = |s: &Session| s.owner.client == owner.client &&
                (owner.fence_owner.is_some() && s.owner.fence_owner == owner.fence_owner ||
                    s.owner.transport == owner.transport);
            let active = |s: &Session| s.shared.0.lock().is_ok_and(|st| st.uncertain ||
                st.completion.is_none() && !st.consumed);
            // A foreign caller cannot cancel an overlapping workspace session.
            if registry.sessions.iter().any(|s| overlaps(s) && !belongs(s) && active(s)) { return false; }
            let mut ok = true;
            registry.sessions.retain(|s| {
                if overlaps(s) && belongs(s) && !(keep_turn && s.owner.same(owner)) {
                    let stopped = s.stop();
                    ok &= stopped;
                    !stopped
                } else { true }
            });
            ok
        })
    }
    pub(crate) fn cancel(&self, client: &str, transport: &str, request: Option<&str>) -> bool {
        self.remove_where(|s| s.owner.client == client && s.owner.transport == transport &&
            request.is_none_or(|id| s.shared.0.lock().is_ok_and(|state| state.request == id)))
    }
    fn remove_where(&self, test: impl Fn(&Session) -> bool) -> bool {
        self.registry.lock().is_ok_and(|mut r| {
            let mut ok = true;
            r.sessions.retain(|s| {
                if test(s) { let stopped = s.stop(); ok &= stopped; !stopped } else { true }
            });
            ok
        })
    }
    pub(crate) fn shutdown(&self) -> bool {
        self.registry.lock().is_ok_and(|mut r| {
            r.closing = true;
            let mut ok = true;
            for s in r.sessions.drain(..) { ok &= s.stop(); }
            ok
        })
    }
    pub(crate) fn poll(&self, owner: &Owner, input: Input<'_>, request: &str, cancellation: Option<&Cancellation>) -> Result<Value> {
        let s = {
            let mut registry = self.registry.lock().map_err(|_| FAILED)?;
            registry.sessions.retain(|s| !s.prune());
            registry.sessions.iter().find(|s| s.id == input.id).cloned().ok_or(UNAVAILABLE)?
        };
        if !s.owner.same(owner) { return Err("EXEC_SESSION_OWNER_MISMATCH"); }
        s.response(input.chars,input.yield_ms,request,cancellation)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start(&self, jobs: &Jobs, mut prepared: Prepared, owner: Owner, request: &str,
        policy: &Path, audit: &Arc<MutationAudit>, cancellation: Option<&Cancellation>) -> Result<Value> {
        let s = {
            let mut registry = self.registry.lock().map_err(|_| FAILED)?;
            registry.sessions.retain(|s| !s.prune());
            if registry.closing || registry.sessions.len() >= MAX_SESSIONS ||
                registry.sessions.iter().filter(|s| s.owner.client == owner.client).count() >= PER_CLIENT ||
                registry.sessions.iter().any(|s| (s.root.starts_with(prepared.launch.root.path())
                    || prepared.launch.root.path().starts_with(&s.root)) &&
                    s.shared.0.lock().is_ok_and(|state| state.uncertain || state.completion.is_none() && !state.consumed)) {
                return Err("EXEC_CAPACITY");
            }
            if cos_worker::monotonic_ms() >= prepared.launch.deadline_ms { return Err("PROVIDER_TURN_UNVERIFIED"); }
            if cancellation.is_some_and(|c| c.check().is_err()) { return Err("EXEC_CANCELLED"); }
            let scopes = jobs.scopes.as_ref().ok_or(FAILED)?;
            let mut random = [0; 4];
            getrandom::fill(&mut random).map_err(|_| FAILED)?;
            let id = (u32::from_le_bytes(random) & 0x7fff_ffff) as i32;
            if id == 0 || registry.sessions.iter().any(|s| s.id == id) { return Err("EXEC_CAPACITY"); }
            let (parent, child) = UnixStream::pair().map_err(|_| FAILED)?;
            parent.set_nonblocking(true).map_err(|_| FAILED)?;
            prepared.launch.policy = policy.to_owned();
            let lifetime = cos_worker::lifetime_guard(policy, true).map_err(|_| FAILED)?;
            let launch = &prepared.launch;
            let before = cos_worker::git_fingerprint(&launch.root).map_err(|_| "GIT_INTEGRITY_UNAVAILABLE")?;
            if cos_worker::monotonic_ms() >= launch.deadline_ms { return Err("PROVIDER_TURN_UNVERIFIED"); }
            let raw = serde_json::to_string(launch).map_err(|_| FAILED)?;
            let seconds = launch.deadline_ms.saturating_sub(cos_worker::monotonic_ms()).div_ceil(1000).max(1);
            let mut command = scopes.command(&launch.scope_id, "--cos-exec-worker", seconds, launch.cpu, launch.memory);
            command.arg(raw).stdin(Stdio::from(std::os::fd::OwnedFd::from(child)))
                .stdout(Stdio::piped()).stderr(Stdio::piped());
            if !audit.record_activity_mode(&owner.client, "cos_exec_command", "standard", AuditPhase::Intent) { return Err(FAILED); }
            if cancellation.is_some_and(|c| c.check().is_err()) {
                let _ = audit.record_activity_mode(&owner.client,"cos_exec_command","standard",AuditPhase::Failure);
                return Err("EXEC_CANCELLED");
            }
            let child = match command.spawn() {
                Ok(child) => Running { child, control: parent, waited: false, _lifetime: lifetime },
                Err(_) => { let _ = audit.record_activity_mode(&owner.client,"cos_exec_command","standard",AuditPhase::Failure); return Err(FAILED); }
            };
            drop(command);
            let shared = Arc::new((Mutex::new(Shared::new(request.to_owned())), Condvar::new()));
            let monitor = Monitor { owner: owner.clone(), root: launch.root.clone(), before,
                policy: policy.to_owned(), audit: Arc::clone(audit), cap: prepared.output_cap, deadline: launch.deadline_ms };
            let target = Arc::clone(&shared);
            let worker = thread::Builder::new().name("veyl-cos-exec".into())
                .spawn(move || monitor.run(child,target)).map_err(|_| FAILED)?;
            let s = Arc::new(Session { id, owner, root: launch.root.path().to_owned(), tty: launch.tty,
                shared, worker: Mutex::new(Some(worker)) });
            registry.sessions.push(Arc::clone(&s));
            s
        };
        s.response("",prepared.yield_ms,request,cancellation)
    }
}
impl Drop for Sessions { fn drop(&mut self) { let _ = self.shutdown(); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_is_bounded_and_omission_count_is_exact() {
        let mut capture = Capture::new();
        capture.append(b"abc", 5);
        capture.append(b"defgh", 5);
        assert_eq!(capture.take(), ("abcde".to_owned(), 3));
        capture.append(b"new", 5);
        assert_eq!(capture.take(), ("new".to_owned(), 0));
    }
    #[test]
    fn shell_batch_quoting_preserves_literal_quotes() {
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }
    #[test]
    fn input_rejects_non_integral_and_unbounded_values() {
        assert!(Input::parse(Some(&json!({"session_id": 1.5}))).is_err());
        assert!(Input::parse(Some(&json!({"session_id": 2147483648_u64}))).is_err());
        assert!(Input::parse(Some(&json!({"session_id": 1,"unexpected":true}))).is_err());
        let args=json!({"session_id": 1,"yield_time_ms":0});
        assert_eq!(Input::parse(Some(&args)).unwrap().yield_ms, 5000);
    }
}
