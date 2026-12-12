//! Local operator UI and API on the dedicated IPv4 loopback listener.

use std::collections::HashMap;
use std::ffi::OsString;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hyper::body::Incoming;
use hyper::{Method, Request, StatusCode as Status, header};
use mcp_gateway::security::audit::AuditSink;
use mcp_gateway::security::policy::ExecutionMode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;

pub(super) mod event_stream;

use super::operator::{PolicyFile, verify_approvals};
use super::{Reply, State, json_response, simple, unix_seconds};
use crate::tools::registry::Tool;
use mcp_gateway::core::session::random_id;

const COOKIE: &str = "mcp_dash_session";
const PAIR_TTL: u64 = 300;
const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);
const HELP: &str = "usage: veyl dashboard open [--remote] [--config PATH] | veyl dashboard <pair|servers> [--config PATH]";
const INDEX: &str = include_str!("dashboard/index.html");
const STYLE: &str = include_str!("dashboard/style.css");
const SCRIPT: &str = concat!(include_str!("dashboard/app.js"), "\n", include_str!("dashboard/extensions.js"));
const ICON: &str = include_str!("../../assets/veyl.svg");

pub(super) struct Admin {
    pub(super) addr: SocketAddr,
    config: PathBuf,
    sessions: Mutex<HashMap<String, AdminSession>>,
    event_slots: Arc<tokio::sync::Semaphore>,
    event_auth_changes: tokio::sync::watch::Sender<u64>,
    cpu_sample: Mutex<Option<(Instant, u64)>>,
    pub(super) trace: Arc<std::sync::Mutex<super::trace::Trace>>,
    pub(super) activity: Arc<super::activity::Activity>,
    pub(super) installer: Arc<crate::upstream::installer::MarketplaceManager>,
}

struct AdminSession {
    created: Instant,
    csrf: String,
    remote: bool,
}

impl AdminSession {
    fn active_at(&self, now: Instant) -> bool {
        now.duration_since(self.created) < SESSION_TTL
    }
}

impl Admin {
    pub(super) fn new(addr: SocketAddr, config: PathBuf) -> Self {
        Self {
            addr,
            config,
            sessions: Mutex::new(HashMap::new()),
            event_slots: event_stream::slots(),
            event_auth_changes: tokio::sync::watch::channel(0).0,
            cpu_sample: Mutex::new(None),
            trace: Arc::default(),
            activity: Arc::default(),
            installer: Arc::default(),
        }
    }
}

pub(super) fn parse_listen(raw: &Value) -> Result<SocketAddr, String> {
    let addr: SocketAddr = raw
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or("Invalid admin_listen address")?;
    if addr.ip() != Ipv4Addr::LOCALHOST {
        return Err("The admin listener must bind to 127.0.0.1".into());
    }
    Ok(addr)
}

pub(crate) fn run(args: &[OsString]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    if args.first().is_some_and(|arg| arg == "open") {
        let mut remote = false;
        let mut config = None;
        let mut options = args[1..].iter();
        while let Some(option) = options.next() {
            match option.to_str() {
                Some("--remote") if !remote => remote = true,
                Some("--config") if config.is_none() => config = options.next(),
                _ => return Err(HELP.into()),
            }
        }
        let path = Path::new(config.ok_or(HELP)?);
        if rustix::process::geteuid().is_root() {
            return Err("Dashboard pairing requires the unprivileged gateway owner".into());
        }
        let (token, address) = {
            let policy = PolicyFile::lock(path, true)?;
            let settings = policy.snapshot()?;
            verify_approvals(&settings)?;
            let listen = settings
                .admin_listen
                .ok_or("Configure admin_listen before pairing")?;
            if listen.port() == 0 {
                return Err("Automatic opening requires a fixed admin port".into());
            }
            let address = if remote {
                format!(
                    "https://{}",
                    settings
                        .tailnet
                        .as_ref()
                        .ok_or("Private Tailscale dashboard is not configured")?
                        .authority(true)
                )
            } else {
                format!("http://{listen}")
            };
            let token = issue_pairing(&policy)?;
            (token, address)
        };
        // A fragment is never sent in the HTTP request. The dashboard removes
        // it before redeeming the single-use code through its normal POST.
        let url = format!("{address}/dashboard/login#pair={token}");
        std::process::Command::new("xdg-open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| "Cannot open the default browser; use veyl dashboard pair")?;
        println!("Opening {address}/dashboard");
        return Ok(());
    }
    let [operation, key, path] = args else {
        return Err(HELP.into());
    };
    if operation == "servers" && key == "--config" {
        println!(
            "{}",
            crate::upstream::admin::manage(Path::new(path), &["list"])?
        );
        return Ok(());
    }
    if operation != "pair" || key != "--config" || rustix::process::geteuid().is_root() {
        return Err(HELP.into());
    }
    let policy = PolicyFile::lock(Path::new(path), true)?;
    let settings = policy.snapshot()?;
    if settings.admin_listen.is_none() {
        return Err("Configure admin_listen before pairing".into());
    }
    verify_approvals(&settings)?;
    let token = issue_pairing(&policy)?;
    println!("PAIRING_TOKEN={token}");
    eprintln!(
        "Open /dashboard at ADMIN_HTTP_LISTEN and enter this one-time code within five minutes."
    );
    Ok(())
}

pub(crate) fn issue_pairing(policy: &PolicyFile) -> Result<String, String> {
    let token = random_id::<24>().map_err(|_| "Secure randomness unavailable")?;
    let expiry = unix_seconds() + PAIR_TTL;
    policy
        .write_pairing(format!("{expiry} {}", digest(&token)).as_bytes())
        .map_err(|_| "Cannot persist the pairing verifier")?;
    Ok(token)
}

pub(super) fn open_paired_local(config: &Path, addr: SocketAddr) -> Result<(), String> {
    let token = {
        let policy = PolicyFile::lock(config, true)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        issue_pairing(&policy)?
    };
    std::process::Command::new("xdg-open")
        .arg(format!("http://{addr}/dashboard/login#pair={token}"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| "Cannot open local dashboard")?;
    Ok(())
}

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn redeem(config: &Path, token: &str) -> Result<bool, String> {
    let policy = PolicyFile::lock(config, true)?;
    let Ok(record) = policy.read_pairing() else {
        return Ok(false);
    };
    let valid = record.split_once(' ').is_some_and(|(expiry, hash)| {
        expiry
            .parse::<u64>()
            .is_ok_and(|time| unix_seconds() < time)
            && bool::from(digest(token).as_bytes().ct_eq(hash.as_bytes()))
    });
    if valid {
        policy
            .consume_pairing()
            .map_err(|_| "Pairing storage unavailable")?;
    }
    Ok(valid)
}

pub(super) async fn serve(request: Request<Incoming>, state: Arc<State>) -> Reply {
    let mut reply = route(request, &state).await;
    for (name, value) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        (
            "content-security-policy",
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
    ] {
        reply
            .headers_mut()
            .insert(name, header::HeaderValue::from_static(value));
    }
    reply
}

async fn route(request: Request<Incoming>, state: &Arc<State>) -> Reply {
    let Some(admin) = &state.admin else {
        return missing();
    };
    let local = admin.addr.to_string();
    let tail = state
        .tailnet
        .as_ref()
        .map(|settings| settings.authority(true));
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let remote = tail.as_deref() == Some(host);
    if request.uri().authority().is_some()
        || request.headers().get_all(header::HOST).iter().count() != 1
        || request.headers().contains_key("Tailscale-Funnel-Request")
        || !(host == local || remote)
    {
        return simple(Status::BAD_REQUEST, "Invalid Host");
    }
    if state.diagnostic_only {
        return unavailable();
    }
    let method = request.method().clone();
    let path = request
        .uri()
        .path()
        .strip_prefix("/dashboard/api/")
        .map_or_else(
            || request.uri().path().to_owned(),
            |rest| format!("/api/dashboard/{rest}"),
        );
    let query = request.uri().query().unwrap_or_default().to_owned();
    // The MCP listener is another Veyl-controlled origin with only bearer-authenticated JSON-RPC.
    // Browser requests from any other origin never reach pairing or state changes.
    if method == Method::POST {
        let scheme = if remote { "https" } else { "http" };
        let admin_origin = format!("{scheme}://{host}");
        let mcp_origin = format!("http://{}", state.addr);
        if request.headers().get_all(header::ORIGIN).iter().count() != 1
            || request.headers().get(header::ORIGIN).is_none_or(|origin| {
                origin.as_bytes() != admin_origin.as_bytes()
                    && (remote
                        || origin.as_bytes() != mcp_origin.as_bytes()
                        || request.headers().contains_key("sec-fetch-site"))
            })
        {
            return forbidden();
        }
    }
    if request
        .headers()
        .get("sec-fetch-site")
        .is_some_and(|site| site == "cross-site")
    {
        return forbidden();
    }
    if method == Method::GET {
        match path.as_str() {
            "/dashboard/login" => return asset(INDEX, "text/html; charset=utf-8"),
            "/dashboard/style.css" => return asset(STYLE, "text/css; charset=utf-8"),
            "/dashboard/app.js" => return asset(SCRIPT, "text/javascript; charset=utf-8"),
            "/dashboard/icon.svg" | "/favicon.ico" => return asset(ICON, "image/svg+xml"),
            "/dashboard" if query.starts_with("token=") => {
                return if remote {
                    redirect("/dashboard/login")
                } else {
                    pair(admin, &query[6..], true, false).await
                };
            }
            "/" => return redirect("/dashboard"),
            _ => {}
        }
    }
    if method == Method::POST && path == "/api/dashboard/pair" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        return pair(
            admin,
            body["pairing_token"].as_str().unwrap_or_default(),
            false,
            remote,
        )
        .await;
    }
    if remote && method == Method::GET && path == "/dashboard" {
        return asset(INDEX, "text/html; charset=utf-8");
    }
    let key = request
        .headers()
        .get(header::COOKIE)
        .and_then(|cookie| cookie.to_str().ok())
        .and_then(|cookies| {
            cookies.split(';').find_map(|cookie| {
                let (name, value) = cookie.trim().split_once('=')?;
                (name == COOKIE && secret_format(value)).then_some(value)
            })
        });
    let csrf = {
        let mut sessions = admin.sessions.lock().await;
        let now = Instant::now();
        sessions.retain(|_, session| session.active_at(now));
        let Some(session) = key
            .and_then(|key| sessions.get(key))
            .filter(|session| session.remote == remote)
        else {
            return if method == Method::GET && path == "/dashboard" {
                redirect("/dashboard/login")
            } else {
                simple(Status::UNAUTHORIZED, "Pair to open the dashboard")
            };
        };
        session.csrf.clone()
    };
    if method == Method::GET && path == "/dashboard" {
        return asset(INDEX, "text/html; charset=utf-8");
    }
    let csrf_matches = request.headers().get_all("X-CSRF-Token").iter().count() == 1
        && request
            .headers()
            .get("X-CSRF-Token")
            .is_some_and(|value| bool::from(value.as_bytes().ct_eq(csrf.as_bytes())));
    if remote && !csrf_matches {
        return simple(Status::UNAUTHORIZED, "Pair this browser tab");
    }
    if method == Method::POST && path == "/api/dashboard/logout" {
        // This endpoint can only end the caller's own session. Exact Origin is required.
        if let Some(key) = key {
            admin.sessions.lock().await.remove(key);
            admin.event_auth_changes.send_modify(|generation| *generation = generation.wrapping_add(1));
        }
        if let Ok(mut trace) = admin.trace.lock() {
            trace.set(&csrf, false);
        }
        return cookie(ok(json!({"signed_out": true})), "", 0);
    }
    if method == Method::POST && !csrf_matches {
        return forbidden();
    }
    if !remote && csrf_matches && method == Method::POST {
        crate::notifications::note_local_activity();
    }
    if path == "/api/dashboard/notifications" {
        let headers = request.headers();
        if remote || !csrf_matches || request.uri().query().is_some()
            || headers.get_all(header::COOKIE).iter().count() != 1
            || ["forwarded", "x-forwarded-host", "x-forwarded-proto", "x-forwarded-for"]
                .iter().any(|h| headers.contains_key(*h))
        {
            return forbidden();
        }
        let key = key.map(str::to_owned);
        let data = if method == Method::GET {
            None
        } else if method == Method::POST
            && mcp_gateway::http_common::one(headers, "origin") == Some(format!("http://{local}").as_str())
            && mcp_gateway::http_common::one(headers, "content-type") == Some("application/json")
        {
            let Ok(data) = body(request).await else { return bad(); };
            if data["confirm"] != true {
                return forbidden();
            }
            Some(data)
        } else {
            return forbidden();
        };
        let sessions = admin.sessions.lock().await;
        if !key.as_deref().and_then(|key| sessions.get(key))
            .is_some_and(|s| !s.remote && s.active_at(Instant::now()) && s.csrf == csrf)
        {
            return forbidden();
        }
        let state = state.clone();
        let response = tokio::task::spawn_blocking(move || {
            let (_policy, settings) = state.policy.read().map_err(|_| "NOTIFICATIONS_POLICY_UNAVAILABLE")?;
            match data {
                Some(data) => crate::notifications::action(
                    state.policy.path(), &settings, data, state.jobs.as_ref()),
                None => crate::notifications::get(state.policy.path()),
            }
        }).await;
        drop(sessions);
        return match response {
            Ok(Ok(value)) => ok(value),
            Ok(Err(error)) => json_response(Status::CONFLICT, json!({"error":error}), None),
            Err(_) => unavailable(),
        };
    }
    // All extension mutations, including compatibility routes, are local operator actions.
    if method == Method::POST && (matches!(path.as_str(), "/api/dashboard/servers" | "/api/dashboard/skills" | "/api/dashboard/clients/grants") || path.starts_with("/api/dashboard/marketplace/"))
        && (remote || request.uri().query().is_some() || request.headers().get_all(header::COOKIE).iter().count()!=1
        || mcp_gateway::http_common::one(request.headers(), "origin") != Some(format!("http://{local}").as_str())
        || mcp_gateway::http_common::one(request.headers(), "content-type") != Some("application/json")
        || ["forwarded","x-forwarded-host","x-forwarded-proto","x-forwarded-for"].iter().any(|h| request.headers().contains_key(*h))) {
        return forbidden();
    }
    if path == "/api/dashboard/workspace" {
        // Workspace authority is confined to the paired loopback operator.
        // A remote or forwarded request must never stage an authorization change.
        if remote || !csrf_matches || request.uri().query().is_some()
            || request.headers().get_all(header::COOKIE).iter().count() != 1
            || ["forwarded", "x-forwarded-host", "x-forwarded-proto", "x-forwarded-for"]
                .iter().any(|h| request.headers().contains_key(*h))
        {
            return forbidden();
        }
        let config = admin.config.clone();
        if method == Method::GET {
            return match tokio::task::spawn_blocking(move || crate::workspace_cli::show(&config)).await {
                Ok(Ok(value)) => ok(value),
                Ok(Err(error)) => json_response(Status::CONFLICT, json!({"error": error}), None),
                Err(_) => unavailable(),
            };
        }
        if method != Method::POST
            || mcp_gateway::http_common::one(request.headers(), "origin")
                != Some(format!("http://{local}").as_str())
            || mcp_gateway::http_common::one(request.headers(), "content-type") != Some("application/json")
        {
            return forbidden();
        }
        let key = key.map(str::to_owned);
        let Ok(data) = body(request).await else { return bad(); };
        if data["confirm"] != true { return forbidden(); }
        let sessions = admin.sessions.lock().await;
        if !key.as_deref().and_then(|key| sessions.get(key))
            .is_some_and(|s| !s.remote && s.active_at(Instant::now()) && s.csrf == csrf)
        {
            return forbidden();
        }
        let response = match tokio::task::spawn_blocking(move || {
            let map = data.as_object().ok_or("Expected workspace request")?;
            match data["action"].as_str() {
                Some("stage") if map.len() == 5 => {
                    let root = data["path"].as_str().ok_or("Expected directory path")?;
                    let digest = data["expected_policy_sha256"].as_str().ok_or("Missing policy digest")?;
                    let generation = match map.get("expected_generation") {
                        Some(Value::Null) => None,
                        Some(Value::String(value)) => Some(value.as_str()),
                        _ => return Err("Missing policy generation".into()),
                    };
                    crate::workspace_cli::stage(&config, Path::new(root), digest, generation)
                }
                Some("cancel") if map.len() == 3 => {
                    let id = data["expected_id"].as_str().ok_or("Missing staged request identity")?;
                    crate::workspace_cli::cancel(&config, id)
                }
                _ => Err("Invalid workspace request".into()),
            }
        }).await {
            Ok(Ok(value)) => ok(value),
            Ok(Err(error)) => json_response(Status::CONFLICT, json!({"error": error}), None),
            Err(_) => unavailable(),
        };
        drop(sessions);
        return response;
    }
    if path == "/api/dashboard/oauth" {
        // Unlike the legacy dashboard compatibility origin, consent accepts
        // only the exact local admin origin and one unambiguous session.
        if remote
            || !csrf_matches
            || method != Method::POST
            || request.uri().query().is_some()
            || mcp_gateway::http_common::one(request.headers(), "origin")
                != Some(format!("http://{local}").as_str())
            || request.headers().get_all(header::COOKIE).iter().count() != 1
            || request
                .headers()
                .get(header::COOKIE)
                .and_then(|v| v.to_str().ok())
                .is_none_or(|v| {
                    v.split(';')
                        .filter(|c| {
                            c.trim()
                                .split_once('=')
                                .is_some_and(|(name, _)| name == COOKIE)
                        })
                        .count()
                        != 1
                })
            || [
                "forwarded",
                "x-forwarded-host",
                "x-forwarded-proto",
                "x-forwarded-for",
            ]
            .iter()
            .any(|h| request.headers().contains_key(*h))
        {
            return forbidden();
        }
        if mcp_gateway::http_common::one(request.headers(), "content-type")
            != Some("application/json")
        {
            return bad();
        }
        if state.oauth.is_none() {
            return missing();
        }
        let key = key.map(str::to_owned);
        let Ok(bytes) = super::bounded_body(request.into_body(), 8192).await else {
            return bad();
        };
        let snapshot = state.clone();
        // Revalidate the paired session after collecting the body. Keep it
        // live through normal transaction completion. A timed-out blocking
        // worker may already have been admitted; do not retry blindly.
        let sessions = admin.sessions.lock().await;
        if !key
            .as_deref()
            .and_then(|key| sessions.get(key))
            .is_some_and(|s| !s.remote && s.active_at(Instant::now()) && s.csrf == csrf)
        {
            return forbidden();
        }
        let server = state
            .oauth
            .as_ref()
            .expect("checked OAuth state")
            .server
            .clone();
        let response = match server
            .admission_work(true, move || {
                let Some(oauth) = &snapshot.oauth else {
                    return missing();
                };
                oauth.consent(&snapshot, &bytes)
            })
            .await
        {
            Ok(response) => response,
            Err(_) => unavailable(),
        };
        drop(sessions);
        return response;
    }
    if path == "/api/dashboard/trace" {
        // Raw command/response previews are explicitly enabled by one
        // paired loopback operator session. Never expose them over Tailnet.
        if remote || !csrf_matches {
            return forbidden();
        }
        if method == Method::GET {
            return match admin.trace.lock() {
                Ok(mut trace) => ok(trace.view(&csrf, parameter(&query, "metadata") != Some("1"))),
                Err(_) => unavailable(),
            };
        }
        if method == Method::POST {
            let Ok(data) = body(request).await else {
                return bad();
            };
            let Some(enabled) = data["enabled"].as_bool() else {
                return bad();
            };
            if data["confirm"] != true {
                return forbidden();
            }
            return match admin.trace.lock() {
                Ok(mut trace) => {
                    if !trace.set(&csrf, enabled) {
                        return simple(Status::CONFLICT, "Trace belongs to another local session");
                    }
                    trace.schedule_expiry(&admin.trace);
                    ok(trace.view(&csrf, false))
                }
                Err(_) => unavailable(),
            };
        }
        return bad();
    }
    if method == Method::GET && path == "/api/dashboard/integrations" {
        let config = admin.config.clone();
        let tailnet = state.tailnet.clone();
        let service_config = config.clone();
        let service =
            tokio::task::spawn_blocking(move || crate::service_cli::health_for(&service_config));
        let routes =
            tokio::task::spawn_blocking(move || crate::tailnet::health(&config, tailnet.as_ref()));
        return match (service.await, routes.await) {
            (Ok(service), Ok(routes)) => ok(json!({"service":service,"tailscale":routes})),
            _ => unavailable(),
        };
    }
    if method == Method::GET && path == "/api/dashboard/status" {
        return status(state, admin, csrf, remote).await;
    }
    if method == Method::GET && path == "/api/dashboard/servers" {
        return manage(admin, vec!["list".into()], crate::upstream::admin::manage).await;
    }
    if method == Method::GET && path == "/api/dashboard/marketplace" {
        return asset(
            include_str!("dashboard/marketplace.json"),
            "application/json; charset=utf-8",
        );
    }
    if method == Method::GET && path == "/api/dashboard/marketplace/state" {
        let installer = Arc::clone(&admin.installer);
        let config = admin.config.clone();
        return match tokio::task::spawn_blocking(move || installer.state(&config)).await {
            Ok(Ok(val)) => ok(val),
            Ok(Err(err)) => json_response(Status::BAD_REQUEST, json!({"error": err}), None),
            Err(_) => unavailable(),
        };
    }
    if method == Method::POST && path == "/api/dashboard/marketplace/install" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        let Ok(req) = serde_json::from_value::<crate::upstream::installer::InstallRequest>(body)
        else {
            return bad();
        };
        return match admin.installer.start_async(admin.config.clone(), req) {
            Ok(op_id) => ok(json!({"accepted": true, "op_id": op_id})),
            Err(err) => json_response(Status::BAD_REQUEST, json!({"error": err}), None),
        };
    }
    if method == Method::POST && path == "/api/dashboard/marketplace/configure" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        let Some(id) = body["id"].as_str().map(str::to_owned) else {
            return bad();
        };
        let families = body
            .get("tool_families")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let enabled = body.get("enabled").and_then(Value::as_bool);
        let config = admin.config.clone();
        return match tokio::task::spawn_blocking(move || {
            crate::upstream::installer::configure(&config, &id, families.as_deref(), enabled)
        })
        .await
        {
            Ok(Ok(val)) => ok(val),
            Ok(Err(err)) => json_response(Status::BAD_REQUEST, json!({"error": err}), None),
            Err(_) => unavailable(),
        };
    }
    if method == Method::POST && path == "/api/dashboard/marketplace/uninstall" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        let Some(id) = body["id"].as_str().map(str::to_owned) else {
            return bad();
        };
        let config = admin.config.clone();
        return match tokio::task::spawn_blocking(move || {
            crate::upstream::installer::uninstall(&config, &id)
        })
        .await
        {
            Ok(Ok(val)) => ok(val),
            Ok(Err(err)) => json_response(Status::BAD_REQUEST, json!({"error": err}), None),
            Err(_) => unavailable(),
        };
    }
    if method == Method::POST && path == "/api/dashboard/marketplace/cancel" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        let Some(op_id) = body["op_id"].as_str() else {
            return bad();
        };
        return match admin.installer.cancel(op_id) {
            Ok(cancelled) => ok(json!({"cancelled": cancelled, "op_id": op_id})),
            Err(err) => json_response(Status::BAD_REQUEST, json!({"error": err}), None),
        };
    }
    if method == Method::POST && path == "/api/dashboard/marketplace/recover" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        let installer = Arc::clone(&admin.installer);
        let config = admin.config.clone();
        return match tokio::task::spawn_blocking(move || installer.recover(&config)).await {
            Ok(Ok(val)) => ok(val),
            Ok(Err(err)) => json_response(Status::BAD_REQUEST, json!({"error": err}), None),
            Err(_) => unavailable(),
        };
    }
    if method == Method::POST && path == "/api/dashboard/clients/mode" {
        if remote
            || mcp_gateway::http_common::one(request.headers(), "origin")
                != Some(format!("http://{local}").as_str())
        {
            return forbidden();
        }
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        let config = admin.config.clone();
        let snapshot = state.clone();
        return match tokio::task::spawn_blocking(move || {
            use crate::http::operator::Mode;
            use crate::mode_cli::transition::{
                remove_disabled_static_client, revoke_static_client, set_static_mode,
            };

            let mode = |value: &Value| match value.as_str() {
                Some("standard") => Ok(Mode::Standard),
                Some("yolo") => Ok(Mode::NativeYolo),
                _ => Err("Invalid permission mode"),
            };
            match body["action"].as_str() {
                Some("default") => {
                    let target = mode(&body["mode"])?;
                    let precondition = body["expected_policy_sha256"].as_str().map(|sha| {
                        let generation =
                            body["expected_generation"].as_str().map(ToOwned::to_owned);
                        (generation, sha.to_owned())
                    });
                    snapshot.apply_global_mode(target, precondition).map(|_| ())
                }
                Some("mode") => set_static_mode(
                    &config,
                    body["client"].as_str().ok_or("Missing client")?,
                    mode(&body["mode"])?,
                ),
                Some("revoke") => {
                    revoke_static_client(&config, body["client"].as_str().ok_or("Missing client")?)
                }
                Some("remove") => remove_disabled_static_client(
                    &config,
                    body["client"].as_str().ok_or("Missing client")?,
                ),
                _ => Err("Invalid client action".into()),
            }
        })
        .await
        {
            Ok(Ok(())) => ok(json!({"updated":true})),
            Ok(Err(error)) => json_response(Status::BAD_REQUEST, json!({"error":error}), None),
            Err(_) => unavailable(),
        };
    }
    if method == Method::POST && path == "/api/dashboard/clients/grants" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true || (remote && body.get("timeshift_retention_count").is_some()) {
            return forbidden();
        }
        let config = admin.config.clone();
        return match tokio::task::spawn_blocking(move || {
            crate::upstream::installer::update_client_grants(&config, &body)
        })
        .await
        {
            Ok(Ok(val)) => ok(val),
            Ok(Err(err)) => json_response(Status::BAD_REQUEST, json!({"error": err}), None),
            Err(_) => unavailable(),
        };
    }
    if method == Method::GET && path == "/api/dashboard/requests" {
        return match crate::tools::extensions::list_requests(&admin.config) {
            Ok(list) => ok(json!({"requests": list, "count": list.len()})),
            Err(_) => unavailable(),
        };
    }
    if method == Method::POST && path == "/api/dashboard/requests" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true || body["action"].as_str() != Some("dismiss") {
            return forbidden();
        }
        let Some(id) = body["id"].as_str() else {
            return bad();
        };
        return match crate::tools::extensions::dismiss_request(&admin.config, id) {
            Ok(removed) => ok(json!({"dismissed": removed, "id": id})),
            Err(_) => bad(),
        };
    }
    if method == Method::GET && path == "/api/dashboard/diagnostics" {
        if remote || !csrf_matches {
            return forbidden();
        }
        let Some(section) = parameter(&query, "section").map(str::to_owned) else {
            return bad();
        };
        return match tokio::task::spawn_blocking(move || {
            crate::inspection::local_diagnostics(&section)
        })
        .await
        {
            Ok(Ok(value)) => ok(value),
            Ok(Err(_)) => bad(),
            Err(_) => unavailable(),
        };
    }
    if path == "/api/dashboard/extensions" {
        // New lifecycle routes never admit a remote dashboard or a request
        // without exact session proof. No generic shell or arbitrary CLI route.
        if remote || !csrf_matches || request.uri().query().is_some()
            || request.headers().get_all(header::COOKIE).iter().count() != 1
            || ["forwarded", "x-forwarded-host", "x-forwarded-proto", "x-forwarded-for"]
                .iter().any(|h| request.headers().contains_key(*h))
        {
            return forbidden();
        }
        if method == Method::GET {
            return manage(admin, vec!["list".into()], crate::extensions::operator::manage).await;
        }
        if method != Method::POST {
            return bad();
        }
        if mcp_gateway::http_common::one(request.headers(), "origin")
            != Some(format!("http://{local}").as_str())
            || mcp_gateway::http_common::one(request.headers(), "content-type") != Some("application/json")
        {
            return forbidden();
        }
        let Ok(bytes) = super::bounded_body(request.into_body(), 8192).await else {
            return bad();
        };
        let Ok(body) = crate::http::operator::parse_unique_json(&bytes) else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        if !body.as_object().is_some_and(|o| o.len() == 2 && o.contains_key("args")) {
            return bad();
        }
        let Some(args) = body["args"].as_array().filter(|a| (2..=18).contains(&a.len())) else {
            return bad();
        };
        let Some(args) = args.iter().map(|v| v.as_str().filter(|s| !s.is_empty()
            && s.len() <= 4096 && !s.contains('\0')).map(str::to_owned)).collect::<Option<Vec<_>>>() else {
            return bad();
        };
        return manage(admin, args, crate::extensions::operator::manage).await;
    }
    if method == Method::POST && path == "/api/dashboard/servers" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        if body["confirm"] != true {
            return forbidden();
        }
        let action = body["action"].as_str().unwrap_or_default();
        if remote && matches!(action, "workspace" | "workspace-folder" | "unworkspace") {
            return forbidden();
        }
        let fields = match action {
            "workspace" | "workspace-folder" => &["client", "id", "root"][..],
            "unworkspace" => &["client", "id"][..],
            "probe" | "enable" | "disable" | "remove" => &["id"][..],
            "add-http" => &["id", "url"],
            "add-stdio" | "add-bundle" => &["id", "command"],
            "grant" | "revoke" => &["client", "id", "tool"],
            _ => return bad(),
        };
        let Some(values) = fields
            .iter()
            .map(|key| body[*key].as_str())
            .collect::<Option<Vec<_>>>()
        else {
            return bad();
        };
        let mut args: Vec<_> = std::iter::once(action)
            .chain(values)
            .map(str::to_owned)
            .collect();
        if matches!(action, "add-stdio" | "add-bundle") {
            let Some(argv) = body["arguments"].as_array() else {
                return bad();
            };
            for arg in argv {
                let Some(arg) = arg.as_str() else {
                    return bad();
                };
                args.push(arg.to_owned());
            }
        }
        if action == "add-http"
            && let Some(address) = body["connect_ip"]
                .as_str()
                .filter(|value| !value.is_empty())
        {
            args.push(address.to_owned());
        }
        return manage(admin, args, crate::upstream::admin::manage).await;
    }
    if method == Method::GET && path == "/api/dashboard/skills" {
        return manage(admin, vec!["list".into()], crate::skills_cli::manage).await;
    }
    if method == Method::GET && path == "/api/dashboard/skills/read" {
        let Some(name) = parameter(&query, "name") else {
            return bad();
        };
        return manage(
            admin,
            vec!["read".into(), name.into()],
            crate::skills_cli::manage,
        )
        .await;
    }
    if method == Method::POST && path == "/api/dashboard/skills" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        let action = body["action"].as_str().unwrap_or_default();
        if body["confirm"] != true {
            return forbidden();
        }
        let fields = match action {
            "import" => &["source"][..],
            "enable" | "disable" => &["name"],
            "grant" | "revoke" => &["client", "name"],
            _ => return bad(),
        };
        let Some(values) = fields
            .iter()
            .map(|key| body[*key].as_str())
            .collect::<Option<Vec<_>>>()
        else {
            return bad();
        };
        let params = std::iter::once(action)
            .chain(values)
            .map(str::to_owned)
            .collect();
        return manage(admin, params, crate::skills_cli::manage).await;
    }
    if method == Method::GET && path == "/api/dashboard/activity" {
        let include_funnel = parameter(&query, "funnel") == Some("1");
        return admin
            .activity
            .view(include_funnel)
            .map_or_else(unavailable, ok);
    }
    if method == Method::GET && path == "/api/dashboard/audit" {
        let result = with_policy(admin, |settings| {
            let path = settings.audit_log.as_deref().ok_or(Status::NOT_FOUND)?;
            AuditSink::recent(path)
                .map(|events| json!({"events": events}))
                .map_err(|_| Status::SERVICE_UNAVAILABLE)
        })
        .await;
        return result;
    }
    if path == "/api/dashboard/goal-worker" {
        if remote { return forbidden(); }
        let value = if method == Method::GET {
            let Some(id) = parameter(&query, "goal_id") else { return bad(); };
            json!({"action":"status","goal_id":id})
        } else if method == Method::POST
            && mcp_gateway::http_common::one(request.headers(), "origin")
                == Some(format!("http://{local}").as_str())
        {
            let Ok(value) = body(request).await else { return bad(); };
            value
        } else { return forbidden(); };
        let config = state.policy.path().to_owned();
        return match tokio::task::spawn_blocking(move || crate::goals::workers::dashboard(&config, value)).await {
            Ok(Ok(value)) => ok(value),
            Ok(Err(error)) => json_response(Status::CONFLICT, json!({"error":error}), None),
            Err(_) => unavailable(),
        };
    }
    if path == "/api/dashboard/ssh-projects" {
        if remote || method != Method::GET {
            return forbidden();
        }
        let state = state.clone();
        return match tokio::task::spawn_blocking(move || {
            let (_policy, settings) = state.policy.read().map_err(|_| "Policy unavailable")?;
            Ok::<_, String>(settings.ssh_projects.dashboard())
        }).await {
            Ok(Ok(value)) => ok(value),
            _ => unavailable(),
        };
    }
    if path == "/api/dashboard/goal-schedule" {
        if remote {
            return forbidden();
        }
        let value = if method == Method::GET {
            let Some(id) = parameter(&query, "goal_id") else { return bad(); };
            json!({"action":"inspect","goal_id":id})
        } else if method == Method::POST
            && mcp_gateway::http_common::one(request.headers(), "origin")
                == Some(format!("http://{local}").as_str())
        {
            let Ok(value) = body(request).await else { return bad(); };
            value
        } else {
            return forbidden();
        };
        let config = state.policy.path().to_owned();
        return match tokio::task::spawn_blocking(move || crate::goals::schedule_dashboard(&config, value)).await {
            Ok(Ok(value)) => ok(value),
            Ok(Err(error)) => json_response(Status::CONFLICT, json!({"error":error}), None),
            Err(_) => unavailable(),
        };
    }
    if matches!(path.as_str(), "/api/dashboard/goal-session/events" | "/api/dashboard/goal-session/events/stream") {
        let headers = request.headers();
        let origin = mcp_gateway::http_common::one(headers, "origin");
        if remote || !csrf_matches || headers.get_all(header::COOKIE).iter().count() != 1
            || (headers.contains_key(header::ORIGIN) && origin != Some(format!("http://{local}").as_str()))
            || headers.keys().any(|h| h.as_str().starts_with("x-forwarded-")
                || matches!(h.as_str(), "forwarded" | "cf-connecting-ip" | "x-real-ip"))
        {
            return forbidden();
        }
        let Some(key) = key else { return forbidden(); };
        let Some(query) = crate::goals::chronological::Query::parse(&query, None) else { return bad(); };
        return event_stream::chronology(state, &request, query,
            event_stream::Scope::Local(key.to_owned()), path.ends_with("/stream")).await;
    }
    if path == "/api/dashboard/goal-session/transcript" {
        if remote || request.headers().get_all(header::COOKIE).iter().count() != 1
            || ["forwarded", "x-forwarded-host", "x-forwarded-proto", "x-forwarded-for"]
                .iter().any(|name| request.headers().contains_key(*name))
        {
            return forbidden();
        }
        let Some(id) = query.strip_prefix("goal_id=").filter(|id| id.len() == 32
            && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))) else {
            return bad();
        };
        let clear = if method == Method::GET {
            None
        } else if method == Method::POST
            && mcp_gateway::http_common::one(request.headers(), "origin")
                == Some(format!("http://{local}").as_str())
        {
            let Ok(value) = body(request).await else { return bad(); };
            let Ok(clear) = serde_json::from_value(value) else { return bad(); };
            Some(clear)
        } else {
            return forbidden();
        };
        let config = state.policy.path().to_owned();
        let id = id.to_owned();
        return match tokio::task::spawn_blocking(move ||
            crate::goals::browser::transcript::dashboard(&config, &id, clear)
        ).await {
            Ok(Ok(value)) => ok(value),
            Ok(Err(error)) => json_response(Status::CONFLICT, json!({"error":error}), None),
            Err(_) => unavailable(),
        };
    }
    if matches!(path.as_str(), "/api/dashboard/goal-session" | "/api/dashboard/goal-session/timeline") {
        if remote || method != Method::GET
            || request.headers().get_all(header::COOKIE).iter().count()!=1
            || ["forwarded","x-forwarded-host","x-forwarded-proto","x-forwarded-for"]
                .iter().any(|h|request.headers().contains_key(*h)) {
            return forbidden();
        }
        let Some(id)=query.strip_prefix("goal_id=").filter(|id|id.len()==32
            && id.bytes().all(|b|matches!(b,b'0'..=b'9'|b'a'..=b'f'))) else {return bad();};
        let id=id.to_owned();
        let config=state.policy.path().to_owned();
        let read = if path.ends_with("/timeline") {
            crate::goals::sessions::timeline
        } else {
            crate::goals::sessions::inspect
        };
        return match tokio::task::spawn_blocking(move || read(&config,&id)).await {
            Ok(Ok(value))=>ok(value),
            Ok(Err(error))=>json_response(Status::CONFLICT,json!({"error":error}),None),
            Err(_)=>unavailable(),
        };
    }
    if path == "/api/dashboard/goal-browser/events/stream" {
        if remote || method != Method::GET
            || request.headers().get_all(header::COOKIE).iter().count() != 1
            || ["forwarded","x-forwarded-host","x-forwarded-proto","x-forwarded-for"]
                .iter().any(|h|request.headers().contains_key(*h)) {
            return forbidden();
        }
        let Some(key)=key else {return forbidden();};
        let Some(mut value)=event_page_query(&format!("view=events&{query}")) else {return bad();};
        if request.headers().get_all("last-event-id").iter().count()>1 {return bad();}
        if let Some(last)=request.headers().get("last-event-id") {
            let Ok(last)=last.to_str() else {return bad();};
            if last.is_empty() || last.len()>20 || !last.bytes().all(|b|b.is_ascii_digit())
                || (last.len()>1 && last.starts_with('0')) {return bad();}
            value["after"]=json!(last);
        }
        return event_stream::prepare(state,key,value).await;
    }
    if path == "/api/dashboard/goal-browser" {
        if remote { return forbidden(); }
        let value = if method == Method::GET {
            if parameter(&query,"view")==Some("events") {
                let Some(value)=event_page_query(&query) else {return bad();};
                value
            } else if let Some(id)=parameter(&query,"goal_id"){json!({"action":"status","goal_id":id})}
            else if parameter(&query,"view")==Some("organization"){json!({"action":"organization_overview"})}
            else if let Some(scope)=parameter(&query,"related_folders"){json!({"action":"related_folders","project_scope":scope})}
            else{json!({"action":"capacity"})}
        } else if method == Method::POST
            && mcp_gateway::http_common::one(request.headers(), "origin")
                == Some(format!("http://{local}").as_str())
        {
            let Ok(value) = body(request).await else { return bad(); };
            value
        } else { return forbidden(); };
        let config = state.policy.path().to_owned();
        return match tokio::task::spawn_blocking(move || crate::goals::browser::dashboard(&config, value)).await {
            Ok(Ok(value)) => ok(value),
            Ok(Err(error)) => json_response(Status::CONFLICT, json!({"error":error}), None),
            Err(_) => unavailable(),
        };
    }
    if path == "/api/dashboard/goal-autonomy" {
        if remote {
            return forbidden();
        }
        let value = if method == Method::GET {
            json!({"operation":"status"})
        } else if method == Method::POST
            && mcp_gateway::http_common::one(request.headers(), "origin")
                == Some(format!("http://{local}").as_str())
        {
            let Ok(value) = body(request).await else { return bad() };
            value
        } else {
            return forbidden();
        };
        return match state.autonomy.request(state.policy.path().to_owned(), value).await {
            Ok(value) => ok(value),
            Err(error) => json_response(Status::CONFLICT, json!({"error":error}), None),
        };
    }
    if path == "/api/dashboard/goals" {
        if remote {
            return forbidden();
        }
        let (tool, args) = if method == Method::GET {
            if let Some(id) = parameter(&query, "goal_id") {
                (Tool::GoalGet, json!({"goal_id":id}))
            } else {
                (
                    Tool::GoalList,
                    json!({"cursor":parameter(&query, "cursor")}),
                )
            }
        } else if method == Method::POST
            && mcp_gateway::http_common::one(request.headers(), "origin")
                == Some(format!("http://{local}").as_str())
        {
            let Ok(body) = body(request).await else {
                return bad();
            };
            let tool = match body["action"].as_str() {
                Some("pause") => Tool::GoalPause,
                Some("resume") => Tool::GoalResume,
                Some("cancel") if body["confirm"] == true => Tool::GoalCancel,
                _ => return bad(),
            };
            (
                tool,
                json!({"goal_id":body["goal_id"],"revision":body["revision"]}),
            )
        } else {
            return forbidden();
        };
        let job_id = parameter(&query, "job_id").map(str::to_owned);
        if job_id.is_some() && tool != Tool::GoalGet {
            return bad();
        }
        let state = state.clone();
        return match tokio::task::spawn_blocking(move || {
            let (_policy, settings) = state.policy.read().map_err(|_| "Policy unavailable")?;
            let goal =
                crate::goals::operator_call(state.policy.path(), &settings, None, tool, args)?;
            if let Some(jobs) = state.jobs.as_ref() {
                crate::goals::stop_active_runner(jobs, tool, &goal)?;
            }
            if let Some(job_id) = job_id {
                if !goal["jobs"]
                    .as_array()
                    .is_some_and(|jobs| jobs.iter().any(|job| job == &job_id))
                {
                    return Err(String::from("Job is unavailable for this goal"));
                }
                let jobs = state.jobs.as_ref().ok_or("Jobs unavailable")?;
                let owner = goal["owner"].as_str().ok_or("Goal owner unavailable")?;
                jobs.owned_tool(Tool::JobLogs, &job_id, owner, &serde_json::Map::new())
                    .map_err(|_| "Job logs unavailable".into())
            } else {
                Ok(goal)
            }
        })
        .await
        {
            Ok(Ok(value)) => ok(value),
            Ok(Err(error)) => json_response(Status::BAD_REQUEST, json!({"error":error}), None),
            Err(_) => unavailable(),
        };
    }
    if method == Method::GET && path == "/api/dashboard/jobs" {
        let Some(client) = parameter(&query, "client") else {
            return bad();
        };
        let cursor = parameter(&query, "cursor").unwrap_or_default().to_owned();
        return job_request(state, client, None, move |jobs, client, _, oauth| {
            if oauth {
                jobs.list_admin_oauth(&cursor)
            } else {
                jobs.list_admin(client, &cursor)
            }
        })
        .await;
    }
    if method == Method::GET
        && let Some(id) = path
            .strip_prefix("/api/dashboard/jobs/")
            .and_then(|path| path.strip_suffix("/logs"))
    {
        let Some(client) = parameter(&query, "client") else {
            return missing();
        };
        return job_request(state, client, Some(id), |jobs, client, id, _| {
            let empty = serde_json::Map::new();
            jobs.owned_tool(Tool::JobLogs, id, client, &empty)
        })
        .await;
    }
    if method == Method::POST && path == "/api/dashboard/jobs/cancel" {
        let Ok(body) = body(request).await else {
            return bad();
        };
        let (Some(client), Some(id), Some(true)) = (
            body["client"].as_str(),
            body["job_id"].as_str(),
            body["confirm"].as_bool(),
        ) else {
            return bad();
        };
        return job_request(state, client, Some(id), |jobs, client, id, _| {
            let empty = serde_json::Map::new();
            jobs.owned_tool(Tool::CancelJob, id, client, &empty)
        })
        .await;
    }
    missing()
}

async fn pair(admin: &Admin, token: &str, navigate: bool, remote: bool) -> Reply {
    if !secret_format(token) {
        return simple(Status::UNAUTHORIZED, "Invalid or expired pairing code");
    }
    let (Ok(session), Ok(csrf)) = (random_id::<24>(), random_id::<24>()) else {
        return unavailable();
    };
    let config = admin.config.clone();
    let token = token.to_owned();
    pair_with_ids(admin, navigate, remote, session, csrf, move || {
        redeem(&config, &token)
    })
    .await
}

async fn pair_with_ids(
    admin: &Admin,
    navigate: bool,
    remote: bool,
    session: String,
    csrf: String,
    redeem_pair: impl FnOnce() -> Result<bool, String> + Send + 'static,
) -> Reply {
    let mut sessions = admin.sessions.lock().await;
    sessions.retain(|_, session| session.created.elapsed() < SESSION_TTL);
    if sessions.len() >= 16 || sessions.contains_key(&session) {
        return unavailable();
    }
    match tokio::task::spawn_blocking(redeem_pair).await {
        Ok(Ok(true)) => {}
        Ok(Ok(false)) => return simple(Status::UNAUTHORIZED, "Invalid or expired pairing code"),
        _ => return unavailable(),
    }
    sessions.insert(
        session.clone(),
        AdminSession {
            created: Instant::now(),
            csrf: csrf.clone(),
            remote,
        },
    );
    let reply = if navigate {
        redirect("/dashboard")
    } else {
        ok(json!({"csrf": csrf}))
    };
    cookie(reply, &session, SESSION_TTL.as_secs())
}

async fn status(state: &Arc<State>, admin: &Admin, csrf: String, remote: bool) -> Reply {
    let mut counts = HashMap::new();
    let mut oauth_counts = HashMap::new();
    let mut connected = 0;
    {
        let sessions = state.sessions.lock().await;
        for session in sessions.values().filter(|s| s.is_live()) {
            connected += 1;
            if let Some((_, registration)) = &session.scope().1 {
                if !remote {
                    *oauth_counts.entry(registration.clone()).or_insert(0) += 1;
                }
            } else {
                *counts.entry(session.owner().clone()).or_insert(0) += 1;
            }
        }
    }
    let cpu = std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|stat| {
            let (_, fields) = stat.rsplit_once(')')?;
            let mut fields = fields.split_ascii_whitespace();
            let user = fields.nth(11)?.parse::<u64>().ok()?;
            let system = fields.next()?.parse::<u64>().ok()?;
            user.checked_add(system)
        });
    let cpu_percent = {
        let mut last = admin.cpu_sample.lock().await;
        cpu.and_then(|ticks| {
            let now = Instant::now();
            last.replace((now, ticks)).and_then(|(then, before)| {
                let samples = now.duration_since(then).as_secs_f64()
                    * rustix::param::clock_ticks_per_second() as f64;
                (samples > 0.0).then(|| 100.0 * ticks.saturating_sub(before) as f64 / samples)
            })
        })
    };
    let rss_kib = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|line| line.strip_prefix("VmRSS:"))?
                .split_ascii_whitespace()
                .next()?
                .parse::<u64>()
                .ok()
        });
    let jobs_configured = state.jobs.is_some();
    let oauth_preview = state.oauth.is_some();
    let listener = state.addr;
    let active_tcp = super::MAX_CONNECTIONS - state.mcp_connections.available_permits();
    let (active_calls, active_tools) = match admin.activity.active_summary() {
        Some((count, tools)) => (Some(count), tools),
        None => (None, Vec::new()),
    };
    let state = state.clone();
    tokio::task::spawn_blocking(move || {
        let (_policy, settings) = state.policy.read().map_err(|_| Status::SERVICE_UNAVAILABLE)?;
        let clients: Vec<_> = settings.clients.iter().map(|client| json!({
            "id": client.id,
            "disabled": client.is_disabled(),
            "mode": client.mode.public_label(),
            "native_tool_preset": client.native_tool_preset,
            "timeshift_retention_count": client.timeshift_retention_count,
            "grants": Tool::ALL.into_iter().filter(|tool| client.tools.contains(tool)).map(Tool::name).collect::<Vec<_>>(),
            "connections": counts.get(&client.id).copied().unwrap_or_default(),
            "skills": client.skills,
            "upstreams": client.upstreams.servers,
            "upstream_tools": client.upstreams.tools,
            "upstream_workspaces": client.upstreams.workspace_metadata(),
            "expired": client.expires_at <= unix_seconds()
        })).collect();
        // Polling checks the live ledger binding. Full verification remains an
        // explicit audit operation, outside the status refresh path.
        let audit = settings.audit_log.as_ref().map(|_| {
            if state.mutations.available() { "available" } else { "unavailable" }
        });
        let native_yolo = settings.clients.iter().any(|client| client.mode == ExecutionMode::Yolo);
        let host_approval = crate::jobs::host::helper_status();
        use crate::protected_paths::{Kind, OPTIONAL_DEFAULTS, READONLY_DEFAULTS};
        let protected = |kind| settings.protected_paths.selected(kind).iter()
            .map(|rule| &rule.path).collect::<Vec<_>>();
        let all_tools: Vec<_> = Tool::ALL
            .into_iter()
            .map(|t| {
                json!({
                    "name": t.name(),
                    "yolo_preset": t.in_yolo_preset(settings.jobs.is_some(), settings.skills.is_some()),
                    "git": t.is_git(),
                    "extension": t.is_extension(),
                    "process": t.process_control(),
                })
            })
            .collect();
        Ok(json!({
            "clients": clients, "all_tools": all_tools, "sessions": connected, "connections": active_tcp, "active_calls": active_calls, "active_tools": active_tools, "cpu_percent": cpu_percent, "rss_kib": rss_kib,
            "csrf": csrf, "listener": listener.to_string(), "audit": audit,
            "jobs_configured": jobs_configured, "job_state_dir": settings.job_state_path(), "audit_log": settings.audit_log,
            "version": env!("CARGO_PKG_VERSION"), "skills_configured": settings.skills.is_some(),
            "oauth_preview": oauth_preview,
            "oauth_diagnostic_drops": (!remote).then(mcp_gateway::http_common::oauth_http::dropped_diagnostic_output).flatten(),
            "default_mode": settings.default_mode.as_str(),
            "oauth_sessions": oauth_counts,
            "workspace": settings.workspace,
            "unified": settings.oauth.is_some() || settings.default_mode_configured,
            "cloudflare": settings.cloudflare.as_ref().map(|c| c.origin()),
            "tailscale": settings.tailnet.as_ref().map(|t| t.authority(false)),
            "configuration": {
                "authorization": if settings.managed { "Managed" } else { "Legacy" },
                "default_mode": settings.default_mode.as_str(),
                "native_yolo": native_yolo,
                "host_approval_helper": host_approval.label(),
                "configured_job_profiles": settings.jobs.is_some(),
                "configured_skills_store": settings.skills.is_some(),
            },
            "protected_paths": {
                "state_directory": null,
                "default_masked": OPTIONAL_DEFAULTS,
                "default_readonly": READONLY_DEFAULTS,
                "extra_masked": protected(Kind::Optional),
                "extra_readonly": protected(Kind::ReadOnly),
                "skills_directory": settings.skills.as_ref().map(|skills| skills.path()),
            },
        }))
    }).await.unwrap_or(Err(Status::SERVICE_UNAVAILABLE))
        .map_or_else(|_| unavailable(), ok)
}

async fn with_policy(
    admin: &Admin,
    f: impl FnOnce(super::Configuration) -> Result<Value, Status> + Send + 'static,
) -> Reply {
    let config = admin.config.clone();
    tokio::task::spawn_blocking(move || {
        let result = {
            let policy =
                PolicyFile::lock(&config, false).map_err(|_| Status::SERVICE_UNAVAILABLE)?;
            let settings = policy.snapshot().map_err(|_| Status::SERVICE_UNAVAILABLE)?;
            verify_approvals(&settings).map_err(|_| Status::SERVICE_UNAVAILABLE)?;
            settings
        };
        f(result)
    })
    .await
    .unwrap_or(Err(Status::SERVICE_UNAVAILABLE))
    .map_or_else(
        |code| simple(code, code.canonical_reason().unwrap_or("Gateway error")),
        ok,
    )
}

async fn manage(
    admin: &Admin,
    args: Vec<String>,
    action: fn(&Path, &[&str]) -> Result<Value, String>,
) -> Reply {
    let config = admin.config.clone();
    match tokio::task::spawn_blocking(move || {
        action(
            &config,
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
        )
    })
    .await
    {
        Ok(Ok(value)) => ok(value),
        Ok(Err(error)) => json_response(Status::BAD_REQUEST, json!({"error":error}), None),
        Err(_) => unavailable(),
    }
}

async fn job_request(
    state: &Arc<State>,
    client: &str,
    job_id: Option<&str>,
    perform: impl FnOnce(&crate::jobs::Jobs, &str, &str, bool) -> std::io::Result<Value>
    + Send
    + 'static,
) -> Reply {
    let snapshot = Arc::clone(state);
    let Some(admin) = &state.admin else {
        return missing();
    };
    let client = client.to_owned();
    let id = job_id.unwrap_or_default().to_owned();
    with_policy(admin, move |settings| {
        let is_oauth = snapshot.oauth.as_ref().is_some_and(|o| {
            (client == "oauth-preview" && o.workspace_jobs)
                || (client == "oauth"
                    && (o.unified || o.workspace_jobs)
                    && !settings.clients.iter().any(|entry| entry.id == "oauth"))
        });
        if !is_oauth && !settings.clients.iter().any(|entry| entry.id == client) {
            return Err(Status::NOT_FOUND);
        }
        let jobs = snapshot.jobs.as_ref().ok_or(Status::NOT_FOUND)?;
        let owner = if is_oauth && !id.is_empty() {
            jobs.oauth_admin_owner(&id).map_err(|_| Status::NOT_FOUND)?
        } else {
            client
        };
        let value = perform(jobs, &owner, &id, is_oauth).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound
            | std::io::ErrorKind::InvalidInput
            | std::io::ErrorKind::PermissionDenied => Status::NOT_FOUND,
            _ => Status::SERVICE_UNAVAILABLE,
        })?;
        if value.to_string().len() > 65_536 {
            return Err(Status::PAYLOAD_TOO_LARGE);
        }
        Ok(value)
    })
    .await
}

async fn body(request: Request<Incoming>) -> Result<Value, ()> {
    if request
        .headers()
        .get(header::CONTENT_TYPE)
        .is_none_or(|value| value != "application/json")
    {
        return Err(());
    }
    let bytes = super::bounded_body(request.into_body(), 8192)
        .await
        .map_err(|_| ())?;
    crate::http::operator::parse_unique_json(&bytes).map_err(|_| ())
}

// Replay queries are strict: malformed/duplicate cursors must never
// silently turn into a replay from zero.
fn event_page_query(query: &str) -> Option<Value> {
    let (mut goal, mut after, mut limit, mut view) = (None, None, None, false);
    for part in query.split('&') {
        let (key, value) = part.split_once('=')?;
        match key {
            "view" if value == "events" && !view => view = true,
            "goal_id" if goal.is_none() && value.len() == 32
                && value.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')) => goal = Some(value),
            "after" if after.is_none() && !value.is_empty() && value.len() <= 20
                && value.bytes().all(|b| b.is_ascii_digit())
                && (value.len()==1 || !value.starts_with('0'))
                && value.parse::<u64>().is_ok() => after = Some(value),
            "limit" if limit.is_none() && !value.is_empty() && value.len() <= 2
                && value.bytes().all(|b| b.is_ascii_digit()) => limit = Some(value.parse::<usize>().ok()?),
            _ => return None,
        }
    }
    if !view {return None;}
    Some(json!({"action":"events","goal_id":goal?,"after":after.unwrap_or("0"),"limit":limit.unwrap_or(32)}))
}

fn parameter<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|item| {
        let (name, value) = item.split_once('=')?;
        (name == key
            && value.len() <= 128
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')))
        .then_some(value)
    })
}

fn secret_format(value: &str) -> bool {
    value.len() == 48 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn redirect(location: &'static str) -> Reply {
    let mut reply = simple(Status::SEE_OTHER, "See other");
    reply
        .headers_mut()
        .insert(header::LOCATION, header::HeaderValue::from_static(location));
    reply
}

fn asset(content: &'static str, content_type: &'static str) -> Reply {
    let mut reply = simple(Status::OK, content);
    reply.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static(content_type),
    );
    reply
}

fn cookie(mut reply: Reply, id: &str, age: u64) -> Reply {
    if let Ok(value) = header::HeaderValue::from_str(&format!(
        "{COOKIE}={id}; Max-Age={age}; Path=/dashboard; HttpOnly; Secure; SameSite=Strict"
    )) {
        reply.headers_mut().insert(header::SET_COOKIE, value);
    }
    reply
}

fn ok(value: Value) -> Reply {
    json_response(Status::OK, value, None)
}
fn missing() -> Reply {
    simple(Status::NOT_FOUND, "Not found")
}
fn forbidden() -> Reply {
    simple(Status::FORBIDDEN, "Forbidden")
}
fn unavailable() -> Reply {
    simple(Status::SERVICE_UNAVAILABLE, "Gateway data unavailable")
}
fn bad() -> Reply {
    simple(Status::BAD_REQUEST, "Invalid request")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_pair_collision_preserves_existing_session() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let admin = Admin::new("127.0.0.1:0".parse().unwrap(), PathBuf::new());
            let id = "a".repeat(48);
            let created = Instant::now();
            admin.sessions.lock().await.insert(
                id.clone(),
                AdminSession {
                    created,
                    csrf: "original".into(),
                    remote: false,
                },
            );
            let redeemed = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let observed = redeemed.clone();
            let reply = pair_with_ids(
                &admin,
                false,
                true,
                id.clone(),
                "replacement".into(),
                move || {
                    observed.store(true, std::sync::atomic::Ordering::SeqCst);
                    Ok(true)
                },
            )
            .await;
            assert_eq!(reply.status(), Status::SERVICE_UNAVAILABLE);
            assert!(!reply.headers().contains_key(header::SET_COOKIE));
            assert!(!redeemed.load(std::sync::atomic::Ordering::SeqCst));
            let sessions = admin.sessions.lock().await;
            assert_eq!(sessions.len(), 1);
            let previous = &sessions[&id];
            assert_eq!(previous.created, created);
            assert_eq!(previous.csrf, "original");
            assert!(!previous.remote);
            drop(sessions);
            // Positive control: the same successful redemption creates a fresh session.
            let fresh = "b".repeat(48);
            let reply = pair_with_ids(&admin, false, true, fresh.clone(), "new".into(), || {
                Ok(true)
            })
            .await;
            assert_eq!(reply.status(), Status::OK);
            assert!(reply.headers().contains_key(header::SET_COOKIE));
            let sessions = admin.sessions.lock().await;
            assert_eq!(sessions.len(), 2);
            assert_eq!(sessions[&fresh].csrf, "new");
            assert!(sessions[&fresh].remote);
        });
    }

    #[test]
    fn dashboard_session_expires_at_its_ttl() {
        let created = Instant::now();
        let session = AdminSession {
            created,
            csrf: String::new(),
            remote: true,
        };
        assert!(session.active_at(created + SESSION_TTL - Duration::from_secs(1)));
        assert!(!session.active_at(created + SESSION_TTL));
    }
}
