//! Explicit shared HTTPS ingress. Never replace a foreground scope or the
//! existing public root. The receipt pins the exact backend and marker, and a
//! socket-pinning guardian disables active Tailscale proxy routes before the
//! bound local port can ever be released on crash or SIGKILL.
use super::{API, SOCKET, entries, local_request, state_object};
use bytes::Bytes;
use http_body_util::Full;
use hyper::{Method, Response, StatusCode, header, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use mcp_gateway::{
    core::session::random_id,
    platform::private_store::Store,
    security::{
        audit::{AuditPhase, AuditSink},
        linux_fs::open_operator_dir,
    },
};
use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{self, FileType, Mode};
use rustix::io::fcntl_dupfd_cloexec;
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    ffi::OsString,
    io::{Read, Write},
    net::SocketAddrV4,
    os::unix::{net::UnixStream, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};
use tokio::net::TcpListener;

const MOUNT: &str = "/veyl-oauth/";
const MARKER: &str = "/veyl-oauth/.well-known/veyl-serve";
const PRM: &str = "/.well-known/oauth-protected-resource/veyl-oauth/mcp";
const AS: &str = "/.well-known/oauth-authorization-server/veyl-oauth";
const DISABLED: &str = "Veyl OAuth MCP disabled";
const PATHS: [&str; 4] = [MOUNT, MARKER, PRM, AS];
const ROUTE_DIR: &str = ".shared-oauth-route";

fn ephemeral_port_range() -> (u16, u16) {
    if let Ok(raw) = std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range") {
        let mut parts = raw.split_whitespace();
        if let (Some(Ok(lo)), Some(Ok(hi))) = (
            parts.next().map(str::parse::<u16>),
            parts.next().map(str::parse::<u16>),
        ) && lo <= hi
        {
            return (lo, hi);
        }
    }
    (32768, 60999)
}

/// Shared persistent routes must never target privileged (<1024) or kernel
/// ephemeral ports that an unrelated outbound socket or process can obtain.
pub(crate) fn validate_port(port: u16) -> Result<(), String> {
    let (lo, hi) = ephemeral_port_range();
    if port < 1024 || (lo..=hi).contains(&port) {
        return Err(format!(
            "Shared OAuth port {port} is privileged or inside ip_local_port_range ({lo}..={hi}); choose a reserved fixed local port"
        ));
    }
    Ok(())
}

pub(super) fn validate(state: &Value, host: &str) -> Result<(), String> {
    let authority = format!("{host}:443");
    if state["TCP"]["443"] != json!({"HTTPS":true})
        || state["AllowFunnel"][&authority] != true
        || !state["Web"][&authority]["Handlers"]["/"].is_object()
    {
        return Err("Shared OAuth requires an existing public HTTPS root on port 443".into());
    }
    for (_, scope) in entries(state, "Foreground")? {
        if entries(scope, "TCP")?.any(|(k, _)| k == "443")
            || entries(scope, "Web")?.any(|(k, _)| k.ends_with(":443"))
            || entries(scope, "AllowFunnel")?.any(|(k, _)| k.ends_with(":443"))
        {
            return Err("Foreground port 443 conflicts with shared OAuth".into());
        }
    }
    let handlers = state["Web"][&authority]["Handlers"]
        .as_object()
        .ok_or("Invalid shared HTTPS handlers")?;
    for key in handlers.keys() {
        if key == "/" || PATHS.contains(&key.as_str()) {
            continue;
        }
        let key = key.trim_end_matches('/');
        if PATHS.iter().any(|p| {
            let p = p.trim_end_matches('/');
            p == key || p.starts_with(&format!("{key}/")) || key.starts_with(&format!("{p}/"))
        }) {
            return Err("Shared OAuth path overlaps an existing handler".into());
        }
    }
    Ok(())
}

fn routes_for(target: SocketAddrV4, marker: &str, enabled: bool) -> Value {
    let base = format!("http://{target}");
    let handler = |suffix: &str| {
        if enabled {
            json!({"Proxy": format!("{base}{suffix}")})
        } else {
            json!({"Text": DISABLED})
        }
    };
    json!({
        (MOUNT): handler(""),
        (MARKER): {"Text": marker},
        (PRM): handler("/.well-known/oauth-protected-resource/mcp"),
        (AS): handler("/.well-known/oauth-authorization-server")
    })
}

fn patch_state(
    mut state: Value,
    host: &str,
    target: SocketAddrV4,
    marker: &str,
    enabled: bool,
) -> Result<Value, String> {
    if enabled {
        validate(&state, host)?;
    }
    let authority = format!("{host}:443");
    let handlers = state["Web"][&authority]["Handlers"]
        .as_object_mut()
        .ok_or("Invalid shared HTTPS handlers")?;
    let active = routes_for(target, marker, true);
    let disabled = routes_for(target, marker, false);
    let absent = PATHS.iter().all(|k| !handlers.contains_key(*k));
    let exact = |routes: &Value| PATHS.iter().all(|k| handlers.get(*k) == routes.get(*k));
    if !exact(&active) && !exact(&disabled) && !(enabled && absent) {
        return Err("Shared OAuth route ownership or backend conflict".into());
    }
    if !enabled && absent {
        return Err("Shared OAuth owned routes unexpectedly missing".into());
    }
    let wanted = routes_for(target, marker, enabled);
    for (key, value) in wanted.as_object().ok_or("Invalid route plan")? {
        handlers.insert(key.clone(), value.clone());
    }
    Ok(state)
}

// Retire the listener only after the full Serve snapshot proves that no
// handler (including a foreign route that we must leave intact) can reuse it.
fn references_backend(value: &Value, port: u16) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(key, value)| {
            let points_to_port = value.as_str().is_some_and(|address| {
                address
                    .parse::<hyper::Uri>()
                    .ok()
                    .and_then(|uri| uri.port_u16())
                    == Some(port)
                    || address
                        .split('/')
                        .next()
                        .and_then(|host| host.rsplit_once(':'))
                        .is_some_and(|(_, p)| p.parse::<u16>() == Ok(port))
            });
            (matches!(key.as_str(), "Proxy" | "TCPForward") && points_to_port)
                || references_backend(value, port)
        }),
        Value::Array(entries) => entries.iter().any(|value| references_backend(value, port)),
        _ => false,
    }
}

async fn apply_cas(
    socket: &Path,
    host: &str,
    target: SocketAddrV4,
    marker: &str,
    enabled: bool,
    allow_absent_on_disable: bool,
) -> Result<bool, String> {
    let mut last_err = String::new();
    for attempt in 0..5 {
        let (state, etag) = local_request(socket, Method::GET, API, None, vec![]).await?;
        let state = state_object(state)?;
        if etag.is_empty() || etag == "*" {
            return Err("Conditional Serve version unavailable".into());
        }
        if !enabled && allow_absent_on_disable && !references_backend(&state, target.port()) {
            return Ok(false);
        }
        let next = patch_state(state.clone(), host, target, marker, enabled)?;
        if next == state {
            return if !enabled && references_backend(&state, target.port()) {
                Err("Another Serve route still refers to this listener".into())
            } else {
                Ok(false)
            };
        }
        match local_request(
            socket,
            Method::POST,
            API,
            Some(&etag),
            serde_json::to_vec(&next).map_err(|_| "Invalid Serve config")?,
        )
        .await
        {
            Ok(_) => {
                let (actual, _) = local_request(socket, Method::GET, API, None, vec![]).await?;
                if patch_state(actual.clone(), host, target, marker, enabled)? == actual {
                    if !enabled && references_backend(&actual, target.port()) {
                        return Err("Another Serve route still refers to this listener".into());
                    }
                    return Ok(true);
                }
                last_err = "Shared OAuth route update could not be verified".into();
            }
            Err(err) => {
                last_err = err;
            }
        }
        if attempt < 4 {
            tokio::time::sleep(Duration::from_millis(25 * (attempt + 1))).await;
        }
    }
    Err(if last_err.is_empty() {
        "Shared OAuth route update failed".into()
    } else {
        last_err
    })
}

fn valid_marker(raw: &str) -> Option<&str> {
    raw.strip_prefix("Veyl shared OAuth route ")
        .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|_| raw)
}

fn parse_receipt(
    receipt: &Value,
    expected_socket: Option<&Path>,
) -> Result<(String, SocketAddrV4, String, Option<PathBuf>), String> {
    let len = receipt.as_object().map_or(0, serde_json::Map::len);
    if !(len == 4 || (len == 5 && receipt.get("socket").is_some())) || receipt["version"] != 1 {
        return Err("Invalid shared route receipt".into());
    }
    let host = receipt["host"]
        .as_str()
        .filter(|h| !h.is_empty() && h.ends_with(".ts.net"))
        .ok_or("Invalid shared route host receipt")?
        .to_owned();
    let target = receipt["target"]
        .as_str()
        .and_then(|s| s.parse::<SocketAddrV4>().ok())
        .ok_or("Invalid shared route target receipt")?;
    let marker = receipt["marker"]
        .as_str()
        .and_then(valid_marker)
        .ok_or("Invalid shared route marker receipt")?
        .to_owned();
    let saved_socket = if let Some(raw) = receipt.get("socket") {
        let p = raw
            .as_str()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or("Invalid shared route socket receipt")?;
        if let Some(exp) = expected_socket
            && exp != p
        {
            return Err("Shared route LocalAPI socket differs from saved receipt".into());
        }
        Some(p)
    } else {
        None
    };
    Ok((host, target, marker, saved_socket))
}

fn spawn_guard(
    listener: &TcpListener,
    socket: &Path,
    host: &str,
    target: SocketAddrV4,
    marker: &str,
    config: &Path,
) -> Result<(Child, UnixStream), String> {
    let exe = std::env::current_exe().map_err(|_| "Gateway executable unavailable")?;
    let dup_fd =
        fcntl_dupfd_cloexec(listener.as_fd(), 3).map_err(|_| "Cannot pin shared listener FD")?;
    let (mut control, peer) =
        UnixStream::pair().map_err(|_| "Cannot create guardian control socket")?;
    control
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|_| "Cannot set guardian readiness deadline")?;
    let mut cmd = Command::new(exe);
    cmd.arg("--shared-route-guard")
        .arg(socket)
        .arg(host)
        .arg(target.to_string())
        .arg(marker)
        .arg(config)
        .stdin(Stdio::from(OwnedFd::from(peer)))
        .stdout(Stdio::from(dup_fd))
        .stderr(Stdio::null())
        .process_group(0);
    let mut child = cmd
        .spawn()
        .map_err(|_| "Cannot spawn shared OAuth route guardian")?;
    let mut ready = [0];
    if control.read_exact(&mut ready).is_err() || ready != [b'R'] {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Shared OAuth route guardian did not become ready".into());
    }
    Ok((child, control))
}

/// Isolated crash-recovery guardian: holds the bound TCP listener socket (via
/// inherited FD 1) open until its Tailscale routes stop forwarding. This pins
/// the port across a gateway crash while the host and guardian remain up.
pub(crate) fn guard_main(args: &[OsString]) -> Result<(), String> {
    if args.len() != 5 {
        return Err("Invalid shared route guardian arguments".into());
    }
    let listener_fd = std::io::stdout();
    let meta = fs::fstat(&listener_fd).map_err(|_| "Invalid guardian listener descriptor")?;
    if FileType::from_raw_mode(meta.st_mode) != FileType::Socket {
        return Err("Guardian descriptor is not a socket".into());
    }

    let socket = PathBuf::from(&args[0]);
    let host = args[1]
        .to_str()
        .filter(|h| !h.is_empty() && h.ends_with(".ts.net"))
        .ok_or("Invalid guardian host")?
        .to_owned();
    let target = args[2]
        .to_str()
        .and_then(|s| s.parse::<SocketAddrV4>().ok())
        .ok_or("Invalid guardian target")?;
    let marker = args[3]
        .to_str()
        .and_then(valid_marker)
        .ok_or("Invalid guardian marker")?
        .to_owned();

    let config = PathBuf::from(&args[4]);
    let settings = crate::http::admission::parse_clients(
        &config,
        &crate::http::admission::read_config(&config)?,
    )?;
    let audit_path = settings
        .audit_log
        .ok_or("Shared OAuth guardian audit unavailable")?;
    let listener = std::net::TcpListener::from(
        fcntl_dupfd_cloexec(listener_fd, 3).map_err(|_| "Cannot retain guarded listener")?,
    );
    if listener.local_addr().ok() != Some(target.into()) {
        return Err("Guardian listener differs from the owned backend".into());
    }
    listener
        .set_nonblocking(true)
        .map_err(|_| "Cannot configure guarded listener")?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Guardian runtime unavailable")?;
    let listener = {
        let _runtime = rt.enter();
        TcpListener::from_std(listener).map_err(|_| "Cannot monitor guarded listener")?
    };
    let mut control = UnixStream::from(
        fcntl_dupfd_cloexec(std::io::stdin(), 3).map_err(|_| "Missing guardian control socket")?,
    );
    control
        .write_all(b"R")
        .map_err(|_| "Guardian readiness delivery failed")?;
    let mut signal = [0; 3];
    if control.read_exact(&mut signal).is_ok() && &signal == b"OK\n" {
        return Ok(());
    }

    rt.block_on(async move {
        let record = move |phase| {
            let path = audit_path.clone();
            tokio::task::spawn_blocking(move || {
                AuditSink::open_with_limits(&path, settings.audit_limits).and_then(|sink| {
                    sink.record_runtime_mode(
                        "local_operator",
                        "shared_oauth_guard",
                        "standard",
                        phase,
                        crate::http::unix_seconds(),
                    )
                })
            })
        };
        let entered = record(AuditPhase::Intent);
        let denial = tokio::spawn(deny_connections(listener));
        let mut delay = Duration::from_millis(100);
        loop {
            if apply_cas(&socket, &host, target, &marker, false, true)
                .await
                .is_ok()
            {
                break;
            }
            tokio::time::sleep(delay).await;
            delay = (delay * 2).min(Duration::from_secs(5));
        }
        let entry_result = entered.await;
        let exit_result = record(AuditPhase::Success).await;
        denial.abort();
        if !matches!(entry_result, Ok(Ok(()))) || !matches!(exit_result, Ok(Ok(()))) {
            return Err("Guardian transition audit unavailable".into());
        }
        Ok(())
    })
}

async fn deny_connections(listener: TcpListener) {
    let mut denied = tokio::task::JoinSet::new();
    loop {
        while denied.try_join_next().is_some() {}
        if denied.len() == 8 {
            let _ = denied.join_next().await;
        }
        let Ok((stream, _)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        denied.spawn(async move {
            let service = service_fn(|_| async {
                let mut response = Response::new(Full::new(Bytes::from_static(
                    b"Veyl shared ingress unavailable\n",
                )));
                *response.status_mut() = StatusCode::SERVICE_UNAVAILABLE;
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static("no-store"),
                );
                Ok::<_, Infallible>(response)
            });
            let mut builder = http1::Builder::new();
            builder.keep_alive(false).max_buf_size(8192).max_headers(32);
            let _ = tokio::time::timeout(
                Duration::from_secs(1),
                builder.serve_connection(TokioIo::new(stream), service),
            )
            .await;
        });
    }
}

pub(super) fn health(config: &Path, runtime: &Value) -> Result<Value, String> {
    let parent = config.parent().ok_or("Missing policy parent")?;
    let path = parent.join(ROUTE_DIR);
    let receipt = Store::open_readonly(&path)?.read()?;
    let (host, target, marker, saved_socket) = parse_receipt(&receipt, None)?;
    let url = format!("https://{host}/veyl-oauth/mcp");
    if runtime["public_mcp_url"] != url || runtime["mcp_listen"] != target.to_string() {
        return Err("Shared route receipt differs from running gateway".into());
    }
    let socket = saved_socket.unwrap_or_else(|| PathBuf::from(SOCKET));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "LocalAPI runtime unavailable")?;
    let (state, _) = rt.block_on(local_request(&socket, Method::GET, API, None, vec![]))?;
    let state = state_object(state)?;
    validate(&state, &host)?;
    let authority = format!("{host}:443");
    let handlers = &state["Web"][&authority]["Handlers"];
    let expected = routes_for(target, &marker, true);
    let enabled = PATHS.iter().all(|p| handlers[*p] == expected[*p]);
    Ok(
        json!({"state":if enabled {"active"}else{"unavailable-or-colliding"},
        "mcp":url,"public":enabled,"provider":"tailscale","route":"shared-oauth",
        "dashboard":runtime["admin_listen"].as_str().map(|a|format!("http://{a}/dashboard"))}),
    )
}

/// Recover or disable any active shared Serve Proxy routes recorded in the
/// private `.shared-oauth-route` ownership receipt (e.g. on SIGKILL/crash,
/// port reuse, startup failure, `veyl down`, or systemd `ExecStopPost`).
pub(crate) fn recover_if_owned(
    config: &Path,
    socket_override: Option<&Path>,
) -> Result<bool, String> {
    let Some(parent) = config.parent() else {
        return Ok(false);
    };
    let path = parent.join(ROUTE_DIR);
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_dir() => {}
        Ok(_) => return Err("Shared route receipt directory is unsafe".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err("Cannot inspect shared route receipt directory".into()),
    }
    let store = Store::open(&path)?;
    match std::fs::symlink_metadata(path.join("registry.json")) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err("Cannot inspect shared route receipt".into()),
    }
    let receipt = store.read()?;
    let (host, target, marker, saved_socket) = parse_receipt(&receipt, socket_override)?;
    let socket = socket_override
        .map(Path::to_path_buf)
        .or(saved_socket)
        .unwrap_or_else(|| PathBuf::from(SOCKET));
    if !socket.is_absolute()
        || !socket
            .symlink_metadata()
            .is_ok_and(|m| std::os::unix::fs::FileTypeExt::is_socket(&m.file_type()))
    {
        return Ok(false);
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "LocalAPI runtime unavailable")?;
    rt.block_on(apply_cas(&socket, &host, target, &marker, false, true))
}

/// Migration may leave only the exact owned non-forwarding tombstones (or
/// no shared OAuth handlers). A foreign, partially changed or unowned route
/// is not authorization to proceed with an issuer cutover.
pub(super) fn retire_for_migration(config: &Path, socket: &Path, host: &str) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "LocalAPI runtime unavailable")?;
    let (state, _) = rt.block_on(local_request(socket, Method::GET, API, None, vec![]))?;
    let state = state_object(state)?;
    validate(&state, host)?;
    let authority = format!("{host}:443");
    let handlers = &state["Web"][&authority]["Handlers"];
    if PATHS.iter().all(|p| handlers.get(*p).is_none()) {
        return Ok(());
    }
    let path = config
        .parent()
        .ok_or("Invalid configuration path")?
        .join(ROUTE_DIR);
    let receipt = Store::open_readonly(&path)?.read()?;
    let (saved_host, target, marker, _) = parse_receipt(&receipt, Some(socket))?;
    if saved_host != host {
        return Err("Shared OAuth receipt hostname differs from the old issuer".into());
    }
    let disabled = routes_for(target, &marker, false);
    let active = routes_for(target, &marker, true);
    if !PATHS.iter().all(|p| handlers[*p] == active[*p])
        && !PATHS.iter().all(|p| handlers[*p] == disabled[*p])
    {
        return Err("Shared OAuth route ownership or backend conflict".into());
    }
    recover_if_owned(config, Some(socket))?;
    let (state, _) = rt.block_on(local_request(socket, Method::GET, API, None, vec![]))?;
    let state = state_object(state)?;
    validate(&state, host)?;
    let handlers = &state["Web"][&authority]["Handlers"];
    if !PATHS.iter().all(|p| handlers[*p] == disabled[*p]) {
        return Err("Shared OAuth handlers are not verified retired; inspect ownership".into());
    }
    Ok(())
}

pub(super) struct SharedLease {
    socket: PathBuf,
    host: String,
    target: SocketAddrV4,
    marker: String,
    _receipt: Store,
    guard: Option<(Child, UnixStream)>,
}

impl Drop for SharedLease {
    fn drop(&mut self) {
        self.guard.take();
    }
}

impl SharedLease {
    fn stop_guard(&mut self, clean: bool) {
        if let Some((mut child, mut pipe)) = self.guard.take() {
            let notified = clean && pipe.write_all(b"OK\n").is_ok();
            drop(pipe);
            if notified {
                let _ = child.wait();
            }
        }
    }

    pub(super) async fn activate(
        socket: &Path,
        host: &str,
        target: SocketAddrV4,
        config: &Path,
        listener: &TcpListener,
    ) -> Result<Self, String> {
        validate_port(target.port())?;
        let parent = config
            .parent()
            .ok_or("Shared route state parent unavailable")?;
        let dir = open_operator_dir(parent).map_err(|_| "Shared route state parent unavailable")?;
        match fs::mkdirat(&dir, ROUTE_DIR, Mode::from_raw_mode(0o700)) {
            Ok(()) => fs::fsync(&dir).map_err(|_| "Cannot sync shared route receipt directory")?,
            Err(rustix::io::Errno::EXIST) => (),
            Err(_) => return Err("Cannot create shared route receipt directory".into()),
        }
        let path = parent.join(ROUTE_DIR);
        let store = Store::open(&path)?;
        let receipt = match std::fs::symlink_metadata(path.join("registry.json")) {
            Ok(_) => store.read()?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let marker = format!(
                    "Veyl shared OAuth route {}",
                    random_id::<16>().map_err(|_| "Secure randomness unavailable")?
                );
                let mut receipt = json!({
                    "version": 1,
                    "host": host,
                    "target": target.to_string(),
                    "marker": marker
                });
                if socket != Path::new(SOCKET) {
                    receipt["socket"] = json!(socket);
                }
                store.write(&receipt, true)?;
                receipt
            }
            Err(_) => return Err("Cannot inspect shared route receipt".into()),
        };
        let (saved_host, saved_target, marker, _) = parse_receipt(&receipt, None)?;
        if saved_host != host || saved_target != target {
            return Err(
                "Shared OAuth requires the original fixed local listener and receipt".into(),
            );
        }
        let guard = spawn_guard(listener, socket, host, target, &marker, config)?;
        let mut lease = Self {
            socket: socket.to_owned(),
            host: host.into(),
            target,
            marker,
            _receipt: store,
            guard: Some(guard),
        };
        if let Err(err) = apply_cas(
            &lease.socket,
            &lease.host,
            lease.target,
            &lease.marker,
            true,
            false,
        )
        .await
        {
            lease.stop_guard(false);
            return Err(err);
        }
        Ok(lease)
    }

    pub(super) async fn down(mut self) -> Result<(), String> {
        let res = apply_cas(
            &self.socket,
            &self.host,
            self.target,
            &self.marker,
            false,
            true,
        )
        .await;
        self.stop_guard(res.is_ok());
        res.map(|_| ())
    }
}
