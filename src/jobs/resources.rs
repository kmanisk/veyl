//! Optional Linux cgroup ceilings using a transient user scope.

use std::fs;
use std::io;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{invalid, random_hex};

const SYSTEMD_RUN: &str = "/usr/bin/systemd-run";
const MEMORY_BYTES: u64 = 256 * 1024 * 1024;
const CPU_PERCENT: u64 = 100;
pub(super) const TASKS_MAX: u64 = 128;

pub(super) struct Scopes {
    executable: PathBuf,
    runtime: PathBuf,
}

impl Scopes {
    pub fn detect() -> Option<Self> {
        // Scope discovery uses only the current UID's local manager. The
        // gateway never passes an ambient D-Bus address to the helper.
        let uid = rustix::process::geteuid().as_raw();
        let runtime = PathBuf::from(format!("/run/user/{uid}"));
        if std::env::var_os("XDG_RUNTIME_DIR").as_deref() != Some(runtime.as_os_str()) {
            return None;
        }
        let manager = runtime.join("systemd/private");
        if !fs::symlink_metadata(&runtime)
            .is_ok_and(|meta| meta.is_dir() && meta.uid() == uid && meta.mode() & 0o777 == 0o700)
            || !fs::symlink_metadata(manager)
                .is_ok_and(|meta| meta.uid() == uid && meta.file_type().is_socket())
        {
            return None;
        }

        let scopes = Self {
            // Keep subsequent scope launches bound to the running gateway inode.
            executable: PathBuf::from(format!("/proc/{}/exe", std::process::id())),
            runtime,
        };
        let id = random_hex().ok()?;
        let mut probe = scopes
            .command(&id, "--job-scope-check", 2, CPU_PERCENT, MEMORY_BYTES)
            .arg(&id)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let deadline = Instant::now() + Duration::from_millis(750);
        loop {
            match probe.try_wait() {
                Ok(Some(status)) => return status.success().then_some(scopes),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(15)),
                _ => {
                    let _ = probe.kill();
                    let _ = probe.wait();
                    return None;
                }
            }
        }
    }

    pub fn command(
        &self,
        id: &str,
        mode: &str,
        timeout_seconds: u64,
        cpu_percent: u64,
        memory_bytes: u64,
    ) -> Command {
        self.job_command(id, mode, timeout_seconds, cpu_percent, memory_bytes, false)
    }

    pub fn native_command(
        &self, id: &str, timeout_seconds: u64, cpu_percent: u64, memory_bytes: u64,
    ) -> Command {
        self.job_command(id, "--job-runner", timeout_seconds, cpu_percent, memory_bytes, true)
    }

    fn job_command(
        &self, id: &str, mode: &str, timeout_seconds: u64, cpu_percent: u64,
        memory_bytes: u64, native_sudo: bool,
    ) -> Command {
        let mut command = Command::new(SYSTEMD_RUN);
        command.env_clear().env("XDG_RUNTIME_DIR", &self.runtime)
            .args(["--user", "--collect", "--quiet"]);
        if native_sudo {
            // The user manager creates the worker under the host user's
            // normal OS policy. No sudoers change or stored password.
            command.args(["--pipe", "--wait", "--service-type=exec",
                "--expand-environment=no", "--property=NoNewPrivileges=no",
                "--property=KillMode=control-group", "--property=WorkingDirectory=/",
                "--property=UnsetEnvironment=LD_PRELOAD LD_LIBRARY_PATH RUST_LOG"])
                .arg(format!("--unit={}", native_unit(id)));
        } else {
            command.arg("--scope").arg(format!("--unit={}", unit(id)));
        }
        command.arg("--property=TimeoutStopSec=1s");
        if cpu_percent != 0 {
            command.arg(format!("--property=CPUQuota={cpu_percent}%"));
        }
        if memory_bytes != 0 {
            command.arg(format!("--property=MemoryMax={memory_bytes}"));
        }
        if cpu_percent != 0 && memory_bytes != 0 {
            command.arg("--property=MemorySwapMax=0")
                .arg(format!("--property=TasksMax={TASKS_MAX}"));
        }
        // A deadline of zero means run until exit or explicit cancellation.
        if timeout_seconds != 0 {
            command.arg(format!("--property=RuntimeMaxSec={}s", timeout_seconds + 10));
        }
        command

            .arg("--")
            .arg(&self.executable)
            .arg(mode);
        command
    }
}

pub(crate) fn verify(id: &str, cpu_percent: u64, memory_bytes: u64) -> io::Result<()> {
    verify_unit(id, cpu_percent, memory_bytes, false)
}

pub(super) fn verify_native_service(id: &str, cpu_percent: u64, memory_bytes: u64) -> io::Result<()> {
    if rustix::process::geteuid().is_root()
        || rustix::process::getuid() != rustix::process::geteuid()
        || rustix::thread::no_new_privs()?
        || !fs::read_to_string("/proc/self/uid_map")?.split_ascii_whitespace()
            .eq(["0", "0", "4294967295"])
    {
        return Err(invalid());
    }
    verify_unit(id, cpu_percent, memory_bytes, true)
}

fn verify_unit(id: &str, cpu_percent: u64, memory_bytes: u64, native_sudo: bool) -> io::Result<()> {
    if !super::store::valid_id(id) {
        return Err(invalid());
    }
    let membership = fs::read_to_string("/proc/self/cgroup")?;
    let location = membership
        .lines()
        .find_map(|line| line.strip_prefix("0::/"))
        .ok_or_else(invalid)?;
    let location = Path::new(location);
    if location
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
        || location.file_name().and_then(|name| name.to_str()) != Some(
            if native_sudo { native_unit(id) } else { unit(id) }.as_str()
        )
    {
        return Err(invalid());
    }
    verify_limits(location, cpu_percent, memory_bytes)
}

pub(super) fn verify_limits(location: &Path, cpu_percent: u64, memory_bytes: u64) -> io::Result<()> {
    let cgroup = Path::new("/sys/fs/cgroup").join(location);
    if memory_bytes != 0 {
        let memory = fs::read_to_string(cgroup.join("memory.max"))?;
        if memory.trim().parse::<u64>().ok() != Some(memory_bytes) {
            return Err(invalid());
        }
    }
    if cpu_percent != 0 && memory_bytes != 0 {
        let swap = fs::read_to_string(cgroup.join("memory.swap.max"))?;
        let tasks = fs::read_to_string(cgroup.join("pids.max"))?;
        let tasks: u64 = tasks.trim().parse().map_err(|_| invalid())?;
        if swap.trim() != "0" || tasks == 0 || tasks > TASKS_MAX {
            return Err(invalid());
        }
    }
    if cpu_percent != 0 {
        let cpu = fs::read_to_string(cgroup.join("cpu.max"))?;
        let (quota, period) = cpu.trim().split_once(' ').ok_or_else(invalid)?;
        let quota: u64 = quota.parse().map_err(|_| invalid())?;
        let period: u64 = period.parse().map_err(|_| invalid())?;
        if period == 0 || u128::from(quota) * 100 != u128::from(period) * u128::from(cpu_percent) {
            return Err(invalid());
        }
    }
    Ok(())
}

pub(super) fn status(enforced: bool, cpu_percent: u64, memory_bytes: u64) -> Value {
    if enforced {
        json!({
            "cpu_percent": (cpu_percent != 0).then_some(cpu_percent),
            "memory_bytes": (memory_bytes != 0).then_some(memory_bytes)
        })
    } else {
        json!({"cpu": "unavailable", "memory": "unavailable"})
    }
}

fn native_unit(id: &str) -> String {
    format!("mcp-gateway-job-{id}.service")
}

fn unit(id: &str) -> String {
    format!("mcp-gateway-job-{id}.scope")
}
