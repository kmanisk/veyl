//! Serializes job admission and hands a signed starting record to the runner.

use std::io::{self, ErrorKind, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use mcp_gateway::security::audit::{AuditAction, AuditPhase};
use sha2::{Digest, Sha256};

use super::config::Profile;
use super::receipt::{Receipt, State};
use super::resources::Scopes;
use super::runner::{Launch, STANDARD_WIRE_LIMIT, WIRE_LIMIT};
use super::store::HISTORY_LIMIT;
use super::{JobPolicy, JobRoot, Jobs, invalid, logs, now, process, random_hex, record};

const GLOBAL_JOBS: usize = 8;
const CLIENT_JOBS: usize = 5;

impl Jobs {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn start(
        &self,
        owner: &str,
        root: &JobRoot,
        name: String,
        profile: Profile,
        policy: JobPolicy<'_>,
        request_id: Option<&str>,
        worktree_repo: Option<&std::path::Path>,
        host_approval: bool,
    ) -> io::Result<(Receipt, bool)> {
        super::sandbox::check_inherited_fds()?;
        let native_sudo = self.native_sudo && policy.full && !host_approval;
        if native_sudo && (self.scopes.is_none() || policy.broad.is_some()
            || policy.workspace_mounts.is_some()
            || (policy.native_authority.is_none() && policy.oauth.is_none()))
        {
            return Err(io::Error::new(ErrorKind::PermissionDenied,
                "Native sudo requires the host user manager and an authorized native YOLO admission"));
        }
        let sandbox_roots = policy
            .workspace_mounts
            .unwrap_or_default()
            .iter()
            .map(|root| root.identity().clone())
            .collect::<Vec<_>>();
        for root in &sandbox_roots {
            root.handle()?;
        }
        if policy.broad.is_some() || policy.workspace_mounts.is_some() {
            super::sandbox::validate_executable(&profile.executable)?;
        }
        let root = root.identity();
        let handle=root.handle()?;
        let oauth_binding = policy.oauth.map(super::session::OAuthBinding::from_auth);
        if policy.oauth_bounded_workspace {
            if !policy.oauth_family || policy.yolo || policy.broad.is_some() {
                return Err(invalid());
            }
            mcp_gateway::security::linux_fs::bounded_oauth_workspace(root.path())?;
        }
        if policy.oauth_family {
            if !policy.full && self.scopes.is_none() {
                return Err(io::Error::from(ErrorKind::Unsupported));
            }
            let interactive_allowed = profile.interactive
                && policy.session.as_ref().is_some_and(|session| session.oauth.is_some());
            let oauth_yolo = policy.full
                && !policy.oauth_bounded_workspace
                && oauth_binding.is_some();
            let oauth_standard = !policy.yolo
                && !policy.full
                && policy.broad.is_none()
                && worktree_repo.is_none()
                && policy.workspace_mounts.is_some_and(|r| r.is_empty());
            if !super::oauth_owner(owner)
                || !(oauth_yolo || oauth_standard)
                || (!oauth_yolo && profile.extended_runtime)
                || (!interactive_allowed && (profile.interactive || profile.pty || policy.session.is_some()))
            {
                return Err(invalid());
            }
            if !oauth_yolo && (profile.timeout_seconds > super::config::SHORT_RUNTIME_MAX
                || profile.cpu_percent > policy.job_cpu_percent_limit.min(100)
                || profile.memory_bytes > policy.job_memory_bytes_limit.min(super::config::default_memory())
                || profile.max_output_bytes > policy.job_output_limit_bytes.min(super::config::MAX_OUTPUT))
            {
                return Err(invalid());
            }
            if !oauth_yolo && !profile.oauth_safe(interactive_allowed) {
                return Err(invalid());
            }
            if !oauth_yolo {
                super::sandbox::verify_oauth_workspace(&handle)?;
            }
        }
        let session = if profile.interactive {
            if !policy.full && (self.scopes.is_none()
                || (policy.broad.is_none() && policy.workspace_mounts.is_none()))
            {
                return Err(io::Error::from(ErrorKind::Unsupported));
            }
            Some(super::session::Binding::new(
                policy.session.ok_or_else(invalid)?,
                root,
                profile.pty,
            ))
        } else {
            None
        };
        if let Some(plan) = policy.broad {
            plan.validate()?;
        } else if policy.workspace_mounts.is_some() {
            super::sandbox::probe()?;
        }
        let _transaction = self.store.lock(false)?;
        let ids = self.store.jobs()?;
        let mut history_count = ids.len();
        // Old unsigned mappings cannot prove the admitted request fingerprint.
        // Refuse reuse rather than accidentally launching the old action twice.
        if let Some(id) = request_id
            && self.store.get_request_id(id)?.is_some()
        {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "Legacy request ID cannot be safely replayed; inspect the original job",
            ));
        }
        let request_key = request_id.map(|id| {
            let mut hash = Sha256::new();
            hash.update(owner.as_bytes());
            hash.update([0]);
            hash.update(id.as_bytes());
            format!("{:x}", hash.finalize())
        });
        if let Some(operation) = policy.scoped_operation
            && (!operation.valid() || request_id != Some(operation.request_id.as_str())
                || worktree_repo != Some(root.path()) || policy.full || policy.yolo
                || policy.native_authority.is_some() || policy.oauth_family || policy.session.is_some()
                || policy.broad.is_some() || !policy.workspace_mounts.is_some_and(|r| r.is_empty())
                || policy.goal_binding.is_some() || self.scopes.is_none()
                || !operation.matches_profile(&name, &profile))
        {
            return Err(invalid());
        }
        if policy.confined_authority.is_some() && policy.goal_binding.is_none() {
            return Err(invalid());
        }
        if let Some(expected) = policy.goal_binding
            && (request_key.is_none() || name != "task_run"
                || !(policy.full && policy.native_authority.is_some() && policy.confined_authority.is_none()
                    || !policy.full && policy.native_authority.is_none() && policy.confined_authority.is_some()
                        && !policy.yolo && policy.workspace_mounts.is_some_and(|r| r.is_empty())
                        && policy.broad.is_none() && !policy.oauth_family && policy.session.is_none()
                        && policy.oauth.is_none() && worktree_repo.is_none() && !host_approval
                        && self.scopes.is_some() && !profile.interactive && !profile.head_tail
                        && super::sandbox::verify_oauth_workspace(&handle).is_ok())
                || super::goal_binding(policy.native_authority, policy.confined_authority, profile.timeout_seconds,
                    profile.cpu_percent, profile.memory_bytes, profile.max_output_bytes) != expected)
        {
            return Err(invalid());
        }
        let mut global = 0;
        let mut owned = 0;
        let mut finalized = Vec::new();
        for id in ids {
            if let Some(receipt) = self.read_if_published(&self.store.job(&id)?)? {
                if request_key.is_some() && receipt.request_key == request_key {
                    if receipt.client_id != owner
                        || receipt.goal_binding.as_deref() != policy.goal_binding
                        || receipt.scoped_operation.as_ref() != policy.scoped_operation
                        || receipt.oauth_family != policy.oauth_family
                        || receipt.oauth_bounded_workspace != policy.oauth_bounded_workspace
                        || receipt.ephemeral_worktree != worktree_repo.is_some()
                        || receipt.profile != name
                        || receipt.argv_sha256 != profile.argv_hash()
                        || receipt.host.is_some() != host_approval
                        || receipt.cwd != root.path()
                        || receipt.session != session
                        || receipt.oauth != oauth_binding
                        || receipt.timeout_seconds != profile.timeout_seconds
                        || receipt.max_output_bytes != profile.max_output_bytes
                        || receipt.head_tail != profile.head_tail
                        || receipt.cpu_percent != profile.cpu_percent
                        || receipt.memory_bytes != profile.memory_bytes
                        || receipt.yolo != policy.yolo
                        || receipt.full != policy.full
                        || receipt.native_sudo != native_sudo
                        || receipt.native_authority != policy.native_authority.map(super::session::NativeAuthority::new)
                        || receipt.confined_authority.as_ref() != policy.confined_authority
                        || receipt.broad.as_ref() != policy.broad
                        || receipt.isolated
                            != (policy.workspace_mounts.is_some() || policy.broad.is_some())
                        || receipt.sandbox_roots != sandbox_roots
                    {
                        return Err(io::Error::new(
                            ErrorKind::InvalidInput,
                            "Request ID already belongs to a different admitted operation",
                        ));
                    }
                    return Ok((receipt, true));
                }
                if receipt.state.active() || receipt.state == State::Uncertain {
                    global += 1;
                    owned += usize::from(receipt.client_id == owner);
                } else if receipt.client_id == owner && !receipt.goal_pending && receipt.linked_goals.is_empty() {
                    finalized.push((receipt.created_at, receipt.job_id));
                }
            }
        }
        if let Some(limit) = policy.job_retention_count {
            finalized.sort_unstable();
            let excess = finalized.len().saturating_sub(limit);
            for (_, id) in finalized.into_iter().take(excess) {
                self.store.remove_finalized(&id)?;
                history_count -= 1;
            }
        }
        if profile.timeout_seconds > policy.job_runtime_limit_seconds {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "Requested job exceeds the locally configured client runtime limit",
            ));
        }
        // Longer unattended work needs a manager-side time and resource backstop.
        if !policy.full && profile.timeout_seconds > super::config::SHORT_RUNTIME_MAX
            && (self.scopes.is_none()
                || (policy.broad.is_none() && policy.workspace_mounts.is_none()))
        {
            return Err(io::Error::from(ErrorKind::Unsupported));
        }
        if history_count >= HISTORY_LIMIT || global >= GLOBAL_JOBS || owned >= CLIENT_JOBS {
            return Err(io::Error::from(ErrorKind::WouldBlock));
        }

        if !host_approval && policy.full && (profile.cpu_percent != 0 || profile.memory_bytes != 0) && self.scopes.is_none() {
            return Err(io::Error::from(ErrorKind::Unsupported));
        }
        let job_id = random_hex()?;
        let mut worktree = worktree_repo
            .map(|repo| match policy.scoped_operation {
                Some(_) => super::worktree::Worktree::snapshot_plan(repo, &job_id),
                None => super::worktree::Worktree::create(repo, &job_id),
            })
            .transpose()?;
        let mut receipt = Receipt {
            job_id,
            client_id: owner.to_owned(),
            oauth_family:policy.oauth_family,
            oauth_bounded_workspace:policy.oauth_bounded_workspace,
            profile: name,
            argv_sha256: profile.argv_hash(),
            executable: Some(profile.executable.clone()),
            ephemeral_worktree: worktree.is_some(),
            worktree_repo: worktree.as_ref().map(|wt| wt.repo.clone()),
            worktree_path: worktree.as_ref().map(|wt| wt.path.clone()),
            worktree_cleaned: worktree.as_ref().map(|_| false),
            root: root.path().to_owned(),
            session,
            oauth: oauth_binding,
            oauth_policy: policy.oauth.map(|oauth| oauth.config.to_owned()),
            oauth_launch: policy.session.and_then(super::session::LaunchAuthority::new),
            native_authority: policy.native_authority.map(super::session::NativeAuthority::new),
            confined_authority: policy.confined_authority.cloned(),
            host: if host_approval {
                Some(super::host::Approval::new(&profile, policy)?)
            } else {
                None
            },
            cwd: root.path().to_owned(),
            timeout_seconds: profile.timeout_seconds,
            max_output_bytes: profile.max_output_bytes,
            head_tail: profile.head_tail,
            stdout_tail: None,
            stderr_tail: None,
            cpu_percent: profile.cpu_percent,
            memory_bytes: profile.memory_bytes,
            state: State::Starting,
            created_at: now(),
            execution_duration_ms: None,
            elapsed_clock: None,
            launch_nonce: random_hex()?,
            request_key,
            goal_binding: policy.goal_binding.map(str::to_owned),
            goal_pending: policy.goal_binding.is_some() || policy.scoped_operation.is_some(),
            linked_goals: Vec::new(),
            scoped_operation: policy.scoped_operation.cloned(),
            runner: None,
            child: None,
            cancel_requested: false,
            exit_code: None,
            signal: None,
            stdout_truncated: false,
            stderr_truncated: false,
            stdout_bytes: 0,
            stderr_bytes: 0,
            stdout_sha256: None,
            stderr_sha256: None,
            resource_ceilings_enforced: false,
            yolo: policy.yolo,
            full: policy.full,
            native_sudo,
            isolated: policy.workspace_mounts.is_some() || policy.broad.is_some(),
            broad: policy.broad.cloned(),
            sandbox_roots: sandbox_roots.clone(),
        };
        if host_approval {
            super::host::Plan::from_receipt(&receipt)?;
            if !super::host::authorized(&receipt) {
                return Err(io::Error::from(ErrorKind::PermissionDenied));
            }
        }
        let job = self.store.create(&receipt.job_id)?;
        let lease = job.init_files()?;
        let audit_id = {
            let mut audit = self.audit.lock().map_err(|_| invalid())?;
            let id = audit.identity()?;
            record(
                &mut audit,
                &receipt,
                AuditAction::JobStart,
                AuditPhase::Intent,
            )?;
            id
        };
        if let Some(host) = &mut receipt.host {
            host.audit_id = audit_id;
        }
        job.save(&receipt)
            .map_err(|e| super::api::at_stage(e, "receipt_publication", Some(&receipt.job_id)))?;
        if host_approval {
            return Ok((receipt, false));
        }
        if let Some(wt) = &mut worktree {
            wt.disarm();
        }
        // Scoped export runs in the one-shot leased runner, outside both
        // admission locks. Its signed receipt already names the snapshot.
        let prepared = (|| -> io::Result<Option<JobRoot>> {
            if policy.scoped_operation.is_none() && let Some(wt) = &worktree {
                return JobRoot::open(&wt.path).map(Some).map_err(io::Error::other);
            }
            Ok(None)
        })();
        let worktree_root = match prepared {
            Ok(root) => root,
            Err(error) => {
                drop(lease);
                let id = receipt.job_id.clone();
                let mut failed = receipt;
                self.reconcile(&job, &mut failed)
                    .map_err(|e| super::api::at_stage(e, "launch_reconciliation", Some(&id)))?;
                return Err(super::api::at_stage(error, "workspace_preparation", Some(&id)));
            }
        };
        let execution_root = worktree_root.as_ref().map_or(root, JobRoot::identity);

        // A transient scope, when available, also survives systemd restarting
        // the gateway service. Native jobs need no resource quotas for it.
        let scope = self.scopes.as_ref();
        let launch = Launch {
            store: self.store.path().to_owned(),
            audit: self.audit_path.clone(),
            audit_limits: self.audit_limits,
            audit_id,
            root: execution_root.clone(),
            profile,
            job_id: receipt.job_id.clone(),
            nonce: receipt.launch_nonce.clone(),
            session: receipt.session.clone(),
            oauth: receipt.oauth.clone(),
            oauth_policy: receipt.oauth_policy.clone(),
            scoped: scope.is_some(),
            native_sudo,
            native_home: policy.full.then(|| std::env::var_os("HOME")).flatten().map(Into::into),
            yolo: receipt.yolo,
            isolated: receipt.isolated,
            broad: receipt.broad.clone(),
            sandbox_roots,
            scoped_operation: receipt.scoped_operation.clone(),
            #[cfg(feature = "test-hooks")]
            crash_snapshot: std::env::var_os("VEYL_TEST_SCOPED_EXPORT_CRASH").as_deref()
                == Some(std::ffi::OsStr::new("1")),
            #[cfg(feature = "test-hooks")]
            hold_snapshot: std::env::var_os("VEYL_TEST_SCOPED_EXPORT_HOLD").as_deref()
                == Some(std::ffi::OsStr::new("1")),
        };
        if let Err(error) = start_runner(launch, lease, scope, policy.full) {
            let id = receipt.job_id.clone();
            let mut failed = receipt;
            self.reconcile(&job, &mut failed)
                .map_err(|e| super::api::at_stage(e, "launch_reconciliation", Some(&id)))?;
            return Err(super::api::at_stage(error, "runner_launch", Some(&id)));
        }
        Ok((receipt, false))
    }
}

fn start_runner(launch: Launch, lease: std::fs::File, scopes: Option<&Scopes>, native: bool) -> io::Result<()> {
    let message = serde_json::to_vec(&launch)?;
    if message.len() as u64 > if native { WIRE_LIMIT } else { STANDARD_WIRE_LIMIT } {
        return Err(io::Error::new(ErrorKind::InvalidInput, "Serialized launch exceeds wire budget"));
    }
    let mut command = match scopes {
        Some(scopes) if launch.native_sudo => scopes.native_command(
            &launch.job_id,
            launch.profile.timeout_seconds,
            launch.profile.cpu_percent,
            launch.profile.memory_bytes,
        ),
        Some(scopes) => scopes.command(
            &launch.job_id,
            "--job-runner",
            launch.profile.timeout_seconds,
            launch.profile.cpu_percent,
            launch.profile.memory_bytes,
        ),
        None if launch.native_sudo => return Err(invalid()),
        None => {
            let mut command = Command::new("/proc/self/exe");
            command.env_clear().arg("--job-runner");
            command
        }
    };
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(lease)
        .stderr(Stdio::null())
        .spawn()?;
    drop(command);
    let message_sent = child
        .stdin
        .take()
        .ok_or_else(invalid)
        .and_then(|pipe| send_launch(pipe, &message));
    // HTTP dispatch already has an executor. A foreground goal controller
    // supplies its own short-lived waiter so it can detach cleanly on exit.
    let reap = move || { let _ = child.wait(); };
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn_blocking(reap);
    } else {
        thread::Builder::new().name("veyl-job-reaper".into()).spawn(reap)?;
    }
    message_sent
}

fn send_launch(mut pipe: std::process::ChildStdin, mut message: &[u8]) -> io::Result<()> {
    logs::nonblocking(&pipe)?;
    let deadline = Instant::now() + Duration::from_secs(1);
    while !message.is_empty() {
        match pipe.write(message) {
            Ok(0) => return Err(io::Error::from(ErrorKind::WriteZero)),
            Ok(written) => message = &message[written..],
            Err(error) if error.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                thread::sleep(process::TICK);
            }
            Err(error) if error.kind() == ErrorKind::Interrupted && Instant::now() < deadline => (),
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
