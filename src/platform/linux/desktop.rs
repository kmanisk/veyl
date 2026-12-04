//! Local-only authenticated Sway observation. No remote desktop authority,
//! input injection, browser launch or session-bus messages.
use std::{
    env, fs, io,
    os::{
        fd::AsRawFd,
        unix::fs::{FileTypeExt, MetadataExt},
    },
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use mcp_gateway::security::linux_fs::{open_absolute_dir, open_proc_fd_dir};
use serde::{Deserialize, Serialize};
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

fn trusted_program(expected: &str, uid: u32) -> Option<fs::Metadata> {
    let installed = fs::metadata(expected).ok()?;
    if !installed.is_file() || installed.mode() & 0o022 != 0 || installed.uid() == uid {
        return None;
    }
    // In the disposable unprivileged namespace, host root is unmapped.
    // Accept a non-root mapped owner only on a read-only installation mount.
    if installed.uid() != 0
        && !rustix::fs::statvfs(expected)
            .is_ok_and(|s| s.f_flag.contains(rustix::fs::StatVfsMountFlags::RDONLY))
    {
        return None;
    }
    Some(installed)
}

fn trusted_executable(pid: i32, uid: u32, expected: &str) -> bool {
    let Some(installed) = trusted_program(expected, uid) else {
        return false;
    };
    fs::metadata(format!("/proc/{pid}/exe"))
        .is_ok_and(|actual| (actual.dev(), actual.ino()) == (installed.dev(), installed.ino()))
}

async fn authenticated_peer(path: &Path, uid: u32, programs: &[&str]) -> Option<(UnixStream, i32)> {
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
        .then_some((stream, pid))
}

async fn peer(path: &Path, uid: u32, programs: &[&str]) -> Option<i32> {
    authenticated_peer(path, uid, programs)
        .await
        .map(|(_, pid)| pid)
}

fn display_name() -> Option<String> {
    let name = env::var("WAYLAND_DISPLAY").ok()?;
    let number = name.strip_prefix("wayland-")?;
    let parsed = number.parse::<u32>().ok()?;
    (parsed.to_string() == number).then_some(name)
}

struct SwaySession {
    display: UnixStream,
    ipc: UnixStream,
}

async fn sway_session(dir: &Path, uid: u32) -> Option<SwaySession> {
    let display = dir.join(display_name()?);
    let (display, pid) = authenticated_peer(&display, uid, &["/usr/bin/sway"]).await?;
    let ipc = dir.join(format!("sway-ipc.{uid}.{pid}.sock"));
    if env::var_os("SWAYSOCK").as_deref() != Some(ipc.as_os_str()) {
        return None;
    }
    let (stream, ipc_pid) = authenticated_peer(&ipc, uid, &["/usr/bin/sway"]).await?;
    (ipc_pid == pid).then_some(SwaySession {
        display,
        ipc: stream,
    })
}

async fn sway_connection(dir: &Path, uid: u32) -> Option<UnixStream> {
    sway_session(dir, uid).await.map(|s| s.ipc)
}

async fn sway(dir: &Path, uid: u32) -> Option<()> {
    sway_connection(dir, uid).await.map(|_| ())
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

const IPC_MAGIC: &[u8; 6] = b"i3-ipc";
const IPC_MAX: usize = 256 * 1024;
const IPC_DEADLINE: Duration = Duration::from_secs(1);
const ROW_MAX: usize = 256;

#[derive(Clone, Copy)]
enum Query {
    Workspaces = 1,
    Outputs = 3,
    Tree = 4,
}

impl Query {
    fn header(self) -> [u8; 14] {
        let mut bytes = [0; 14];
        bytes[..6].copy_from_slice(IPC_MAGIC);
        bytes[10..].copy_from_slice(&(self as u32).to_le_bytes());
        bytes
    }

    fn response_len(self, header: &[u8; 14]) -> Option<usize> {
        if &header[..6] != IPC_MAGIC || header[10..] != (self as u32).to_le_bytes() {
            return None;
        }
        let len = u32::from_le_bytes(header[6..10].try_into().ok()?) as usize;
        (len > 0 && len <= IPC_MAX).then_some(len)
    }
}

async fn write_frame(stream: &UnixStream, mut bytes: &[u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        stream.writable().await?;
        match stream.try_write(bytes) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

async fn read_frame(stream: &UnixStream, mut bytes: &mut [u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        stream.readable().await?;
        match stream.try_read(bytes) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => bytes = &mut bytes[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

async fn query_value<T: serde::de::DeserializeOwned>(
    stream: &UnixStream,
    kind: Query,
) -> Option<T> {
    tokio::time::timeout(IPC_DEADLINE, async {
        write_frame(stream, &kind.header()).await.ok()?;
        let mut header = [0; 14];
        read_frame(stream, &mut header).await.ok()?;
        let len = kind.response_len(&header)?;
        let mut payload = vec![0; len];
        read_frame(stream, &mut payload).await.ok()?;
        serde_json::from_slice(&payload).ok()
    })
    .await
    .ok()?
}

async fn query<T: serde::de::DeserializeOwned>(stream: &UnixStream, kind: Query) -> Option<Vec<T>> {
    let rows: Vec<T> = query_value(stream, kind).await?;
    (rows.len() <= ROW_MAX).then_some(rows)
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Deserialize, Serialize)]
struct Output {
    name: String,
    active: bool,
    rect: Rect,
}

#[derive(Deserialize, Serialize)]
struct Workspace {
    num: i32,
    focused: bool,
    visible: bool,
    output: String,
    rect: Rect,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && !name.chars().any(char::is_control)
}

async fn observe_session(dir: &Path, uid: u32) -> Option<Value> {
    // Requests use the authenticated stream, not a second unchecked socket.
    let stream = sway_connection(dir, uid).await?;
    let outputs: Vec<Output> = query(&stream, Query::Outputs).await?;
    let workspaces: Vec<Workspace> = query(&stream, Query::Workspaces).await?;
    if outputs.iter().any(|o| !valid_name(&o.name))
        || workspaces.iter().any(|w| !valid_name(&w.output))
    {
        return None;
    }
    // Only typed projection; no window titles, workspace names, serials,
    // socket paths, arbitrary response fields or remote-control capability.
    Some(json!({"authority":"local_operator_only","outputs":outputs,"workspaces":workspaces}))
}

pub(super) fn observe() -> Result<Value, &'static str> {
    let uid = rustix::process::geteuid().as_raw();
    let dir = runtime(uid).ok_or("Authenticated Sway session unavailable")?;
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|_| "Desktop runtime unavailable")?
        .block_on(observe_session(&dir, uid))
        .ok_or("Authenticated Sway observation unavailable")
}

#[derive(Deserialize)]
struct Tree {
    id: u64,
    #[serde(rename = "type")]
    kind: String,
    rect: Rect,
    focused: bool,
    num: Option<i32>,
    app_id: Option<String>,
    shell: Option<String>,
    #[serde(default)]
    nodes: Vec<Tree>,
    #[serde(default)]
    floating_nodes: Vec<Tree>,
}

#[derive(Serialize)]
struct Window<'a> {
    id: u64,
    workspace: Option<i32>,
    app_id: Option<&'a str>,
    focused: bool,
    floating: bool,
    rect: Rect,
}

fn project_windows(tree: &Tree) -> Option<Vec<Window<'_>>> {
    let mut stack = vec![(tree, None, false, 0usize)];
    let mut seen = std::collections::BTreeSet::new();
    let mut windows = Vec::new();
    while let Some((node, workspace, floating, depth)) = stack.pop() {
        if depth > 48 || seen.len() >= 1024 || !seen.insert(node.id) {
            return None;
        }
        let workspace = if node.kind == "workspace" {
            node.num
        } else {
            workspace
        };
        let floating = floating || node.kind == "floating_con";
        if node.shell.as_deref() == Some("xdg_shell") {
            if windows.len() >= ROW_MAX || node.app_id.as_deref().is_some_and(|s| !valid_name(s)) {
                return None;
            }
            windows.push(Window {
                id: node.id,
                workspace,
                app_id: node.app_id.as_deref(),
                focused: node.focused,
                floating,
                rect: node.rect,
            });
        }
        stack.extend(
            node.floating_nodes
                .iter()
                .rev()
                .map(|n| (n, workspace, true, depth + 1)),
        );
        stack.extend(
            node.nodes
                .iter()
                .rev()
                .map(|n| (n, workspace, floating, depth + 1)),
        );
    }
    Some(windows)
}

pub(super) fn windows() -> Result<Value, &'static str> {
    let uid = rustix::process::geteuid().as_raw();
    let dir = runtime(uid).ok_or("Authenticated Sway session unavailable")?;
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|_| "Desktop runtime unavailable")?
        .block_on(async {
            let ipc = sway_connection(&dir, uid).await?;
            let tree: Tree = query_value(&ipc, Query::Tree).await?;
            Some(json!({"authority":"local_operator_only","windows":project_windows(&tree)?}))
        })
        .ok_or("Authenticated window observation unavailable")
}

const CAPTURE_MAX: usize = 16 * 1024 * 1024;

async fn selected_output(ipc: &UnixStream, name: &str) -> Option<Rect> {
    let outputs: Vec<Output> = query(ipc, Query::Outputs).await?;
    let mut selected = outputs.iter().filter(|o| o.active && o.name == name);
    let rect = selected.next()?.rect;
    if selected.next().is_some()
        || rect.width == 0
        || rect.height == 0
        || rect.width > 4096
        || rect.height > 4096
        || u64::from(rect.width) * u64::from(rect.height) > 4 * 1024 * 1024
    {
        return None;
    }
    Some(rect)
}

fn verify_capture(bytes: &[u8], rect: Rect) -> Result<(), &'static str> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("Capture did not return PNG");
    }
    crate::tools::image_view::validate_png_structure(bytes).map_err(|_| "Invalid capture PNG")?;
    let width = u32::from_be_bytes(
        bytes
            .get(16..20)
            .ok_or("Invalid capture geometry")?
            .try_into()
            .map_err(|_| "Invalid capture geometry")?,
    );
    let height = u32::from_be_bytes(
        bytes
            .get(20..24)
            .ok_or("Invalid capture geometry")?
            .try_into()
            .map_err(|_| "Invalid capture geometry")?,
    );
    if (width, height) != (rect.width, rect.height) {
        return Err("Capture geometry changed");
    }
    Ok(())
}

// Only a local CLI command may inherit this authenticated display descriptor.
// No remote gateway call, live service or concurrent child spawn uses it.
async fn capture_session(dir: &Path, uid: u32, name: &str) -> Result<Vec<u8>, &'static str> {
    let session = sway_session(dir, uid)
        .await
        .ok_or("Authenticated Sway session unavailable")?;
    let rect = selected_output(&session.ipc, name)
        .await
        .ok_or("Output unavailable or oversized")?;
    trusted_program("/usr/bin/grim", uid).ok_or("Trusted grim executable unavailable")?;
    let display = session
        .display
        .into_std()
        .map_err(|_| "Cannot retain display connection")?;
    display
        .set_nonblocking(false)
        .map_err(|_| "Cannot prepare display connection")?;
    // Duplicate without CLOEXEC in this single-shot, single-threaded CLI.
    // libwayland consumes WAYLAND_SOCKET instead of reconnecting by pathname.
    let inherited = rustix::io::fcntl_dupfd_cloexec(&display, 3)
        .map_err(|_| "Cannot pass display connection")?;
    rustix::io::fcntl_setfd(&inherited, rustix::io::FdFlags::empty())
        .map_err(|_| "Cannot inherit display connection")?;
    let mut command = Command::new("/usr/bin/grim");
    command
        .env_clear()
        .current_dir("/")
        .env("XDG_RUNTIME_DIR", dir)
        .env("WAYLAND_SOCKET", inherited.as_raw_fd().to_string())
        .args(["-o", name, "-s", "1", "-t", "png", "-"]);
    let (status, bytes, err) = crate::linux_command::capture_with_input(
        &mut command,
        &[],
        CAPTURE_MAX,
        Duration::from_secs(4),
    )
    .map_err(|_| "Capture failed or exceeded limits")?;
    drop(inherited);
    if !status.success() || !err.is_empty() {
        return Err("Capture failed");
    }
    if selected_output(&session.ipc, name).await != Some(rect) {
        return Err("Output changed during capture");
    }
    verify_capture(&bytes, rect)?;
    Ok(bytes)
}

pub(super) fn screenshot(args: &[std::ffi::OsString]) -> Result<Vec<u8>, &'static str> {
    let [flag, output, confirm] = args else {
        return Err("Usage: veyl platform --desktop-screenshot --output NAME --confirm-capture");
    };
    if flag != "--output" || confirm != "--confirm-capture" {
        return Err("Explicit output and --confirm-capture required");
    }
    let name = output
        .to_str()
        .filter(|name| valid_name(name))
        .ok_or("Invalid output name")?;
    let uid = rustix::process::geteuid().as_raw();
    let dir = runtime(uid).ok_or("Authenticated Sway session unavailable")?;
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|_| "Desktop runtime unavailable")?
        .block_on(capture_session(&dir, uid, name))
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

#[cfg(test)]
mod observation_tests {
    use super::*;

    #[test]
    fn framing_refuses_wrong_type_magic_and_size() {
        let mut header = Query::Outputs.header();
        assert_eq!(header, *b"i3-ipc\0\0\0\0\x03\0\0\0");
        assert_eq!(Query::Outputs.response_len(&header), None);
        header[6..10].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(Query::Outputs.response_len(&header), Some(2));
        assert_eq!(Query::Workspaces.response_len(&header), None);
        header[6..10].copy_from_slice(&((IPC_MAX as u32) + 1).to_le_bytes());
        assert_eq!(Query::Outputs.response_len(&header), None);
        header[6..10].copy_from_slice(&2u32.to_le_bytes());
        header[0] = b'x';
        assert_eq!(Query::Outputs.response_len(&header), None);
    }

    #[test]
    fn projection_omits_private_fields() {
        let output: Output = serde_json::from_value(json!({
            "name":"HEADLESS-1","active":true,
            "rect":{"x":0,"y":0,"width":640,"height":480},
            "serial":"private","make":"private","model":"private"
        }))
        .unwrap();
        let value = serde_json::to_value(output).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 3);
        assert!(value.get("serial").is_none());
        assert!(!valid_name("bad\nname"));
    }
}
