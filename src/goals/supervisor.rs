//! Opt-in gateway-owned controller admission. No worker or timer exists
//! without an explicitly admitted goal. Reuse runner.rs for every turn.
use super::*;
use rustix::event::{EventfdFlags, PollFd, PollFlags, Timespec, eventfd, poll};
use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use rustix::time::{ClockId, Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags,
    clock_gettime, timerfd_create, timerfd_settime};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, atomic::{AtomicU8, Ordering}};

const MAX_MANAGED: usize = 2;
const RUNNING: u8 = 0;
const STOP: u8 = 1;
const SHUTDOWN: u8 = 2;
const USAGE: &str = "Usage: veyl goal autonomy start|recover ID REVISION --runner ABSOLUTE_PATH --sha256 DIGEST --confirm-native-runner [--iterations N] [--seconds N] [--retries N] [--resume-on-restart] [--config PATH]\n       veyl goal autonomy status|disable|enable [--confirm] [--config PATH]";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Start {
    pub(super) goal_id: String,
    pub(super) revision: u64,
    pub(super) runner: PathBuf,
    pub(super) runner_sha256: String,
    pub(super) iterations: u32,
    pub(super) seconds: u64,
    pub(super) retries: u32,
    pub(super) recover: bool,
    confirm_native_runner: bool,
    #[serde(default)]
    pub(super) resume_on_restart: bool,
}

impl Start {
    fn valid(&self) -> bool {
        self.confirm_native_runner && is_id(&self.goal_id) && self.revision > 0
            && self.runner.is_absolute() && self.runner_sha256.len() == 64
            && self.runner_sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && (1..=MAX_ITERATIONS).contains(&self.iterations)
            && (1..=MAX_SECONDS).contains(&self.seconds) && self.retries <= 5
    }
}

struct Signal {
    state: AtomicU8,
    fd: OwnedFd,
}

impl Signal {
    fn new() -> Result<Self, String> {
        Ok(Self {
            state: AtomicU8::new(RUNNING),
            fd: eventfd(0, EventfdFlags::NONBLOCK | EventfdFlags::CLOEXEC)
                .map_err(|_| "Cannot create controller wake event")?,
        })
    }

    fn set(&self, state: u8) {
        self.state.fetch_max(state, Ordering::AcqRel);
        let _ = rustix::io::write(&self.fd, &1_u64.to_ne_bytes());
    }
}

pub(super) fn boot_id() -> Result<String, String> {
    let value = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map_err(|_| "Boot identity unavailable")?;
    let value = value.trim();
    if value.len() != 36 || !value.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return Err("Invalid boot identity".into());
    }
    Ok(value.to_owned())
}

pub(super) fn boot_seconds() -> u64 {
    u64::try_from(clock_gettime(ClockId::Boottime).tv_sec).unwrap_or(u64::MAX)
}

pub(super) struct ManagedRun {
    pub(super) generation: u64,
    pub(super) epoch: String,
    pub(super) boot_deadline: u64,
    cancel_deadline: Cell<Option<u64>>,
    signal: Arc<Signal>,
}

impl ManagedRun {
    pub(super) fn request_stop(&self) {
        self.signal.set(STOP);
    }

    pub(super) fn remaining(&self) -> u64 {
        self.boot_deadline.saturating_sub(boot_seconds())
    }

    pub(super) fn expired(&self) -> bool { self.remaining() == 0 }

    pub(super) fn begin_cancel(&self) {
        if self.cancel_deadline.get().is_none() {
            self.cancel_deadline.set(Some(boot_seconds().saturating_add(10)));
        }
    }

    pub(super) fn past_grace(&self) -> bool {
        let deadline = self.cancel_deadline.get().unwrap_or(u64::MAX)
            .min(self.boot_deadline.saturating_add(10));
        boot_seconds() >= deadline
    }

    pub(super) fn stop_requested(&self) -> bool {
        self.signal.state.load(Ordering::Acquire) == STOP
    }

    pub(super) fn shutdown_requested(&self) -> bool {
        self.signal.state.load(Ordering::Acquire) == SHUTDOWN
    }

    pub(super) fn watch(&self, job: Option<(&Path, &str)>, config: &Path) -> Result<OwnedFd, String> {
        let fd = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)
            .map_err(|_| "Cannot create managed receipt watch")?;
        let mut name = OsString::from(".");
        name.push(config.file_name().ok_or("Goal policy name unavailable")?);
        name.push(".goals");
        let goal_dir = config.parent().ok_or("Goal state parent unavailable")?.join(name);
        let flags = WatchFlags::MOVED_TO | WatchFlags::DELETE | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF | WatchFlags::ONLYDIR | WatchFlags::DONT_FOLLOW;
        inotify::add_watch(&fd, goal_dir, flags)
            .map_err(|_| "Cannot watch managed goal directory")?;
        if let Some((jobs, id)) = job {
            inotify::add_watch(&fd, jobs.join(id), flags)
                .map_err(|_| "Cannot watch managed receipt directory")?;
        }
        Ok(fd)
    }

    pub(super) fn wait(&self, fd: &OwnedFd, until: u64, goal_stopped: bool, grace: bool) -> Result<(), String> {
        // Do not repeatedly wake on the already-consumed stop event while
        // reconciling a cancellation. The shutdown signal may arrive later.
        if self.stop_requested() {
            if !goal_stopped { return Ok(()); }
            let mut buf = [0_u8; 8];
            let _ = rustix::io::read(&self.signal.fd, &mut buf);
        }
        if self.shutdown_requested() {
            return Ok(());
        }
        let timer = timerfd_create(TimerfdClockId::Boottime, TimerfdFlags::CLOEXEC)
            .map_err(|_| "Cannot create managed deadline timer")?;
        let boot_deadline = if grace {
            self.boot_deadline.saturating_add(11).min(self.cancel_deadline.get().unwrap_or(u64::MAX))
        } else { self.boot_deadline };
        let remaining = until.saturating_sub(crate::http::unix_seconds())
            .min(boot_deadline.saturating_sub(boot_seconds())).min(MAX_SECONDS + 11);
        if remaining == 0 { return Ok(()); }
        let zero = Timespec { tv_sec: 0, tv_nsec: 0 };
        timerfd_settime(&timer, TimerfdTimerFlags::empty(), &Itimerspec {
            it_interval: zero, it_value: Timespec { tv_sec: remaining as i64, tv_nsec: 0 },
        }).map_err(|_| "Cannot arm managed deadline timer")?;
        let mut fds = [PollFd::new(fd, PollFlags::IN), PollFd::new(&self.signal.fd, PollFlags::IN),
            PollFd::new(&timer, PollFlags::IN)];
        match poll(&mut fds, None) {
            Ok(_) | Err(rustix::io::Errno::INTR) => Ok(()),
            Err(_) => Err("Managed controller event wait unavailable".into()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    version: u8,
    epoch: String,
    enabled: bool,
}

impl Settings {
    fn fresh(enabled: bool) -> Result<Self, String> {
        Ok(Self { version: 1, enabled,
            epoch: mcp_gateway::core::session::random_id::<16>()
                .map_err(|_| "Autonomy epoch unavailable")? })
    }

    fn open(config: &Path) -> Result<Store, String> {
        for _ in 0..4 {
            match Store::open_goal_autonomy(config) {
                Err(error) if error == "State in use or lock unavailable" => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                result => return result,
            }
        }
        Store::open_goal_autonomy(config)
    }

    fn read(config: &Path) -> Result<Option<Self>, String> {
        let mut name = OsString::from(".");
        name.push(config.file_name().ok_or("Goal policy name unavailable")?);
        name.push(".goals");
        let path = config.parent().ok_or("Goal state parent unavailable")?.join(name).join("autonomy.json");
        match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("Autonomy settings unavailable".into()),
            Ok(_) => {}
        }
        let store = Self::open(config)?;
        let value = store.read_optional()?.ok_or("Autonomy settings disappeared")?;
        let settings: Self = decode(value)?;
        if settings.version != 1 || !is_id(&settings.epoch) {
            return Err("Invalid autonomy settings".into());
        }
        Ok(Some(settings))
    }

    fn save(&self, config: &Path, initial: bool) -> Result<(), String> {
        let policy = PolicyFile::lock(config, false)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        let audit = AuditSink::open_with_limits(
            settings.audit_log.as_deref().ok_or("Autonomy requires audit")?, settings.audit_limits)
            .map_err(|_| "Autonomy audit unavailable")?;
        let store = Self::open(config)?;
        let action = if self.enabled { "autonomy_enable" } else { "autonomy_disable" };
        let record = |phase| audit.record_runtime_mode("local_operator", action,
            "standard", phase, crate::http::unix_seconds()).is_ok();
        if !record(AuditPhase::Intent) {
            return Err("Autonomy audit intent unavailable".into());
        }
        if let Err(error) = store.write(&json!(self), initial) {
            record(AuditPhase::Uncertain);
            return Err(error);
        }
        if !record(AuditPhase::Success) {
            return Err("Autonomy setting publication uncertain; inspect before continuing".into());
        }
        Ok(())
    }
}

#[derive(Default)]
struct Registry {
    disabled: bool,
    settings: Option<Settings>,
    owner_guard: Option<OwnedFd>,
    active: BTreeMap<String, Arc<Signal>>,
}

#[derive(Default, Clone)]
pub(crate) struct Supervisor(Arc<Mutex<Registry>>);

struct Slot {
    registry: Supervisor,
    goal_id: String,
    signal: Arc<Signal>,
    epoch: String,
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Ok(mut state) = self.registry.0.lock()
            && state.active.get(&self.goal_id).is_some_and(|s| Arc::ptr_eq(s, &self.signal))
        {
            state.active.remove(&self.goal_id);
        }
    }
}

impl Supervisor {
    fn acquire_owner(state: &mut Registry, config: &Path) -> Result<(), String> {
        if state.owner_guard.is_none() {
            let store = Settings::open(config)?;
            state.owner_guard = Some(store.goal_autonomy_guard()
                .map_err(|_| "Another gateway owns autonomy for this policy")?);
        }
        Ok(())
    }

    fn slot(&self, config: &Path, id: &str) -> Result<Slot, String> {
        let mut state = self.0.lock().map_err(|_| "Autonomy state unavailable")?;
        if state.disabled {
            return Err("Autonomy disabled by operator".into());
        }
        if state.active.len() >= MAX_MANAGED || state.active.contains_key(id) {
            return Err("Autonomous controller capacity reached or goal already owned".into());
        }
        Self::acquire_owner(&mut state, config)?;
        if state.settings.is_none() && let Some(settings) = Settings::read(config)? {
            state.disabled = !settings.enabled;
            state.settings = Some(settings);
        }
        if state.settings.is_none() {
            let settings = Settings::fresh(true)?;
            // Initial creation is exclusive. A missing in-memory setting may
            // never overwrite an existing durable kill switch.
            settings.save(config, true)?;
            state.settings = Some(settings);
        }
        let epoch = state.settings.as_ref().filter(|s| s.enabled)
            .ok_or("Autonomy disabled by operator")?.epoch.clone();
        let signal = Arc::new(Signal::new()?);
        state.active.insert(id.to_owned(), signal.clone());
        Ok(Slot { registry: self.clone(), goal_id: id.to_owned(), signal, epoch })
    }

    fn status(&self) -> Result<Value, String> {
        let state = self.0.lock().map_err(|_| "Autonomy state unavailable")?;
        Ok(json!({"disabled":state.disabled,"limit":MAX_MANAGED,
            "active":state.active.keys().collect::<Vec<_>>()}))
    }

    fn set_enabled(&self, config: &Path, enabled: bool) -> Result<Value, String> {
        {
            let mut state = self.0.lock().map_err(|_| "Autonomy state unavailable")?;
            if enabled && !state.active.is_empty() {
                return Err("Wait for prior managed controllers to stop".into());
            }
            // Stop immediately even if durable publication fails. No new
            // admission until a subsequent explicit, successful enable.
            state.disabled = true;
            if !enabled {
                for signal in state.active.values() { signal.set(STOP); }
            }
            Self::acquire_owner(&mut state, config)?;
            let existing = Settings::read(config)?;
            let settings = Settings::fresh(enabled)?;
            settings.save(config, existing.is_none())?;
            state.settings = Some(settings);
            state.disabled = !enabled;
        }
        self.status()
    }

    // One startup read only. Old/manual goals are never selected. Reboot,
    // expired budgets, changed authorization, disabled epoch, and ambiguous
    // delivery all fail closed. No automatic retries of uncertain turns.
    pub(crate) async fn restore(&self, config: PathBuf) {
        let this = self.clone();
        let path = config.clone();
        let loaded = tokio::task::spawn_blocking(move || -> Result<Vec<Start>, String> {
            let mut settings = Settings::read(&path)?;
            if settings.is_some() {
                let mut state = this.0.lock().map_err(|_| "Autonomy state unavailable")?;
                Self::acquire_owner(&mut state, &path)?;
                settings = Settings::read(&path)?;
                state.disabled = settings.as_ref().is_some_and(|s| !s.enabled);
                state.settings = settings.clone();
            }
            let Some(settings) = settings.filter(|s| s.enabled) else { return Ok(Vec::new()) };
            let boot = boot_id()?;
            let store = Store::open_goals(&path)?;
            let registry = load(&store)?;
            let mut requests = Vec::new();
            for goal in registry.goals.values() {
                let Some(budget) = goal.execution.budget.as_ref() else { continue };
                let Some(auth) = budget.managed.as_ref() else { continue };
                if goal.state != State::Running || !goal.blockers.is_empty()
                    || !goal.require_review || !auth.resume_on_restart || auth.epoch != settings.epoch
                    || auth.boot_id != boot || boot_seconds() >= auth.boot_deadline
                    || crate::http::unix_seconds() >= budget.deadline {
                    continue;
                }
                if requests.len() == MAX_MANAGED { break; }
                requests.push(Start {
                    goal_id:goal.id.clone(), revision:goal.revision, runner:budget.runner.clone(),
                    runner_sha256:budget.digest.clone(), iterations:1, seconds:1, retries:0,
                    recover:true, confirm_native_runner:true, resume_on_restart:true,
                });
            }
            Ok(requests)
        }).await;
        let requests = match loaded {
            Ok(Ok(requests)) => requests,
            _ => {
                if let Ok(mut state) = self.0.lock() { state.disabled = true; }
                eprintln!("Autonomy recovery disabled: private state unavailable");
                return;
            }
        };
        for request in requests {
            if self.request(config.clone(), json!({"operation":"recover","request":request})).await.is_err() {
                eprintln!("Managed goal recovery held; inspect goal and existing signed turn");
            }
        }
    }

    pub(crate) fn shutdown(&self) {
        if let Ok(mut state) = self.0.lock() {
            state.disabled = true;
            for signal in state.active.values() {
                signal.set(SHUTDOWN);
            }
        }
    }

    pub(crate) async fn request(&self, config: PathBuf, value: Value) -> Result<Value, String> {
        match value["operation"].as_str() {
            Some("status") => {
                let this = self.clone();
                tokio::task::spawn_blocking(move || this.status()).await
                    .map_err(|_| "Autonomy status unavailable".to_owned())?
            }
            Some("disable" | "enable") if value["confirm"] == true => {
                let this = self.clone();
                let enabled = value["operation"] == "enable";
                tokio::task::spawn_blocking(move || this.set_enabled(&config, enabled)).await
                    .map_err(|_| "Autonomy setting worker unavailable".to_owned())?
            }
            Some("start" | "recover") => {
                let request: Start = decode(value["request"].clone())?;
                if !request.valid() || request.recover != (value["operation"] == "recover") {
                    return Err("Invalid or unconfirmed managed goal request".into());
                }
                let this = self.clone();
                let id = request.goal_id.clone();
                let path = config.clone();
                let slot = tokio::task::spawn_blocking(move || this.slot(&path, &id)).await
                    .map_err(|_| "Autonomy slot unavailable".to_owned())??;
                let (reply, accepted) = tokio::sync::oneshot::channel();
                tokio::task::spawn_blocking(move || {
                    let run = ManagedRun { generation: 0, epoch: slot.epoch.clone(),
                        boot_deadline: 0, cancel_deadline: Cell::new(None), signal: slot.signal.clone() };
                    let mut controller = match Controller::open(&config, &request.goal_id) {
                        Ok(c) => c,
                        Err(error) => { let _ = reply.send(Err(error)); return; }
                    };
                    let options = match controller.prepare_managed(&request, run) {
                        Ok(o) => o,
                        Err(error) => { let _ = reply.send(Err(error)); return; }
                    };
                    // The durable generation is already published; a lost
                    // response must not cause a second admission.
                    let _ = reply.send(Ok(json!({"goal_id":request.goal_id,
                        "generation":controller.managed.as_ref().map(|r| r.generation),
                        "status":"admitted"})));
                    if controller.run(&options, false).is_err() {
                        // Stored state and pending turn receipt remain the
                        // authority. Do not automatically replay on error.
                        eprintln!("Managed goal stopped; inspect goal and signed receipt before recovery");
                    }
                    drop(controller);
                    drop(slot);
                });
                accepted.await.map_err(|_| "Managed controller admission unavailable".to_owned())?
            }
            _ => Err("Invalid autonomy operation".into()),
        }
    }
}

pub(crate) fn cli(args: &[OsString]) -> Result<(), String> {
    if args.is_empty() || args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let operation = args[0].to_str().ok_or(USAGE)?;
    let mut config = None;
    let mut value = json!({"action":"goal_autonomy","operation":operation});
    let mut flags = if matches!(operation, "start" | "recover") {
        let id = args.get(1).and_then(|s|s.to_str()).filter(|s|is_id(s)).ok_or(USAGE)?;
        let revision = number(args.get(2), 1, u64::MAX)?;
        let mut request = Start { goal_id:id.to_owned(), revision, runner:PathBuf::new(),
            runner_sha256:String::new(), iterations:8, seconds:900, retries:2,
            recover:operation=="recover", confirm_native_runner:false, resume_on_restart:false };
        let mut rest = args[3..].iter();
        while let Some(flag) = rest.next() {
            match flag.to_str() {
                Some("--runner") if request.runner.as_os_str().is_empty() => request.runner = PathBuf::from(rest.next().ok_or(USAGE)?),
                Some("--sha256") if request.runner_sha256.is_empty() => request.runner_sha256 = rest.next().and_then(|s|s.to_str()).ok_or(USAGE)?.to_owned(),
                Some("--iterations") => request.iterations = number(rest.next(),1,MAX_ITERATIONS.into())? as u32,
                Some("--seconds") => request.seconds = number(rest.next(),1,MAX_SECONDS)?,
                Some("--retries") => request.retries = number(rest.next(),0,5)? as u32,
                Some("--confirm-native-runner") if !request.confirm_native_runner => request.confirm_native_runner=true,
                Some("--resume-on-restart") if !request.resume_on_restart => request.resume_on_restart=true,
                Some("--config") if config.is_none() => config=Some(PathBuf::from(rest.next().ok_or(USAGE)?)),
                _ => return Err(USAGE.into()),
            }
        }
        if !request.valid() { return Err(USAGE.into()); }
        value["request"] = json!(request);
        rest
    } else if matches!(operation,"status"|"disable"|"enable") {
        args[1..].iter()
    } else { return Err(USAGE.into()); };
    while let Some(flag) = flags.next() {
        match flag.to_str() {
            Some("--config") if config.is_none() => config=Some(PathBuf::from(flags.next().ok_or(USAGE)?)),
            Some("--confirm") => value["confirm"]=json!(true),
            _ => return Err(USAGE.into()),
        }
    }
    value["config"]=json!(resolve_config(config)?);
    let (status, response)=crate::unified::send_control_command(&crate::unified::home_dir()?,&value)?;
    if status != 200 {
        return Err(response["error"].as_str().unwrap_or("Autonomy request refused").to_owned());
    }
    println!("{response}");
    Ok(())
}
