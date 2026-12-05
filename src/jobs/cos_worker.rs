//! Ephemeral CoS command worker. The control socket is never passed to the
//! workload. Its EOF is a gateway-lifetime fence, including abrupt death.
use std::io::{self, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use rustix::event::{poll, PollFd, PollFlags};
use rustix::fs::{self, FileType, Mode, OFlags, ResolveFlags};
use rustix::fd::{AsFd, OwnedFd};
use rustix::process::Signal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{config::RootIdentity, invalid, logs, process, sandbox};
use super::session::terminal::{Terminal, SETSID};

const RESOLVE: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_XDEV).union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS);
const GIT_LIMIT: usize = 4 * 1024 * 1024;
pub(super) const MAX_INPUT: usize = 4096;
pub(super) const MAX_COMMAND: usize = 64 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Launch {
    pub root: RootIdentity,
    pub policy: PathBuf,
    pub cwd: PathBuf,
    pub shell: String,
    pub script: String,
    pub login: bool,
    pub tty: bool,
    pub deadline_ms: u64,
    pub scope_id: String,
    pub cpu: u64,
    pub memory: u64,
}

pub(crate) fn lifetime_path(policy: &Path) -> Option<PathBuf> {
    let mut name = policy.file_name()?.to_os_string();
    name.push(".cos-exec-live");
    Some(policy.with_file_name(name))
}

/// A private lock survives the gateway process, not a job receipt or a
/// resumable command. A restarted gateway must observe prior workers gone
/// before recovering checkpoints or serving mutations.
fn lifetime_file(policy: &Path, create: bool) -> io::Result<Option<OwnedFd>> {
    let path = lifetime_path(policy).ok_or_else(invalid)?;
    let parent = mcp_gateway::security::linux_fs::open_operator_dir(path.parent().ok_or_else(invalid)?)?;
    let name = path.file_name().ok_or_else(invalid)?;
    let handle = match fs::openat(&parent, name, OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty()) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) if !create => return Ok(None),
        Err(rustix::io::Errno::NOENT) => {
            let fd = fs::openat(&parent, name, OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::RUSR | Mode::WUSR)?;
            fs::fchmod(&fd, Mode::RUSR | Mode::WUSR)?;
            fs::fsync(&fd)?;
            fs::fsync(&parent)?;
            fd
        }
        Err(e) => return Err(e.into()),
    };
    let stat = fs::fstat(&handle)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || stat.st_nlink != 1
        || stat.st_mode & 0o7777 != 0o600 || stat.st_uid != rustix::process::geteuid().as_raw() {
        return Err(invalid());
    }
    Ok(Some(mcp_gateway::security::linux_fs::reopen_regular(&handle, OFlags::RDONLY)?))
}

pub(super) fn lifetime_guard(policy: &Path, create: bool) -> io::Result<OwnedFd> {
    let fd = lifetime_file(policy, create)?.ok_or_else(invalid)?;
    fs::flock(&fd, fs::FlockOperation::NonBlockingLockShared)?;
    Ok(fd)
}

pub(crate) fn restart_barrier(policy: &Path) -> io::Result<()> {
    let Some(fd) = lifetime_file(policy, false)? else { return Ok(()); };
    let until = Instant::now() + Duration::from_secs(4);
    loop {
        match fs::flock(&fd, fs::FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => return Ok(()),
            Err(rustix::io::Errno::WOULDBLOCK) if Instant::now() < until => std::thread::sleep(process::TICK),
            Err(e) => return Err(e.into()),
        }
    }
}

pub(super) fn monotonic_ms() -> u64 {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    (now.tv_sec as u64).saturating_mul(1000).saturating_add(now.tv_nsec as u64 / 1_000_000)
}

pub(super) fn relative_cwd(root: &RootIdentity, value: &str) -> io::Result<PathBuf> {
    if value.is_empty() || value.len() > 4096 || value.chars().any(char::is_control)
        || value.split('/').any(|part| part == "..") {
        return Err(invalid());
    }
    let path = Path::new(value);
    let relative = if path.is_absolute() {
        path.strip_prefix(root.path()).map_err(|_| invalid())?
    } else {
        path
    };
    let relative: PathBuf = relative.components().filter(|part| *part != Component::CurDir).collect();
    if relative.components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(invalid());
    }
    let relative = if relative.as_os_str().is_empty() { PathBuf::from(".") } else { relative };
    let _ = open_cwd(root, &relative)?;
    Ok(relative)
}

fn open_cwd(root: &RootIdentity, relative: &Path) -> io::Result<OwnedFd> {
    Ok(fs::openat2(root.handle()?, relative,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(), RESOLVE)?)
}

fn bounded_git_file(root: &OwnedFd, path: &Path, hash: &mut Sha256, head: bool) -> io::Result<Option<Vec<u8>>> {
    hash.update(path.as_os_str().as_encoded_bytes());
    hash.update([0]);
    let fd = match fs::openat2(root, path, OFlags::PATH | OFlags::CLOEXEC, Mode::empty(), RESOLVE) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => { hash.update([0]); return Ok(None); }
        Err(e) => return Err(e.into()),
    };
    let stat = fs::fstat(&fd)?;
    let cap = if head { 4096 } else { GIT_LIMIT };
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || stat.st_nlink != 1
        || stat.st_size < 0 || stat.st_size as u64 > cap as u64 { return Err(invalid()); }
    let mut file = std::fs::File::from(mcp_gateway::security::linux_fs::reopen_regular(&fd, OFlags::RDONLY)?);
    let mut buf = [0; 8192];
    let mut remaining = cap + 1;
    let mut head_bytes = if head { Some(Vec::new()) } else { None };
    hash.update([1]);
    hash.update(stat.st_ino.to_le_bytes());
    hash.update(stat.st_size.to_le_bytes());
    hash.update(stat.st_mtime.to_le_bytes());
    hash.update(stat.st_mtime_nsec.to_le_bytes());
    hash.update(stat.st_ctime.to_le_bytes());
    hash.update(stat.st_ctime_nsec.to_le_bytes());
    loop {
        let n = file.read(&mut buf[..remaining.min(8192)])?;
        if n == 0 { break; }
        remaining -= n;
        if remaining == 0 { return Err(invalid()); }
        hash.update(&buf[..n]);
        if let Some(head) = head_bytes.as_mut() { head.extend_from_slice(&buf[..n]); }
    }
    let after = fs::fstat(&fd)?;
    if (stat.st_size, stat.st_mtime, stat.st_mtime_nsec, stat.st_ctime, stat.st_ctime_nsec)
        != (after.st_size, after.st_mtime, after.st_mtime_nsec, after.st_ctime, after.st_ctime_nsec) {
        return Err(invalid());
    }
    Ok(head_bytes)
}

/// Bounded, descriptor-relative fingerprint. Detects end-state changes, not
/// transient writes restored before observation, or all Git object mutations.
pub(super) fn git_fingerprint(root: &RootIdentity) -> io::Result<[u8; 32]> {
    let fd = root.handle()?;
    let mut hash = Sha256::new();
    let head = bounded_git_file(&fd, Path::new(".git/HEAD"), &mut hash, true)?;
    bounded_git_file(&fd, Path::new(".git/index"), &mut hash, false)?;
    bounded_git_file(&fd, Path::new(".git/packed-refs"), &mut hash, false)?;
    if let Some(head) = head.as_deref().and_then(|h| std::str::from_utf8(h).ok())
        && let Some(reference) = head.trim_end_matches('\n').strip_prefix("ref: ") {
        let path = Path::new(reference);
        if !reference.starts_with("refs/") || reference.chars().any(char::is_control)
            || path.components().any(|part| !matches!(part, Component::Normal(_))) {
            return Err(invalid());
        }
        bounded_git_file(&fd, &Path::new(".git").join(path), &mut hash, false)?;
    }
    Ok(hash.finalize().into())
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Exit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub reason: String,
}

fn socket_flags(fd: impl AsFd) -> io::Result<PollFlags> {
    let mut fds = [PollFd::new(&fd, PollFlags::IN | PollFlags::RDHUP | PollFlags::HUP)];
    let zero = rustix::event::Timespec { tv_sec: 0, tv_nsec: 0 };
    poll(&mut fds, Some(&zero))?;
    Ok(fds[0].revents())
}

fn closed(flags: PollFlags) -> bool {
    flags.intersects(PollFlags::RDHUP | PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL)
}

fn report(control: impl AsFd, result: &Exit) -> io::Result<()> {
    let bytes = serde_json::to_vec(result)?;
    let mut remaining = bytes.as_slice();
    let deadline = Instant::now() + Duration::from_millis(250);
    while !remaining.is_empty() {
        match rustix::io::write(&control, remaining) {
            Ok(0) => return Err(invalid()),
            Ok(n) => remaining = &remaining[n..],
            Err(rustix::io::Errno::AGAIN) if Instant::now() < deadline => std::thread::sleep(process::TICK),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub(crate) fn worker(raw: &str) -> io::Result<()> {
    if raw.len() > 2 * MAX_COMMAND { return Err(invalid()); }
    let launch: Launch = serde_json::from_str(raw)?;
    sandbox::check_inherited_fds()?;
    process::prepare_worker(false)?;
    super::config::restrict_child_privileges()?;
    let control = std::io::stdin();
    logs::nonblocking(&control)?;
    let _lifetime = lifetime_guard(&launch.policy, false)?;
    let result = run(&launch, &control).unwrap_or(Exit {
        code: None, signal: None, reason: "uncertain".into(),
    });
    report(&control, &result)
}

fn run(launch: &Launch, control: &std::io::Stdin) -> io::Result<Exit> {
    if launch.script.len() > MAX_COMMAND || launch.script.contains('\0')
        || !matches!(launch.shell.as_str(), "/usr/bin/bash" | "/usr/bin/sh")
        || !super::store::valid_id(&launch.scope_id)
        || launch.cpu == 0 || launch.memory == 0
        || monotonic_ms() >= launch.deadline_ms || closed(socket_flags(control)?) {
        return Err(invalid());
    }
    super::resources::verify(&launch.scope_id, launch.cpu, launch.memory)?;
    let cwd = relative_cwd(&launch.root, launch.cwd.to_str().ok_or_else(invalid)?)?;
    let workspace = launch.root.handle()?;
    sandbox::verify_oauth_workspace(&workspace)?;
    let mut args = vec![if launch.login { "-lc".into() } else { "-c".into() }, launch.script.clone()];
    let executable = if launch.tty {
        let mut prefix = vec!["--ctty".into(), "--wait".into(), "--".into(), launch.shell.clone()];
        prefix.append(&mut args);
        args = prefix;
        SETSID
    } else { &launch.shell };
    let mut box_ = sandbox::Sandbox::for_cos_command(&launch.root, &workspace, &cwd, executable, &args)?;
    let output = std::io::stdout();
    let mut terminal = if launch.tty {
        logs::nonblocking(&output)?;
        Some(Terminal::attach(&mut box_.command)?)
    } else {
        box_.command.stdin(Stdio::null()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
        None
    };
    // Repeat the deadline and lifetime check immediately before spawn.
    if monotonic_ms() >= launch.deadline_ms || closed(socket_flags(control)?) {
        return Err(invalid());
    }
    let mut child = process::OwnedProcess::new(box_.command.process_group(0).spawn()?, false);
    drop(box_);
    let mut out = [0u8; 8192];
    let (mut offset, mut length) = (0, 0);
    let mut input = [0u8; MAX_INPUT];
    let mut ended = false;
    let mut stop = None;
    let mut status = None;
    loop {
        let now = monotonic_ms();
        let flags = socket_flags(control)?;
        let gone = closed(flags);
        if stop.is_none() {
            let reason = if gone { Some("cancelled") }
                else if now >= launch.deadline_ms { Some("timed_out") }
                else if child.leader_exited()? { Some("exited") }
                else { None };
            if let Some(reason) = reason {
                // Immediate KILL, not a grace period that could mutate after
                // lease expiry. WNOWAIT retains the process-group identity.
                child.signal_group(Signal::KILL)?;
                stop = Some((reason, Instant::now() + Duration::from_secs(2)));
            }
        }
        if let Some(terminal) = terminal.as_mut() {
            if stop.is_none() {
                terminal.flush()?;
                if terminal.idle() && flags.contains(PollFlags::IN) {
                    match rustix::io::read(control, &mut input) {
                        Ok(n) if n > 0 => terminal.enqueue(&input[..n]),
                        Ok(_) | Err(rustix::io::Errno::AGAIN | rustix::io::Errno::INTR) => (),
                        Err(e) => return Err(e.into()),
                    }
                }
            }
            if offset == length && !ended {
                offset = 0;
                match terminal.read(&mut out) {
                    Ok(0) => { ended = true; length = 0; }
                    Ok(n) => length = n,
                    Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => { length = 0; }
                    Err(e) => return Err(e),
                }
            }
            if offset < length {
                if gone { offset = length; }
                else {
                    match rustix::io::write(&output, &out[offset..length]) {
                        Ok(n) => offset += n,
                        Err(rustix::io::Errno::AGAIN | rustix::io::Errno::INTR) => (),
                        Err(e) => return Err(e.into()),
                    }
                }
            }
        }
        if let Some((reason, until)) = stop {
            if status.is_none() {
                status = child.reap()?;
                if status.is_some() { child.clean_adopted_children()?; }
            }
            if let Some(status) = status && (terminal.is_none() || ended && offset == length || gone) {
                return Ok(Exit { code: status.code(), signal: status.signal(), reason: reason.into() });
            }
            if Instant::now() >= until { return Err(invalid()); }
        }
        std::thread::sleep(process::TICK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadline_clock_is_monotonic() {
        let before = monotonic_ms();
        std::thread::sleep(Duration::from_millis(2));
        assert!(monotonic_ms() >= before);
    }
}
