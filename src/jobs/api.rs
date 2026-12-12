//! Validates tool inputs and returns owner-scoped, bounded responses.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use mcp_gateway::security::audit::{AuditAction, AuditPhase};

use crate::tools::registry::{Tool, tool_text};

use super::config::{MAX_OUTPUT, Profile, SHORT_RUNTIME_MAX};
use super::receipt::Receipt;
use super::store::{JobDir, valid_id};
use super::{JobPolicy, JobRoot, Jobs, SHORT_TIMEOUT, invalid, logs, process, record};

/// Verify a check submitted by a separately authenticated static Standard
/// reviewer. The opaque request key commits to the operator's check plan.
/// No recovery, execution, or retention mutation occurs in this path.
pub(crate) fn verify_review_receipt(
    state: &Path, reviewer: &str, request: &str, workspace: &Path,
    operation: &super::ScopedOperation, expected_stdout: &str,
) -> Result<(String, String), String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let spec=&operation.profile;
    if !operation.valid() || !operation.read_only || operation.request_id!=request {
        return Err("Invalid review operation".into());
    }
    let mut hash = Sha256::new();
    hash.update(reviewer.as_bytes());
    hash.update([0]);
    hash.update(request.as_bytes());
    let key = format!("{:x}", hash.finalize());
    let verify = || -> io::Result<(String, String)> {
        let store = super::store::Store::open(state, false)?;
        let _transaction = store.lock(false)?;
        let mut result = None;
        for id in store.jobs()? {
            let job = store.job(&id)?;
            let (receipt, digest) = match job.read_with_digest() {
                Ok(value) => value,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            if receipt.client_id != reviewer || receipt.request_key.as_deref() != Some(key.as_str()) {
                continue;
            }
            if result.is_some() || receipt.profile != spec.name
                || receipt.argv_sha256 != spec.argv_sha256
                || receipt.timeout_seconds != spec.timeout_seconds
                || receipt.cpu_percent != spec.cpu_percent
                || receipt.memory_bytes != spec.memory_bytes
                || receipt.max_output_bytes != spec.max_output_bytes
                || receipt.root != workspace || receipt.cwd != workspace
                || receipt.full || receipt.yolo || !receipt.isolated
                || receipt.oauth_family || !receipt.ephemeral_worktree
                || receipt.scoped_operation.as_ref()!=Some(operation) || !receipt.goal_pending
                || !receipt.resource_ceilings_enforced || receipt.worktree_cleaned!=Some(true)
                || receipt.worktree_repo.as_deref()!=Some(workspace)
                || receipt.session.is_some() || receipt.oauth.is_some()
                || receipt.native_authority.is_some() || receipt.broad.is_some()
                || !receipt.sandbox_roots.is_empty() || receipt.head_tail
                || receipt.state != super::receipt::State::Exited || receipt.exit_code != Some(0)
                || receipt.stdout_truncated || receipt.stderr_truncated
                || receipt.stderr_bytes != 0
                || receipt.stdout_sha256.as_deref() != Some(expected_stdout)
                || receipt.stderr_sha256.as_deref() != Some(&format!("{:x}", Sha256::digest(b"")))
            {
                return Err(invalid());
            }
            let _lease = job.idle_lease()?.ok_or_else(invalid)?;
            let mut stdout = Vec::new();
            job.open_log("stdout.log", rustix::fs::OFlags::RDONLY)?
                .take(spec.max_output_bytes as u64 + 1).read_to_end(&mut stdout)?;
            if stdout.len() != receipt.stdout_bytes || stdout.len() > spec.max_output_bytes
                || format!("{:x}", Sha256::digest(&stdout)) != expected_stdout
                || job.open_log("stderr.log", rustix::fs::OFlags::RDONLY)?.metadata()?.len() != 0
            {
                return Err(invalid());
            }
            result = Some((id, digest));
        }
        result.ok_or_else(invalid)
    };
    verify().map_err(|_| "Independent check receipt missing, invalid, incomplete, or unexpected".into())
}

const PAGE_SIZE: usize = 40;

/// Fixed, non-secret execution boundary. Preserve the OS category without
/// exposing command text, paths, credentials or another owner's receipts.
#[derive(Debug)]
struct StageError {
    stage: &'static str,
    job_id: Option<String>,
    cause: io::Error,
}
impl std::fmt::Display for StageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Job failed at {}", self.stage)
    }
}
impl std::error::Error for StageError {}

pub(super) fn at_stage(error: io::Error, stage: &'static str, id: Option<&str>) -> io::Error {
    if error.get_ref().is_some_and(|e| e.is::<StageError>()) {
        return error;
    }
    io::Error::new(error.kind(), StageError {
        stage, job_id: id.map(str::to_owned), cause: error,
    })
}

fn job_failure(error: &io::Error, request: Option<&str>, known_id: Option<&str>) -> Value {
    let context = error.get_ref().and_then(|e| e.downcast_ref::<StageError>());
    let cause = context.map_or(error, |s| &s.cause);
    let stage = context.map_or("operation", |s| s.stage);
    let id = context.and_then(|s| s.job_id.as_deref()).or(known_id);
    let (category, message) = if stage == "audit_outcome" { ("audit_unavailable", "Audit outcome unavailable; operation status uncertain") } else { match cause.kind() {
        ErrorKind::InvalidInput => ("invalid_input", "Invalid job arguments or limit exceeded"),
        ErrorKind::InvalidData => ("invalid_state", "Job state is invalid or changed"),
        ErrorKind::NotFound => ("not_found", "Job or required resource not found"),
        ErrorKind::PermissionDenied => ("permission_denied", "Job execution denied; verify inherited descriptors and workspace permissions"),
        ErrorKind::Unsupported => ("unsupported", "Required Linux execution isolation unavailable"),
        ErrorKind::WouldBlock => ("capacity_or_busy", "Job capacity reached or resource busy"),
        ErrorKind::TimedOut => ("timeout", "Execution timed out"),
        _ => ("io_failure", "Job operation unavailable or uncertain"),
    }};
    let detail = if cause.kind() == ErrorKind::InvalidInput && cause.raw_os_error().is_none() {
        let description = cause.to_string();
        // All argument_error() values in this module and the budget validator
        // are static, but other callers can wrap arbitrary error messages.
        // Expose only audited fixed prefixes and never raw paths or argv.
        const FIXED: &[&str] = &[
            "Argument count exceeds 32", "Arguments must not contain NUL",
            "Native argument exceeds 16384 UTF-8 bytes",
            "Standard argument exceeds 1024 UTF-8 bytes",
            "Native arguments exceed 32768 total UTF-8 bytes",
            "Standard arguments exceed 8192 total UTF-8 bytes",
            "Serialized launch exceeds wire budget", "Command executable not found", "Command executable not found on the native execution PATH",
            "Request ID already belongs to a different admitted operation",
            "Legacy request ID cannot be safely replayed; inspect the original job",
            "Requested job exceeds the locally configured client runtime limit",
            "Invalid request_id", "Unexpected command argument",
            "Specify exactly one nonempty command or argv",
            "Invalid working directory", "Invalid command time budget",
            "argv must contain only strings", "Use an absolute executable or a name in /usr/bin",
        ];
        FIXED.iter().copied().find(|message| *message == description)
    } else { None };
    let state = match stage {
        "validation" => "not_started_by_this_attempt",
        "receipt_publication" | "workspace_preparation" => "not_started_by_this_attempt",
        "status_or_output" => "admitted",
        _ => "unknown",
    };
    let value = json!({"code":"job_operation_failed","category":category,
        "message":message,"detail":detail,"stage":stage,
        "request_id":request,"job_id":id,"execution_state":state,
        "os_error":cause.raw_os_error(),
        "recovery":if id.is_some() {"Query job_status with job_id; do not retry blindly"}
            else if request.is_some() {"Query job_status with request_id; absence of a retained receipt does not prove nonexecution"}
            else {"Inspect list_jobs and actual effects before retrying; use a stable request_id for future commands"}});
    tool_text(true, &value.to_string())
}


pub(crate) fn audit_outcome_failure(args: Option<&Value>, result: &Value) -> Value {
    let request = args.and_then(Value::as_object).and_then(|args| request_id(args).ok().flatten());
    let receipt = result["content"][0]["text"].as_str()
        .and_then(|text| serde_json::from_str::<Value>(text).ok());
    let id = receipt.as_ref().and_then(|value| value["job_id"].as_str()).filter(|id| valid_id(id));
    let error = at_stage(io::Error::other("Audit outcome unavailable"), "audit_outcome", id);
    job_failure(&error, request, id)
}

impl Jobs {
    /// Read exact terminal stdout, verifying the signed digest and length under
    /// the same transaction. Missing legacy digests fail closed.
    pub(crate) fn verified_stdout(&self, owner:&str,id:&str,limit:usize)->io::Result<(Vec<u8>,bool)> {
        use sha2::{Digest,Sha256};
        use std::io::Read;
        let _transaction=self.store.lock(false)?;
        let job=self.store.job(id)?;
        let receipt=self.owned_receipt(&job,owner)?;
        if receipt.state!=super::receipt::State::Exited || receipt.exit_code!=Some(0)
            || receipt.stdout_bytes>limit || receipt.head_tail {
            return Err(invalid());
        }
        let _lease=job.idle_lease()?.ok_or_else(invalid)?;
        let mut bytes=Vec::new();
        job.open_log("stdout.log",rustix::fs::OFlags::RDONLY)?
            .take(limit as u64+1).read_to_end(&mut bytes)?;
        if bytes.len()!=receipt.stdout_bytes || bytes.len()>limit
            || receipt.stdout_sha256.as_deref()!=Some(&format!("{:x}",Sha256::digest(&bytes))) {
            return Err(invalid());
        }
        Ok((bytes,receipt.stdout_truncated))
    }

    pub(crate) fn call(
        &self,
        tool: Tool,
        args: Option<&Value>,
        owner: &str,
        root: &JobRoot,
        policy: JobPolicy<'_>,
    ) -> Value {
        if !self.available() {
            return tool_text(true, "Job audit unavailable");
        }
        let empty = serde_json::Map::new();
        let args = match args {
            None if matches!(tool, Tool::ListJobs | Tool::ShellStatus) => &empty,
            Some(Value::Object(args)) => args,
            _ => return tool_text(true, "Expected a job arguments object"),
        };
        let req = request_id(args).ok().flatten();
        let result = match tool {
            Tool::StartJob | Tool::JobStart | Tool::RunCommand => {
                let short = tool == Tool::RunCommand;
                if args.keys().any(|key| {
                    !matches!(key.as_str(), "profile" | "request_id") && !(short && key == "argv")
                }) || args.contains_key("profile") == args.contains_key("argv")
                {
                    return tool_text(
                        true,
                        "Expected exactly one configured job profile or permitted argv, with no unexpected arguments",
                    );
                }
                let req_id = match request_id(args) {
                    Ok(value) => value,
                    Err(_) => return tool_text(true, "Invalid request_id"),
                };
                let selected = match args.len() {
                    _ if args.contains_key("profile") => {
                        args["profile"].as_str().and_then(|name| {
                            self.profiles
                                .named(name)
                                .filter(|profile| !profile.interactive)
                                .map(|profile| (name.to_owned(), profile))
                        })
                    }
                    _ if short && args.contains_key("argv") => {
                        self.profiles.matching(&args["argv"])
                    }
                    _ => return tool_text(true, "Expected exactly one configured job profile"),
                };
                let Some((name, mut profile)) = selected else {
                    return tool_text(true, "Unknown or invalid job profile");
                };
                if short {
                    profile.timeout_seconds = profile.timeout_seconds.min(SHORT_TIMEOUT);
                }
                self.start(owner, root, name, profile, policy, req_id, None, false)
                    .map_err(|e| at_stage(e, "admission", None))
                    .and_then(|(receipt, replay)| {
                        let mut result = if short {
                            self.wait_short(owner, &receipt.job_id).map_err(|e| at_stage(e, "status_or_output", Some(&receipt.job_id)))?
                        } else {
                            self.present_status(&receipt)
                        };
                        if replay {
                            result["idempotent_replay"] = json!(true);
                        }
                        Ok(result)
                    })
            }
            Tool::ListJobs => match args.get("cursor") {
                None if args.is_empty() => self.list(owner, ""),
                Some(Value::String(id)) if args.len() == 1 && valid_id(id) => self.list(owner, id),
                _ => return tool_text(true, "Expected an optional job cursor"),
            },
            Tool::JobStatus if args.contains_key("request_id") => {
                match request_id(args) {
                    Ok(Some(key)) if args.len() == 1 => self.status_by_request(owner, key).map_err(|e| at_stage(e, "receipt_lookup", None)),
                    _ => return tool_text(true, "Expected exactly one job_id or request_id"),
                }
            }
            Tool::JobStatus | Tool::JobLogs | Tool::CancelJob | Tool::JobCancel | Tool::JobWait => {
                if tool == Tool::JobStatus && args.len() != 1 {
                    return tool_text(true, "Expected exactly one job_id or request_id");
                }
                let Some(id) = args
                    .get("job_id")
                    .and_then(Value::as_str)
                    .filter(|id| valid_id(id))
                else {
                    return tool_text(true, "Expected exactly one job identifier");
                };
                self.owned_tool(tool, id, owner, args)
            }
            Tool::ProcessStart
            | Tool::ProcessInput
            | Tool::ProcessResize
            | Tool::ShellStatus
            | Tool::ShellReset => self.session_call(tool, args, owner, root, policy),
            Tool::ExecCommand | Tool::TaskRun => {
                self.dynamic_command(tool, owner, root, args, policy)
                    .map_err(|e| at_stage(e, "operation", None))
            }
            _ => return tool_text(true, "Invalid job tool"),
        };
        match result {
            Ok(mut value) => {
                if let Some(request) = req.filter(|_| matches!(tool,
                    Tool::StartJob | Tool::JobStart | Tool::RunCommand | Tool::ExecCommand | Tool::TaskRun))
                    && let Some(fields) = value.as_object_mut()
                {
                    fields.insert("request_id".into(), json!(request));
                }
                tool_text(false, &value.to_string())
            },
            Err(error) if matches!(tool, Tool::StartJob | Tool::JobStart | Tool::RunCommand | Tool::ExecCommand | Tool::TaskRun)
                || tool == Tool::JobStatus && req.is_some() => {
                job_failure(&error, req, None)
            }
            Err(error) if tool == Tool::ProcessInput && error.kind() == ErrorKind::Other => {
                tool_text(
                    true,
                    "Session input unavailable or delivery uncertain. Query with job_id before sending more input.",
                )
            }
            Err(error) if error.kind() == ErrorKind::NotFound => tool_text(true, "Job not found"),
            Err(error) if error.kind() == ErrorKind::Unsupported => {
                tool_text(true, "Required Linux execution isolation unavailable")
            }
            Err(error) if error.kind() == ErrorKind::PermissionDenied => tool_text(
                true,
                "Job execution denied; verify inherited descriptors and workspace permissions",
            ),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                tool_text(true, "Job capacity reached")
            }
            Err(error) if error.kind() == ErrorKind::TimedOut => {
                tool_text(true, "Execution timed out")
            }
            Err(error) if error.kind() == ErrorKind::InvalidInput => {
                tool_text(true, &format!("Invalid arguments: {error}"))
            }
            Err(error) => job_failure(&error, req, None),
        }
    }

    fn wait_short(&self, owner: &str, id: &str) -> io::Result<Value> {
        let receipt = self.wait_for_end(owner, id, Duration::from_secs(super::SHORT_RESPONSE_WAIT_MAX))?;
        if receipt.state.active() {
            return Err(io::Error::from(ErrorKind::TimedOut));
        }
        let mut status = receipt.status();
        status["logs"] = logs::excerpts(&self.store.job(id)?, &receipt)?;
        Ok(status)
    }

    pub(crate) fn owned_tool(
        &self,
        tool: Tool,
        id: &str,
        owner: &str,
        args: &serde_json::Map<String, Value>,
    ) -> io::Result<Value> {
        let _transaction = self.store.lock(false)?;
        let job = self.store.job(id)?;
        let mut receipt = self.owned_receipt(&job, owner)?;
        match tool {
            Tool::JobStatus => Ok(self.present_status(&receipt)),
            Tool::JobLogs => {
                let number = |key: &str, default: usize| -> io::Result<usize> {
                    match args.get(key) {
                        None => Ok(default),
                        Some(value) => value
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok())
                            .filter(|n| *n <= i64::MAX as usize)
                            .ok_or_else(|| {
                                io::Error::new(
                                    ErrorKind::InvalidInput,
                                    "Expected a nonnegative byte offset or limit",
                                )
                            }),
                    }
                };
                let max_bytes = number("max_bytes", 4096)?.min(65536);
                let base64 = match args.get("encoding") {
                    None => false,
                    Some(Value::String(s)) if s == "utf8" => false,
                    Some(Value::String(s)) if s == "base64" => true,
                    _ => {
                        return Err(io::Error::new(
                            ErrorKind::InvalidInput,
                            "Invalid log encoding",
                        ));
                    }
                };
                let separate =
                    args.contains_key("stdout_offset") || args.contains_key("stderr_offset");
                match args.get("tail") {
                    None | Some(Value::Bool(false)) => (),
                    Some(Value::Bool(true)) => {
                        if separate || args.contains_key("offset") {
                            return Err(argument_error("Tail view does not accept byte cursors"));
                        }
                        return logs::tail_view(&receipt, max_bytes, base64);
                    }
                    _ => return Err(argument_error("Invalid tail view")),
                }
                if base64 {
                    if separate && args.contains_key("offset") {
                        return Err(io::Error::new(
                            ErrorKind::InvalidInput,
                            "Use either offset or independent stream offsets",
                        ));
                    }
                    let offset = number("offset", 0)?;
                    let mut value = logs::excerpts_encoded(
                        &job,
                        &receipt,
                        number("stdout_offset", offset)?,
                        number("stderr_offset", offset)?,
                        max_bytes,
                        true,
                    )?;
                    if !separate {
                        let next = value["next_stdout_offset"]
                            .as_u64()
                            .ok_or_else(super::invalid)?
                            .max(
                                value["next_stderr_offset"]
                                    .as_u64()
                                    .ok_or_else(super::invalid)?,
                            );
                        let object = value.as_object_mut().ok_or_else(super::invalid)?;
                        for key in [
                            "stdout_offset",
                            "stderr_offset",
                            "next_stdout_offset",
                            "next_stderr_offset",
                        ] {
                            object.remove(key);
                        }
                        value["offset"] = json!(offset);
                        value["next_offset"] = json!(next);
                    }
                    return Ok(value);
                }
                if separate {
                    if args.contains_key("offset") {
                        return Err(io::Error::new(
                            ErrorKind::InvalidInput,
                            "Use either offset or independent stream offsets",
                        ));
                    }
                    logs::excerpts_streams(
                        &job,
                        &receipt,
                        number("stdout_offset", 0)?,
                        number("stderr_offset", 0)?,
                        max_bytes,
                    )
                } else if args.contains_key("offset") || args.contains_key("max_bytes") {
                    logs::excerpts_offset(&job, &receipt, number("offset", 0)?, max_bytes)
                } else {
                    logs::excerpts(&job, &receipt)
                }
            }
            Tool::JobWait => {
                let timeout_secs = super::job_wait_seconds(args.get("timeout_seconds"));
                drop(_transaction);
                let final_receipt =
                    self.wait_for_end(owner, id, Duration::from_secs(timeout_secs))?;
                Ok(self.present_status(&final_receipt))
            }
            Tool::CancelJob | Tool::JobCancel => {
                if receipt.state.active() && !receipt.cancel_requested {
                    let mut audit = self.audit.lock().map_err(|_| invalid())?;
                    record(
                        &mut audit,
                        &receipt,
                        AuditAction::JobCancel,
                        AuditPhase::Intent,
                    )?;
                    receipt.cancel_requested = true;
                    job.save(&receipt)?;
                }
                if receipt.host.is_some() && receipt.cancel_requested {
                    self.reconcile(&job, &mut receipt)?;
                }
                if receipt.state.active() {
                    drop(_transaction);
                    return Ok(self
                        .wait_for_end(owner, id, Duration::from_secs(2))?
                        .status());
                }
                Ok(self.present_status(&receipt))
            }
            _ => Err(invalid()),
        }
    }

    fn wait_for_end(&self, owner: &str, id: &str, timeout: Duration) -> io::Result<Receipt> {
        self.wait_for_receipt(owner, id, timeout, |_| false)
    }

    /// A one-shot SSH helper must survive until the scope has resolved its
    /// pinned executable and the runner has saved its signed identity.
    pub(crate) fn confirm_ssh_handoff(&self, owner: &str, id: &str) -> io::Result<Value> {
        let receipt = self.wait_for_receipt(owner, id, Duration::from_secs(5), |receipt| {
            receipt.runner.is_some()
        })?;
        if receipt.state.active() && receipt.runner.is_none() {
            return Err(io::Error::from(ErrorKind::TimedOut));
        }
        Ok(self.present_status(&receipt))
    }

    fn wait_for_receipt(
        &self,
        owner: &str,
        id: &str,
        timeout: Duration,
        ready: impl Fn(&Receipt) -> bool,
    ) -> io::Result<Receipt> {
        let deadline = Instant::now() + timeout;
        loop {
            {
                let _transaction = self.store.lock(false)?;
                let job = self.store.job(id)?;
                let receipt = self.owned_receipt(&job, owner)?;
                if !receipt.state.active() || ready(&receipt) || Instant::now() >= deadline {
                    return Ok(receipt);
                }
            }
            thread::sleep(process::TICK);
        }
    }

    pub(crate) fn list(&self, owner: &str, cursor: &str) -> io::Result<Value> {
        self.list_page(owner, cursor, false,false)
    }

    pub(crate) fn list_admin(&self, owner: &str, cursor: &str) -> io::Result<Value> {
        self.list_page(owner, cursor, true,false)
    }

    // Only the authenticated local operator of an isolated OAuth profile
    // may aggregate its family-owned receipts, including revoked families.
    pub(crate) fn list_admin_oauth(&self,cursor:&str)->io::Result<Value>{
        self.list_page("",cursor,true,true)
    }
    pub(crate) fn oauth_admin_owner(&self,id:&str)->io::Result<String>{
        let _transaction=self.store.lock(false)?;
        let receipt=self.store.job(id)?.read()?;
        if !receipt.oauth_family || !super::oauth_owner(&receipt.client_id){
            return Err(io::Error::from(ErrorKind::NotFound));
        }
        Ok(receipt.client_id)
    }
    fn list_page(&self, owner: &str, cursor: &str, admin: bool, oauth_admin:bool) -> io::Result<Value> {
        let _transaction = self.store.lock(false)?;
        let mut receipts = Vec::new();
        let mut next = None;
        for id in self
            .store
            .jobs()?
            .into_iter()
            .filter(|id| id.as_str() > cursor)
        {
            let job = self.store.job(&id)?;
            let Some(receipt) = self.read_if_published(&job)? else {
                continue;
            };
            if if oauth_admin { !receipt.oauth_family || !super::oauth_owner(&receipt.client_id) } else {receipt.client_id != owner} {
                continue;
            }
            if receipts.len() == PAGE_SIZE {
                next = receipts
                    .last()
                    .and_then(|receipt: &Value| receipt.get("job_id"))
                    .cloned();
                break;
            }
            let mut status = self.present_status(&receipt);
            if admin {
                status["created_at"] = json!(receipt.created_at);
                status["cwd"] = json!(receipt.cwd);
                status["profile"] = json!(receipt.profile);
                status["client"] = json!(receipt.client_id);
                status["executable"] = json!(receipt.executable);
                status["argv_sha256"] = json!(receipt.argv_sha256);
                status["timeout_seconds"] = json!(receipt.timeout_seconds);
                status["max_output_bytes"] = json!(receipt.max_output_bytes);
            }
            receipts.push(status);
        }
        Ok(json!({"jobs":receipts,"next_cursor":next}))
    }

    pub(super) fn owned_receipt(&self, job: &JobDir<'_>, owner: &str) -> io::Result<Receipt> {
        let mut receipt = job.read()?;
        if receipt.client_id != owner {
            return Err(io::Error::from(ErrorKind::NotFound));
        }
        self.reconcile(job, &mut receipt)?;
        Ok(receipt)
    }

    pub(crate) fn owned_receipt_state(
        &self,
        id: &str,
        owner: &str,
    ) -> io::Result<mcp_gateway::core::lifecycle::JobState> {
        let _transaction = self.store.lock(false)?;
        let job = self.store.job(id)?;
        Ok(self.owned_receipt(&job, owner)?.state)
    }

    /// A detached runner remains responsible for finishing the job after an
    /// HTTP restart. The new HTTP instance must not assert a fresh RUNNING
    /// observation for a job it did not launch. This is a presentation-only
    /// uncertainty marker: the signed receipt stays RUNNING, concurrency
    /// limits still count it, and the runner can publish its real final state.
    pub(super) fn present_status(&self, receipt: &Receipt) -> Value {
        let mut status = receipt.status();
        if receipt.state.active() && self.recovered.contains(&receipt.job_id)
            && receipt.host.as_ref().is_none_or(|host| host.claimed)
        {
            status["state"] = json!("uncertain");
            if let Some(fields) = status.as_object_mut() {
                fields.remove("live_elapsed_ms");
            }
            status["recovery"] =
                json!("detached runner may still be active; awaiting final receipt");
        }
        status
    }

    /// Ad-hoc commands use the same signed, supervised runner as profiles.
    /// Never launch a caller-selected program or Git operation in the gateway.
    fn dynamic_command(
        &self,
        tool: Tool,
        owner: &str,
        root: &JobRoot,
        args: &serde_json::Map<String, Value>,
        policy: JobPolicy<'_>,
    ) -> io::Result<Value> {
        let task = tool == Tool::TaskRun;
        let elevated = match args.get("privileged") {
            Some(Value::Bool(true)) if policy.full && self.native_sudo => {
                if args.get("argv").is_none() || args.get("command").is_some() {
                    return Err(argument_error("Privileged execution requires explicit argv"));
                }
                true
            }
            Some(Value::Bool(true)) if policy.full => return self.request_host_job(tool, owner, root, args, policy),
            Some(Value::Bool(false)) if policy.full => false,
            Some(_) => return Err(argument_error("Privileged job selection requires native YOLO and a boolean value")),
            None => false,
        };
        if args.keys().any(|key| {
            !matches!(
                key.as_str(),
                "command" | "argv" | "cwd" | "timeout_seconds" | "request_id" | "privileged"
            ) && !(task
                && matches!(
                    key.as_str(),
                    "wait_seconds" | "ephemeral_worktree" | "head_tail"
                )) && !((task || policy.full)
                    && matches!(key.as_str(), "cpu_percent" | "memory_bytes" | "max_output_bytes"))
        }) {
            return Err(argument_error("Unexpected command argument"));
        }
        if !policy.full && policy.broad.is_none() && policy.workspace_mounts.is_none() {
            return Err(io::Error::from(ErrorKind::Unsupported));
        }
        let ephemeral = match args.get("ephemeral_worktree") {
            None => false,
            Some(value) => value
                .as_bool()
                .ok_or_else(|| argument_error("Invalid ephemeral_worktree"))?,
        };
        if policy.oauth_family
            && !policy.full
            && (ephemeral || args.get("cwd").is_some_and(|v| v.as_str() != Some(".")))
        {
            return Err(argument_error("OAuth dynamic commands use only the approved workspace root; worktrees are disabled"));
        }
        let req = request_id(args)?;
        let number = |key: &str, default: u64, min: u64, max: u64| -> io::Result<u64> {
            match args.get(key) {
                None => Ok(default),
                Some(value) => value
                    .as_u64()
                    .filter(|n| *n >= min && *n <= max)
                    .ok_or_else(|| argument_error("Invalid command time budget")),
            }
        };
        let timeout = if policy.full && args.get("timeout_seconds").is_none() {
            policy.native_default_timeout.unwrap_or(0)
        } else {
            number(
                "timeout_seconds",
                if task { super::TASK_TIMEOUT_DEFAULT.min(policy.job_runtime_limit_seconds) } else { 30 },
                1,
                if task || policy.full { policy.job_runtime_limit_seconds } else { SHORT_RUNTIME_MAX },
            )?
        };
        let wait = if policy.full && timeout == 0 && !task {
            2
        } else if task && policy.oauth_family {
            number("wait_seconds", super::OAUTH_WAIT_MAX, 0, super::OAUTH_WAIT_MAX)?
        } else if task {
            number("wait_seconds", 15, 0, 60)?.min(super::STATIC_COMMAND_WAIT_MAX)
        } else if policy.oauth_family { timeout.saturating_add(2).min(2) } else {
            timeout.saturating_add(2).min(super::STATIC_COMMAND_WAIT_MAX)
        };
        let cwd = match args.get("cwd") {
            None => None,
            Some(value) => Some(
                value
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| argument_error("Invalid working directory"))?,
            ),
        };
        let (executable, argv) = match (args.get("command"), args.get("argv")) {
            (Some(Value::String(command)), None) if !command.trim().is_empty() => (
                "/usr/bin/sh".to_owned(),
                vec!["-c".to_owned(), command.clone()],
            ),
            (None, Some(Value::Array(values))) if !values.is_empty() => {
                let strings = values
                    .iter()
                    .map(|value| {
                        value
                            .as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| argument_error("argv must contain only strings"))
                    })
                    .collect::<io::Result<Vec<_>>>()?;
                let program = &strings[0];
                let executable = if Path::new(program).is_absolute() {
                    program.clone()
                } else if !program.is_empty()
                    && !program.contains('/')
                    && program != "."
                    && program != ".."
                {
                    if policy.full {
                        native_executable(program)?
                    } else {
                        format!("/usr/bin/{program}")
                    }
                } else {
                    return Err(argument_error(
                        "Use an absolute executable or a name in /usr/bin",
                    ));
                };
                (executable, strings[1..].to_vec())
            }
            _ => {
                return Err(argument_error(
                    "Specify exactly one nonempty command or argv",
                ));
            }
        };
        let (executable, argv) = if elevated {
            let mut sudo_args = vec!["-n".to_owned(), "--".to_owned(), executable];
            sudo_args.extend(argv);
            ("/usr/bin/sudo".to_owned(), sudo_args)
        } else {
            (executable, argv)
        };
        let mut profile = Profile {
            head_tail: match args.get("head_tail") {
                None => false,
                Some(v) => v.as_bool().ok_or_else(|| argument_error("Invalid head_tail"))?,
            },
            interactive: false,
            pty: false,
            executable,
            args: argv,
            timeout_seconds: timeout,
            extended_runtime: policy.full || task && timeout > SHORT_RUNTIME_MAX,
            max_output_bytes: if task || policy.full {
                number(
                    "max_output_bytes",
                    super::TASK_OUTPUT_DEFAULT.min(policy.job_output_limit_bytes as u64),
                    1,
                    policy.job_output_limit_bytes as u64,
                )? as usize
            } else {
                MAX_OUTPUT
            },
            cpu_percent: if policy.full {
                number("cpu_percent", policy.job_cpu_percent_limit, 10, if policy.job_cpu_percent_limit == 0 { 1600 } else { policy.job_cpu_percent_limit })?
            } else if task {
                number(
                    "cpu_percent",
                    100.min(policy.job_cpu_percent_limit),
                    10,
                    policy.job_cpu_percent_limit,
                )?
            } else {
                super::config::default_cpu()
            },
            memory_bytes: if policy.full {
                number("memory_bytes", policy.job_memory_bytes_limit, 16 * 1024 * 1024, if policy.job_memory_bytes_limit == 0 { 16 * 1024 * 1024 * 1024 } else { policy.job_memory_bytes_limit })?
            } else if task {
                number(
                    "memory_bytes",
                    super::TASK_MEMORY_DEFAULT.min(policy.job_memory_bytes_limit),
                    16 * 1024 * 1024,
                    policy.job_memory_bytes_limit,
                )?
            } else {
                super::config::default_memory()
            },
        };
        profile.validate(policy.full).map_err(|error| {
            let error = if error.kind() == ErrorKind::NotFound {
                argument_error("Command executable not found")
            } else {
                error
            };
            at_stage(error, "validation", None)
        })?;
        // Revalidate original approved handles before resolving a nested cwd.
        root.identity().handle()?;
        for mount in policy.workspace_mounts.unwrap_or_default() {
            mount.identity().handle()?;
        }
        let canonical = resolve_cwd(root, cwd, policy)?;
        let repo = if ephemeral {
            let repo = super::worktree::repository(&canonical)?;
            let allowed = canonical == repo
                || repo.starts_with(root.path())
                || policy
                    .workspace_mounts
                    .unwrap_or_default()
                    .iter()
                    .any(|mount| repo.starts_with(mount.path()))
                || policy.full
                || policy.broad.is_some_and(|broad| !broad.is_masked(&repo));
            if !allowed {
                return Err(argument_error(
                    "Git repository is outside the permitted scope",
                ));
            }
            Some(repo)
        } else {
            None
        };
        let effective_root = JobRoot::open(&canonical).map_err(io::Error::other)?;
        if canonical == root.path() && effective_root.identity() != root.identity() {
            return Err(invalid());
        }
        let mut mounts = Vec::new();
        if let Some(approved) = policy.workspace_mounts {
            for source in std::iter::once(root).chain(approved.iter()) {
                if source.path() == canonical
                    || repo
                        .as_ref()
                        .is_some_and(|repo| repo.starts_with(source.path()))
                    || mounts
                        .iter()
                        .any(|item: &JobRoot| item.path() == source.path())
                {
                    continue;
                }
                let copy = JobRoot::open(source.path()).map_err(io::Error::other)?;
                if copy.identity() != source.identity() {
                    return Err(invalid());
                }
                mounts.push(copy);
            }
        }
        let effective_policy = JobPolicy {
            workspace_mounts: policy.workspace_mounts.map(|_| mounts.as_slice()),
            ..policy
        };
        let (receipt, replay) = self.start(
            owner,
            &effective_root,
            if task {
                "task_run".into()
            } else {
                "exec_command".into()
            },
            profile,
            effective_policy,
            req,
            repo.as_deref(),
            false,
        ).map_err(|e| at_stage(e, "admission", None))?;
        let receipt = if wait > 0 && receipt.state.active() {
            self.wait_for_end(owner, &receipt.job_id, Duration::from_secs(wait))
                .map_err(|e| at_stage(e, "status_or_output", Some(&receipt.job_id)))?
        } else {
            receipt
        };
        let logs = self.store.job(&receipt.job_id).and_then(|job| logs::excerpts(&job, &receipt))
            .map_err(|e| at_stage(e, "status_or_output", Some(&receipt.job_id)))?;
        let mut result = self.present_status(&receipt);
        result["stdout"] = logs["stdout"].clone();
        result["stderr"] = logs["stderr"].clone();
        result["truncated"] =
            json!(logs["stdout_truncated"] == true || logs["stderr_truncated"] == true);
        if let Some(ms) = receipt.execution_duration_ms {
            result["duration_ms"] = json!(ms);
        }
        if replay {
            result["idempotent_replay"] = json!(true);
        }
        if task {
            result["task_id"] = json!(receipt.job_id);
            result["ephemeral_worktree"] = json!(receipt.ephemeral_worktree);
            result["checkpoint"] = json!(false);
        }
        Ok(result)
    }
}

pub(super) fn argument_error(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, message)
}

pub(super) fn request_id(args: &serde_json::Map<String, Value>) -> io::Result<Option<&str>> {
    match args.get("request_id") {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .filter(|id| {
                !id.is_empty()
                    && id.len() <= 64
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            })
            .map(Some)
            .ok_or_else(|| argument_error("Invalid request_id")),
    }
}

fn native_executable(program: &str) -> io::Result<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    super::native_search_path(home.as_deref())
        .into_iter()
        .map(|dir| dir.join(program))
        .find(|path| {
            path.metadata().is_ok_and(|meta| {
                meta.is_file() && meta.permissions().mode() & 0o111 != 0
            })
        })
        .and_then(|path| path.into_os_string().into_string().ok())
        .ok_or_else(|| argument_error("Command executable not found on the native execution PATH"))
}

fn resolve_cwd(
    root: &JobRoot,
    cwd_arg: Option<&str>,
    policy: JobPolicy<'_>,
) -> io::Result<PathBuf> {
    let target = match cwd_arg {
        Some(s) if !s.trim().is_empty() => {
            let p = Path::new(s);
            if p.is_relative() {
                root.path().join(p)
            } else {
                p.to_path_buf()
            }
        }
        _ => root.path().to_owned(),
    };
    let canonical = std::fs::canonicalize(&target)?;

    if policy.full {
        return Ok(canonical);
    }
    if let Some(broad) = policy.broad {
        if broad.is_masked(&canonical) {
            return Err(io::Error::from(ErrorKind::PermissionDenied));
        }
        return Ok(canonical);
    }
    let mut allowed = vec![root.path()];
    if let Some(mounts) = policy.workspace_mounts {
        for m in mounts {
            allowed.push(m.path());
        }
    }
    if !allowed
        .iter()
        .any(|allowed_root| canonical.starts_with(allowed_root))
    {
        return Err(io::Error::from(ErrorKind::PermissionDenied));
    }
    Ok(canonical)
}

impl Jobs {
    /// Match the signed durable receipt to the exact admitted goal operation,
    /// rather than merely trusting a caller-supplied request key or job ID.
    pub(crate) fn find_goal_request(
        &self, owner: &str, request_id: &str, workspace: &Path, argv_hash: &str,
        binding: Option<&str>,
    ) -> Result<Option<String>, String> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(owner.as_bytes());
        hash.update([0]);
        hash.update(request_id.as_bytes());
        let key = format!("{:x}", hash.finalize());
        let read = || -> io::Result<Option<String>> {
            let _transaction = self.store.lock(false)?;
            let mut matched = None;
            for id in self.store.jobs()? {
                let Some(receipt) = self.read_if_published(&self.store.job(&id)?)? else {
                    continue;
                };
                if receipt.client_id != owner || receipt.request_key.as_deref() != Some(&key) {
                    continue;
                }
                if matched.is_some() || receipt.argv_sha256 != argv_hash
                    || binding.is_some_and(|b| !receipt.goal_binding_matches(b)
                        || !receipt.goal_pending || receipt.head_tail
                        || receipt.profile != "task_run")
                    || receipt.root != workspace || receipt.cwd != workspace
                    || receipt.yolo
                    || !(receipt.full && !receipt.isolated
                        || binding.is_some() && !receipt.full && receipt.isolated
                            && receipt.native_authority.is_none() && receipt.confined_authority.is_some() && receipt.broad.is_none()
                            && receipt.sandbox_roots.is_empty() && !receipt.native_sudo)
                    || receipt.oauth_family || receipt.ephemeral_worktree
                    || receipt.session.is_some() || receipt.oauth.is_some()
                {
                    return Err(invalid());
                }
                matched = Some(id);
            }
            Ok(matched)
        };
        read().map_err(|_| "Cannot verify the exact goal job receipt".into())
    }

    /// Only called for an already-durable terminal goal history entry. If
    /// the runner still holds its lease or a crash occurs, retain the pin.
    pub(crate) fn release_goal_pin(&self, owner: &str, id: &str, request: &str,
        binding: &str) -> io::Result<()> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(owner.as_bytes());
        hash.update([0]);
        hash.update(request.as_bytes());
        let key = format!("{:x}", hash.finalize());
        let _transaction = self.store.lock(false)?;
        let job = match self.store.job(id) {
            Ok(job) => job,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        let mut receipt = job.read()?;
        if receipt.client_id != owner || receipt.request_key.as_deref() != Some(key.as_str())
            || !receipt.goal_binding_matches(binding) {
            return Err(invalid());
        }
        if !receipt.goal_pending {
            return Ok(());
        }
        if receipt.state.active() || receipt.state == super::receipt::State::Uncertain {
            return Err(invalid());
        }
        let _lease = job.idle_lease()?.ok_or_else(invalid)?;
        receipt.goal_pending = false;
        job.save(&receipt)
    }

    fn status_by_request(&self, owner: &str, request: &str) -> io::Result<Value> {
        use sha2::{Digest, Sha256};
        let key = format!("{:x}", Sha256::new().chain_update(owner.as_bytes())
            .chain_update([0]).chain_update(request.as_bytes()).finalize());
        let _transaction = self.store.lock(false)?;
        let mut found = None;
        for id in self.store.jobs()? {
            let job = self.store.job(&id)?;
            let receipt = match job.read() {
                Ok(receipt) => receipt,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            if receipt.client_id == owner && receipt.request_key.as_deref() == Some(&key) {
                if found.is_some() {
                    return Err(invalid());
                }
                found = Some(receipt);
            }
        }
        let receipt = found.ok_or_else(|| io::Error::from(ErrorKind::NotFound))?;
        let job = self.store.job(&receipt.job_id)?;
        let receipt = self.owned_receipt(&job, owner)?;
        let mut status = self.present_status(&receipt);
        status["request_id"] = json!(request);
        Ok(status)
    }

    /// Recover a committed signed receipt without retrying uncertain delivery.
    pub(crate) fn find_request(&self, owner: &str, request_id: &str) -> Result<Option<String>, String> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(owner.as_bytes());
        hash.update([0]);
        hash.update(request_id.as_bytes());
        let key = format!("{:x}", hash.finalize());
        let read = || -> io::Result<Option<String>> {
            let _transaction = self.store.lock(false)?;
            for id in self.store.jobs()? {
                let job = self.store.job(&id)?;
                if self.read_if_published(&job)?.is_some_and(|receipt| {
                    receipt.client_id == owner && receipt.request_key.as_deref() == Some(key.as_str())
                }) {
                    return Ok(Some(id));
                }
            }
            Ok(None)
        };
        read().map_err(|_| "Cannot safely reconcile the iteration's job receipt".into())
    }
}
