//! Local, observational Sway session prerequisite check. Never an MCP tool.
//! No compositor or bus messages, browser launch, or desktop authority.
use std::{
    env, fs,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    time::Duration,
};

use mcp_gateway::security::linux_fs::{open_absolute_dir, open_proc_fd_dir};
use serde_json::{Value, json};
use tokio::net::UnixStream;

fn runtime(uid: u32) -> Option<PathBuf> {
    if uid == 0 {
        return None;
    }
    let path = PathBuf::from(format!("/run/user/{uid}"));
    if env::var_os("XDG_RUNTIME_DIR").as_deref() != Some(path.as_os_str()) {
        return None;
    }
    let dir = open_absolute_dir(&path).ok()?;
    let st = rustix::fs::fstat(&dir).ok()?;
    if st.st_uid != uid || st.st_mode & 0o7777 != 0o700 {
        return None;
    }
    // Do not interpret a peer PID through a counterfeit procfs.
    open_proc_fd_dir().ok()?;
    Some(path)
}

fn trusted_executable(pid: i32, uid: u32, expected: &str) -> bool {
    let Ok(installed) = fs::metadata(expected) else {
        return false;
    };
    if !installed.is_file() || installed.mode() & 0o022 != 0 || installed.uid() == uid {
        return false;
    }
    // In the disposable unprivileged namespace, host root is unmapped.
    // Accept a non-root mapped owner only on a read-only installation mount.
    if installed.uid() != 0
        && !rustix::fs::statvfs(expected)
            .is_ok_and(|s| s.f_flag.contains(rustix::fs::StatVfsMountFlags::RDONLY))
    {
        return false;
    }
    fs::metadata(format!("/proc/{pid}/exe"))
        .is_ok_and(|actual| (actual.dev(), actual.ino()) == (installed.dev(), installed.ino()))
}

async fn peer(path: &Path, uid: u32, programs: &[&str]) -> Option<i32> {
    let before = fs::symlink_metadata(path).ok()?;
    if !before.file_type().is_socket() || before.uid() != uid {
        return None;
    }
    let stream = tokio::time::timeout(Duration::from_millis(250), UnixStream::connect(path))
        .await
        .ok()?
        .ok()?;
    let credentials = stream.peer_cred().ok()?;
    let pid = credentials.pid()?;
    if credentials.uid() != uid
        || pid <= 0
        || !programs.iter().any(|p| trusted_executable(pid, uid, p))
    {
        return None;
    }
    let after = fs::symlink_metadata(path).ok()?;
    (after.file_type().is_socket()
        && after.uid() == uid
        && (before.dev(), before.ino()) == (after.dev(), after.ino()))
        .then_some(pid)
}

fn display_name() -> Option<String> {
    let name = env::var("WAYLAND_DISPLAY").ok()?;
    let number = name.strip_prefix("wayland-")?;
    let parsed = number.parse::<u32>().ok()?;
    (parsed.to_string() == number).then_some(name)
}

async fn sway(dir: &Path, uid: u32) -> Option<()> {
    let display = dir.join(display_name()?);
    let pid = peer(&display, uid, &["/usr/bin/sway"]).await?;
    let ipc = dir.join(format!("sway-ipc.{uid}.{pid}.sock"));
    if env::var_os("SWAYSOCK").as_deref() != Some(ipc.as_os_str()) {
        return None;
    }
    (peer(&ipc, uid, &["/usr/bin/sway"]).await? == pid).then_some(())
}

async fn bus(dir: &Path, uid: u32) -> Option<()> {
    let path = dir.join("bus");
    let expected = format!("unix:path={}", path.display());
    if env::var("DBUS_SESSION_BUS_ADDRESS").ok()?.as_str() != expected {
        return None;
    }
    // A systemd-activated listening socket may be owned by the user manager.
    // This authenticates a listening endpoint, not D-Bus protocol readiness.
    peer(
        &path,
        uid,
        &[
            "/usr/bin/dbus-daemon",
            "/usr/bin/dbus-broker",
            "/usr/bin/dbus-broker-launch",
            "/usr/lib/systemd/systemd",
        ],
    )
    .await?;
    Some(())
}

pub(super) fn report() -> Value {
    let uid = rustix::process::geteuid().as_raw();
    let (sway_available, bus_available) = match runtime(uid) {
        Some(dir) => match tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
        {
            Ok(rt) => rt.block_on(async {
                (
                    sway(&dir, uid).await.is_some(),
                    bus(&dir, uid).await.is_some(),
                )
            }),
            Err(_) => (false, false),
        },
        None => (false, false),
    };
    json!({
        "sway": if sway_available { "available" } else { "unavailable" },
        "session_bus": if bus_available { "available" } else { "unavailable" },
        "graphical_handoff": if sway_available && bus_available {
            "manual_dashboard_pairing"
        } else { "operator_action_required" },
        "authority": "local_operator_only",
    })
}
