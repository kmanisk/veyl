//! Foreground, unprivileged adapter between the job store and sudo. Closing
//! its local control socket requests stop in the root worker.

use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use mcp_gateway::security::audit::{AuditAction, AuditPhase, AuditSink};

use super::super::Jobs;
use super::super::logs::Log;
use super::super::receipt::{Receipt, State};
use super::super::store::JobDir;
use super::root;
use super::{Plan, authorization, finish, invalid, now, record};

const CONTROL_POLL: Duration = Duration::from_millis(100);
const STOP_GRACE: Duration = Duration::from_secs(8);

struct SudoChild(Child);

impl Drop for SudoChild {
    fn drop(&mut self) {
        if self.0.try_wait().is_ok_and(|status| status.is_none()) {
            let _ = self.0.kill();
            let _ = self.0.try_wait();
        }
    }
}

fn unavailable(message: &'static str) -> io::Error {
    io::Error::other(message)
}

pub(super) fn check_audit(audit: &AuditSink, receipt: &Receipt) -> io::Result<()> {
    if audit.identity()? != receipt.host.as_ref().ok_or_else(invalid)?.audit_id {
        return Err(unavailable("Job audit binding changed"));
    }
    audit.check_binding()
}

pub(super) fn show(jobs: &Jobs, id: &str) -> io::Result<()> {
    let _transaction = jobs.store.lock(false)?;
    let job = jobs.store.job(id)?;
    let mut receipt = job.read()?;
    if receipt.host.is_none() {
        return Err(unavailable("This is an ordinary job"));
    }
    jobs.reconcile(&job, &mut receipt)?;
    println!("{}", receipt.status());
    if receipt.state.active() || receipt.state == State::Uncertain {
        print!("{}", Plan::from_receipt(&receipt)?.review());
    }
    Ok(())
}

pub(super) fn reconcile(jobs: &Jobs, id: &str) -> io::Result<()> {
    let _transaction = jobs.store.lock(false)?;
    let job = jobs.store.job(id)?;
    let mut receipt = job.read()?;
    if receipt.host.is_none() {
        return Err(unavailable("This is an ordinary job"));
    }
    jobs.reconcile(&job, &mut receipt)?;
    if receipt.state != State::Uncertain {
        println!("{}", receipt.status());
        return Ok(());
    }
    let _lease = job
        .idle_lease()?
        .ok_or_else(|| unavailable("The local supervisor still owns the job"))?;
    let plan = Plan::from_receipt(&receipt)?;
    if !root::unit_stopped(&plan)? {
        return Err(unavailable(
            "The system manager has not confirmed the host unit stopped",
        ));
    }
    let mut audit = jobs.audit.lock().map_err(|_| invalid())?;
    check_audit(&audit, &receipt)?;
    finish(&job, &mut audit, &mut receipt, State::Lost)?;
    println!("{}", receipt.status());
    Ok(())
}

pub(super) fn approve(jobs: &Jobs, id: &str) -> io::Result<()> {
    root::operator_tty()?;
    if !rustix::termios::isatty(io::stdin())
        || !rustix::termios::isatty(io::stdout())
        || !rustix::termios::isatty(io::stderr())
    {
        return Err(unavailable(
            "Use an interactive terminal with standard input, output and error attached",
        ));
    }
    root::trusted_file(Path::new(root::HELPER))
        .map_err(|_| unavailable("The system-owned Veyl approval helper is unavailable"))?;
    let job = jobs.store.job(id)?;
    let mut audit = AuditSink::open_with_limits(&jobs.audit_path, jobs.audit_limits)?;
    let (mut receipt, _lease, plan) = {
        let _transaction = jobs.store.lock(false)?;
        let mut receipt = job.read()?;
        jobs.reconcile(&job, &mut receipt)?;
        if receipt.state != State::Starting
            || receipt.cancel_requested
            || receipt.host.as_ref().is_none_or(|host| host.claimed)
        {
            return Err(unavailable("Job is no longer awaiting local approval"));
        }
        let plan = Plan::from_receipt(&receipt)?;
        let _authorization = authorization(&receipt).map_err(|_| {
            unavailable("The requesting client no longer has the original YOLO grant")
        })?;
        check_audit(&audit, &receipt)?;
        let lease = job
            .idle_lease()?
            .ok_or_else(|| unavailable("Job is already claimed"))?;
        receipt.host.as_mut().ok_or_else(invalid)?.claimed = true;
        job.save(&receipt)?;
        (receipt, lease, plan)
    };
    let (mut stdout_log, mut stderr_log) = (
        Log::open(&job, "stdout.log", receipt.max_output_bytes, false)?,
        Log::open(&job, "stderr.log", receipt.max_output_bytes, false)?,
    );
    let outcome = supervise(
        jobs,
        &job,
        &audit,
        &plan,
        &receipt,
        &mut stdout_log,
        &mut stderr_log,
    );
    stdout_log.sync()?;
    stderr_log.sync()?;
    let _transaction = jobs.store.lock(false)?;
    receipt = job.read()?;
    receipt.stdout_bytes = stdout_log.retained_bytes(receipt.max_output_bytes);
    receipt.stderr_bytes = stderr_log.retained_bytes(receipt.max_output_bytes);
    receipt.stdout_truncated = stdout_log.truncated;
    receipt.stderr_truncated = stderr_log.truncated;
    receipt.stdout_sha256 = Some(stdout_log.prefix_sha256());
    receipt.stderr_sha256 = Some(stderr_log.prefix_sha256());
    let state = match outcome {
        Ok((code, sent)) => {
            let command_exit = if sent {
                code.and_then(root::decode_exit)
            } else {
                None
            };
            receipt.resource_ceilings_enforced = sent
                && (command_exit.is_some()
                    || matches!(
                        code,
                        Some(root::TIMEOUT | root::COMMAND_FAILED | root::SPAWN_FAILED)
                    ));
            match (code, sent) {
                (_, true) if command_exit.is_some() => {
                    receipt.exit_code = command_exit;
                    State::Exited
                }
                (Some(root::COMMAND_FAILED | root::SPAWN_FAILED), true) => State::Failed,
                (Some(root::TIMEOUT), true) => State::TimedOut,
                (Some(root::CANCELED), _) | (Some(root::DECLINED), false) => State::Cancelled,
                (_, false) if receipt.cancel_requested => State::Cancelled,
                (_, false) => State::Failed,
                (_, true) => State::Uncertain,
            }
        }
        Err(_) => State::Uncertain,
    };
    check_audit(&audit, &receipt)?;
    finish(&job, &mut audit, &mut receipt, state)?;
    println!("{}", receipt.status());
    outcome.map(|_| ())
}

fn send_plan(input: &mut UnixStream, plan: &Plan) -> io::Result<()> {
    let payload = serde_json::to_vec(plan)?;
    input.set_write_timeout(Some(Duration::from_secs(2)))?;
    input.write_all(&(payload.len() as u32).to_be_bytes())?;
    input.write_all(&payload)
}

fn supervise(
    jobs: &Jobs,
    job: &JobDir<'_>,
    audit: &AuditSink,
    plan: &Plan,
    admitted: &Receipt,
    stdout_log: &mut Log,
    stderr_log: &mut Log,
) -> io::Result<(Option<i32>, bool)> {
    let nonce = super::super::random_hex()?;
    let address = root::socket_address(nonce.as_ref())?;
    let listener = UnixListener::bind_addr(&address)?;
    listener.set_nonblocking(true)?;
    let mut child = SudoChild(
        Command::new("/usr/bin/sudo")
            .args(["-k", "--", root::HELPER, "--host-root-approve"])
            .arg(nonce)
            .current_dir("/")
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin")
            .env("LANG", "C.UTF-8")
            .spawn()?,
    );
    let mut first = None;
    let (mut stdout, mut stderr) = loop {
        if let Some(status) = child.0.try_wait()? {
            return Ok((status.code(), false));
        }
        let receipt = job.read()?;
        check_audit(audit, &receipt)?;
        if receipt.cancel_requested || now() >= plan.expires_at {
            return Ok((Some(root::CANCELED), false));
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let cred = rustix::net::sockopt::socket_peercred(&stream)?;
                if cred.uid.is_root() {
                    if let Some((peer, _)) = &first {
                        if cred.pid == *peer {
                            let (_, primary) = first.take().ok_or_else(invalid)?;
                            break (primary, stream);
                        }
                    } else {
                        first = Some((cred.pid, stream));
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => (),
            Err(error) => return Err(error),
        }
        thread::sleep(CONTROL_POLL);
    };
    drop(listener);
    send_plan(&mut stdout, plan)?;
    stdout.set_nonblocking(true)?;
    stderr.set_nonblocking(true)?;
    let mut marker = [0; root::READY.len()];
    let mut marker_len = 0;
    let mut sent = false;
    let mut denied = false;
    let mut next_grant_check = Instant::now();
    let mut stopping = None;
    let mut exit = None;
    let hard_deadline = Instant::now()
        + Duration::from_secs(
            plan.expires_at.saturating_sub(now()) + plan.profile.timeout_seconds + 10,
        );
    loop {
        stderr_log.drain(&mut stderr)?;
        if marker_len < marker.len()
            && let Ok(len) = stdout.read(&mut marker[marker_len..])
        {
            marker_len += len;
            if !root::READY.starts_with(&marker[..marker_len]) {
                return Err(unavailable(
                    "The system-owned helper returned an invalid approval response",
                ));
            }
        }
        if marker_len == marker.len() {
            stdout_log.drain(&mut stdout)?;
        }
        if exit.is_none() {
            exit = child.0.try_wait()?;
        }
        if let Some(status) = exit
            && stderr_log.ended
            && (marker_len != marker.len() || stdout_log.ended)
        {
            return Ok((status.code(), sent));
        }
        let tick = Instant::now();
        if tick >= hard_deadline || stopping.is_some_and(|deadline| tick >= deadline) {
            return Err(unavailable(
                "Host job stopped responding. Reconcile the system unit locally.",
            ));
        }
        let receipt = job.read()?;
        check_audit(audit, &receipt)?;
        let revoked = tick >= next_grant_check && {
            next_grant_check = tick + Duration::from_millis(500);
            let current = !super::authorized(admitted);
            let revoked = current && denied;
            denied = current;
            revoked
        };
        if stopping.is_none()
            && (receipt.cancel_requested || revoked || (!sent && now() >= plan.expires_at))
        {
            stdout.shutdown(Shutdown::Write)?;
            stopping = Some(tick + STOP_GRACE);
        }
        if !sent && marker_len == marker.len() && stopping.is_none() {
            let _transaction = jobs.store.lock(false)?;
            let mut current = job.read()?;
            check_audit(audit, &current)?;
            let grant = authorization(&current);
            if current.cancel_requested || grant.is_err() || now() >= plan.expires_at {
                stdout.shutdown(Shutdown::Write)?;
                stopping = Some(tick + STOP_GRACE);
            } else {
                current.state = State::Running;
                // Recheck that the ledger can append before giving the trusted
                // approver permission to start the actual privileged command.
                let mut audit = jobs.audit.lock().map_err(|_| invalid())?;
                record(
                    &mut audit,
                    &current,
                    AuditAction::JobStart,
                    AuditPhase::Intent,
                )?;
                job.save(&current)?;
                stdout.write_all(&[root::GO])?;
                sent = true;
            }
        }
        thread::sleep(CONTROL_POLL);
    }
}
