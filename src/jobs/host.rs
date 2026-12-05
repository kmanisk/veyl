//! Attended host jobs. The gateway only persists an inert request. The local
//! operator and the system manager establish the separate privilege boundary.

mod root;
mod supervise;

use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use mcp_gateway::security::audit::{AuditAction, AuditPhase};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::http::operator::PolicyFile;
use crate::tools::registry::Tool;

use super::api::{argument_error, request_id};
use super::config::Profile;
use super::receipt::{Receipt, State};
use super::store::{JobDir, valid_id};
use super::{JobPolicy, JobRoot, Jobs, invalid, now, record};

pub(super) const APPROVAL_SECONDS: u64 = 600;
const RUNTIME_MAX: u64 = 3600;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Approval {
    args: Vec<String>,
    pub claimed: bool,
    policy_digest: Option<[u8; 32]>,
    pub audit_id: [u64; 4],
}

impl Approval {
    pub(super) fn new(profile: &Profile, policy: JobPolicy<'_>) -> io::Result<Self> {
        let policy_digest = policy
            .oauth
            .map(|binding| -> io::Result<_> {
                let guard = PolicyFile::try_admit(binding.config)?;
                Ok(Sha256::digest(guard.bytes().map_err(io::Error::other)?).into())
            })
            .transpose()?;
        Ok(Self {
            args: profile.args.clone(),
            claimed: false,
            policy_digest,
            audit_id: [0; 4],
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    id: String,
    owner: String,
    expires_at: u64,
    profile: Profile,
}

impl Plan {
    pub(super) fn from_receipt(receipt: &Receipt) -> io::Result<Self> {
        let host = receipt.host.as_ref().ok_or_else(invalid)?;
        let plan = Self {
            id: receipt.job_id.clone(),
            owner: receipt.client_id.clone(),
            expires_at: receipt.created_at.saturating_add(APPROVAL_SECONDS),
            profile: Profile {
                executable: receipt.executable.clone().ok_or_else(invalid)?,
                args: host.args.clone(),
                timeout_seconds: receipt.timeout_seconds,
                interactive: false,
                pty: false,
                extended_runtime: true,
                max_output_bytes: receipt.max_output_bytes,
                head_tail: receipt.head_tail,
                cpu_percent: receipt.cpu_percent,
                memory_bytes: receipt.memory_bytes,
            },
        };
        if !receipt.full
            || receipt.isolated
            || receipt.ephemeral_worktree
            || receipt.session.is_some()
            || receipt.scoped_operation.is_some()
            || receipt.cwd != Path::new("/")
            || receipt.argv_sha256 != plan.profile.argv_hash()
        {
            return Err(invalid());
        }
        plan.validate()?;
        Ok(plan)
    }

    fn validate(&self) -> io::Result<()> {
        self.profile.check_limits(true)?;
        if !valid_id(&self.id)
            || self.owner.is_empty()
            || self.owner.len() > 128
            || !(1..=RUNTIME_MAX).contains(&self.profile.timeout_seconds)
            || self.profile.cpu_percent == 0
            || self.profile.memory_bytes == 0
            || self.profile.interactive
            || self.profile.pty
            || self.profile.head_tail
            || !Path::new(&self.profile.executable).starts_with("/usr")
            || serde_json::to_vec(self)?.len() > root::LIMIT
        {
            return Err(invalid());
        }
        Ok(())
    }

    fn unit(&self) -> String {
        format!("veyl-host-{}.service", self.id)
    }

    fn review(&self) -> String {
        let digest = Sha256::digest(serde_json::to_vec(self).expect("serializable host plan"));
        let mut summary = format!(
            "Host operation {}\nRequester: {}\nWorking directory: /\nTime limit: {} seconds\nCPU quota: {}%\nMemory ceiling: {} bytes\nLog cap: {} bytes per stream\nPlan SHA-256: {digest:x}\n",
            self.id,
            self.owner.escape_default(),
            self.profile.timeout_seconds,
            self.profile.cpu_percent,
            self.profile.memory_bytes,
            self.profile.max_output_bytes
        );
        for (index, arg) in std::iter::once(&self.profile.executable)
            .chain(&self.profile.args)
            .enumerate()
        {
            use std::fmt::Write as _;
            let _ = writeln!(summary, "argv[{index}] = \"{}\"", arg.escape_default());
        }
        summary
    }
}

fn authorization(receipt: &Receipt) -> io::Result<(PolicyFile, Option<rustix::fd::OwnedFd>)> {
    let host = receipt.host.as_ref().ok_or_else(invalid)?;
    if let Some(oauth) = &receipt.oauth {
        let config = receipt.oauth_policy.as_ref().ok_or_else(invalid)?;
        let approval =
            PolicyFile::input_snapshot(config, &host.policy_digest.ok_or_else(invalid)?)?;
        let family = super::session::verify_oauth_grant_mode(oauth, true)?;
        Ok((approval, Some(family)))
    } else {
        let approval = receipt
            .native_authority
            .as_ref()
            .ok_or_else(invalid)?
            .guard(&receipt.client_id)
            .map_err(io::Error::other)?;
        Ok((approval, None))
    }
}

pub(super) fn authorized(receipt: &Receipt) -> bool {
    authorization(receipt).is_ok()
}

impl Jobs {
    pub(super) fn request_host_job(
        &self,
        tool: Tool,
        owner: &str,
        root: &JobRoot,
        args: &Map<String, Value>,
        policy: JobPolicy<'_>,
    ) -> io::Result<Value> {
        if !policy.full
            || policy.oauth_family != policy.oauth.is_some()
            || (policy.oauth.is_none() && policy.native_authority.is_none())
            || policy.goal_binding.is_some()
        {
            return Err(io::Error::from(ErrorKind::PermissionDenied));
        }
        let task = tool == Tool::TaskRun;
        if args.keys().any(|key| {
            !matches!(
                key.as_str(),
                "privileged"
                    | "argv"
                    | "cwd"
                    | "timeout_seconds"
                    | "request_id"
                    | "cpu_percent"
                    | "memory_bytes"
                    | "max_output_bytes"
            ) && !(task && key == "wait_seconds")
        }) {
            return Err(argument_error(
                "Host jobs use explicit argv and do not support shells, worktrees, or terminal options as arguments",
            ));
        }
        if args.get("cwd").is_some_and(|cwd| cwd != "/") {
            return Err(argument_error(
                "Host jobs use cwd=/; pass absolute paths to the command",
            ));
        }
        let argv = args
            .get("argv")
            .and_then(Value::as_array)
            .ok_or_else(|| argument_error("Host jobs require explicit argv"))?;
        if !(1..=33).contains(&argv.len()) {
            return Err(argument_error("Host jobs require 1 to 33 argv entries"));
        }
        let argv: Vec<String> = argv
            .iter()
            .map(|arg| {
                arg.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| argument_error("argv must contain only strings"))
            })
            .collect::<io::Result<_>>()?;
        let bounded = |key, default: u64, min, max| -> io::Result<u64> {
            args.get(key).map_or(Ok(default), |value| {
                value
                    .as_u64()
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(|| argument_error("Invalid host job resource or runtime limit"))
            })
        };
        if task {
            bounded(
                "wait_seconds",
                0,
                0,
                if policy.oauth_family {
                    super::OAUTH_WAIT_MAX
                } else {
                    60
                },
            )?;
        }
        let timeout_max = RUNTIME_MAX.min(policy.job_runtime_limit_seconds);
        let cpu_max = if policy.job_cpu_percent_limit == 0 {
            1600
        } else {
            policy.job_cpu_percent_limit
        };
        let memory_max = if policy.job_memory_bytes_limit == 0 {
            16 * 1024 * 1024 * 1024
        } else {
            policy.job_memory_bytes_limit
        };
        let output_max = policy.job_output_limit_bytes as u64;
        let mut profile = Profile {
            executable: argv[0].clone(),
            args: argv[1..].to_vec(),
            timeout_seconds: bounded(
                "timeout_seconds",
                policy
                    .native_default_timeout
                    .unwrap_or(120)
                    .min(timeout_max),
                1,
                timeout_max,
            )?,
            interactive: false,
            pty: false,
            extended_runtime: true,
            max_output_bytes: bounded(
                "max_output_bytes",
                super::TASK_OUTPUT_DEFAULT.min(output_max),
                1,
                output_max,
            )? as usize,
            head_tail: false,
            cpu_percent: bounded("cpu_percent", 200.min(cpu_max), 10, cpu_max)?,
            memory_bytes: bounded(
                "memory_bytes",
                (1024 * 1024 * 1024).min(memory_max),
                16 * 1024 * 1024,
                memory_max,
            )?,
        };
        if !Path::new(&profile.executable).starts_with("/usr") {
            return Err(argument_error(
                "Use an absolute system executable under /usr",
            ));
        }
        profile.validate(true)?;
        root.identity().handle()?;
        let (receipt, replay) = self.start(
            owner,
            &JobRoot::open(Path::new("/")).map_err(io::Error::other)?,
            tool.name().into(),
            profile,
            policy,
            request_id(args)?,
            None,
            true,
        )?;
        let mut result = self.present_status(&receipt);
        if replay {
            result["idempotent_replay"] = json!(true);
        }
        if task {
            result["task_id"] = json!(receipt.job_id);
            result["checkpoint"] = json!(false);
        }
        Ok(result)
    }

    pub(super) fn reconcile_host_job(
        &self,
        job: &JobDir<'_>,
        receipt: &mut Receipt,
    ) -> io::Result<()> {
        let Some(_lease) = job.idle_lease()? else {
            return Ok(());
        };
        let claimed = receipt.host.as_ref().is_some_and(|host| host.claimed);
        let state = if claimed {
            State::Uncertain
        } else if receipt.cancel_requested {
            State::Cancelled
        } else if now() >= receipt.created_at.saturating_add(APPROVAL_SECONDS) {
            State::TimedOut
        } else {
            return Ok(());
        };
        let mut audit = self.audit.lock().map_err(|_| invalid())?;
        supervise::check_audit(&audit, receipt)?;
        finish(job, &mut audit, receipt, state)
    }
}

fn finish(
    job: &JobDir<'_>,
    audit: &mut mcp_gateway::security::audit::AuditSink,
    receipt: &mut Receipt,
    state: State,
) -> io::Result<()> {
    audit.check_binding()?;
    receipt.state = state;
    if receipt.cancel_requested {
        record(
            audit,
            receipt,
            AuditAction::JobCancel,
            if state == State::Cancelled {
                AuditPhase::Success
            } else {
                AuditPhase::Uncertain
            },
        )?;
    }
    let phase = match state {
        State::Exited if receipt.exit_code == Some(0) => AuditPhase::Success,
        State::Uncertain | State::Lost => AuditPhase::Uncertain,
        _ => AuditPhase::Failure,
    };
    record(audit, receipt, AuditAction::JobStart, phase)?;
    // The signed terminal receipt no longer needs to retain plaintext argv.
    if state != State::Uncertain
        && let Some(host) = &mut receipt.host
    {
        host.args.clear();
    }
    job.save(receipt)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelperStatus {
    Missing,
    Unavailable,
    InvalidFile,
    Visible,
    Untrusted,
    Trusted,
}

impl HelperStatus {
    pub(crate) fn installed(self) -> bool {
        matches!(self, Self::Visible | Self::Untrusted | Self::Trusted)
    }

    pub(crate) fn trust(self) -> &'static str {
        match self {
            Self::Trusted => "verified_path",
            Self::Untrusted | Self::InvalidFile => "rejected",
            Self::Visible => "requires_host_check",
            Self::Missing | Self::Unavailable => "unknown",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Trusted => "System-owned helper visible. Local approval required.",
            Self::Visible => "Helper visible. The host checks ownership at approval.",
            Self::Untrusted | Self::InvalidFile => "Helper fails the installation checks.",
            Self::Missing => "Helper is absent from this process's filesystem view.",
            Self::Unavailable => "Helper visibility could not be determined.",
        }
    }
}

fn inspect_helper(path: &Path, mapping: &str) -> HelperStatus {
    use std::os::unix::fs::MetadataExt;
    let info = match std::fs::symlink_metadata(path) {
        Ok(info) => info,
        Err(error) if error.kind() == ErrorKind::NotFound => return HelperStatus::Missing,
        Err(_) => return HelperStatus::Unavailable,
    };
    if !info.is_file() || info.mode() & 0o111 == 0 {
        return HelperStatus::InvalidFile;
    }
    // A restricted user namespace can translate unmapped ownership to the
    // overflow UID. Filesystem visibility says nothing about host ownership.
    if !mapping
        .split_ascii_whitespace()
        .eq(["0", "0", "4294967295"])
    {
        return HelperStatus::Visible;
    }
    if root::trusted_file(path).is_ok() {
        HelperStatus::Trusted
    } else {
        HelperStatus::Untrusted
    }
}

pub(crate) fn helper_status_for(mapping: &str) -> HelperStatus {
    inspect_helper(Path::new(root::HELPER), mapping)
}

pub(crate) fn helper_status() -> HelperStatus {
    let mapping = std::fs::read_to_string("/proc/self/uid_map").unwrap_or_default();
    helper_status_for(&mapping)
}

pub(crate) fn cli(args: &[OsString]) -> Result<(), String> {
    const USAGE: &str = "Usage: veyl host-job status\n       veyl host-job show|approve|cancel|reconcile JOB_ID [--config PATH]\nRun approve from a trusted local terminal with sudo access. Review the exact argv and limits in the system-owned prompt.";
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    if args == ["status"] {
        let helper = helper_status();
        println!(
            "{}",
            json!({
                "host_approval_helper_installed": helper.installed(),
                "host_approval_helper_trust": helper.trust(),
                "host_approval_helper_status": helper.label(),
                "host_root_execution_requires_local_approval": true
            })
        );
        return Ok(());
    }
    let (action, id, config) = match args {
        [action, id] => (
            action,
            id,
            crate::local_cli::optional_default_config()?.ok_or(USAGE)?,
        ),
        [action, id, option, config] if option == "--config" => (action, id, PathBuf::from(config)),
        _ => return Err(USAGE.into()),
    };
    let id = id.to_str().filter(|id| valid_id(id)).ok_or(USAGE)?;
    if rustix::process::geteuid().is_root() {
        return Err("Run host-job commands as the gateway's local operator".into());
    }
    use crate::http::admission::{parse_clients, read_config};
    let settings = parse_clients(&config, &read_config(&config)?)?;
    let (path, profiles) = settings
        .jobs
        .ok_or("This gateway has no durable job store")?;
    let audit = settings
        .audit_log
        .ok_or("This gateway has no audit ledger")?;
    let jobs = Jobs::open(&path, profiles, &audit, settings.audit_limits)?;
    let result = match action.to_str() {
        Some("show") => supervise::show(&jobs, id),
        Some("approve") => supervise::approve(&jobs, id),
        Some("cancel") => {
            let owner = jobs
                .store
                .job(id)
                .and_then(|job| job.read())
                .map_err(|e| e.to_string())?;
            if owner.host.is_none() {
                return Err("This is an ordinary job".into());
            }
            jobs.owned_tool(Tool::JobCancel, id, &owner.client_id, &Map::new())
                .map(|status| println!("{status}"))
        }
        Some("reconcile") => supervise::reconcile(&jobs, id),
        _ => return Err(USAGE.into()),
    };
    result.map_err(|error| format!("Host job {id}: {error}"))
}

pub(crate) fn internal(args: &[OsString]) -> ! {
    let outcome = match args {
        [operation, socket] if operation == "--host-root-approve" => root::approve(socket),
        [operation, plan] if operation == "--host-root-worker" => root::worker(plan),
        _ => Err(invalid()),
    };
    match outcome {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("Veyl host execution unavailable: {error}");
            std::process::exit(root::UNAVAILABLE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_visibility_never_implies_host_trust() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "veyl-host-status-{}",
            super::super::random_hex().unwrap()
        ));
        std::fs::create_dir(&dir).unwrap();
        let helper = dir.join("helper");
        let restricted = "1000 1000 1\n";
        assert_eq!(inspect_helper(&helper, restricted), HelperStatus::Missing);
        std::fs::write(&helper, b"fixture").unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            inspect_helper(&helper, restricted),
            HelperStatus::InvalidFile
        );
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let visible = inspect_helper(&helper, restricted);
        assert!(visible.installed());
        assert_eq!(visible.trust(), "requires_host_check");
        assert_eq!(
            inspect_helper(&helper, "0 0 4294967295"),
            HelperStatus::Untrusted
        );
        assert_eq!(inspect_helper(&helper, "0 1000 1"), HelperStatus::Visible);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn plan() -> Plan {
        Plan {
            id: "a".repeat(32),
            owner: "operator".into(),
            expires_at: 600,
            profile: Profile {
                executable: "/usr/bin/printf".into(),
                args: vec!["\u{1b}\n\u{202e}$HOME".into()],
                timeout_seconds: 5,
                interactive: false,
                pty: false,
                extended_runtime: true,
                max_output_bytes: 64,
                head_tail: false,
                cpu_percent: 50,
                memory_bytes: 32 * 1024 * 1024,
            },
        }
    }

    #[test]
    fn review_displays_literal_arguments_without_terminal_controls() {
        let plan = plan();
        assert!(plan.validate().is_ok());
        let preview = plan.review();
        assert!(preview.contains("argv[1] = \"\\u{1b}\\n\\u{202e}$HOME\""));
        assert!(!preview.contains(['\u{1b}', '\u{202e}']));
    }

    #[test]
    fn plan_has_bounded_arguments_and_required_host_limits() {
        let mut plan = plan();
        plan.profile.timeout_seconds = 0;
        assert!(plan.validate().is_err());
        plan.profile.timeout_seconds = 1;
        plan.profile.cpu_percent = 0;
        assert!(plan.validate().is_err());
        plan.profile.cpu_percent = 50;
        plan.profile.args = vec!["\n".repeat(1024); 4];
        assert!(plan.validate().is_err());
        plan.profile.args.clear();
        plan.profile.executable = "/tmp/program".into();
        assert!(plan.validate().is_err());
    }
}
