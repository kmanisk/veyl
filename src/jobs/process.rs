//! Process identity and signaling for a single runner's owned children.

use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::process::{Child, Command, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

use rustix::fd::AsFd;
use rustix::io::Errno;
use rustix::process::{self, Pid, PidfdFlags, Signal, WaitId, WaitIdOptions, WaitOptions, waitid};
use serde::{Deserialize, Serialize};

use super::invalid;

pub(super) const TICK: Duration = Duration::from_millis(15);
pub(super) const TERM_GRACE: Duration = Duration::from_millis(150);
pub(super) const KILL_GRACE: Duration = Duration::from_millis(500);
const OBSERVE_EXIT: WaitIdOptions = WaitIdOptions::EXITED
    .union(WaitIdOptions::NOHANG)
    .union(WaitIdOptions::NOWAIT);

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Identity {
    pid: u32,
    start_ticks: u64,
    namespace: [u64; 2],
    boot_id: String,
}

/// Signed, cross-process monotonic observation. Never compare clock values
/// across boot or time namespaces.
#[derive(Clone, Deserialize, Serialize)]
pub(super) struct ElapsedClock {
    started_ms: u64,
    boot_id: String,
    time_namespace: [u64; 2],
}

impl ElapsedClock {
    fn domain() -> io::Result<(String, [u64; 2])> {
        let (_, boot) = observation_domain()?;
        let ns = fs::metadata("/proc/self/ns/time")?;
        Ok((boot, [ns.dev(), ns.ino()]))
    }

    fn now_ms() -> Option<u64> {
        let stamp = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        u64::try_from(stamp.tv_sec)
            .ok()?
            .checked_mul(1000)?
            .checked_add(u64::try_from(stamp.tv_nsec).ok()? / 1_000_000)
    }

    pub(super) fn capture() -> Option<Self> {
        let (boot_id, time_namespace) = Self::domain().ok()?;
        Some(Self {
            started_ms: Self::now_ms()?,
            boot_id,
            time_namespace,
        })
    }

    pub(super) fn elapsed_ms(&self) -> Option<u64> {
        let (boot, namespace) = Self::domain().ok()?;
        if boot != self.boot_id || namespace != self.time_namespace {
            return None;
        }
        Self::now_ms()?.checked_sub(self.started_ms)
    }
}

#[derive(PartialEq, Eq)]
pub(super) enum Presence {
    Present,
    Absent,
    Unknown,
}

impl Identity {
    pub fn capture(pid: u32) -> io::Result<Self> {
        let (start_ticks, _) = proc_stat(pid)?;
        let (namespace, boot_id) = observation_domain()?;
        Ok(Self {
            pid,
            start_ticks,
            namespace,
            boot_id,
        })
    }

    pub fn presence(&self) -> Presence {
        let Ok((namespace, boot_id)) = observation_domain() else {
            return Presence::Unknown;
        };
        if self.boot_id != boot_id {
            return Presence::Absent;
        }
        if self.namespace != namespace {
            return Presence::Unknown;
        }
        match proc_stat(self.pid) {
            Ok((ticks, state)) if ticks == self.start_ticks && state != "Z" && state != "X" => {
                Presence::Present
            }
            Ok(_) => Presence::Absent,
            Err(error) if error.kind() == ErrorKind::NotFound => Presence::Absent,
            Err(_) => Presence::Unknown,
        }
    }
}

fn observation_domain() -> io::Result<([u64; 2], String)> {
    let ns = fs::metadata("/proc/self/ns/pid")?;
    let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
    Ok(([ns.dev(), ns.ino()], boot_id.trim().to_owned()))
}

fn proc_stat(pid: u32) -> io::Result<(u64, String)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
    // comm can contain spaces and parentheses. The final ')' ends comm.
    let (_, fields) = stat.rsplit_once(')').ok_or_else(invalid)?;
    let mut fields = fields.split_whitespace();
    let state = fields.next().ok_or_else(invalid)?;
    let ticks = fields
        .nth(18)
        .ok_or_else(invalid)?
        .parse()
        .map_err(|_| invalid())?;
    Ok((ticks, state.to_owned()))
}

pub(super) struct OwnedProcess {
    child: Child,
    group: Pid,
    reaped: bool,
    native_sudo: bool,
}

impl OwnedProcess {
    pub fn new(child: Child, native_sudo: bool) -> Self {
        let group = Pid::from_child(&child);
        Self {
            child,
            group,
            reaped: false,
            native_sudo,
        }
    }

    pub fn leader_exited(&self) -> io::Result<bool> {
        Ok(waitid(WaitId::Pid(self.group), OBSERVE_EXIT)?.is_some())
    }

    pub fn signal_group(&self, signal: Signal) -> io::Result<()> {
        // WNOWAIT verifies direct parentage and keeps the leader's numeric
        // PID reserved even when it is a zombie. Only this runner reaps it.
        self.leader_exited()?;
        match process::kill_process_group(self.group, signal) {
            Ok(()) | Err(Errno::SRCH) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn clean_adopted_children(&self) -> io::Result<()> {
        clean_adopted_children(self.native_sudo)
    }

    pub fn reap(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        self.reaped = status.is_some();
        Ok(status)
    }
}

impl Drop for OwnedProcess {
    fn drop(&mut self) {
        if !self.reaped && self.signal_group(Signal::KILL).is_ok() {
            let deadline = Instant::now() + KILL_GRACE;
            while Instant::now() < deadline && matches!(self.reap(), Ok(None)) {
                thread::sleep(TICK);
            }
        }
        if self.reaped {
            let _ = self.clean_adopted_children();
        }
    }
}

pub(super) fn prepare_worker(manager_session: bool) -> io::Result<()> {
    // SIG_IGN for SIGCHLD survives exec on Linux and would let the kernel
    // reap a child before we finished signaling its group.
    let status = fs::read_to_string("/proc/self/status")?;
    let ignored = status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .and_then(|mask| u64::from_str_radix(mask.trim(), 16).ok())
        .ok_or_else(invalid)?;
    if ignored & (1_u64 << (Signal::CHILD.as_raw() - 1)) != 0 {
        return Err(invalid());
    }
    if manager_session {
        if process::getsid(None)? != process::getpid()
            || process::getpgrp() != process::getpid()
        {
            return Err(invalid());
        }
    } else {
        process::setsid()?;
    }
    process::set_child_subreaper(Some(process::getpid()))?;
    process::umask(rustix::fs::Mode::from_raw_mode(0o077));
    Ok(())
}

/// After the group leader has been reaped, collect descendants reparented
/// to this subreaper, including children that made their own process group.
fn clean_adopted_children(native_sudo: bool) -> io::Result<()> {
    let deadline = Instant::now() + KILL_GRACE;
    loop {
        match process::wait(WaitOptions::NOHANG) {
            Err(Errno::CHILD) => return Ok(()),
            Err(Errno::INTR) | Ok(Some(_)) => (),
            Err(error) => return Err(error.into()),
            Ok(None) => {
                signal_adopted(native_sudo)?;
                thread::sleep(TICK);
            }
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                ErrorKind::TimedOut,
                "job children not reaped",
            ));
        }
    }
}

fn signal_adopted(native_sudo: bool) -> io::Result<()> {
    let children = fs::read_to_string("/proc/thread-self/children")?;
    for field in children.split_whitespace() {
        let pid = field
            .parse()
            .ok()
            .and_then(Pid::from_raw)
            .ok_or_else(invalid)?;
        let pidfd = match process::pidfd_open(pid, PidfdFlags::empty()) {
            Ok(fd) => fd,
            Err(Errno::SRCH) => continue,
            Err(error) => return Err(error.into()),
        };
        match waitid(WaitId::PidFd(pidfd.as_fd()), OBSERVE_EXIT) {
            Ok(None) => match process::pidfd_send_signal(&pidfd, Signal::KILL) {
                Ok(()) | Err(Errno::SRCH) => (),
                Err(Errno::PERM) if native_sudo => {
                    // waitid(WNOWAIT) above proves this is our unreaped
                    // direct child. This single-threaded runner is its sole
                    // reaper, so its numeric PID cannot be recycled here.
                    // No caller-provided PID or shell enters the fallback.
                    let mut command = Command::new("/usr/bin/sudo");
                    command.env_clear().args(["-n", "--", "/usr/bin/kill", "--signal", "KILL", "--"])
                        .arg(pid.as_raw_pid().to_string());
                    let (status, _) = crate::linux_command::capture(
                        &mut command, 1024, Duration::from_millis(250),
                    )?;
                    if !status.success() && waitid(WaitId::PidFd(pidfd.as_fd()), OBSERVE_EXIT)?.is_none() {
                        return Err(Errno::PERM.into());
                    }
                }
                Err(error) => return Err(error.into()),
            },
            Ok(Some(_)) | Err(Errno::CHILD) => (),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_identity_rejects_pid_reuse_and_changed_boot() {
        let mut identity = Identity::capture(std::process::id()).unwrap();
        assert!(identity.presence() == Presence::Present);
        identity.start_ticks += 1;
        assert!(identity.presence() == Presence::Absent);
        identity.namespace[1] ^= 1;
        assert!(identity.presence() == Presence::Unknown);
        identity.boot_id.push('!');
        assert!(identity.presence() == Presence::Absent);
    }
}
