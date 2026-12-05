//! Root-only entry points. No root process opens the gateway's mutable
//! policy, receipts, logs, or workspace. The system manager owns the cgroup.

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::{APPROVAL_SECONDS, Plan, invalid, now};

pub(super) const HELPER: &str = "/usr/local/libexec/veyl-host-approval";
pub(super) const READY: &[u8] = b"VEYL-HOST-READY-1\n";
pub(super) const GO: u8 = 1;
pub(super) const UNAVAILABLE: i32 = 71;
pub(super) const DECLINED: i32 = 72;
pub(super) const CANCELED: i32 = 73;
pub(super) const TIMEOUT: i32 = 74;
pub(super) const SPAWN_FAILED: i32 = 75;
pub(super) const COMMAND_FAILED: i32 = 76;
pub(super) const LIMIT: usize = 4092;
const REVIEW_TIME: Duration = Duration::from_secs(120);

pub(super) fn trusted_file(path: &Path) -> io::Result<()> {
    if !path.is_absolute() || path.canonicalize()? != path || !path.starts_with("/usr") {
        return Err(invalid());
    }
    for parent in path.ancestors().skip(1) {
        let info = fs::symlink_metadata(parent)?;
        if !info.is_dir() || info.uid() != 0 || info.mode() & 0o022 != 0 {
            return Err(invalid());
        }
    }
    let info = fs::symlink_metadata(path)?;
    if !info.is_file() || info.uid() != 0 || info.mode() & 0o022 != 0 || info.mode() & 0o111 == 0 {
        return Err(invalid());
    }
    Ok(())
}

fn host_namespace(kind: &str) -> io::Result<bool> {
    let current = fs::metadata(format!("/proc/self/ns/{kind}"))?;
    let init = fs::metadata(format!("/proc/1/ns/{kind}"))?;
    Ok(current.dev() == init.dev() && current.ino() == init.ino())
}

fn require_root(check_mount: bool) -> io::Result<()> {
    if !rustix::process::getuid().is_root()
        || !rustix::process::geteuid().is_root()
        || rustix::thread::no_new_privs()?
        || !host_namespace("user")?
        || (check_mount && !host_namespace("mnt")?)
        || std::env::current_exe()? != Path::new(HELPER)
    {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "the approval helper requires the host UID and system installation",
        ));
    }
    trusted_file(Path::new(HELPER))
}

pub(super) fn operator_tty() -> io::Result<File> {
    use rustix::termios::{isatty, tcgetpgrp};
    let tty = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
    if !isatty(&tty) || tcgetpgrp(&tty)? != rustix::process::getpgrp() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "terminal is not in the foreground",
        ));
    }
    Ok(tty)
}

fn poll_input(input: impl AsFd, deadline: Instant) -> io::Result<PollFlags> {
    let mut fds = [PollFd::new(&input, PollFlags::IN)];
    let timeout = deadline.saturating_duration_since(Instant::now());
    let timespec = Timespec {
        tv_sec: timeout.as_secs() as i64,
        tv_nsec: timeout.subsec_nanos().into(),
    };
    match poll(&mut fds, Some(&timespec)) {
        Ok(_) => Ok(fds[0].revents()),
        Err(rustix::io::Errno::INTR) => Ok(PollFlags::empty()),
        Err(error) => Err(error.into()),
    }
}

fn read_bounded(input: impl AsFd, bytes: &mut [u8], deadline: Instant) -> io::Result<()> {
    let mut remaining = bytes;
    while !remaining.is_empty() {
        if Instant::now() >= deadline {
            return Err(io::Error::from(ErrorKind::TimedOut));
        }
        if poll_input(&input, deadline)?.is_empty() {
            continue;
        }
        let count = rustix::io::read(&input, &mut *remaining)?;
        if count == 0 {
            return Err(io::Error::from(ErrorKind::UnexpectedEof));
        }
        remaining = &mut remaining[count..];
    }
    Ok(())
}

fn confirm(tty: &mut File, input: &impl AsFd, plan: &Plan, deadline: Instant) -> io::Result<bool> {
    use rustix::termios::{QueueSelector, tcflush};
    tcflush(&*tty, QueueSelector::IFlush)?;
    write!(
        tty,
        "\nVeyl privileged host operation\n{}\nType approve {} to execute or Enter to decline: ",
        plan.review(),
        plan.id
    )?;
    tty.flush()?;
    let mut answer = [0; 64];
    while Instant::now() < deadline && now() < plan.expires_at {
        if !poll_input(input, Instant::now())?.is_empty() {
            return Ok(false);
        }
        let wait = deadline.min(Instant::now() + Duration::from_millis(100));
        if !poll_input(&*tty, wait)?.is_empty() {
            let count = tty.read(&mut answer)?;
            let expected = format!("approve {}\n", plan.id);
            return Ok(answer[..count] == *expected.as_bytes());
        }
    }
    Ok(false)
}

pub(super) fn socket_address(nonce: &OsStr) -> io::Result<SocketAddr> {
    let nonce = nonce
        .to_str()
        .filter(|nonce| super::valid_id(nonce))
        .ok_or_else(invalid)?;
    SocketAddr::from_abstract_name(format!("veyl-host-approval-{nonce}"))
}

pub(super) fn approve(nonce: &OsStr) -> io::Result<i32> {
    require_root(false)?;
    let uid = std::env::var("SUDO_UID")
        .ok()
        .and_then(|uid| uid.parse::<u32>().ok())
        .filter(|uid| *uid != 0)
        .ok_or_else(invalid)?;
    let mut tty = operator_tty()?;
    let address = socket_address(nonce)?;
    let mut control = UnixStream::connect_addr(&address)?;
    let stderr = UnixStream::connect_addr(&address)?;
    for stream in [&control, &stderr] {
        if rustix::net::sockopt::socket_peercred(stream)?.uid.as_raw() != uid {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "the approval socket is not owned by the authenticated operator",
            ));
        }
    }
    let deadline = Instant::now() + REVIEW_TIME;
    let mut header = [0; 4];
    read_bounded(&control, &mut header, deadline)?;
    let length = u32::from_be_bytes(header) as usize;
    if !(1..=LIMIT).contains(&length) {
        return Err(invalid());
    }
    let mut payload = vec![0; length];
    read_bounded(&control, &mut payload, deadline)?;
    let plan: Plan = serde_json::from_slice(&payload)?;
    plan.validate()?;
    trusted_file(Path::new(&plan.profile.executable))?;
    if !(now()..=now().saturating_add(APPROVAL_SECONDS)).contains(&plan.expires_at)
        || !confirm(&mut tty, &control, &plan, deadline)?
    {
        return Ok(DECLINED);
    }
    drop(tty);
    control.write_all(READY)?;
    let mut decision = [0];
    if read_bounded(&control, &mut decision, deadline).is_err()
        || decision[0] != GO
        || now() >= plan.expires_at
        || !poll_input(&control, Instant::now())?.is_empty()
    {
        return Ok(CANCELED);
    }
    let profile = &plan.profile;
    let status = Command::new("/usr/bin/systemd-run")
        .env_clear()
        .args([
            "--system",
            "--no-ask-password",
            "--quiet",
            "--wait",
            "--pipe",
            "--collect",
            "--service-type=exec",
            "--expand-environment=no",
            "--property=User=root",
            "--property=KillMode=control-group",
            "--property=SendSIGKILL=yes",
            "--property=TimeoutStopSec=2s",
            "--property=MemorySwapMax=0",
            "--property=WorkingDirectory=/",
        ])
        .arg(format!("--unit={}", plan.unit()))
        .arg(format!(
            "--description=Veyl host job {} approved by UID {uid}",
            plan.id
        ))
        .arg(format!(
            "--property=RuntimeMaxSec={}s",
            profile.timeout_seconds + 3
        ))
        .arg(format!("--property=CPUQuota={}%", profile.cpu_percent))
        .arg(format!(
            "--property=TasksMax={}",
            super::super::resources::TASKS_MAX
        ))
        .arg(format!("--property=MemoryMax={}", profile.memory_bytes))
        .args(["--", HELPER, "--host-root-worker"])
        .arg(URL_SAFE_NO_PAD.encode(payload))
        .stdin(Stdio::from(rustix::io::dup(&control)?))
        .stdout(Stdio::from(rustix::io::dup(&control)?))
        .stderr(Stdio::from(rustix::io::dup(&stderr)?))
        .status()?;
    Ok(status.code().unwrap_or(UNAVAILABLE))
}

pub(super) fn worker(wire: &OsStr) -> io::Result<i32> {
    require_root(true)?;
    let wire = wire
        .to_str()
        .filter(|wire| wire.len() <= LIMIT * 2)
        .ok_or_else(invalid)?;
    let bytes = URL_SAFE_NO_PAD.decode(wire).map_err(io::Error::other)?;
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    let plan: Plan = serde_json::from_slice(&bytes)?;
    plan.validate()?;
    let expected = format!("/system.slice/{}", plan.unit());
    let cgroup = fs::read_to_string("/proc/self/cgroup")?;
    if !cgroup
        .lines()
        .any(|line| line.strip_prefix("0::") == Some(expected.as_str()))
    {
        return Err(invalid());
    }
    super::super::resources::verify_limits(
        Path::new(&expected[1..]),
        plan.profile.cpu_percent,
        plan.profile.memory_bytes,
    )?;
    let program = Path::new(&plan.profile.executable);
    trusted_file(program)?;
    let stdin = io::stdin();
    if !poll_input(&stdin, Instant::now())?.is_empty() || now() >= plan.expires_at {
        return Ok(CANCELED);
    }
    let start = Instant::now();
    let deadline = start + Duration::from_secs(plan.profile.timeout_seconds);
    let mut child = match Command::new(program)
        .args(&plan.profile.args)
        .current_dir("/")
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin")
        .env("HOME", "/root")
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return Ok(SPAWN_FAILED),
    };
    // Exiting this main process directs systemd to stop the entire unit,
    // including descendants that changed session or process group.
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(encode_exit(status.code()));
        }
        if Instant::now() >= deadline {
            return Ok(TIMEOUT);
        }
        let wait = deadline.min(Instant::now() + Duration::from_millis(50));
        if !poll_input(&stdin, wait)?.is_empty() {
            return Ok(CANCELED);
        }
    }
}

pub(super) fn unit_stopped(plan: &Plan) -> io::Result<bool> {
    let mapping = fs::read_to_string("/proc/self/uid_map")?;
    if !mapping
        .split_ascii_whitespace()
        .eq(["0", "0", "4294967295"])
        || rustix::thread::no_new_privs()?
    {
        return Err(invalid());
    }
    let mut cmd = Command::new("/usr/bin/systemctl");
    cmd.env_clear()
        .args([
            "--system",
            "--no-ask-password",
            "show",
            "-p",
            "LoadState",
            "-p",
            "ActiveState",
            "--",
        ])
        .arg(plan.unit());
    let (_, output) = crate::linux_command::capture(&mut cmd, 1024, Duration::from_secs(5))?;
    let status = std::str::from_utf8(&output).map_err(io::Error::other)?;
    Ok(status
        .lines()
        .any(|line| matches!(line, "ActiveState=inactive" | "ActiveState=failed"))
        && status
            .lines()
            .any(|line| matches!(line, "LoadState=loaded" | "LoadState=not-found")))
}

fn encode_exit(code: Option<i32>) -> i32 {
    match code {
        Some(0) => 0,
        Some(code @ 1..=64) => code + 79,
        Some(126) => 144,
        Some(127) => 145,
        _ => COMMAND_FAILED,
    }
}

pub(super) fn decode_exit(code: i32) -> Option<i32> {
    match code {
        0 => Some(0),
        80..=143 => Some(code - 79),
        144 => Some(126),
        145 => Some(127),
        _ => None,
    }
}
