//! Authenticated Linux job service and runner entry points.

mod api;
pub(crate) mod broad;
mod config;
mod cos_worker;
pub(crate) mod cos_exec;
pub(crate) mod host;
mod launch;
pub(crate) mod goal_evidence;
mod logs;
mod process;
mod receipt;
mod recovery;
mod resources;
mod runner;
mod sandbox;
mod session;
pub(crate) use session::ConfinedAuthority;
pub(crate) mod store;
mod upstream_workspace;
mod worktree;
mod snapshot;
mod scoped;

use std::collections::HashSet;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use mcp_gateway::security::audit::{AuditAction, AuditLimits, AuditPhase, AuditSink, JobAuditInfo};

pub(crate) use config::{
    EXTENDED_RUNTIME_MAX, JobRoot, Profiles, ReviewProfile, SHORT_RUNTIME_MAX, parse_settings, oauth_profiles,
};
pub(crate) use worktree::review_snapshot;
pub(crate) use scoped::{ScopedOperation, scoped_root_safe, release_review_pin};
pub(crate) use api::{verify_review_receipt, audit_outcome_failure};
pub(crate) use resources::verify as verify_scope;
pub(crate) use runner::run_worker;
pub(crate) use cos_worker::worker as cos_command_worker;
pub(crate) use cos_worker::{lifetime_path as cos_lifetime_path, restart_barrier as cos_restart_barrier};
pub(crate) use sandbox::{
    GitToolRequest, git_tool_worker, git_worker,
    image_decoder_worker, image_export_worker, code_mode_worker,
    probe_worker as probe_sandbox_worker, probe_at as probe_sandbox_at, upstream_worker,
};
pub(crate) use session::{
    Authorization as SessionAuthorization, OAuthAuthorization as OAuthSessionAuthorization,
};
pub(crate) use store::{has_active_jobs, has_unconfined_jobs};

use receipt::Receipt;
use resources::Scopes;
use store::Store;

const SHORT_TIMEOUT: u64 = 2;
// Named short commands also reserve two seconds for receipt publication.
pub(crate) const SHORT_RESPONSE_WAIT_MAX: u64 = SHORT_TIMEOUT + 2;
pub(crate) const OAUTH_WAIT_MAX: u64 = 2;
/// Maximum synchronous wait for a static dynamic-command response.
pub(crate) const STATIC_COMMAND_WAIT_MAX: u64 = 20;
pub(crate) fn job_wait_seconds(timeout: Option<&serde_json::Value>) -> u64 {
    timeout.and_then(serde_json::Value::as_u64)
        .unwrap_or(10)
        .min(60)
}
pub(crate) const TASK_TIMEOUT_DEFAULT: u64 = 120;
pub(crate) const TASK_OUTPUT_DEFAULT: u64 = config::MAX_OUTPUT as u64;
pub(crate) const TASK_MEMORY_DEFAULT: u64 = config::default_memory();

// Reserved only inside the separate onboarded OAuth job store. The suffix
// is a domain-separated digest, not an access token or code verifier.
pub(crate) fn oauth_owner(value:&str)->bool {
    value.strip_prefix("oauth-job-v1-").is_some_and(|s|s.len()==64 && s.bytes().all(|b|matches!(b,b'a'..=b'f'|b'0'..=b'9')))
}

#[derive(Clone, Copy)]
pub(crate) struct JobPolicy<'a> {
    /// Internal-only goal receipt binding; remote arguments cannot set it.
    pub goal_binding: Option<&'a str>,
    pub confined_authority: Option<&'a ConfinedAuthority>,
    pub scoped_operation: Option<&'a ScopedOperation>,
    pub oauth_family: bool,
    pub oauth_bounded_workspace: bool,
    pub yolo: bool,
    pub session: Option<SessionAuthorization<'a>>,
    pub native_authority: Option<(&'a Path, &'a str)>,
    pub oauth: Option<OAuthSessionAuthorization<'a>>,
    pub full: bool,
    pub job_runtime_limit_seconds: u64,
    pub native_default_timeout: Option<u64>,
    pub job_cpu_percent_limit: u64,
    pub job_memory_bytes_limit: u64,
    pub job_output_limit_bytes: usize,
    pub job_retention_count: Option<usize>,
    pub broad: Option<&'a broad::Broad>,
    /// Some (including an empty slice) requires kernel isolation.
    pub workspace_mounts: Option<&'a [JobRoot]>,
}

pub(crate) fn goal_binding(
    authority: Option<(&Path, &str)>, confined: Option<&ConfinedAuthority>, timeout: u64, cpu: u64, memory: u64, output: usize,
) -> String {
    receipt::goal_binding(authority.map(session::NativeAuthority::new).as_ref(), confined,
        timeout, cpu, memory, output)
}

pub(crate) struct Jobs {
    store: Store,
    profiles: Profiles,
    audit_path: PathBuf,
    audit_limits: AuditLimits,
    audit: Mutex<AuditSink>,
    scopes: Option<Scopes>,
    native_sudo: bool,
    /// Jobs that existed before this HTTP instance began. Their runner may
    /// remain active, but this instance did not observe their spawn.
    recovered: HashSet<String>,
    pub(crate) recovered_scoped_pins: bool,
}

impl Jobs {
    pub(crate) fn open(
        state: &Path,
        profiles: Profiles,
        audit_path: &Path,
        audit_limits: AuditLimits,
    ) -> Result<Self, String> {
        if rustix::process::geteuid().is_root() {
            return Err("Jobs require an unprivileged gateway user".into());
        }
        let store = Store::open(state, true).map_err(|_| "Private job state unavailable")?;
        let recovered = store
            .jobs()
            .map_err(|_| "Cannot inspect existing private job receipts")?
            .into_iter()
            .collect();
        let audit = AuditSink::open_with_limits(audit_path, audit_limits)
            .map_err(|_| "Job grants require a private audit log")?;
        let mut jobs = Self {
            store,
            profiles,
            audit_path: audit_path.to_owned(),
            audit_limits,
            audit: Mutex::new(audit),
            scopes: Scopes::detect(),
            native_sudo: native_sudo_configured(),
            recovered,
            recovered_scoped_pins:false,
        };
        jobs.recovered_scoped_pins=jobs.recover()
            .map_err(|_| "Job state could not be reconciled")?;
        Ok(jobs)
    }

    pub(crate) fn available(&self) -> bool {
        self.audit
            .lock()
            .is_ok_and(|sink| sink.check_binding().is_ok())
    }
    pub(crate) fn reconcile_linked_evidence<'a>(&self,
        disposition: impl Fn(&str, &str, &str) -> goal_evidence::LinkDisposition<'a>,
    ) -> io::Result<()> {
        goal_evidence::reconcile(self.store.path(), disposition)
    }
    pub(crate) fn oauth_launch_available(&self)->bool {
        self.scopes.is_some() && self.available()
    }
    /// Reject unsafe confined workspaces before recording a dispatch intent.
    /// Launch and worker admission independently recheck the same boundary.
    pub(crate) fn confined_goal_preflight(&self, root: &JobRoot) -> Result<(), String> {
        if self.scopes.is_none() || !self.available() {
            return Err("Confined goals require an available resource manager and audit store".into());
        }
        let handle = root.identity().handle().map_err(|_| "Confined workspace identity changed")?;
        sandbox::verify_oauth_workspace(&handle).map_err(|_| "Confined workspace contains unsupported aliases, mounts or special files")?;
        sandbox::probe().map_err(|_| "Confined sandbox unavailable".to_owned())
    }
    pub(crate) fn cos_launch_available(&self) -> bool {
        self.scopes.is_some() && self.available()
    }
}
/// Explicit local installation opt-in; remote request fields cannot enable it.
/// Existing installations retain their previously admitted privilege contract.
pub(crate) fn native_sudo_configured() -> bool {
    std::env::var_os("VEYL_YOLO_NATIVE_SUDO").as_deref() == Some(std::ffi::OsStr::new("1"))
}

fn native_search_path(home: Option<&std::path::Path>) -> Vec<std::path::PathBuf> {
    let mut entries = Vec::with_capacity(5);
    if let Some(home) = home.filter(|path| path.is_absolute()) {
        entries.extend([home.join(".local/bin"), home.join(".cargo/bin")]);
    }
    entries.extend(["/usr/local/bin", "/usr/bin", "/bin"].map(std::path::PathBuf::from));
    entries
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn random_hex() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| invalid())?;
    Ok(store::hex(&bytes))
}

fn record(
    sink: &mut AuditSink,
    receipt: &Receipt,
    action: AuditAction,
    phase: AuditPhase,
) -> io::Result<()> {
    sink.record_job(
        &receipt.client_id,
        action,
        phase,
        now(),
        JobAuditInfo {
            job_id: &receipt.job_id,
            argv_sha256: &receipt.argv_sha256,
            cwd: &receipt.cwd,
            timeout_seconds: receipt.timeout_seconds,
            max_output_bytes: receipt.max_output_bytes,
            state: receipt.state.label(),
            stdout_bytes: receipt.stdout_bytes,
            stderr_bytes: receipt.stderr_bytes,
            yolo: receipt.yolo || receipt.host.is_some(),
            effective_mode: if receipt.host.is_some() {
                "yolo_host_approved"
            } else if receipt.broad.is_some() {
                "broad_yolo"
            } else if receipt.full {
                "full"
            } else if receipt.yolo {
                "legacy_scoped_yolo"
            } else if receipt.isolated {
                "standard"
            } else {
                "legacy_unversioned"
            },
        },
    )
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid or changed job state")
}

pub(crate) fn owns_job(state: &Path, owner: &str, id: &str) -> bool {
    Store::open(state, false).is_ok_and(|store| {
        store.job(id).and_then(|job| job.read()).is_ok_and(|receipt| receipt.client_id == owner)
    })
}
