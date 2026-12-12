//! Explicitly launched, loopback-only authenticated MCP-over-HTTP transport.
//! No persistent unit, public listener, or privileged operation is created.

#[cfg(target_os = "linux")]
mod activity;
pub(crate) mod admission;
#[cfg(target_os = "linux")]
mod batch;
#[cfg(target_os = "linux")]
pub(crate) mod code_mode;
#[cfg(target_os = "linux")]
pub(crate) mod dashboard;
#[cfg(target_os = "linux")]
pub(crate) mod funnel;
#[cfg(target_os = "linux")]
pub(crate) mod oauth;
#[cfg(target_os = "linux")]
pub(crate) mod operator;
#[cfg(target_os = "linux")]
mod provider_turn;
#[cfg(target_os = "linux")]
pub(crate) mod scope;
#[cfg(target_os = "linux")]
mod trace;
#[cfg(target_os = "linux")]
mod upstream_requests;

#[cfg(target_os = "linux")]
pub(crate) use oauth::compute_unified_binding;

use std::collections::HashMap;
use std::convert::Infallible;
use std::ffi::OsString;
use std::future::{Future, poll_fn};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
#[cfg(target_os = "linux")]
use hyper::body::Body as _;
use hyper::body::Incoming;
use hyper::header::{self, HeaderValue};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::{Mutex, Notify, Semaphore, watch};
use tokio::task::JoinSet;

use mcp_gateway::http_common::{event_log, one, one_value};
use mcp_gateway::security::policy::{self, Action, ExecutionMode, Grant, PolicyInput};

use crate::file_access::FileAccess;
#[cfg(target_os = "linux")]
use crate::jobs::{JobPolicy, Jobs, OAuthSessionAuthorization, SessionAuthorization};
use crate::protocol::Protocol;
use crate::tools::mutation::MutationAudit;
#[cfg(not(target_os = "linux"))]
use crate::tools::registry::read_file;
use crate::tools::registry::{Tool, tool_text};

#[cfg(not(target_os = "linux"))]
use admission::load_clients;
use admission::{Client, Configuration, authenticate};
#[cfg(target_os = "linux")]
use mcp_gateway::core::oauth::ConnectionMode;
#[cfg(target_os = "linux")]
use mcp_gateway::http_common::oauth_http::{TraceId, TracedBody, TransportDiagnostics};
#[cfg(target_os = "linux")]
use mcp_gateway::security::audit::AuditPhase;

#[cfg(target_os = "linux")]
enum ResolvedClient<'a> {
    Borrowed(&'a Client),
    Owned(Box<Client>),
}

#[cfg(target_os = "linux")]
impl std::ops::Deref for ResolvedClient<'_> {
    type Target = Client;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Borrowed(client) => client,
            Self::Owned(client) => client,
        }
    }
}

#[cfg(target_os = "linux")]
async fn handle_control_stream(
    stream: tokio::net::UnixStream,
    state: Arc<State>,
    shutdown: tokio::sync::mpsc::Sender<()>,
) {
    let mut input = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while let Ok(Ok(())) = tokio::time::timeout_at(deadline, stream.readable()).await {
        let mut buf = [0u8; 1024];
        match stream.try_read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                input.extend_from_slice(&buf[..n]);
                if input.len() > 8192 {
                    return;
                }
                if input.contains(&b'\n') {
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(_) => return,
        }
    }
    let line = String::from_utf8_lossy(&input);
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed == "{\"action\":\"shutdown\"}" {
        let _ = shutdown.try_send(());
        return;
    }
    let parsed: Value = serde_json::from_str(trimmed).unwrap_or(Value::Null);
    let response_line = if parsed["action"] == "goal_autonomy" {
        let result = if state.diagnostic_only
            || parsed["config"].as_str().map(std::path::Path::new) != Some(state.policy.path())
        {
            Err("Autonomy request does not match running policy".to_owned())
        } else {
            state.autonomy.request(state.policy.path().to_owned(), parsed.clone()).await
        };
        let (status, body) = match result {
            Ok(value) => (200, value),
            Err(error) => (409, serde_json::json!({"error":error})),
        };
        format!("{}\n", serde_json::json!({"status":status,"body":body}))
    } else if parsed["action"] == "global_mode" {
        let snapshot = state.clone();
        let result = tokio::task::spawn_blocking(move || {
            use operator::Mode;
            if parsed["confirm"] != true
                || parsed["config"].as_str().map(std::path::Path::new)
                    != Some(snapshot.policy.path())
            {
                return Err("Global decision does not match the running policy".to_owned());
            }
            let expected_generation = match &parsed["expected_generation"] {
                Value::Null => None,
                Value::String(value)
                    if value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
                {
                    Some(value.clone())
                }
                _ => return Err("Invalid global authorization generation precondition".to_owned()),
            };
            let expected_sha = parsed["expected_policy_sha256"]
                .as_str()
                .filter(|value| {
                    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
                .ok_or_else(|| "Missing or invalid global policy digest precondition".to_owned())?
                .to_owned();
            let mode = match parsed["mode"].as_str() {
                Some("standard") => Mode::Standard,
                Some("yolo") => Mode::NativeYolo,
                _ => return Err("Invalid global mode".to_owned()),
            };
            snapshot.apply_global_mode(mode, Some((expected_generation, expected_sha)))
        })
        .await;
        let (status, body) = match result {
            Ok(Ok(reauth)) => (200, serde_json::json!({"reauthorization_required": reauth})),
            Ok(Err(error)) => (409, serde_json::json!({"error": error})),
            Err(_) => (
                503,
                serde_json::json!({"error": "Global decision worker unavailable"}),
            ),
        };
        format!("{}\n", serde_json::json!({"status": status, "body": body}))
    } else if parsed["action"] == "oauth_scope_reauthorize" {
        let snapshot = state.clone();
        let result = tokio::task::spawn_blocking(move || {
            if parsed["confirm"] != true
                || parsed["config"].as_str().map(std::path::Path::new)
                    != Some(snapshot.policy.path())
            {
                return Err(
                    "OAuth scope reauthorization does not match the running policy".to_owned(),
                );
            }
            let expected_sha = parsed["expected_policy_sha256"]
                .as_str()
                .filter(|value| {
                    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
                .ok_or_else(|| "Missing or invalid policy digest precondition".to_owned())?
                .to_owned();
            let raw_params = parsed["params"]
                .as_array()
                .ok_or_else(|| "Invalid OAuth scope parameters".to_owned())?;
            let params: Vec<String> = raw_params
                .iter()
                .map(|value| value.as_str().map(ToOwned::to_owned))
                .collect::<Option<_>>()
                .ok_or_else(|| "Invalid OAuth scope parameters".to_owned())?;
            let param_refs: Vec<&str> = params.iter().map(String::as_str).collect();
            snapshot.reauthorize_oauth_scopes(&param_refs, &expected_sha)
        })
        .await;
        let (status, body) = match result {
            Ok(Ok(())) => (
                200,
                serde_json::json!({
                    "status": "reauthorized_requires_connect",
                    "reauthorization_required": true
                }),
            ),
            Ok(Err(error)) => (409, serde_json::json!({"error": error})),
            Err(_) => (
                503,
                serde_json::json!({"error": "OAuth scope worker unavailable"}),
            ),
        };
        format!("{}\n", serde_json::json!({"status": status, "body": body}))
    } else if let Some(oauth) = &state.oauth {
        let payload = trimmed.as_bytes().to_vec();
        let state_ref = state.clone();
        let oauth_server = oauth.server.clone();
        match oauth_server
            .admission_work(true, move || {
                state_ref
                    .oauth
                    .as_ref()
                    .map(|oauth| oauth.consent(&state_ref, &payload))
            })
            .await
        {
            Ok(Some(reply)) => {
                let status = reply.status().as_u16();
                let body = reply
                    .into_body()
                    .collect()
                    .await
                    .map(|collected| collected.to_bytes())
                    .unwrap_or_default();
                let parsed: Value = serde_json::from_slice(&body)
                    .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
                format!(
                    "{}\n",
                    serde_json::json!({"status": status, "body": parsed})
                )
            }
            _ => "{\"status\":503,\"body\":{\"error\":\"temporarily_unavailable\"}}\n".into(),
        }
    } else if parsed["action"] == "list" {
        let default_mode = state
            .policy
            .read()
            .ok()
            .map(|(_, s)| s.default_mode.as_str())
            .unwrap_or("standard");
        format!(
            "{}\n",
            serde_json::json!({
                "status": 200,
                "body": {
                    "local_client": "veyl-oauth",
                    "eligible": false,
                    "supports_yolo": false,
                    "default_mode": default_mode,
                    "registrations": []
                }
            })
        )
    } else {
        "{\"status\":503,\"body\":{\"error\":\"oauth_unavailable\"}}\n".into()
    };
    let bytes = response_line.as_bytes();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    let mut written = 0;
    while written < bytes.len() {
        match tokio::time::timeout_at(deadline, stream.writable()).await {
            Ok(Ok(())) => match stream.try_write(&bytes[written..]) {
                Ok(n) => written += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(_) => break,
            },
            _ => break,
        }
    }
}

const MAX_BODY: usize = 1_048_576;
const MAX_SESSIONS: usize = 4096;
#[cfg(target_os = "linux")]
const WORKER_QUEUE_TIMEOUT: Duration = Duration::from_secs(1);
const MAX_CONNECTIONS: usize = 64;
const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
use mcp_gateway::core::{
    protocol::MCP_VERSION,
    session::{OwnedSession, random_id},
};

type Reply = Response<Full<Bytes>>;

// Only admitted event streams use a channel body. Keep the existing
// traced Full body on normal MCP, OAuth and dashboard response paths.
#[cfg(target_os = "linux")]
enum WireBody {
    Full(TracedBody),
    Live(Box<dashboard::event_stream::LiveBody>),
}

#[cfg(target_os = "linux")]
impl hyper::body::Body for WireBody {
    type Data=Bytes;
    type Error=Infallible;
    fn poll_frame(mut self: std::pin::Pin<&mut Self>, cx:&mut std::task::Context<'_>)
        -> Poll<Option<Result<hyper::body::Frame<Bytes>,Infallible>>>
    {
        match &mut *self {
            Self::Full(body)=>std::pin::Pin::new(body).poll_frame(cx),
            Self::Live(body)=>std::pin::Pin::new(body.as_mut()).poll_frame(cx),
        }
    }
    fn is_end_stream(&self)->bool {
        match self {Self::Full(body)=>body.is_end_stream(),Self::Live(body)=>body.is_end_stream()}
    }
    fn size_hint(&self)->hyper::body::SizeHint {
        match self {Self::Full(body)=>body.size_hint(),Self::Live(body)=>body.size_hint()}
    }
}


type SessionScope = (bool, Option<([u8; 32], String)>);
type Session = OwnedSession<String, SessionScope, Protocol>;

struct Failure {
    count: u32,
    until: Instant,
}

struct State {
    addr: SocketAddr,
    #[cfg(target_os = "linux")]
    tailnet: Option<crate::tailnet::Settings>,
    #[cfg(not(target_os = "linux"))]
    clients: Vec<Client>,
    #[cfg(target_os = "linux")]
    policy: operator::PolicyCache,
    #[cfg(target_os = "linux")]
    oauth: Option<oauth::Native>,
    mutations: Arc<MutationAudit>,
    #[cfg(target_os = "linux")]
    cos_commands: crate::jobs::cos_exec::Sessions,
    #[cfg(target_os = "linux")]
    jobs: Option<Jobs>,
    sessions: Mutex<HashMap<String, Session>>,
    session_wake: Arc<Notify>,
    #[cfg(target_os = "linux")]
    activity: Arc<activity::Activity>,
    failures: Mutex<HashMap<IpAddr, Failure>>,
    #[cfg(target_os = "linux")]
    funnel_rate: Mutex<Failure>,
    #[cfg(target_os = "linux")]
    admin: Option<dashboard::Admin>,
    #[cfg(target_os = "linux")]
    diagnostic_only: bool,
    #[cfg(target_os = "linux")]
    mcp_connections: Arc<Semaphore>,
    #[cfg(target_os = "linux")]
    tool_workers: Arc<Semaphore>,
    #[cfg(target_os = "linux")]
    upstream_requests: upstream_requests::Requests,
    #[cfg(target_os = "linux")]
    autonomy: crate::goals::supervisor::Supervisor,
    #[cfg(target_os = "linux")]
    goal_event_slots: Arc<Semaphore>,
}

#[cfg(target_os = "linux")]
impl State {
    fn apply_global_mode(
        &self,
        mode: operator::Mode,
        precondition: Option<(Option<String>, String)>,
    ) -> Result<bool, String> {
        let precondition_ref = precondition
            .as_ref()
            .map(|(generation, digest)| (generation.as_deref(), digest.as_str()));
        crate::mode_cli::transition::apply_global(
            self.policy.path(),
            mode,
            false,
            precondition_ref,
            &|settings, mode, recovering| {
                use mcp_gateway::core::oauth::ConnectionMode;
                let Some(oauth) = self.oauth.as_ref().filter(|oauth| oauth.unified) else {
                    return crate::mode_cli::update_stopped_oauth(
                        self.policy.path(),
                        settings,
                        mode,
                        recovering,
                    );
                };
                if settings.oauth.as_ref().is_none_or(|configured| {
                    configured.state_dir.canonicalize().ok().as_ref()
                        != oauth.durable_state_dir.as_ref()
                        || oauth.server.local_client() != configured.local_client.as_str()
                }) {
                    return Err("Running OAuth state differs from policy; restart required".into());
                }
                let target = if mode == operator::Mode::NativeYolo {
                    if !oauth.unified_ready(settings)
                        || !self.mutations.available()
                        || !self.jobs.as_ref().is_some_and(crate::jobs::Jobs::available)
                    {
                        return Err("Native OAuth authorization unavailable".into());
                    }
                    ConnectionMode::Yolo
                } else {
                    ConnectionMode::Standard
                };
                oauth.server.apply_global_mode(target, recovering)
            },
        )
    }

    fn reauthorize_oauth_scopes(&self, params: &[&str], expected_sha: &str) -> Result<(), String> {
        let Some(oauth) = self.oauth.as_ref().filter(|oauth| oauth.unified) else {
            return Err("Unified OAuth runtime unavailable".into());
        };
        let policy = operator::PolicyFile::lock(self.policy.path(), true)?;
        if policy.pending_client()?.is_some() {
            return Err("Resolve the interrupted policy transaction first".into());
        }
        let bytes = policy.bytes()?;
        if operator::policy_sha256(&bytes) != expected_sha {
            return Err("Policy changed before reauthorization was applied; retry".into());
        }
        let settings = admission::parse_clients(self.policy.path(), &bytes)?;
        operator::verify_approvals(&settings)?;
        if !oauth.unified_ready(&settings) {
            return Err("Running OAuth state differs from policy; restart required".into());
        }
        let configured = settings
            .oauth
            .as_ref()
            .filter(|o| o.enabled)
            .ok_or("Configure unified OAuth first")?;
        if configured.state_dir.canonicalize().ok().as_ref() != oauth.durable_state_dir.as_ref()
            || oauth.server.local_client() != configured.local_client.as_str()
        {
            return Err("Running OAuth state differs from policy; restart required".into());
        }
        let crate::upstream::admin::PreparedOAuthScopeUpdate {
            candidate,
            next,
            max_timeshift,
            retained_roots,
        } = crate::upstream::admin::prepare_oauth_scope_update(
            self.policy.path(),
            &bytes,
            &settings,
            params,
        )?;
        let (new_binding, _) = oauth::unified_state_binding(&next, self.policy.path())?;
        let ledger = settings
            .audit_log
            .as_deref()
            .ok_or("OAuth scope edits require audit logging")?;
        let audit = mcp_gateway::security::audit::AuditSink::open_with_limits(
            ledger,
            settings.audit_limits,
        )
        .map_err(|_| "Audit unavailable")?;
        let now = unix_seconds();
        audit
            .record_runtime_mode(
                "local_operator",
                params[0],
                next.default_mode.as_str(),
                AuditPhase::Intent,
                now,
            )
            .map_err(|_| "Cannot persist OAuth scope intent")?;
        policy
            .begin(crate::upstream::admin::OAUTH_SCOPE_REBIND_MARKER)
            .map_err(|_| "Cannot persist OAuth scope marker")?;
        let publish_result = oauth.server.reauthorize_policy_scopes(
            &new_binding,
            max_timeshift,
            &retained_roots,
            || {
                policy
                    .replace(&candidate)
                    .map_err(|_| "Cannot publish OAuth scope policy".to_owned())
            },
        );
        if let Err(err) = publish_result {
            let _ = audit.record_runtime_mode(
                "local_operator",
                params[0],
                next.default_mode.as_str(),
                AuditPhase::Uncertain,
                now,
            );
            return Err(err);
        }
        audit
            .record_runtime_mode(
                "local_operator",
                params[0],
                next.default_mode.as_str(),
                AuditPhase::Success,
                now,
            )
            .map_err(|_| "Cannot record durable OAuth scope reauthorization")?;
        policy
            .finish()
            .map_err(|_| "Cannot confirm OAuth scope reauthorization")?;
        self.policy.accept_reauthorized_oauth_scopes(&policy)?;
        oauth.set_durable_policy(next.oauth_binding_digest);
        Ok(())
    }
}

#[cfg(target_os = "linux")]
#[derive(Clone, Debug)]
pub(crate) enum UnifiedTunnelLaunch {
    None,
    Tailscale {
        socket: Option<PathBuf>,
        port: Option<u16>,
    },
    Cloudflare,
}

#[cfg(target_os = "linux")]
pub(crate) struct UnifiedRuntimeOptions {
    pub listen: SocketAddr,
    pub path: PathBuf,
    pub initialize_oauth: bool,
    pub tunnel: UnifiedTunnelLaunch,
    pub open_ui: bool,
    pub control: std::os::unix::net::UnixListener,
    pub status_path: PathBuf,
    pub systemd_unit: bool,
}

#[cfg(target_os = "linux")]
fn is_oauth_or_tunnel_request(request: &Request<Incoming>, oauth: &oauth::Native) -> bool {
    let path = request.uri().path();
    if path.starts_with("/oauth/") || path.starts_with("/.well-known/")
        || path.starts_with("/api/oauth/goals/") {
        return true;
    }
    let headers = request.headers();
    if [
        "tailscale-funnel-request",
        "forwarded",
        "x-forwarded-host",
        "x-forwarded-proto",
        "x-forwarded-for",
        "cf-connecting-ip",
    ]
    .iter()
    .any(|h| headers.contains_key(*h))
    {
        return true;
    }
    let oauth_authority = oauth.server.authority();
    one(headers, "host") == Some(oauth_authority)
}

#[cfg(target_os = "linux")]
struct RuntimeStatusFile(PathBuf);
#[cfg(target_os = "linux")]
impl Drop for RuntimeStatusFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn run(args: Vec<OsString>) -> Result<(), String> {
    run_inner(args, None, false, None, None)
}

#[cfg(target_os = "linux")]
pub(crate) fn run_unified(options: UnifiedRuntimeOptions) -> Result<(), String> {
    run_inner_unified(options)
}

pub(crate) fn run_onboarded(
    path: PathBuf,
    config: Value,
    open_ui: bool,
    funnel: Option<crate::tailnet::oauth_provider::Plan>,
    control: Option<std::os::unix::net::UnixListener>,
) -> Result<(), String> {
    let origin = funnel
        .as_ref()
        .map_or("https://veyl.example", |p| p.origin())
        .to_owned();
    run_inner(
        vec![
            "--listen".into(),
            "127.0.0.1:0".into(),
            "--config".into(),
            path.into_os_string(),
            "--oauth-preview-origin".into(),
            origin.into(),
        ],
        Some(config),
        open_ui,
        funnel,
        control,
    )
}

fn run_inner(
    args: Vec<OsString>,
    automated: Option<Value>,
    open_ui: bool,
    funnel: Option<crate::tailnet::oauth_provider::Plan>,
    control: Option<std::os::unix::net::UnixListener>,
) -> Result<(), String> {
    let onboarded = automated.is_some();
    let mut listen = None;
    let mut config = None;
    #[cfg(target_os = "linux")]
    let mut oauth_origin = None;
    #[cfg(target_os = "linux")]
    let mut schedule_autonomy = false;
    let mut args = args.into_iter();
    while let Some(key) = args.next() {
        match key.to_str() {
            Some("--listen") if listen.is_none() => listen = args.next(),
            Some("--config") if config.is_none() => config = args.next(),
            #[cfg(target_os = "linux")]
            Some("--oauth-preview-origin") if oauth_origin.is_none() => {
                oauth_origin = Some(args.next().ok_or("Missing preview origin")?);
            }
            #[cfg(target_os = "linux")]
            Some("--schedule-autonomy") if !schedule_autonomy => {
                schedule_autonomy = true;
            }
            _ => {
                return Err(
                    "usage: veyl http --listen 127.0.0.1:PORT --config /absolute/clients.json"
                        .into(),
                );
            }
        }
    }
    let addr: SocketAddr = listen
        .ok_or("missing --listen")?
        .to_string_lossy()
        .parse()
        .map_err(|_| "invalid loopback listen address")?;
    if addr.ip() != IpAddr::V4(Ipv4Addr::LOCALHOST) {
        return Err("HTTP service may only listen on 127.0.0.1".into());
    }
    let path = PathBuf::from(config.ok_or("missing --config")?);
    #[cfg(not(target_os = "linux"))]
    let config = load_clients(&path)?;
    #[cfg(target_os = "linux")]
    let (policy, config) = operator::PolicyCache::open(&path)?;
    #[cfg(target_os = "linux")]
    let oauth = if let Some(origin) = oauth_origin {
        if addr.port() != 0 {
            return Err("OAuth native preview requires an ephemeral MCP port".into());
        }
        Some(oauth::Native::open(
            origin.to_str().ok_or("Invalid preview origin")?,
            &config,
            &path,
            automated,
            funnel.is_some(),
        )?)
    } else {
        None
    };
    run_loop(
        addr,
        path,
        onboarded,
        open_ui,
        funnel,
        None,
        control,
        #[cfg(target_os = "linux")]
        policy,
        #[cfg(target_os = "linux")]
        config,
        #[cfg(target_os = "linux")]
        oauth,
        None,
        #[cfg(target_os = "linux")]
        schedule_autonomy,
    )
}

#[cfg(target_os = "linux")]
fn run_inner_unified(options: UnifiedRuntimeOptions) -> Result<(), String> {
    if options.listen.ip() != IpAddr::V4(Ipv4Addr::LOCALHOST) {
        return Err("HTTP service may only listen on 127.0.0.1".into());
    }
    let (policy, config) = match operator::PolicyCache::open(&options.path) {
        Ok(pair) => pair,
        Err(err) => {
            if let UnifiedTunnelLaunch::Tailscale { socket, .. } = &options.tunnel {
                let _ = crate::tailnet::oauth_provider::recover_shared(
                    &options.path,
                    socket.as_deref(),
                );
            }
            return Err(err);
        }
    };
    let tailscale_socket_hint = match &options.tunnel {
        UnifiedTunnelLaunch::Tailscale { socket, .. } => socket.clone(),
        _ => None,
    };
    let recover_on_err = |err: String| -> String {
        let _ = crate::tailnet::oauth_provider::recover_shared(
            &options.path,
            tailscale_socket_hint.as_deref(),
        );
        err
    };
    enum TunnelCfg {
        None,
        Tailscale(crate::tailnet::oauth_provider::Plan),
        Cloudflare(crate::cloudflare::Settings),
    }
    let tunnel_cfg = match options.tunnel {
        UnifiedTunnelLaunch::None => TunnelCfg::None,
        UnifiedTunnelLaunch::Tailscale { socket, port } => {
            let port = port.or_else(|| config.tailnet.as_ref().map(|t| t.mcp_https_port));
            let managed = config
                .tailnet
                .as_ref()
                .filter(|tailnet| tailnet.managed_node);
            let plan = if managed.is_some() {
                crate::tailnet::oauth_provider::Plan::detect_dedicated(socket, port, true)
            } else if config
                .tailnet
                .as_ref()
                .is_some_and(|t| t.foreground_oauth_443)
            {
                if port != Some(443) {
                    return Err("Configured exclusive port is 443; migrate the issuer first".into());
                }
                crate::tailnet::oauth_provider::Plan::detect_dedicated(
                    socket,
                    port,
                    options.systemd_unit,
                )
            } else if options.systemd_unit {
                crate::tailnet::oauth_provider::Plan::detect_for_service(socket, port)
            } else {
                crate::tailnet::oauth_provider::Plan::detect(socket, port)
            }
            .map_err(recover_on_err)?;
            if let Some(tailnet) = managed
                && plan.origin()
                    != crate::tailnet::oauth_provider::dedicated_origin(
                        &tailnet.hostname,
                        tailnet.mcp_https_port,
                    )
            {
                return Err(
                    "Managed Tailscale hostname changed; explicit issuer migration required".into(),
                );
            }
            TunnelCfg::Tailscale(plan)
        }
        UnifiedTunnelLaunch::Cloudflare => {
            let cf = config
                .cloudflare
                .clone()
                .ok_or("Cloudflare tunnel requested, but cloudflare_tunnel is not configured")?;
            cf.validate_ready()?;
            TunnelCfg::Cloudflare(cf)
        }
    };
    let (funnel, cf_settings, origin_and_ingress) = match tunnel_cfg {
        TunnelCfg::None => {
            let saved = config
                .oauth
                .as_ref()
                .filter(|o| o.enabled && o.state_dir.join("oauth-state.json").exists())
                .and_then(|o| {
                    mcp_gateway::http_common::oauth_http::persisted_origin(&o.state_dir).ok()
                });
            (
                None,
                None,
                saved.map(|origin| {
                    (
                        origin,
                        mcp_gateway::http_common::oauth_http::IngressKind::Direct,
                    )
                }),
            )
        }
        TunnelCfg::Tailscale(plan) => {
            if plan.is_shared() {
                crate::tailnet::oauth_provider::recover_shared(&options.path, Some(plan.socket()))?;
            }
            let origin = plan.origin().to_owned();
            if let Some(o) = &config.oauth
                && !options.initialize_oauth
                && o.state_dir.join("oauth-state.json").exists()
            {
                let saved = mcp_gateway::http_common::oauth_http::persisted_origin(&o.state_dir)
                    .map_err(recover_on_err)?;
                if saved != origin {
                    return Err(recover_on_err(format!(
                        "OAuth issuer conflict: persisted origin is {saved}, detected Tailscale origin is {origin}"
                    )));
                }
            }
            (
                Some(plan),
                None,
                Some((
                    origin,
                    mcp_gateway::http_common::oauth_http::IngressKind::TailscaleFunnel,
                )),
            )
        }
        TunnelCfg::Cloudflare(cf) => {
            let origin = cf.origin();
            if let Some(o) = &config.oauth
                && !options.initialize_oauth
                && o.state_dir.join("oauth-state.json").exists()
            {
                let saved = mcp_gateway::http_common::oauth_http::persisted_origin(&o.state_dir)?;
                if saved != origin {
                    return Err(format!(
                        "OAuth issuer conflict: persisted origin is {saved}, configured Cloudflare origin is {origin}"
                    ));
                }
            }
            (
                None,
                Some(cf),
                Some((
                    origin,
                    mcp_gateway::http_common::oauth_http::IngressKind::CloudflareTunnel,
                )),
            )
        }
    };
    let oauth =
        if let (Some(_), Some((origin, ingress))) = (&config.oauth, origin_and_ingress.as_ref()) {
            Some(
                oauth::Native::open_unified(
                    origin,
                    &config,
                    &options.path,
                    *ingress,
                    options.initialize_oauth,
                )
                .map_err(recover_on_err)?,
            )
        } else {
            None
        };
    let cf_info = cf_settings.map(|cf| {
        let dir = options
            .path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        (cf, dir)
    });
    run_loop(
        options.listen,
        options.path.clone(),
        true,
        options.open_ui,
        funnel,
        cf_info,
        Some(options.control),
        policy,
        config,
        oauth,
        Some((options.status_path, options.systemd_unit)),
        true,
    )
    .map_err(recover_on_err)
}

#[allow(clippy::too_many_arguments)]
fn run_loop(
    addr: SocketAddr,
    path: PathBuf,
    onboarded: bool,
    open_ui: bool,
    funnel: Option<crate::tailnet::oauth_provider::Plan>,
    cf_info: Option<(crate::cloudflare::Settings, PathBuf)>,
    control: Option<std::os::unix::net::UnixListener>,
    #[cfg(target_os = "linux")] policy: operator::PolicyCache,
    #[cfg(target_os = "linux")] config: Arc<Configuration>,
    #[cfg(target_os = "linux")] oauth: Option<oauth::Native>,
    #[cfg(target_os = "linux")] unified_status: Option<(PathBuf, bool)>,
    #[cfg(target_os = "linux")] schedule_autonomy: bool,
) -> Result<(), String> {
    let has_mutation_grants = config.clients.iter().any(|client| {
        client.actions.contains(&Action::WriteFile) || client.actions.contains(&Action::ApplyPatch)
    });
    let audit_log = config.audit_log.as_deref();
    #[cfg(target_os = "linux")]
    let startup_transaction = crate::update_cli::startup_transaction(&path, audit_log)?;
    let mutations = MutationAudit::open(
        &path,
        audit_log,
        #[cfg(target_os = "linux")]
        config.audit_limits,
    );
    #[cfg(target_os = "linux")]
    let (mutations, diagnostic_only) = match mutations {
        Ok(mutations) => (mutations, false),
        Err(_) if config.admin_listen.is_some() => {
            eprintln!("Gateway diagnostic mode: audit ledger unavailable");
            (MutationAudit::open(&path, None, config.audit_limits)?, true)
        }
        Err(error) => return Err(error),
    };
    #[cfg(not(target_os = "linux"))]
    let mutations = mutations?;
    #[cfg(target_os = "linux")]
    let degraded = mutations.read_only() || diagnostic_only;
    #[cfg(target_os = "linux")]
    if startup_transaction.is_some() && degraded {
        return Err("Cannot complete update startup with a degraded audit ledger".into());
    }
    #[cfg(target_os = "linux")]
    if oauth.is_some() && (degraded || !mutations.available()) {
        return Err("OAuth native preview requires a writable audit ledger".into());
    }
    #[cfg(not(target_os = "linux"))]
    let degraded = false;
    if has_mutation_grants && !mutations.available() && !degraded {
        return Err("Mutation grants require a private, available audit log".into());
    }
    #[cfg(target_os = "linux")]
    if !diagnostic_only {
        operator::verify_approvals(&config)?;
        crate::jobs::cos_restart_barrier(&path)
            .map_err(|_| "Prior ephemeral command teardown not verified")?;
        mutations.recover(&config.clients, config.workspace.as_deref())?;
        if config.clients.iter().any(|c| {
            c.tools.contains(&Tool::CosAskUser) || c.tools.contains(&Tool::CosUserRequestStatus)
        }) {
            crate::tools::provider_sessions::recover_human_requests(&path, unix_seconds())
                .map_err(|e| e.code().to_owned())?;
        }
    }
    #[cfg(target_os = "linux")]
    let jobs = config
        .jobs
        .as_ref()
        .filter(|_| !degraded)
        .map(|(state, profiles)| {
            Jobs::open(
                state,
                profiles.clone(),
                config.audit_log.as_deref().ok_or("Missing job audit log")?,
                config.audit_limits,
            )
        })
        .transpose()?;

    #[cfg(target_os = "linux")]
    if let Some(jobs) = &jobs
        && jobs.recovered_scoped_pins
        && crate::goals::reconcile_published_pins(&path, jobs).is_err()
    {
        // Conservative retention on unavailable or inconsistent proof. Never
        // treat a cleanup failure as authorization to replay execution.
        eprintln!("Published scoped receipt pin reconciliation incomplete");
    }

    #[cfg(target_os = "linux")]
    if config.managed && !diagnostic_only {
        operator::require_completed_legacy_jobs(&config)?;
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "cannot initialize HTTP runtime")?;
    let result = runtime.block_on(async move {
        let control = control.map(tokio::net::UnixListener::from_std).transpose().map_err(|_| "Cannot initialize private logout listener")?;
        #[cfg(unix)]
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .map_err(|_| "cannot register SIGTERM handler")?;
        #[cfg(unix)]
        let mut interrupt =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
                .map_err(|_| "cannot register SIGINT handler")?;
        #[cfg(target_os = "linux")]
        if funnel.as_ref().is_some_and(|p| p.is_shared()) {
            let std::net::SocketAddr::V4(v4) = addr else {
                return Err("Expected IPv4 loopback".into());
            };
            crate::tailnet::oauth_provider::validate_shared_port(v4.port())?;
        }
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|_| "cannot bind requested loopback address")?;
        let actual = listener
            .local_addr()
            .map_err(|_| "cannot inspect bound listener")?;
        #[cfg(target_os = "linux")]
        let admin_listener = match config.admin_listen {
            Some(addr) => Some(
                TcpListener::bind(addr)
                    .await
                    .map_err(|_| "Cannot bind admin listener")?,
            ),
            None => None,
        };
        #[cfg(target_os = "linux")]
        let admin = admin_listener
            .as_ref()
            .map(|listener| {
                listener
                    .local_addr()
                    .map(|addr| dashboard::Admin::new(addr, path.clone()))
            })
            .transpose()
            .map_err(|_| "Cannot get admin listener address")?;
        let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        let state = Arc::new(State {
            addr: actual,
            #[cfg(target_os = "linux")]
            tailnet: config.tailnet.clone(),
            #[cfg(not(target_os = "linux"))]
            clients: config.clients,
            #[cfg(target_os = "linux")]
            policy,
            #[cfg(target_os = "linux")]
            oauth,
            mutations: Arc::new(mutations),
            #[cfg(target_os = "linux")]
            cos_commands: crate::jobs::cos_exec::Sessions::default(),
            #[cfg(target_os = "linux")]
            jobs,
            sessions: Mutex::new(HashMap::new()),
            session_wake: Arc::new(Notify::new()),
            #[cfg(target_os = "linux")]
            activity: admin.as_ref().map(|a| Arc::clone(&a.activity)).unwrap_or_default(),
            failures: Mutex::new(HashMap::new()),
            #[cfg(target_os = "linux")]
            funnel_rate: Mutex::new(Failure {
                count: 0,
                until: Instant::now(),
            }),
            #[cfg(target_os = "linux")]
            admin,
            #[cfg(target_os = "linux")]
            diagnostic_only,
            #[cfg(target_os = "linux")]
            mcp_connections: Arc::clone(&permits),
            #[cfg(target_os = "linux")]
            tool_workers: Arc::new(Semaphore::new(MAX_CONNECTIONS)),
            #[cfg(target_os = "linux")]
            upstream_requests: upstream_requests::Requests::default(),
            #[cfg(target_os = "linux")]
            autonomy: crate::goals::supervisor::Supervisor::default(),
            #[cfg(target_os = "linux")]
            goal_event_slots: Arc::new(Semaphore::new(2)),
        });
        schedule_session_expiry(&state);
        // The updater probes the bound TCP listener before committing its
        // transaction. Do not admit requests until the rollback window closes.
        #[cfg(target_os = "linux")]
        if let Some(journal) = startup_transaction {
            let until = tokio::time::Instant::now() + Duration::from_secs(15);
            loop {
                match std::fs::symlink_metadata(&journal) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                    Err(_) => return Err("Cannot inspect update transaction".into()),
                    Ok(_) if tokio::time::Instant::now() >= until => {
                        return Err("Interrupted update requires local recovery before admission".into());
                    }
                    Ok(_) => {}
                }
                let mut pause = std::pin::pin!(tokio::time::sleep(Duration::from_millis(50)));
                let stopping = poll_fn(|cx| {
                    if term.poll_recv(cx).is_ready() || interrupt.poll_recv(cx).is_ready() {
                        return Poll::Ready(true);
                    }
                    std::future::Future::poll(pause.as_mut(), cx).map(|()| false)
                }).await;
                if stopping {
                    return Ok(());
                }
            }
        }
        #[cfg(target_os = "linux")]
        let tailscale_localapi_socket = funnel.as_ref().map(|plan| plan.socket().to_path_buf());
        let mut lease=if let Some(plan)=funnel {
            let std::net::SocketAddr::V4(target)=actual else {return Err("Expected IPv4 loopback".into());};
            if !state.mutations.record_runtime_mode("local_operator","oauth_funnel_up","standard",AuditPhase::Intent){
                return Err("Funnel audit unavailable".into());
            }
            let lease=match plan.up(target,&path,&listener).await {
                Ok(lease)=>lease,
                Err(err)=>{
                    let _=state.mutations.record_runtime_mode("local_operator","oauth_funnel_up","standard",AuditPhase::Uncertain);
                    return Err(err);
                }
            };
            if !state.mutations.record_runtime_mode("local_operator","oauth_funnel_up","standard",AuditPhase::Success){
                let _ = lease.down().await;
                return Err("Funnel activation receipt unavailable".into());
            }
            let mcp_url = format!("{}/mcp", plan.origin());
            eprintln!("OAUTH_FUNNEL_URL={mcp_url}");
            eprintln!("Funnel route configured; external HTTPS reachability has not been verified.");
            if plan.port() != 443 {
                eprintln!(
                    "Note: Public HTTPS port {} is nonstandard; ChatGPT cloud OAuth discovery has failed on nonstandard ports in testing and may time out before reaching Veyl (free port 443 and run `veyl serve change-funnel-port --public-port 443 --yes` or use --cloudflare).",
                    plan.port()
                );
            }
            if onboarded && copy_clipboard(&mcp_url) {
                eprintln!("Copied MCP URL to clipboard.");
            } else if onboarded {
                eprintln!("Copy the MCP URL above to configure your OAuth MCP client.");
            }
            Some((lease, mcp_url, "tailscale"))
        } else {None};
        #[cfg(target_os = "linux")]
        let mut cf_tunnel = if let Some((cf_cfg, runtime_dir)) = cf_info {
            let std::net::SocketAddr::V4(target) = actual else {
                return Err("Expected IPv4 loopback".into());
            };
            if !state.mutations.record_runtime_mode(
                "local_operator",
                "cloudflare_tunnel_up",
                "standard",
                AuditPhase::Intent,
            ) {
                return Err("Cloudflare audit unavailable".into());
            }
            let owned = match crate::cloudflare::OwnedTunnel::start(&cf_cfg, &runtime_dir, target).await {
                Ok(t) => t,
                Err(err) => {
                    let _ = state.mutations.record_runtime_mode(
                        "local_operator",
                        "cloudflare_tunnel_up",
                        "standard",
                        AuditPhase::Uncertain,
                    );
                    return Err(err);
                }
            };
            if !state.mutations.record_runtime_mode(
                "local_operator",
                "cloudflare_tunnel_up",
                "standard",
                AuditPhase::Success,
            ) {
                let _ = owned.stop().await;
                return Err("Cloudflare activation receipt unavailable".into());
            }
            let mcp_url = format!("{}/mcp", cf_cfg.origin());
            eprintln!("PUBLIC_MCP_URL={mcp_url}");
            if onboarded && copy_clipboard(&mcp_url) {
                eprintln!("Copied MCP URL to clipboard.");
            }
            Some((owned, mcp_url, "cloudflare"))
        } else {
            None
        };
        #[cfg(target_os = "linux")]
        let _runtime_status_guard = if let Some((status_path, systemd_unit)) = unified_status {
            let (tunnel_provider, public_mcp_url) = if let Some((_, ref url, provider)) = lease {
                (Some(provider), Some(url.clone()))
            } else if let Some((_, ref url, provider)) = cf_tunnel {
                (Some(provider), Some(url.clone()))
            } else {
                (None, None)
            };
            let issuer = state
                .oauth
                .as_ref()
                .map(|o| o.server.origin().to_owned());
            let payload = serde_json::json!({
                "pid": std::process::id(),
                "mcp_listen": actual.to_string(),
                "admin_listen": state.admin.as_ref().map(|a| a.addr.to_string()),
                "tunnel_provider": tunnel_provider,
                "tailscale_localapi_socket": tailscale_localapi_socket,
                "public_mcp_url": public_mcp_url,
                "issuer": issuer,
                "started_unix_seconds": unix_seconds(),
                "systemd_unit": systemd_unit,
            });
            if let Ok(encoded) = serde_json::to_vec_pretty(&payload) {
                let _ = std::fs::write(&status_path, encoded);
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&status_path, std::fs::Permissions::from_mode(0o600));
            }
            Some(RuntimeStatusFile(status_path))
        } else {
            None
        };
        // Publish complete readiness records in one short pipe write; formatted
        // eprintln can expose a prefix before the address to a launcher.
        let mut readiness = String::new();
        #[cfg(target_os = "linux")]
        if let Some(admin) = &state.admin {
            readiness.push_str(&format!("ADMIN_HTTP_LISTEN={}\n", admin.addr));
        }
        readiness.push_str(&format!("MCP_HTTP_LISTEN={actual}\n"));
        std::io::stderr().lock().write_all(readiness.as_bytes())
            .map_err(|_| "Cannot publish listener readiness")?;
        if onboarded && let Some(admin) = &state.admin {
            eprintln!("Private dashboard / local approval: http://{}/dashboard",admin.addr);
            if open_ui && dashboard::open_paired_local(&path,admin.addr).is_err() {
                eprintln!("Automatic browser opening failed; use local dashboard pairing.");
            }
        }
        #[cfg(target_os = "linux")]
        let admin_permits = Arc::new(Semaphore::new(8));
        #[cfg(target_os = "linux")]
        let transport_diag = state.oauth.as_ref().and_then(|_| TransportDiagnostics::from_env());
        event_log::init();
        #[cfg(target_os = "linux")]
        if !state.diagnostic_only {
            state.autonomy.restore(state.policy.path().to_owned(), schedule_autonomy).await;
        }
        let (shutdown, _) = watch::channel(false);
        let (control_shutdown_tx, mut control_shutdown_rx) = tokio::sync::mpsc::channel::<()>(1);
        let mut connections = JoinSet::new();
        let mut lease_lost=false;
        let mut cf_exited = false;
        let mut ingress_closed=Box::pin(async {
            if let Some((ref mut l, _, _)) = lease {
                l.ended().await;
            } else {
                std::future::pending::<()>().await;
            }
        });
        #[cfg(target_os = "linux")]
        let mut cf_closed = Box::pin(async {
            if let Some((ref mut cf, _, _)) = cf_tunnel {
                cf.exited().await
            } else {
                std::future::pending::<Option<i32>>().await
            }
        });
        enum AcceptEvent {
            Tcp(bool, std::io::Result<(tokio::net::TcpStream, SocketAddr)>),
            #[cfg(target_os = "linux")]
            Control(tokio::net::UnixStream),
        }
        loop {
            let event = poll_fn(|cx| {
                if ingress_closed.as_mut().poll(cx).is_ready(){lease_lost=true;return Poll::Ready(None);}
                #[cfg(target_os = "linux")]
                if cf_closed.as_mut().poll(cx).is_ready(){cf_exited=true;return Poll::Ready(None);}
                #[cfg(unix)]
                if term.poll_recv(cx).is_ready() || interrupt.poll_recv(cx).is_ready() {
                    return Poll::Ready(None);
                }
                if control_shutdown_rx.poll_recv(cx).is_ready() {
                    return Poll::Ready(None);
                }
                if let Some(control) = &control {
                    match control.poll_accept(cx) {
                        Poll::Ready(Ok((stream, _))) => {
                            if stream.peer_cred().is_ok_and(|c| c.uid() == rustix::process::geteuid().as_raw()) {
                                #[cfg(target_os = "linux")]
                                return Poll::Ready(Some(AcceptEvent::Control(stream)));
                                #[cfg(not(target_os = "linux"))]
                                {
                                    drop(stream);
                                    return Poll::Ready(None);
                                }
                            }
                        }
                        Poll::Ready(Err(_)) => return Poll::Ready(None),
                        Poll::Pending => {},
                    }
                }
                #[cfg(target_os = "linux")]
                if let Some(admin) = &admin_listener
                    && let Poll::Ready(event) = admin.poll_accept(cx)
                {
                    return Poll::Ready(Some(AcceptEvent::Tcp(true, event)));
                }
                listener.poll_accept(cx).map(|event| Some(AcceptEvent::Tcp(false, event)))
            })
            .await;
            let Some(accept_event) = event else {
                break;
            };
            let (is_admin, event) = match accept_event {
                #[cfg(target_os = "linux")]
                AcceptEvent::Control(stream) => {
                    tokio::spawn(handle_control_stream(
                        stream,
                        state.clone(),
                        control_shutdown_tx.clone(),
                    ));
                    continue;
                }
                AcceptEvent::Tcp(is_admin, event) => (is_admin, event),
            };
            let (stream, peer) = event.map_err(|_| "loopback accept failed")?;
            while connections.try_join_next().is_some() {}
            #[cfg(target_os = "linux")]
            let connection_trace = if is_admin { None } else {
                transport_diag.as_ref().and_then(TransportDiagnostics::accept)
            };
            #[cfg(target_os = "linux")]
            let selected = if is_admin { &admin_permits } else { &permits };
            #[cfg(not(target_os = "linux"))]
            let selected = &permits;
            let Ok(permit) = selected.clone().try_acquire_owned() else {
                #[cfg(target_os = "linux")]
                if let Some(trace) = connection_trace {
                    trace.reject("max_connections");
                }
                drop(stream);
                continue;
            };
            let state = state.clone();
            let mut stopping = shutdown.subscribe();
            connections.spawn(async move {
                #[cfg(target_os = "linux")]
                let oauth_preview_connection = state.oauth.is_some();
                #[cfg(not(target_os = "linux"))]
                let oauth_preview_connection = false;
                #[cfg(target_os = "linux")]
                let trace_id = connection_trace.as_ref().map(|trace| trace.id());
                #[cfg(target_os = "linux")]
                let (stream_shutdown, mut stream_abort) = if is_admin || oauth_preview_connection {
                    let (abort, receiver)=watch::channel(false);
                    (Some((stopping.clone(),abort)),Some(receiver))
                } else { (None,None) };
                let service = service_fn(move |request: Request<Incoming>| {
                    let state = state.clone();
                    #[cfg(target_os = "linux")]
                    let stream_shutdown = stream_shutdown.clone();
                    async move {
                        #[cfg(target_os = "linux")]
                        let (request, head) = {
                            let mut request = request;
                            let head = request.method() == Method::HEAD;
                            if let Some(id) = trace_id {
                                request.extensions_mut().insert(id);
                            }
                            (request, head)
                        };
                        #[cfg(target_os = "linux")]
                        let mut call = None;
                        let extend = std::sync::atomic::AtomicU64::new(0);
                        #[cfg(target_os = "linux")]
                        let deadline_route = if is_admin {
                            "admin"
                        } else if state.oauth.as_ref().is_some_and(|oauth| !oauth.unified || is_oauth_or_tunnel_request(&request, oauth)) {
                            "oauth"
                        } else {
                            "static"
                        };
                        let deadline = tokio::time::Instant::now() + HTTP_TIMEOUT;
                        let result = {
                            let mut work = std::pin::pin!(async {
                                #[cfg(target_os = "linux")]
                                if is_admin {
                                    if let Some(oauth) = &state.oauth
                                        && oauth.legacy_operator
                                        && matches!(request.uri().path(), "/inspect" | "/approve" | "/deny" | "/revoke")
                                    {
                                        return Box::pin(oauth.operator(request, state.clone())).await;
                                    }
                                    return Box::pin(dashboard::serve(request, state)).await;
                                }
                                #[cfg(target_os = "linux")]
                                if let Some(oauth) = &state.oauth
                                    && (!oauth.unified || is_oauth_or_tunnel_request(&request, oauth))
                                {
                                    let server = oauth.server.clone();
                                    return Box::pin(server.handle(request, None, |request| async {
                                        serve_admitted(request, state.clone(), peer.ip(), false, None, true, &mut call, &extend).await
                                    })).await;
                                }
                                #[cfg(target_os = "linux")]
                                if let Some(id) = trace_id {
                                    id.record("non_oauth_route", "serve");
                                }
                                serve(
                                    request,
                                    state,
                                    peer.ip(),
                                    #[cfg(target_os = "linux")]
                                    &mut call,
                                    #[cfg(target_os = "linux")]
                                    &extend,
                                )
                                .await
                            });
                            match tokio::time::timeout_at(deadline, &mut work).await {
                                Err(elapsed) => {
                                    let extra = extend.load(std::sync::atomic::Ordering::Relaxed);
                                    if extra == 0 {
                                        Err(elapsed)
                                    } else {
                                        tokio::time::timeout_at(deadline + Duration::from_secs(extra), &mut work).await
                                    }
                                }
                                result => result,
                            }
                        };
                        // Metadata only: a timed-out durable worker may still finish.
                        if result.is_err() {
                            #[cfg(target_os = "linux")]
                            event_log::optional(format!("<4>MCP_HTTP_DEADLINE budget_seconds={} tracked_tool_call={} route={deadline_route}",
                                HTTP_TIMEOUT.as_secs() + extend.load(std::sync::atomic::Ordering::Relaxed),
                                call.is_some()));
                            #[cfg(not(target_os = "linux"))]
                            event_log::optional(format!("<4>MCP_HTTP_DEADLINE budget_seconds={}", HTTP_TIMEOUT.as_secs()));
                        }
                        #[cfg(target_os = "linux")]
                        if let Some(call) = call {
                            call.finish(match &result {
                                Ok(reply) => reply
                                    .extensions()
                                    .get::<activity::Outcome>()
                                    .copied()
                                    .unwrap_or(activity::Outcome::plain(activity::Status::Failure)),
                                Err(_) => activity::Outcome { status: activity::Status::TimedOut, reason: Some("Request deadline exceeded") },
                            });
                        }
                        #[cfg(target_os = "linux")]
                        let detail = if result.is_ok() { "handler" } else { "deadline" };
                        let response = result.unwrap_or_else(|_| {
                            simple(StatusCode::REQUEST_TIMEOUT, "Request timed out")
                        });
                        #[cfg(target_os = "linux")]
                        let response = {
                            let mut response=response;
                            if let Some((shutdown,abort))=stream_shutdown
                                && let Some(start)=response.extensions_mut().remove::<dashboard::event_stream::Start>()
                            {
                                response.headers_mut().remove(header::CONTENT_LENGTH);
                                return Ok::<_,Infallible>(response.map(|_|WireBody::Live(Box::new(start.body(shutdown,abort)))));
                            }
                            TracedBody::response(response, trace_id, head, detail).map(WireBody::Full)
                        };
                        Ok::<_, Infallible>(response)
                    }
                });
                let mut builder = http1::Builder::new();
                if is_admin || oauth_preview_connection {
                    builder
                        .timer(hyper_util::rt::TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(5))
                        .keep_alive(false);
                }
                let conn_outcome = {
                    let mut connection =
                        std::pin::pin!(builder.serve_connection(TokioIo::new(stream), service));
                    let mut changed = std::pin::pin!(stopping.changed());
                    #[cfg(target_os = "linux")]
                    let mut aborted = std::pin::pin!(async {
                        if let Some(receiver)=&mut stream_abort {
                            // Channel closure is not an abort.
                            if receiver.changed().await.is_ok() {return;}
                        }
                        std::future::pending::<()>().await;
                    });
                    let completed = poll_fn(|cx| {
                        #[cfg(target_os = "linux")]
                        if aborted.as_mut().poll(cx).is_ready() {return Poll::Ready(Some(Ok(())));}
                        if let Poll::Ready(result) = connection.as_mut().poll(cx) {
                            return Poll::Ready(Some(result));
                        }
                        changed.as_mut().poll(cx).map(|_| None)
                    }).await;
                    match completed {
                        Some(result) => result,
                        None => {
                            connection.as_mut().graceful_shutdown();
                            #[cfg(target_os = "linux")]
                            { poll_fn(|cx| {
                                if aborted.as_mut().poll(cx).is_ready() {return Poll::Ready(Ok(()));}
                                connection.as_mut().poll(cx)
                            }).await }
                            #[cfg(not(target_os = "linux"))]
                            { connection.await }
                        }
                    }
                };
                #[cfg(target_os = "linux")]
                if let Some(trace) = connection_trace {
                    trace.close(conn_outcome);
                }
                #[cfg(not(target_os = "linux"))]
                let _ = conn_outcome;
                drop(permit);
            });
        }
        #[cfg(target_os = "linux")]
        state.autonomy.shutdown();
        drop(ingress_closed);
        #[cfg(target_os = "linux")]
        drop(cf_closed);
        if let Some((lease, _, _)) = lease {
            if !state.mutations.record_runtime_mode("local_operator","oauth_funnel_down","standard",AuditPhase::Intent){
                let _ = lease.down().await;
                return Err("Funnel shutdown audit unavailable".into());
            }
            if let Err(err)=lease.down().await {
                let _=state.mutations.record_runtime_mode("local_operator","oauth_funnel_down","standard",AuditPhase::Uncertain);
                return Err(err);
            }
            if !state.mutations.record_runtime_mode("local_operator","oauth_funnel_down","standard",AuditPhase::Success){
                return Err("Funnel removal receipt unavailable".into());
            }
        }
        #[cfg(target_os = "linux")]
        if let Some((cf_owned, _, _)) = cf_tunnel {
            let _ = state.mutations.record_runtime_mode(
                "local_operator",
                "cloudflare_tunnel_down",
                "standard",
                AuditPhase::Intent,
            );
            let _ = cf_owned.stop().await;
            let _ = state.mutations.record_runtime_mode(
                "local_operator",
                "cloudflare_tunnel_down",
                "standard",
                AuditPhase::Success,
            );
        }
        drop(listener);
        let _ = shutdown.send(true);
        #[cfg(target_os = "linux")]
        if !state.cos_commands.shutdown() {
            return Err("Ephemeral command teardown uncertain".into());
        }
        tokio::time::timeout(Duration::from_secs(7), async {
            while connections.join_next().await.is_some() {}
        })
        .await
        .map_err(|_| "Timed out draining HTTP connections")?;
        if lease_lost {
            Err("Funnel foreground lease lost; gateway stopped".into())
        } else if cf_exited {
            Err("Configured Cloudflare tunnel process exited unexpectedly; gateway stopped".into())
        } else {
            Ok(())
        }
    });
    // Detached job runners own their leases. Reaping waiters must not keep
    // the gateway alive after its listener and in-flight HTTP work drain.
    runtime.shutdown_timeout(Duration::from_secs(1));
    result
}

async fn serve(
    request: Request<Incoming>,
    state: Arc<State>,
    peer: IpAddr,
    #[cfg(target_os = "linux")] call: &mut Option<activity::Call>,
    #[cfg(target_os = "linux")] extend: &std::sync::atomic::AtomicU64,
) -> Reply {
    let marker = request.headers().contains_key("Tailscale-Funnel-Request");
    let raw_path = request.uri().path();
    let path = raw_path.strip_prefix("/veyl").unwrap_or(raw_path);
    if path != "/mcp" && !(marker && path.starts_with("/mcp/")) {
        return simple(StatusCode::NOT_FOUND, "Not found");
    }
    #[cfg(target_os = "linux")]
    if state.diagnostic_only {
        return simple(StatusCode::SERVICE_UNAVAILABLE, "Gateway audit unavailable");
    }
    let expected = format!("127.0.0.1:{}", state.addr.port());
    let local_alias = format!("localhost:{}", state.addr.port());
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok());
    #[cfg(target_os = "linux")]
    let remote = state
        .tailnet
        .as_ref()
        .map(|settings| settings.authority(false));
    #[cfg(not(target_os = "linux"))]
    let remote: Option<String> = None;
    #[cfg(target_os = "linux")]
    let shared_origin = state.tailnet.as_ref().and_then(|settings| {
        (marker && host.is_some_and(|host| settings.shared_authority(host)))
            .then(|| format!("https://{}", settings.hostname))
    });
    #[cfg(not(target_os = "linux"))]
    let shared_origin: Option<String> = None;
    #[cfg(target_os = "linux")]
    let public = state
        .tailnet
        .as_ref()
        .and_then(|settings| settings.funnel.as_ref())
        .filter(|_| {
            (host == remote.as_deref() || shared_origin.is_some())
                && host.is_some()
                && funnel::marked(request.headers())
        })
        .map(|settings| settings.allow_secret_path);
    if request.uri().authority().is_some()
        || request.headers().get_all(header::HOST).iter().count() != 1
        || !(shared_origin.is_some()
            || host
                .is_some_and(|h| h == expected || h == local_alias || remote.as_deref() == Some(h)))
    {
        return simple(StatusCode::FORBIDDEN, "Invalid Host");
    }
    #[cfg(target_os = "linux")]
    if marker && (public.is_none() || request.uri().query().is_some()) {
        return simple(StatusCode::FORBIDDEN, "Invalid public MCP route");
    }
    #[cfg(not(target_os = "linux"))]
    if marker {
        return simple(StatusCode::FORBIDDEN, "Invalid Host");
    }
    let origin = if let Some(origin) = shared_origin {
        origin
    } else if host == remote.as_deref() {
        format!("https://{}", host.unwrap_or_default())
    } else {
        format!("http://{}", host.unwrap_or_default())
    };
    #[cfg(target_os = "linux")]
    if let Some(allow_secret_path) = public {
        let origin = funnel::Origin::parse(request.headers(), &origin);
        return Box::pin(serve_public(
            request,
            state,
            peer,
            origin,
            allow_secret_path,
            call,
            extend,
        ))
        .await;
    }
    if request.headers().get_all(header::ORIGIN).iter().count() > 1
        || request
            .headers()
            .get(header::ORIGIN)
            .is_some_and(|value| value.as_bytes() != origin.as_bytes())
    {
        return simple(StatusCode::FORBIDDEN, "Invalid Origin");
    }
    serve_admitted(
        request,
        state,
        peer,
        false,
        None,
        #[cfg(target_os = "linux")]
        false,
        #[cfg(target_os = "linux")]
        call,
        #[cfg(target_os = "linux")]
        extend,
    )
    .await
}

#[cfg(target_os = "linux")]
async fn serve_public(
    request: Request<Incoming>,
    state: Arc<State>,
    peer: IpAddr,
    origin: funnel::Origin,
    allow_secret_path: bool,
    call: &mut Option<activity::Call>,
    extend: &std::sync::atomic::AtomicU64,
) -> Reply {
    let options = request.method() == Method::OPTIONS;
    let valid_path = funnel::route_matches(request.uri().path(), allow_secret_path);
    {
        // Charge all requests on the validated public route to one budget,
        // including rejected origins and preflights. Private admission is separate.
        let mut rate = state.funnel_rate.lock().await;
        let instant = Instant::now();
        if instant >= rate.until {
            rate.until = instant + Duration::from_secs(10);
            rate.count = 0;
        }
        if rate.count >= 60 {
            let mut response = simple(
                StatusCode::TOO_MANY_REQUESTS,
                "Too many public MCP requests",
            );
            if valid_path {
                funnel::cors_headers(response.headers_mut(), origin, options);
            }
            return response;
        }
        rate.count += 1;
    }
    let method = match *request.method() {
        Method::OPTIONS => "OPTIONS",
        Method::POST => "POST",
        Method::GET => "GET",
        _ => "other",
    };
    let mut response = if !valid_path {
        simple(StatusCode::NOT_FOUND, "Not found")
    } else if matches!(origin, funnel::Origin::Rejected) {
        simple(StatusCode::FORBIDDEN, "Invalid Origin")
    } else if options {
        if origin.value().is_none()
            || !request.body().is_end_stream()
            || !funnel::options_allowed(request.headers())
        {
            simple(StatusCode::FORBIDDEN, "Invalid MCP preflight")
        } else {
            let mut response = Response::new(Full::default());
            *response.status_mut() = StatusCode::NO_CONTENT;
            funnel::preflight_headers(response.headers_mut());
            response
        }
    } else {
        let proof = funnel::proof(request.uri().path(), request.headers(), allow_secret_path);
        serve_admitted(request, state, peer, true, proof, false, call, extend).await
    };
    if valid_path {
        funnel::cors_headers(response.headers_mut(), origin, options);
    }
    if !options && response.status().is_success() {
        response.headers_mut().insert(
            "Mcp-Protocol-Version",
            HeaderValue::from_static(MCP_VERSION),
        );
    }
    // Only fixed classifications and an HTTP status. In particular, the
    // request target, raw Origin and client-supplied identity are sensitive.
    event_log::optional(format!(
        "MCP_HTTP_EVENT=funnel.response method={method} origin={} status={}",
        origin.label(),
        response.status().as_u16()
    ));
    response
}

#[allow(clippy::too_many_arguments)]
async fn serve_admitted(
    request: Request<Incoming>,
    state: Arc<State>,
    peer: IpAddr,
    marker: bool,
    proof: Option<[u8; 32]>,
    #[cfg(target_os = "linux")] via_oauth_tunnel: bool,
    #[cfg(target_os = "linux")] call: &mut Option<activity::Call>,
    #[cfg(target_os = "linux")] extend: &std::sync::atomic::AtomicU64,
) -> Reply {
    #[cfg(not(target_os = "linux"))]
    let _ = proof;
    if let Some(version) = one(request.headers(), "MCP-Protocol-Version") {
        if !matches!(
            version,
            MCP_VERSION | "2025-06-18" | "2025-03-26" | "2024-11-05"
        ) {
            if marker {
                event_log::optional("MCP_HTTP_EVENT=funnel.unsupported_protocol".into());
            }
            return simple(StatusCode::BAD_REQUEST, "Unsupported protocol version");
        }
    } else if request.headers().contains_key("MCP-Protocol-Version") {
        if marker {
            event_log::optional("MCP_HTTP_EVENT=funnel.unsupported_protocol".into());
        }
        return simple(StatusCode::BAD_REQUEST, "Unsupported protocol version");
    }

    // Admission precedes reading even one byte of an untrusted request body.
    let now = unix_seconds();
    let bearer = one_value(request.headers(), "authorization").cloned();
    if !marker {
        let locks = state.failures.lock().await;
        if locks
            .get(&peer)
            .is_some_and(|f| f.count >= 5 && Instant::now() < f.until)
        {
            return simple(StatusCode::TOO_MANY_REQUESTS, "Too many requests");
        }
    }
    #[cfg(target_os = "linux")]
    let (settings, oauth_identity) = if !via_oauth_tunnel
        && let Some(settings) = state.policy.try_read_fast()
    {
        (settings, None)
    } else {
        let snapshot_state = state.clone();
        let auth = bearer.clone();
        let load = move || {
            let (_guard, settings) = snapshot_state
                .policy
                .read()
                .map_err(|_| "Authorization state unavailable or restart required")?;
            let identity = if via_oauth_tunnel {
                snapshot_state.oauth.as_ref().and_then(|oauth| {
                    oauth.admit(
                        &settings,
                        auth.as_ref().and_then(|h| h.to_str().ok()),
                        unix_seconds(),
                    )
                })
            } else {
                None
            };
            if let Some((index, id)) = &identity {
                let mode_label = if id.mode == ConnectionMode::Yolo {
                    "native_yolo"
                } else {
                    "standard"
                };
                let principal = index
                    .map(|idx| settings.clients[idx].id.as_str())
                    .or_else(|| {
                        snapshot_state
                            .oauth
                            .as_ref()
                            .map(|oauth| oauth.server.local_client())
                    })
                    .unwrap_or("veyl-oauth");
                if ![AuditPhase::Intent, AuditPhase::Success]
                    .into_iter()
                    .all(|phase| {
                        snapshot_state.mutations.record_activity_mode(
                            principal,
                            "oauth_admission",
                            mode_label,
                            phase,
                        )
                    })
                {
                    return Err("Audit unavailable");
                }
            }
            Ok((settings, identity))
        };
        let loaded = tokio::task::spawn_blocking(load).await.map_err(|_| ());
        match loaded {
            Ok(Ok(result)) => result,
            Ok(Err(message)) => return simple(StatusCode::SERVICE_UNAVAILABLE, message),
            _ => {
                return simple(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Authorization state unavailable or restart required",
                );
            }
        }
    };
    #[cfg(target_os = "linux")]
    let clients = &settings.clients;
    #[cfg(not(target_os = "linux"))]
    let clients = &state.clients;

    #[cfg(target_os = "linux")]
    let (resolved_client, oauth_identity, cached_client_index) = if via_oauth_tunnel {
        let Some((client_index, identity)) = oauth_identity else {
            return simple(StatusCode::UNAUTHORIZED, "Unauthorized");
        };
        let client = match (client_index, state.oauth.as_ref()) {
            (Some(index), Some(oauth)) => {
                match oauth.resolve_client_override(&settings, index, Some(&identity)) {
                    Ok(Some(c)) => ResolvedClient::Owned(Box::new(c)),
                    Ok(None) => ResolvedClient::Borrowed(&clients[index]),
                    Err(msg) => return simple(StatusCode::SERVICE_UNAVAILABLE, msg),
                }
            }
            (None, Some(oauth)) => match oauth.resolve_unified_client(&settings, &identity, now) {
                Ok(c) => ResolvedClient::Owned(Box::new(c)),
                Err(msg) => return simple(StatusCode::SERVICE_UNAVAILABLE, msg),
            },
            _ => return simple(StatusCode::UNAUTHORIZED, "Unauthorized"),
        };
        (client, Some(identity), None)
    } else {
        let client_index = if marker {
            funnel::authenticate(&settings, proof.as_ref(), now)
        } else {
            authenticate(clients, bearer.as_ref(), now)
        };
        let Some(client_index) = client_index else {
            if marker {
                if settings.audit_limits.retains_history() {
                    state
                        .activity
                        .funnel_admission(None, activity::Status::Failure);
                }
                event_log::optional("MCP_HTTP_EVENT=funnel.denied".into());
                return simple(StatusCode::NOT_FOUND, "Not found");
            }
            let mut locks = state.failures.lock().await;
            let failure = locks.entry(peer).or_insert(Failure {
                count: 0,
                until: Instant::now(),
            });
            if Instant::now() >= failure.until {
                failure.count = 0;
            }
            failure.count = failure.count.saturating_add(1);
            failure.until = Instant::now() + Duration::from_secs(60);
            event_log::optional("MCP_HTTP_EVENT=auth.denied".into());
            return simple(
                if failure.count > 5 {
                    StatusCode::TOO_MANY_REQUESTS
                } else {
                    StatusCode::UNAUTHORIZED
                },
                "Unauthorized",
            );
        };
        (ResolvedClient::Borrowed(&clients[client_index]), None, Some(client_index))
    };
    #[cfg(not(target_os = "linux"))]
    let client = {
        let Some(client_index) = authenticate(clients, bearer.as_ref(), now) else {
            let mut locks = state.failures.lock().await;
            let failure = locks.entry(peer).or_insert(Failure {
                count: 0,
                until: Instant::now(),
            });
            if Instant::now() >= failure.until {
                failure.count = 0;
            }
            failure.count = failure.count.saturating_add(1);
            failure.until = Instant::now() + Duration::from_secs(60);
            event_log::optional("MCP_HTTP_EVENT=auth.denied".into());
            return simple(
                if failure.count > 5 {
                    StatusCode::TOO_MANY_REQUESTS
                } else {
                    StatusCode::UNAUTHORIZED
                },
                "Unauthorized",
            );
        };
        &clients[client_index]
    };
    #[cfg(target_os = "linux")]
    let client: &Client = &resolved_client;
    #[cfg(target_os = "linux")]
    let session_scope = (
        marker,
        oauth_identity
            .as_ref()
            .map(|identity| (identity.family, identity.oauth_client.clone())),
    );
    #[cfg(not(target_os = "linux"))]
    let session_scope = (marker, None);
    #[cfg(target_os = "linux")]
    if marker
        && ![AuditPhase::Intent, AuditPhase::Success]
            .into_iter()
            .all(|phase| {
                state.mutations.record_activity_mode(
                    &client.id,
                    "funnel_admission",
                    "broad_yolo",
                    phase,
                )
            })
    {
        return simple(StatusCode::SERVICE_UNAVAILABLE, "Audit unavailable");
    }
    #[cfg(target_os = "linux")]
    if marker && settings.audit_limits.retains_history() {
        state
            .activity
            .funnel_admission(Some(&client.id), activity::Status::Success);
    }
    let accepted = event_log::required_async("MCP_HTTP_EVENT=auth.accepted".into()).await;
    if !accepted {
        return simple(StatusCode::SERVICE_UNAVAILABLE, "Audit unavailable");
    }
    let session_header = one(request.headers(), "Mcp-Session-Id").map(str::to_owned);
    if request.headers().contains_key("Mcp-Session-Id") && session_header.is_none() {
        return simple(StatusCode::BAD_REQUEST, "Invalid MCP session header");
    }
    #[cfg(target_os = "linux")]
    if let Some(id) = mcp_gateway::http_common::oauth::goal_events_id(request.uri().path()) {
        let Some((identity, bearer)) = oauth_identity.as_ref().zip(bearer) else {
            return simple(StatusCode::UNAUTHORIZED, "Unauthorized");
        };
        if identity.mode != ConnectionMode::Standard
            || permit_tool(Tool::GoalGet, client, &state, &settings, true, now, true).is_err()
            || ["x-csrf-token", "cookie", "veyl-goal-id", "mcp-session-id", "sec-fetch-site"]
                .iter().any(|name| request.headers().contains_key(*name))
        {
            return simple(StatusCode::FORBIDDEN, "Goal events unavailable");
        }
        let Some(query) = crate::goals::chronological::Query::parse(
            request.uri().query().unwrap_or_default(), Some(id)) else {
            return simple(StatusCode::BAD_REQUEST, "Invalid goal event query");
        };
        let owner = dashboard::event_stream::OwnerStream {
            identity: identity.clone(), bearer, client: client.id.clone(),
            workspace: client.root.clone(), session_id: None, session_scope,
        };
        return dashboard::event_stream::chronology(&state, &request, query,
            dashboard::event_stream::Scope::Owner(Arc::new(owner)), false).await;
    }
    if request.method() == Method::DELETE {
        let Some(session_id) = session_header else {
            return simple(StatusCode::BAD_REQUEST, "MCP session required");
        };
        let mut sessions = state.sessions.lock().await;
        let Some(existing) = sessions.get(&session_id) else {
            return simple(StatusCode::NOT_FOUND, "Unknown MCP session");
        };
        if !existing.belongs_to(&client.id, &session_scope) {
            return simple(StatusCode::FORBIDDEN, "Session access denied");
        }
        sessions.remove(&session_id);
        #[cfg(target_os = "linux")]
        state.activity.close_session(&session_id);
        return simple(StatusCode::NO_CONTENT, "");
    }
    #[cfg(target_os = "linux")]
    if request.method() == Method::GET
        && let Some(identity) = oauth_identity.as_ref()
        && request.headers().contains_key("Veyl-Goal-Id")
    {
        if identity.mode != ConnectionMode::Standard
            || permit_tool(Tool::GoalGet, client, &state, &settings, true, now, true).is_err()
        {
            return simple(StatusCode::FORBIDDEN, "Goal events unavailable");
        }
        let Some(session_id) = session_header else {
            return simple(StatusCode::BAD_REQUEST, "MCP session required");
        };
        {
            let sessions = state.sessions.lock().await;
            let Some(existing) = sessions.get(&session_id).filter(|session| session.is_live()) else {
                return simple(StatusCode::NOT_FOUND, "Unknown MCP session");
            };
            if !existing.belongs_to(&client.id, &session_scope) {
                return simple(StatusCode::FORBIDDEN, "Session access denied");
            }
        }
        let Some(bearer) = bearer else {
            return simple(StatusCode::UNAUTHORIZED, "Unauthorized");
        };
        return dashboard::event_stream::prepare_owner(
            &state,
            &request,
            dashboard::event_stream::OwnerStream {
                identity: identity.clone(),
                bearer,
                client: client.id.clone(),
                workspace: client.root.clone(),
                session_id: Some(session_id),
                session_scope,
            },
        ).await;
    }
    // Even unsupported HTTP methods require Host/Origin validation and
    // bearer admission. GET without SSE is explicitly 405 under MCP 2025-11-25.
    if request.method() != Method::POST {
        return simple(StatusCode::METHOD_NOT_ALLOWED, "Only POST is supported");
    }
    if !one(request.headers(), "content-type").is_some_and(|v| {
        mcp_gateway::http_common::oauth_http::oauth_content_type(v, "application/json")
    }) {
        return simple(StatusCode::UNSUPPORTED_MEDIA_TYPE, "JSON required");
    }
    #[cfg(target_os = "linux")]
    let mut evidence = if client.automatic_project_checkpoints {
        provider_turn::Evidence::parse(request.headers())
    } else {
        None
    };
    #[cfg(target_os = "linux")]
    let trace = request.extensions().get::<TraceId>().copied();
    #[cfg(target_os = "linux")]
    if let Some(id) = trace {
        id.record("mcp", "read_body");
    }
    let body = match tokio::time::timeout(HTTP_TIMEOUT, bounded_body(request.into_body(), MAX_BODY))
        .await
    {
        Ok(Ok(body)) => body,
        Ok(Err(StatusCode::PAYLOAD_TOO_LARGE)) => {
            return simple(StatusCode::PAYLOAD_TOO_LARGE, "Request too large");
        }
        _ => return simple(StatusCode::BAD_REQUEST, "Invalid request body"),
    };
    #[cfg(target_os = "linux")]
    if let Some(evidence) = &mut evidence {
        evidence.bind_body(&body);
    }
    let payload: Value = match serde_json::from_slice(&body) {
        Ok(value @ Value::Object(_)) => value,
        _ => return simple(StatusCode::BAD_REQUEST, "Malformed JSON-RPC request"),
    };
    let method = payload.get("method").and_then(Value::as_str);
    #[cfg(target_os = "linux")]
    if let Some(id) = trace {
        id.record(
            "mcp",
            match method {
                Some("initialize") => "initialize",
                Some("tools/list") => "tools_list",
                Some("tools/call") => "tools_call",
                Some("notifications/initialized" | "notifications/cancelled") => "notification",
                _ => "other",
            },
        );
    }
    if marker {
        match method {
            Some("initialize") => {
                event_log::optional("MCP_HTTP_EVENT=funnel.rpc_initialize".into());
            }
            Some("tools/list") => {
                event_log::optional("MCP_HTTP_EVENT=funnel.rpc_tools_list".into());
            }
            _ => {}
        }
    }

    if method == Some("initialize") {
        if let Some(ref existing_id) = session_header {
            let mut sessions = state.sessions.lock().await;
            if sessions
                .get(existing_id)
                .is_some_and(|existing| existing.belongs_to(&client.id, &session_scope))
            {
                sessions.remove(existing_id);
                #[cfg(target_os = "linux")]
                state.activity.close_session(existing_id);
            }
        }
        let Ok(files) = FileAccess::new(&client.root) else {
            return simple(StatusCode::SERVICE_UNAVAILABLE, "Client root unavailable");
        };
        let mut protocol = Protocol::new(files);
        let Some(reply) = protocol.dispatch(payload) else {
            return simple(StatusCode::BAD_REQUEST, "Invalid initialization");
        };
        if reply.get("result").is_none() {
            return json_response(StatusCode::OK, reply, None);
        }
        let mut sessions = state.sessions.lock().await;
        if sessions.len() >= MAX_SESSIONS {
            reclaim_sessions(&state, &mut sessions);
            if sessions.len() >= MAX_SESSIONS {
                return simple(StatusCode::SERVICE_UNAVAILABLE, "Session capacity reached");
            }
        }
        let wake_expiry = sessions.is_empty();
        let Ok(id) = random_id::<24>() else {
            return simple(StatusCode::SERVICE_UNAVAILABLE, "Session unavailable");
        };
        if sessions.contains_key(&id) {
            return simple(StatusCode::SERVICE_UNAVAILABLE, "Session unavailable");
        }
        #[cfg(target_os = "linux")]
        let binding =
            if client.automatic_project_checkpoints && !client.provider_turn_keys.is_empty() {
                provider_turn::binding(client, &settings, &session_scope, &id)
            } else {
                None
            };
        #[cfg(target_os = "linux")]
        if !state.activity.open_session(&id) {
            return simple(
                StatusCode::SERVICE_UNAVAILABLE,
                "Session activity unavailable",
            );
        }
        sessions.insert(
            id.clone(),
            Session::new(client.id.clone(), session_scope, protocol),
        );
        if wake_expiry {
            state.session_wake.notify_one();
        }
        #[allow(unused_mut)]
        let mut response = json_response(StatusCode::OK, reply, Some(&id));
        #[cfg(target_os = "linux")]
        if let Some(binding) = binding
            && let Ok(value) = HeaderValue::from_str(&provider_turn::challenge(&binding))
        {
            response
                .headers_mut()
                .insert(provider_turn::BINDING_HEADER, value);
        }
        return response;
    }

    let Some(session_id) = session_header else {
        return simple(StatusCode::BAD_REQUEST, "MCP session required");
    };
    let mut sessions = state.sessions.lock().await;
    let Some(session) = sessions.get_mut(&session_id) else {
        return simple(StatusCode::NOT_FOUND, "Unknown MCP session");
    };
    if !session.belongs_to(&client.id, &session_scope) {
        return simple(StatusCode::FORBIDDEN, "Session access denied");
    }
    if !session.is_live() {
        sessions.remove(&session_id);
        #[cfg(target_os = "linux")]
        state.activity.close_session(&session_id);
        return simple(StatusCode::NOT_FOUND, "Expired MCP session");
    }
    session.touch();

    #[cfg(target_os = "linux")]
    if method == Some("notifications/cancelled")
        && payload.get("id").is_none()
        && payload["jsonrpc"] == "2.0"
    {
        state
            .upstream_requests
            .cancel(&session_id, &payload["params"]["requestId"]);
        if let Some(request) = upstream_requests::request_key(&payload["params"]["requestId"]) {
            let state = Arc::clone(&state);
            let client_id = client.id.clone();
            let transport = session_id.clone();
            drop(sessions);
            let _ = tokio::task::spawn_blocking(move || {
                state
                    .cos_commands
                    .cancel(&client_id, &transport, Some(&request))
            })
            .await;
        }
        return simple(StatusCode::ACCEPTED, "");
    }

    #[cfg(target_os = "linux")]
    if client
        .actions
        .contains(&mcp_gateway::security::policy::Action::CallUpstream)
    {
        extend.store(
            client
                .upstreams
                .extra_response_seconds(&settings.upstreams, &payload),
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    #[cfg(target_os = "linux")]
    if matches!(method, Some("tools/list" | "tools/call")) {
        if payload["params"]["name"].as_str().is_some_and(|name| {
            matches!(
                name,
                "cos_exec_command" | "cos_write_stdin" | "write_stdin" | "exec" | "save_image"
            ) || name == "exec_command" && client.tools.contains(&Tool::CosExecCommand)
        }) {
            extend.fetch_max(35, std::sync::atomic::Ordering::Relaxed);
        }
        // Only authenticated, session-bound calls to granted command tools
        // receive a bounded receipt-response budget. The ordinary body,
        // authentication and non-command deadlines remain unchanged.
        if method == Some("tools/call")
            && let Some(tool) = payload["params"]["name"].as_str().and_then(Tool::parse)
            && client.tools.contains(&tool)
        {
            let args = &payload["params"]["arguments"];
            let extra = if oauth_identity.is_none() {
                match tool {
                    Tool::ExecCommand | Tool::TaskRun => crate::jobs::STATIC_COMMAND_WAIT_MAX,
                    Tool::JobWait => crate::jobs::job_wait_seconds(args.get("timeout_seconds")),
                    Tool::SshProject if settings.ssh_projects.has_client(&client.id) => 15,
                    Tool::SshProjectMutate if settings.ssh_projects.has_writer(&client.id) => 15,
                    Tool::SshProjectJob if settings.ssh_projects.has_job_client(&client.id) => 15,
                    _ => 0,
                }
            } else if payload["jsonrpc"] == "2.0" && payload.get("id").is_some() {
                if matches!(tool, Tool::SshProject | Tool::SshProjectMutate | Tool::SshProjectJob)
                    && client.oauth_ssh_principal.is_some()
                {
                    15
                } else {
                    oauth_command_response_extra(client, tool, args)
                }
            } else {
                0
            };
            extend.fetch_max(extra, std::sync::atomic::Ordering::Relaxed);
        }
        // Tool requests leave protocol phase unchanged. Release session state
        // before waiting on storage, a short command, or crash instrumentation.
        let fast_read = !via_oauth_tunnel
            && !marker
            && method == Some("tools/call")
            && session.protocol.is_ready()
            && !client.automatic_project_checkpoints
            && client.mode == ExecutionMode::Standard
            && client.tools.contains(&Tool::ReadFile)
            && cached_client_index.is_some()
            && payload.get("jsonrpc").and_then(Value::as_str) == Some("2.0")
            && payload
                .get("id")
                .is_some_and(|id| id.is_string() || id.is_i64() || id.is_u64())
            && payload["params"]["name"].as_str() == Some("read_file")
            && payload["params"]["arguments"]
                .as_object()
                .is_some_and(|a| {
                    a.keys().all(|k| k == "path" || k == "format")
                        && a.get("path").and_then(Value::as_str).is_some_and(|p| {
                            !p.is_empty()
                                && !p.starts_with('/')
                                && !p.split('/').any(|part| part == ".." || part == ".")
                        })
                        && match a.get("format") {
                            None => true,
                            Some(Value::String(f)) => f == "text" || f == "json",
                            _ => false,
                        }
                })
            && state
                .admin
                .as_ref()
                .is_none_or(|admin| admin.trace.lock().is_ok_and(|t| !t.is_active()));
        let mut protocol = session.protocol.clone();
        drop(sessions);
        // Blocking work may outlive a disconnected or timed-out RPC. Keep
        // its capacity slot until the actual worker exits.
        let (worker, waited) = match state.tool_workers.clone().try_acquire_owned() {
            Ok(worker) => (worker, false),
            Err(_) => {
                let Ok(Ok(worker)) = tokio::time::timeout(
                    WORKER_QUEUE_TIMEOUT,
                    state.tool_workers.clone().acquire_owned(),
                )
                .await
                else {
                    return simple(StatusCode::SERVICE_UNAVAILABLE, "Tool workers busy");
                };
                (worker, true)
            }
        };
        // The connection cap bounds waiters. A session may have ended while
        // queued; never dispatch against a deleted, expired or foreign session.
        if waited {
            let sessions = state.sessions.lock().await;
            let Some(current) = sessions.get(&session_id) else {
                return simple(StatusCode::NOT_FOUND, "Unknown MCP session");
            };
            if !current.belongs_to(&client.id, &session_scope) {
                return simple(StatusCode::FORBIDDEN, "Session access denied");
            }
            if !current.is_live() {
                return simple(StatusCode::NOT_FOUND, "Expired MCP session");
            }
        }
        let cos_request = payload["params"]["name"].as_str().is_some_and(|name| {
            matches!(
                name,
                "cos_exec_command" | "cos_write_stdin" | "write_stdin" | "exec" | "save_image"
            ) || name == "exec_command"
                && client.tools.contains(&Tool::CosExecCommand)
                && (payload["params"]["arguments"].get("cmd").is_some()
                    || payload["params"]["arguments"].get("cmds").is_some()
                    || !client.tools.contains(&Tool::ExecCommand))
        });
        let request = if method == Some("tools/call")
            && (cos_request
                || client.actions.contains(&Action::CallUpstream)
                    && !client.upstreams.servers.is_empty()
                    && payload["params"]["name"].as_str().is_some_and(|name| {
                        matches!(Tool::parse(name), None | Some(Tool::UpstreamsCall))
                    })) {
            match upstream_requests::request_key(&payload["id"])
                .map(|id| state.upstream_requests.start(&session_id, id))
                .transpose()
            {
                Ok(request) => request,
                Err((code, reason)) => return simple(code, reason),
            }
        } else {
            None
        };
        let upstream_cancellation = request.as_ref().map(upstream_requests::RequestGuard::token);
        *call = if state.admin.is_some() {
            state.activity.start_session(
                &session_id,
                &client.id,
                &payload,
                client.upstreams.activity_label(&payload),
            )
        } else {
            None
        };
        if let (Some(id), Some(call)) = (trace, call.as_ref()) {
            id.activity(call.sequence());
        }
        let trace_key = call.as_ref().map(activity::Call::trace_key);
        let expected_client_id = client.id.clone();
        #[cfg(feature = "test-hooks")]
        if let Some(marker_path) = std::env::var_os("VEYL_TEST_WORKER_HOLD_MARKER") {
            let marker = std::path::PathBuf::from(marker_path);
            let _ = std::fs::write(&marker, b"ready");
            let release = marker.with_extension("release");
            let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
            while !release.exists() && tokio::time::Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
        if fast_read && !waited {
            let audited = event_log::required_async("MCP_HTTP_EVENT=policy.checked".into()).await;
            if let Some(current) = state.policy.try_read_fast()
                && let Some(index) = cached_client_index
                && Arc::ptr_eq(&current, &settings)
                && let Some(cached) = current.clients.get(index)
                && !cached.is_disabled()
                && let now = unix_seconds()
                && now < cached.expires_at
                && cached.id == expected_client_id
            {
                let _worker = worker;
                let response = fast_read_file_dispatch(
                    &mut protocol,
                    payload,
                    &state,
                    cached,
                    &current,
                    audited,
                    now,
                );
                return mcp_json_reply(response, None);
            }
        }
        return match tokio::task::spawn_blocking(move || {
            let _worker = worker;
            let Ok((_admission, current)) = state.policy.read() else {
                return simple(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Authorization state unavailable or restart required",
                );
            };
            let now = unix_seconds();
            let (worker_client, worker_identity) = if !via_oauth_tunnel
                && let Some(index) = cached_client_index
                && Arc::ptr_eq(&current, &settings)
                && let Some(cached) = current.clients.get(index)
                && !cached.is_disabled()
                && now < cached.expires_at
            {
                (ResolvedClient::Borrowed(cached), None)
            } else if via_oauth_tunnel {
                let Some(oauth) = &state.oauth else {
                    return simple(StatusCode::UNAUTHORIZED, "Unauthorized");
                };
                match oauth_identity
                    .as_ref()
                    .and_then(|expected| oauth.admit_family(&current, expected, now))
                    .filter(|(_, identity)| Some(identity) == oauth_identity.as_ref())
                {
                    Some((Some(index), id)) => {
                        let c = match oauth.resolve_client_override(&current, index, Some(&id)) {
                            Ok(Some(c)) => ResolvedClient::Owned(Box::new(c)),
                            Ok(None) => ResolvedClient::Borrowed(&current.clients[index]),
                            Err(msg) => return simple(StatusCode::SERVICE_UNAVAILABLE, msg),
                        };
                        (c, Some(id))
                    }
                    Some((None, id)) => {
                        let c = match oauth.resolve_unified_client(&current, &id, now) {
                            Ok(c) => ResolvedClient::Owned(Box::new(c)),
                            Err(msg) => return simple(StatusCode::SERVICE_UNAVAILABLE, msg),
                        };
                        (c, Some(id))
                    }
                    None => return simple(StatusCode::UNAUTHORIZED, "Unauthorized"),
                }
            } else if marker {
                match funnel::authenticate(&current, proof.as_ref(), now) {
                    Some(index) => (ResolvedClient::Borrowed(&current.clients[index]), None),
                    None => return simple(StatusCode::UNAUTHORIZED, "Unauthorized"),
                }
            } else {
                match authenticate(&current.clients, bearer.as_ref(), now) {
                    Some(index) => (ResolvedClient::Borrowed(&current.clients[index]), None),
                    None => return simple(StatusCode::UNAUTHORIZED, "Unauthorized"),
                }
            };
            if worker_client.id != expected_client_id {
                return simple(StatusCode::FORBIDDEN, "Session access denied");
            }
            if worker_identity.is_some()
                && ![AuditPhase::Intent, AuditPhase::Success]
                    .into_iter()
                    .all(|phase| {
                        state.mutations.record_activity_mode(
                            &worker_client.id,
                            "oauth_worker_admission",
                            worker_client.mode.audit_mode().unwrap_or("standard"),
                            phase,
                        )
                    })
            {
                return simple(StatusCode::SERVICE_UNAVAILABLE, "Audit unavailable");
            }
            let verified = if worker_client.automatic_project_checkpoints {
                provider_turn::binding(&worker_client, &current, &session_scope, &session_id)
                    .and_then(|binding| evidence.as_ref()?.verify(binding, &worker_client, now))
            } else {
                None
            };
            dispatch_tools(
                &mut protocol,
                payload,
                &state,
                &worker_client,
                &current,
                (trace_key, worker_identity.as_ref()),
                upstream_cancellation.as_deref(),
                verified.as_ref(),
                &session_id,
            )
        })
        .await
        {
            Ok(reply) => reply,
            Err(_) => simple(
                StatusCode::SERVICE_UNAVAILABLE,
                "Tool operation unavailable",
            ),
        };
    }
    dispatch_tools(
        &mut session.protocol,
        payload,
        &state,
        client,
        &settings,
        #[cfg(target_os = "linux")]
        (None, None),
        #[cfg(target_os = "linux")]
        None,
        #[cfg(target_os = "linux")]
        None,
        #[cfg(target_os = "linux")]
        &session_id,
    )
}

// One gateway-owned timer, regardless of how many sessions are created or
// deleted. No polling while empty, and no per-session sleeping tasks left
// behind by reconnect churn. Expired sessions never regain access.
fn reclaim_sessions(state: &State, sessions: &mut HashMap<String, Session>) -> Option<Duration> {
    #[cfg(not(target_os = "linux"))]
    let _ = state;
    let mut next = None::<Duration>;
    sessions.retain(|id, session| {
        let remaining = session.idle_remaining();
        if remaining.is_zero() {
            #[cfg(target_os = "linux")]
            state.activity.close_session(id);
            #[cfg(not(target_os = "linux"))]
            let _ = id;
            false
        } else {
            next = Some(next.map_or(remaining, |previous| previous.min(remaining)));
            true
        }
    });
    next
}

fn schedule_session_expiry(state: &Arc<State>) {
    let wake = Arc::clone(&state.session_wake);
    let state = Arc::downgrade(state);
    tokio::spawn(async move {
        loop {
            let next = {
                let Some(state) = state.upgrade() else { return };
                let mut sessions = state.sessions.lock().await;
                reclaim_sessions(&state, &mut sessions)
            };
            match next {
                Some(delay) => {
                    let _ = tokio::time::timeout(delay, wake.notified()).await;
                }
                None => wake.notified().await,
            }
        }
    });
}

// Extra response time is not a command/runtime grant. Allow three seconds
// for contended durable admission/dispatch/publication in addition to the
// existing bounded synchronous wait. Never perform blocking audit checks
// on the async executor; worker re-admission and permit_tool remain the
// authority for execution. The extra is measured against the original
// absolute request deadline, so repeated work cannot renew it.
#[cfg(target_os = "linux")]
fn oauth_command_response_extra(client: &Client, tool: Tool, args: &Value) -> u64 {
    const DISPATCH_SLACK: u64 = 3;
    if !args.is_object() || !client.actions.contains(&tool.action()) {
        return 0;
    }
    let wait = match tool {
        Tool::ExecCommand => crate::jobs::OAUTH_WAIT_MAX,
        Tool::TaskRun => match args.get("wait_seconds") {
            None => crate::jobs::OAUTH_WAIT_MAX,
            Some(value) => match value.as_u64().filter(|v| *v <= crate::jobs::OAUTH_WAIT_MAX) {
                Some(wait) => wait,
                None => return 0,
            },
        },
        Tool::RunCommand
            if client.mode == ExecutionMode::Yolo
                && args.get("profile").is_none()
                && (args.get("argv").is_some() || args.get("command").is_some()) =>
        {
            if !client.tools.contains(&Tool::ExecCommand)
                || !client.actions.contains(&Tool::ExecCommand.action())
            {
                return 0;
            }
            crate::jobs::OAUTH_WAIT_MAX
        }
        Tool::RunCommand
            if args.get("command").is_none()
                && (args.get("profile").and_then(Value::as_str).is_some()
                    || args.get("argv").is_some()) =>
        {
            crate::jobs::SHORT_RESPONSE_WAIT_MAX
        }
        Tool::StartJob | Tool::JobStart => 0,
        Tool::JobWait => match args.get("timeout_seconds").and_then(Value::as_u64) {
            Some(wait) if wait <= crate::jobs::OAUTH_WAIT_MAX => wait,
            _ => return 0,
        },
        _ => return 0,
    };
    DISPATCH_SLACK + wait
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn dispatch_tools(
    protocol: &mut Protocol,
    payload: Value,
    state: &State,
    client: &Client,
    settings: &Configuration,
    #[cfg(target_os = "linux")] (trace_key, oauth_identity): (
        Option<(String, Instant)>,
        Option<&mcp_gateway::http_common::oauth_http::Identity>,
    ),
    #[cfg(target_os = "linux")] upstream_cancellation: Option<&crate::upstream::Cancellation>,
    #[cfg(target_os = "linux")] verified_turn: Option<
        &mcp_gateway::core::provider_turn::VerifiedTurn,
    >,
    #[cfg(target_os = "linux")] transport: &str,
) -> Reply {
    #[cfg(target_os = "linux")]
    let command_request = if payload.get("method").and_then(Value::as_str) == Some("tools/call")
        && (client.automatic_project_checkpoints
            || payload["params"]["name"].as_str().is_some_and(|n| {
                matches!(
                    n,
                    "cos_exec_command"
                        | "cos_write_stdin"
                        | "write_stdin"
                        | "exec"
                        | "exec_command"
                )
            }))
    {
        upstream_requests::request_key(&payload["id"]).filter(|id| id.len() <= 256)
    } else {
        None
    };
    #[cfg(target_os = "linux")]
    let oauth_owner = oauth_identity.map(oauth::job_owner);
    #[cfg(target_os = "linux")]
    let oauth_owner = oauth_owner.as_deref();
    #[cfg(target_os = "linux")]
    let trace = trace_key.filter(|(id, _)| {
        // A continuation brief and its signed cursors are not diagnostic data.
        if payload["params"]["arguments"]
            .get("provider_artifact_sha256")
            .is_some()
            || client.automatic_project_checkpoints
                && payload["params"]["name"] == "project_checkpoint"
            || payload["params"]["name"].as_str().is_some_and(|n| {
                matches!(
                    n,
                    "cos_exec_command" | "cos_write_stdin" | "write_stdin" | "exec" | "save_image"
                ) || Tool::parse(n).is_some_and(Tool::is_cos_session)
                    || n == "exec_command" && client.tools.contains(&Tool::CosExecCommand)
            })
        {
            return false;
        }
        state.admin.as_ref().is_some_and(|admin| {
            admin
                .trace
                .lock()
                .is_ok_and(|mut trace| trace.begin(id, &client.id, &payload))
        })
    });
    #[cfg(not(target_os = "linux"))]
    let _ = settings;
    #[cfg(target_os = "linux")]
    let upstream_outcome = std::cell::Cell::new(None);
    let response = protocol.dispatch_with_tools(
        payload,
        || {
            let audited = audit("policy.checked");
            if !authorized(client, Action::ListTools, state, audited, unix_seconds()) {
                return Vec::new();
            }
            #[cfg(target_os = "linux")]
            if let Some(mode) = client.mode.audit_mode()
                && (!state.mutations.record_activity_mode(
                    &client.id,
                    "tools/list",
                    mode,
                    AuditPhase::Intent,
                ) || !state.mutations.record_activity_mode(
                    &client.id,
                    "tools/list",
                    mode,
                    AuditPhase::Success,
                ))
            {
                return Vec::new();
            }
            let now = unix_seconds();
            // Persistent unified OAuth connections advertise the stable core
            // catalog. Discovery does not grant execution authority.
            let stable = oauth_identity.is_some_and(|id| id.persistent)
                && state.oauth.as_ref().is_some_and(|o| o.unified);
            let timeshift_authorized = oauth_identity
                .is_some_and(|id| id.optional_scopes.timeshift_retention_count.is_some())
                && settings
                    .oauth
                    .as_ref()
                    .is_some_and(|o| o.yolo_timeshift_retention_count.is_some());
            let legacy_patch = permit_tool(Tool::ApplyPatch,client,state,settings,audited,now,oauth_identity.is_some()).is_ok();
            let cos_patch = permit_tool(Tool::CosApplyPatch,client,state,settings,audited,now,oauth_identity.is_some()).is_ok();
            let legacy_exec = permit_tool(Tool::ExecCommand,client,state,settings,audited,now,oauth_identity.is_some()).is_ok();
            let cos_exec = permit_tool(Tool::CosExecCommand,client,state,settings,audited,now,oauth_identity.is_some()).is_ok();
            let mut tools: Vec<_> = Tool::ALL
                .into_iter()
                .filter(|tool| if stable {
                    tool.in_yolo_preset(settings.jobs.is_some(), settings.skills.is_some())
                        || (tool.is_rewind() && timeshift_authorized)
                        || (matches!(*tool, Tool::ViewImage | Tool::CosSaveImage | Tool::SshProject | Tool::SshProjectMutate | Tool::SshProjectJob)
                            && permit_tool(*tool, client, state, settings, audited, now, true).is_ok())
                } else {
                    permit_tool(*tool, client, state, settings, audited, now, oauth_identity.is_some()).is_ok()
                })
                .filter(|tool| *tool!=Tool::CosApplyPatch || !legacy_patch)
                .filter(|tool| *tool!=Tool::CosExecCommand || !legacy_exec)
                .map(|tool| {
                    let mut schema = tool.schema();
                    #[cfg(target_os = "linux")]
                    if tool == Tool::ProjectContext && client.explicit_extra_roots
                        && !client.extra_roots.is_empty()
                    {
                        schema["inputSchema"]["properties"]["discover_projects"] = serde_json::json!({
                            "type": "boolean", "const": true,
                            "description": "List this client's explicitly approved project roots. Supply this argument alone."
                        });
                    }
                    #[cfg(target_os = "linux")]
                    if tool == Tool::ViewImage && oauth_identity.is_none()
                        && client.automatic_project_checkpoints
                        && provider_turn::supported(tool, client)
                        && permit_tool(Tool::ProjectCheckpoint,client,state,settings,audited,now,false).is_ok()
                        && permit_tool(Tool::ReadFile,client,state,settings,audited,now,false).is_ok()
                    {
                        schema["inputSchema"]["properties"]["provider_artifact_sha256"] = serde_json::json!({
                            "type": "string", "pattern": "^[0-9a-f]{64}$",
                            "description": "Retrieve the exact PNG, JPEG or WebP artifact from the approved workspace (512 KiB maximum). Requires this request to be signed by the enrolled provider."
                        });
                    }
                    #[cfg(target_os = "linux")]
                    if tool == Tool::ReadFile {
                        schema["description"] = "Read a UTF-8 file (maximum 65536 bytes). Default format is text; use format=json for an exact JSON-escaped text and byte-count result when the client trims whitespace.".into();
                        schema["inputSchema"]["properties"]["format"] = serde_json::json!({
                            "type": "string", "enum": ["text", "json"], "default": "text",
                            "description": "Return plain text or a JSON object containing text and size_bytes; JSON preserves trailing whitespace through text-only connectors."
                        });
                    }
                    if tool==Tool::CosApplyPatch {
                        schema["name"]="apply_patch".into();
                    }
                    if tool==Tool::CosExecCommand { schema["name"]="exec_command".into(); }
                    if tool==Tool::CosWriteStdin { schema["name"]="write_stdin".into(); }
                    if tool==Tool::ExecCommand && cos_exec {
                        schema["inputSchema"]=serde_json::json!({"type":"object","oneOf":[schema["inputSchema"].clone(),Tool::CosExecCommand.schema()["inputSchema"].clone()]});
                    }
                    if tool==Tool::ApplyPatch && cos_patch {
                        schema["description"]="Apply an exact digest-guarded replacement or a bounded CoS multi-file patch.".into();
                        schema["inputSchema"]=serde_json::json!({"type":"object","oneOf":[schema["inputSchema"].clone(),Tool::CosApplyPatch.schema()["inputSchema"].clone()]});
                    }
                    #[cfg(target_os = "linux")]
                    if tool == Tool::ProjectCheckpoint && client.automatic_project_checkpoints && provider_turn::supported(tool, client) {
                        provider_turn::session_schema(&mut schema);
                    }
                    #[cfg(target_os = "linux")]
                    if oauth_owner.is_some() && tool==Tool::JobWait {
                        schema["inputSchema"]["properties"]["timeout_seconds"]=serde_json::json!({"type":"integer","minimum":0,"maximum":2});
                        schema["inputSchema"]["required"]=serde_json::json!(["job_id","timeout_seconds"]);
                    }
                    #[cfg(target_os = "linux")]
                    if oauth_owner.is_some()
                        && !stable && client.mode != ExecutionMode::Yolo
                        && matches!(tool, Tool::ExecCommand | Tool::TaskRun)
                    {
                        schema["description"]=serde_json::json!("Execute explicitly granted arbitrary code in the offline, writable workspace sandbox. Returns a durable job ID; poll job_status/job_logs for completion.");
                        schema["inputSchema"]["properties"]["cwd"]=serde_json::json!({"type":"string","enum":["."]});
                        if tool==Tool::TaskRun {
                            schema["inputSchema"]["properties"]["ephemeral_worktree"]=serde_json::json!({"type":"boolean","enum":[false]});
                        }
                    }
                    #[cfg(target_os = "linux")]
                    if matches!(tool, Tool::TaskRun | Tool::ProcessStart) {
                        schema["inputSchema"]["properties"]["timeout_seconds"]["maximum"] =
                            serde_json::json!(if stable { 86400 } else { client.job_runtime_limit_seconds });
                    }
                    #[cfg(target_os = "linux")]
                    if stable || client.mode == ExecutionMode::Yolo {
                        let native = match tool {
                            Tool::ExecCommand | Tool::TaskRun => Some("Start a native host-user command or request an attended privileged host job. Use the returned job ID for status, logs and cancellation."),
                            Tool::ProcessStart => Some("Start a native pipe or PTY session using shell, pty, or a configured interactive profile."),
                            _ => None,
                        };
                        if let Some(description) = native {
                            schema["description"] = if stable {
                                match tool {
                                    Tool::ExecCommand | Tool::TaskRun => "Run a supervised command in the current authorized execution mode: native host-user execution in YOLO, explicitly granted workspace sandbox in Standard. Poll the job ID for long-running work.",
                                    _ => "Start a supervised pipe or PTY session when permitted by the current mode.",
                                }.into()
                            } else { description.into() };
                            let properties = &mut schema["inputSchema"]["properties"];
                            properties["timeout_seconds"] = serde_json::json!({
                                "type":"integer", "minimum":1, "maximum":if stable { 86400 } else { client.job_runtime_limit_seconds }
                            });
                            if tool == Tool::ExecCommand {
                                let task = Tool::TaskRun.schema();
                                for key in ["cpu_percent", "memory_bytes", "max_output_bytes"] {
                                    properties[key] = task["inputSchema"]["properties"][key].clone();
                                }
                            }
                            if matches!(tool, Tool::ExecCommand | Tool::TaskRun) {
                                properties["cwd"] = serde_json::json!({
                                    "type":"string", "description":"Host path, absolute or relative to the approved default workspace"
                                });
                            }
                        }
                    }
                    #[cfg(target_os = "linux")]
                    if tool == Tool::TaskRun {
                        let properties = &mut schema["inputSchema"]["properties"];
                        if oauth_owner.is_some() {
                            let wait = crate::jobs::OAUTH_WAIT_MAX;
                            properties["wait_seconds"] = serde_json::json!({
                                "type":"integer", "minimum":0, "maximum":wait, "default":wait
                            });
                            if client.mode != ExecutionMode::Yolo {
                                properties["cwd"] = serde_json::json!({"type":"string","enum":["."]});
                                properties["ephemeral_worktree"] = serde_json::json!({"type":"boolean","const":false,"default":false});
                            }
                        }
                        let limit = client.job_runtime_limit_seconds;
                        let mut timeout = serde_json::json!({"type":"integer", "minimum":1, "maximum":limit});
                        if client.mode == ExecutionMode::Yolo {
                            if let Some(default) = client.native_default_timeout {
                                timeout["default"] = serde_json::json!(default);
                            } else {
                                timeout["description"] = "Omit to use the native policy without a fixed deadline.".into();
                            }
                        } else {
                            timeout["default"] = serde_json::json!(crate::jobs::TASK_TIMEOUT_DEFAULT.min(limit));
                        }
                        properties["timeout_seconds"] = timeout;
                        let native = client.mode == ExecutionMode::Yolo;
                        let cpu = client.job_cpu_percent_limit;
                        let memory = client.job_memory_bytes_limit;
                        let output = client.job_output_limit_bytes as u64;
                        for (name, maximum, default) in [
                            ("cpu_percent", if native && cpu == 0 { 1600 } else { cpu },
                                if native { cpu } else { 100.min(cpu) }),
                            ("memory_bytes", if native && memory == 0 { 16 * 1024 * 1024 * 1024 } else { memory },
                                if native { memory } else { crate::jobs::TASK_MEMORY_DEFAULT.min(memory) }),
                            ("max_output_bytes", output, crate::jobs::TASK_OUTPUT_DEFAULT.min(output)),
                        ] {
                            properties[name]["maximum"] = maximum.into();
                            if default != 0 {
                                properties[name]["default"] = default.into();
                            } else {
                                properties[name]["description"] = "Omit to use the native policy without this resource limit.".into();
                            }
                        }
                    }
                    #[cfg(target_os = "linux")]
                    if client.mode == ExecutionMode::Yolo
                        && matches!(tool, Tool::ExecCommand | Tool::TaskRun)
                        && permit_tool(tool,client,state,settings,audited,now,oauth_identity.is_some()).is_ok()
                    {
                        schema["description"] = "Start a supervised host-user command, or submit explicit argv with privileged=true for local OS authentication and per-command approval. Poll the job ID for status, logs and cancellation.".into();
                        if let Some(input) = schema["inputSchema"].as_object_mut() {
                            // Some connectors import only a fixed object schema.
                            // Dispatch still enforces the exact command form.
                            input.remove("oneOf");
                        }
                        let properties = &mut schema["inputSchema"]["properties"];
                        properties["privileged"] = serde_json::json!({
                            "type": "boolean", "default": false,
                            "description": "Set true to request a locally approved host job. Use argv with an absolute executable under /usr. The working directory is /. Omit command, cmd, cmds, ephemeral_worktree and head_tail. The returned job waits for veyl host-job approve in a local terminal."
                        });
                        properties["argv"]["description"] = "Explicit program and arguments. Supply argv or command. Privileged jobs require argv.".into();
                        properties["command"]["description"] = "Shell command for ordinary host-user execution. Supply command or argv.".into();
                        if crate::jobs::native_sudo_configured() {
                            schema["description"] = "Native YOLO runs commands under the host user's OS sudo policy, without Veyl per-job approval. Use sudo -n in argv or a shell command, or privileged=true with explicit argv. Poll the job ID for status, logs and cancellation.".into();
                            let properties = &mut schema["inputSchema"]["properties"];
                            properties["privileged"]["description"] = "Set true to execute explicit argv via sudo -n using the locally configured OS sudo policy. No Veyl approval prompt; OS denial is returned as a command failure.".into();
                            properties["command"]["description"] = "Native host-user shell command; sudo is available subject to OS policy. Supply command or argv.".into();
                        }
                    }
                    if stable || client.mode == ExecutionMode::Yolo {
                        if matches!(tool, Tool::ReadFile | Tool::ListDirectory | Tool::DirectoryTree | Tool::FileInfo | Tool::SearchFiles | Tool::GitInspect | Tool::ProjectContext | Tool::SystemContext) {
                            schema["inputSchema"]["properties"]["path"]["description"] =
                                serde_json::json!("Workspace-relative path, or an absolute host path in native YOLO mode");
                        }
                        if stable && tool == Tool::SystemInfo {
                            schema["description"] = "Report effective permission mode, approved workspace and authorized core tools. Host diagnostics are included only if authorized.".into();
                        }
                        if tool == Tool::RunCommand {
                            let dynamic = Tool::ExecCommand.schema();
                            for key in ["command", "cwd", "request_id", "timeout_seconds"] {
                                schema["inputSchema"]["properties"][key] =
                                    dynamic["inputSchema"]["properties"][key].clone();
                            }
                            schema["inputSchema"]["properties"]["timeout_seconds"] =
                                serde_json::json!({"type":"integer","minimum":1,"maximum":if stable {86400} else {client.job_runtime_limit_seconds}});
                            // Stable OAuth catalog describes the maximum native
                            // budget; dispatcher still enforces Standard limits.
                            schema["inputSchema"]["properties"]["argv"]["items"]["maxLength"] = serde_json::json!(16384);
                            schema["description"] = "Run a named profile, or in native YOLO execute argv or a shell command as a supervised job. Standard only accepts permitted profiles.".into();
                        }
                        if stable {
                            let description = schema["description"].as_str().unwrap_or_default();
                            schema["description"] = format!("{description} Availability and execution scope depend on current local permissions; use system_info for effective mode.").into();
                        }
                    }
                    schema
                })
                .collect();
            #[cfg(target_os = "linux")]
            if permit_tool(Tool::UpstreamsCall, client, state, settings, audited, now, oauth_identity.is_some()).is_ok()
                && !client.upstreams.servers.is_empty()
            {
                let mode = client.mode.audit_mode().unwrap_or("standard");
                let record = |phase| {
                    state.mutations.record_activity_mode(
                        oauth_owner.unwrap_or(&client.id),
                        "upstream_discovery",
                        mode,
                        phase,
                    )
                };
                if record(AuditPhase::Intent) {
                    let found = settings
                        .upstreams
                        .discover(state.policy.path(), &client.upstreams, oauth_identity.is_none().then(|| crate::upstream::OAuthPrincipal { id: &client.id, digest: client.credential_digest() }));
                    if record(AuditPhase::Success) {
                        tools.extend(found);
                    }
                }
            }
            tools
        },
        |_, name, args| {
          let resolve_tool = |name: &str, args: Option<&Value>| {
            if name=="apply_patch" && client.tools.contains(&Tool::CosApplyPatch)
                && (args.is_some_and(|a|a.get("patch").is_some()) || !client.tools.contains(&Tool::ApplyPatch)) {
                Some(Tool::CosApplyPatch)
            } else if name=="exec_command" && client.tools.contains(&Tool::CosExecCommand)
                && (args.is_some_and(|a|a.get("cmd").is_some() || a.get("cmds").is_some()) || !client.tools.contains(&Tool::ExecCommand)) {
                Some(Tool::CosExecCommand)
            } else {Tool::parse(name)}
          };
          let call_one = |name: &str, args: Option<&Value>, observe: bool| -> Option<Value> {
            let tool = resolve_tool(name, args);
            #[cfg(target_os = "linux")]
            if tool == Some(Tool::ViewImage)
                && args.is_some_and(|a| a.get("provider_artifact_sha256").is_some())
            {
                let Some(verified) = verified_turn.filter(|_| observe && client.automatic_project_checkpoints) else {
                    return Some(tool_text(true, PROVIDER_TURN_UNVERIFIED));
                };
                return Some(provider_turn::dispatch(state,settings,client,verified,Tool::ViewImage,args,unix_seconds(),oauth_identity,transport,command_request.as_deref(),upstream_cancellation));
            }
            // Fenced tools take a separate synchronous, workspace-scoped path.
            // Missing evidence or unsupported mutations never fall through to
            // native, detached job, extension or upstream dispatch.
            #[cfg(target_os = "linux")]
            if client.automatic_project_checkpoints
                && (tool == Some(Tool::CosSaveImage) || !unified_oauth_client(state, oauth_identity.is_some()))
                && !tool.is_some_and(|tool| tool.is_goal() || allowed_without_provider_turn(tool))
            {
                let Some((verified, tool)) = verified_turn.zip(tool) else {
                    return Some(tool_text(true, PROVIDER_TURN_UNVERIFIED));
                };
                return Some(provider_turn::dispatch(state,settings,client,verified,tool,args,unix_seconds(),oauth_identity,transport,command_request.as_deref(),upstream_cancellation));
            }
            let now = unix_seconds();
            let audited = audit("policy.checked");
            let is_oauth = oauth_identity.is_some();
            let permits = |tool| permit_tool(tool, client, state, settings, audited, now, is_oauth);
            #[cfg(target_os = "linux")]
            let signed_read = if observe && client.automatic_project_checkpoints
                && (client.tools.contains(&Tool::CosExecCommand) || client.tools.contains(&Tool::CosCodeMode) || client.tools.contains(&Tool::CosSaveImage) || client.tools.iter().any(|tool| tool.is_cos_session()))
                && let Some((verified, tool)) = verified_turn.zip(tool)
                && allowed_without_provider_turn(tool) && permits(tool).is_ok()
            {
                match provider_turn::observe_signed_read(state,settings,client,verified,transport,args) {
                    Ok(lease) => lease,
                    Err(denied) => return Some(denied),
                }
            } else { None };
            #[cfg(not(target_os = "linux"))]
            let _ = observe;
            let result = (|| {
            let stable = oauth_identity.is_some_and(|id| id.persistent)
                && state.oauth.as_ref().is_some_and(|o| o.unified);
            if stable && tool == Some(Tool::SystemInfo) {
                if args.is_some_and(|a| !a.as_object().is_some_and(serde_json::Map::is_empty))
                    || !authorized(client, Action::ListTools, state, audited, now)
                    || !state.mutations.record_activity_mode(oauth_owner.unwrap_or(&client.id), name, client.mode.audit_mode().unwrap_or("standard"), AuditPhase::Intent)
                {
                    return Some(tool_text(true, "Connection information unavailable"));
                }
                let mut allowed: Vec<_> = Tool::ALL.into_iter()
                    .filter(|t| *t == Tool::SystemInfo || permits(*t).is_ok()).map(|t| t.name()).collect();
                allowed.sort_unstable();
                let mut info = if permits(Tool::SystemInfo).is_ok() {
                    crate::inspection::system(client.mutation_root.as_ref())
                } else {
                    serde_json::json!({})
                };
                if let Some(authority) = info.get_mut("execution_authority") {
                    authority["privileged_host_job_requests_authorized"] =
                        (client.mode == ExecutionMode::Yolo
                            && [Tool::ExecCommand,Tool::TaskRun].into_iter().any(|tool| permits(tool).is_ok())).into();
                }
                info["effective_mode"] = client.mode.public_label().into();
                info["workspace"] = serde_json::json!(client.root);
                info["authorized_tools"] = serde_json::json!(allowed);
                info["persistent_connection"] = true.into();
                if let Some((_, profiles)) = settings.jobs.as_ref()
                    && permits(Tool::JobStart).is_ok()
                {
                    let (safe, _) = profiles.unified_oauth_summary(
                        state.oauth.as_ref().is_some_and(|o| o.workspace_interactive));
                    info["standard_job_profiles"] = serde_json::json!(
                        safe.as_object().map(|p| p.keys().collect::<Vec<_>>()).unwrap_or_default());
                }
                if !state.mutations.record_activity_mode(oauth_owner.unwrap_or(&client.id), name, client.mode.audit_mode().unwrap_or("standard"), AuditPhase::Success) {
                    return Some(tool_text(true, "Audit outcome unavailable"));
                }
                return Some(tool_text(false, &info.to_string()));
            }
            // Native alias uses the same supervised execution path and requires
            // both grants. Standard and named profile semantics are unchanged.
            let tool = if tool == Some(Tool::RunCommand)
                && client.mode == ExecutionMode::Yolo
                && args.is_some_and(|a| a.get("profile").is_none() && (a.get("argv").is_some() || a.get("command").is_some()))
            {
                if permits(Tool::RunCommand).is_err() {
                    return Some(tool_text(true, "Not authorized or capability unavailable"));
                }
                Some(Tool::ExecCommand)
            } else { tool };
            #[cfg(target_os = "linux")]
            if tool == Some(Tool::UpstreamsList) {
                if permits(Tool::UpstreamsList).is_err()
                    || args.is_some_and(|value| {
                        !value.as_object().is_some_and(serde_json::Map::is_empty)
                    })
                {
                    return Some(tool_text(
                        true,
                        "Upstream access denied or invalid arguments",
                    ));
                }
                let listing = settings.upstreams.listing(Some(&client.upstreams));
                return Some(tool_text(
                    false,
                    &serde_json::json!({"servers":listing}).to_string(),
                ));
            }
            #[cfg(target_os = "linux")]
            if tool == Some(Tool::UpstreamsCall) || (tool.is_none() && !settings.upstreams.empty())
            {
                if permits(Tool::UpstreamsCall).is_err() {
                    upstream_outcome.set(Some(activity::Outcome::upstream_error("Upstream access denied")));
                    return Some(tool_text(true, "Upstream access denied"));
                }
                let (name, args) = if tool == Some(Tool::UpstreamsCall) {
                    let Some(args) = args
                        .and_then(Value::as_object)
                        .filter(|a| a.keys().all(|k| matches!(k.as_str(), "name" | "arguments")))
                    else {
                        upstream_outcome.set(Some(activity::Outcome::upstream_error("Invalid upstream tool arguments")));
                        return Some(tool_text(true, "Invalid upstream tool arguments"));
                    };
                    let Some(name) = args.get("name").and_then(Value::as_str) else {
                        upstream_outcome.set(Some(activity::Outcome::upstream_error("Expected a namespaced upstream tool name")));
                        return Some(tool_text(true, "Expected a namespaced upstream tool name"));
                    };
                    (name, args.get("arguments"))
                } else {
                    (name, args)
                };
                let mode = client.mode.audit_mode().unwrap_or("standard");
                return Some(
                    settings
                        .upstreams
                        .call(
                            state.policy.path(),
                            &client.upstreams,
                            oauth_identity.is_none().then(|| crate::upstream::OAuthPrincipal { id: &client.id, digest: client.credential_digest() }),
                            name,
                            args,
                            upstream_cancellation,
                            |tool, intent, successful| {
                                let phase = if intent {
                                    AuditPhase::Intent
                                } else if successful {
                                    AuditPhase::Success
                                } else {
                                    AuditPhase::Failure
                                };
                                state
                                    .mutations
                                    .record_activity_mode(oauth_owner.unwrap_or(&client.id), tool, mode, phase)
                            },
                        )
                        .map(|value| {
                            if value["isError"] == true {
                                upstream_outcome.set(Some(activity::Outcome::upstream_error("Provider reported an error; inspect its result")));
                            }
                            value
                        })
                        .unwrap_or_else(|reason| {
                            upstream_outcome.set(Some(activity::Outcome::upstream_error(reason)));
                            tool_text(true, reason)
                        }),
                );
            }
            if let Err(reason) = tool.ok_or("Unknown tool").and_then(permits) {
                #[cfg(target_os = "linux")]
                if let Some(mode) = client.mode.audit_mode() {
                    // Known names come from the tool registry. Never journal
                    // the caller's arbitrary text for an unknown tool.
                    let name = if tool.is_some() { name } else { "unknown_tool" };
                    if state.mutations.record_activity_mode(
                        &client.id,
                        name,
                        mode,
                        AuditPhase::Intent,
                    ) {
                        let _ = state.mutations.record_activity_mode(
                            &client.id,
                            name,
                            mode,
                            AuditPhase::Failure,
                        );
                    }
                }
                return tool.map(|_| tool_text(true, reason));
            }
            let tool = tool?;
            #[cfg(target_os = "linux")]
            if matches!(tool,Tool::CosExecCommand|Tool::CosWriteStdin) {
                return Some(cos_command(state,settings,client,tool,args,
                    crate::jobs::cos_exec::Owner{client:client.id.clone(),transport:transport.to_owned(),
                        turn:None,fence_owner:None,revision:settings.digest},
                    command_request.as_deref(),None,upstream_cancellation));
            }
            #[cfg(target_os = "linux")]
            if tool==Tool::CosApplyPatch {
                let Some(root)=client.mutation_root.as_ref().and_then(|r|r.strict_alias_scope().ok()) else {
                    return Some(tool_text(true,"Patch workspace unavailable"));
                };
                let allowed=|relative:&str| {
                    let path=root.path().join(relative);
                    !crate::protected_paths::denies_host_path(&path,state.policy.path(),settings,false)
                        && !settings.oauth.as_ref().is_some_and(|o|path.starts_with(&o.state_dir))
                };
                return Some(state.mutations.cos_patch(args,&root,&client.id,now,
                    crate::tools::cos_patch::Permissions{
                        read:permits(Tool::ReadFile).is_ok(),edit:permits(Tool::EditFile).is_ok(),write:permits(Tool::WriteFile).is_ok()
                    },&allowed,None));
            }
            #[cfg(target_os = "linux")]
            if matches!(tool, Tool::CosRead | Tool::CosFind) {
                let record = |phase| state.mutations.record_activity_mode(&client.id,name,"standard",phase);
                if !record(AuditPhase::Intent) {
                    return Some(tool_text(true,"Audit intent unavailable"));
                }
                let result = crate::tools::cos_read::call(tool,args,client.mutation_root.as_ref(),
                    crate::tools::cos_read::Permissions {
                        read: permits(Tool::ReadFile).is_ok(),
                        browse: permits(Tool::ListDirectory).is_ok(),
                        metadata: permits(Tool::FileInfo).is_ok(),
                        image: permits(Tool::ViewImage).is_ok(),
                    }, |path| !crate::protected_paths::denies_host_path(path,state.policy.path(),settings,true)
                        && !settings.oauth.as_ref().is_some_and(|o| path.starts_with(&o.state_dir)));
                let phase = if result["isError"] == true { AuditPhase::Failure } else { AuditPhase::Success };
                return Some(if record(phase) { result } else { tool_text(true,"Audit outcome unavailable") });
            }
            #[cfg(target_os = "linux")]
            if tool == Tool::ProjectCheckpoint {
                let action = args.and_then(|a| a.get("action")).and_then(Value::as_str);
                if permits(Tool::ReadFile).is_err()
                    || matches!(action,Some("restore"|"recover_delete"|"prune_dirs"|"restore_tree"|"recover_batch_delete"|"reconstruct_subtree"|"recover_reconstruction"|"undo_reconstruction")) && (permits(Tool::RewindRestore).is_err() || permits(Tool::WriteFile).is_err())
                    || action == Some("clear") && permits(Tool::RewindClear).is_err()
                {
                    return Some(tool_text(true, "Project checkpoint requires explicit file and rewind grants"));
                }
                let Some(root) = client.mutation_root.as_ref().and_then(|root| root.strict_alias_scope().ok()) else {
                    return Some(tool_text(true, "Project checkpoint workspace unavailable"));
                };
                return Some(state.mutations.project_checkpoint(
                    args, &root, &client.id, now, |relative| {
                        let path = root.path().join(relative);
                        !crate::protected_paths::denies_host_path(&path, state.policy.path(), settings, false)
                            && !settings.oauth.as_ref().is_some_and(|o| path.starts_with(&o.state_dir))
                    },
                ));
            }
            #[cfg(target_os = "linux")]
            if tool == Tool::ViewImage {
                let record=|phase|state.mutations.record_activity_mode(oauth_owner.unwrap_or(&client.id),name,"standard",phase);
                if !record(AuditPhase::Intent) {
                    return Some(tool_text(true,"Image audit unavailable"));
                }
                let result=client_file_tool(state,settings,client,tool,args,now)
                    .unwrap_or_else(||tool_text(true,"Image outside approved scope or invalid arguments"));
                let phase=if result["isError"]==true {AuditPhase::Failure}else{AuditPhase::Success};
                return Some(if record(phase){result}else{tool_text(true,"Image audit outcome unavailable")});
            }
            #[cfg(target_os = "linux")]
            if tool == Tool::ReviewRun {
                return Some(match crate::goals::review::launch(
                    state.policy.path(),settings,client,state.jobs.as_ref(),
                    args.cloned().unwrap_or_else(||serde_json::json!({})),
                    |id,phase|state.mutations.record_runtime_mode(&client.id,
                        &format!("review_run/{id}"),"standard",phase),
                ){
                    Ok(value)=>tool_text(false,&value.to_string()),
                    Err(error)=>tool_text(true,&error),
                });
            }
            #[cfg(target_os = "linux")]
            if matches!(tool, Tool::SshProject | Tool::SshProjectMutate | Tool::SshProjectJob) {
                let principal = client.ssh_principal();
                let record = |phase| state.mutations.record_runtime_mode(principal, name, "standard", phase);
                let authorized = || oauth_identity.is_none_or(|identity| state.oauth.as_ref()
                    .and_then(|oauth| oauth.admit_family(settings, identity, unix_seconds()))
                    .is_some_and(|(_, current)| current == *identity
                        && current.persistent && current.mode == ConnectionMode::Standard));
                let path = state.policy.path();
                let result = match tool {
                    Tool::SshProject => settings.ssh_projects.call(path, settings, client, args, record, authorized),
                    Tool::SshProjectMutate => settings.ssh_projects.mutate(path, settings, client, args, record, authorized),
                    Tool::SshProjectJob => settings.ssh_projects.job(path, settings, client, args, record, authorized),
                    _ => unreachable!("SSH tool checked before dispatch"),
                };
                return Some(match result {
                    Ok(output) => tool_text(false, &output),
                    Err(error) => tool_text(true, &error),
                });
            }
            #[cfg(target_os = "linux")]
            if tool == Tool::WorkerInbox {
                return Some(match crate::goals::workers::call(
                    state.policy.path(), settings, client,
                    args.cloned().unwrap_or_else(|| serde_json::json!({})),
                    state.jobs.as_ref(),
                    |id, phase| state.mutations.record_runtime_mode(&client.id,
                        &format!("worker_inbox/{id}"), "standard", phase),
                ) {
                    Ok(value) => tool_text(false, &value.to_string()),
                    Err(error) => tool_text(true, &error),
                });
            }
            #[cfg(target_os = "linux")]
            if matches!(tool, Tool::SkillsList | Tool::SkillsRead) {
                let store = settings.skills.as_ref()?;
                let mode = client.mode.audit_mode().unwrap_or("standard");
                if !state
                    .mutations
                    .record_activity_mode(&client.id, name, mode, AuditPhase::Intent)
                {
                    return Some(tool_text(true, "Audit intent unavailable"));
                }
                let reply = store.call(tool, args, &client.skills, client.native_tool_preset);
                let phase = if reply["isError"] == true {
                    AuditPhase::Failure
                } else {
                    AuditPhase::Success
                };
                return Some(
                    if state
                        .mutations
                        .record_activity_mode(&client.id, name, mode, phase)
                    {
                        reply
                    } else {
                        tool_text(true, "Audit outcome unavailable")
                    },
                );
            }
            #[cfg(target_os = "linux")]
            if tool.inspection() || tool == Tool::Remember {
                let mode = client.mode.audit_mode().unwrap_or("standard");
                let audit_client = oauth_owner.unwrap_or(&client.id);
                let record = |phase| {
                    state
                        .mutations
                        .record_activity_mode(audit_client, name, mode, phase)
                };
                if !record(AuditPhase::Intent) {
                    return Some(tool_text(true, "Audit intent unavailable"));
                }
                let result =
                    crate::inspection::run(tool, args, state.policy.path(), settings, client);
                let phase = if result["isError"] == true {
                    AuditPhase::Failure
                } else {
                    AuditPhase::Success
                };
                return Some(if record(phase) {
                    result
                } else {
                    tool_text(true, "Audit outcome unavailable")
                });
            }
            #[cfg(target_os = "linux")]
            if tool.is_git() {
                let mode = client.mode.audit_mode().unwrap_or("standard");
                let audit_client = oauth_owner.unwrap_or(&client.id);
                let record = |phase| {
                    state
                        .mutations
                        .record_activity_mode(audit_client, name, mode, phase)
                };
                if !record(AuditPhase::Intent) {
                    return Some(tool_text(true, "Audit intent unavailable"));
                }
                let result =
                    crate::tools::git::run(tool, args, state.policy.path(), settings, client);
                let phase = if result["isError"] == true {
                    AuditPhase::Failure
                } else {
                    AuditPhase::Success
                };
                return Some(if record(phase) {
                    result
                } else {
                    tool_text(true, "Audit outcome unavailable")
                });
            }
            #[cfg(target_os = "linux")]
            if tool.is_extension() {
                let mode = client.mode.audit_mode().unwrap_or("standard");
                let audit_client = oauth_owner.unwrap_or(&client.id);
                let record = |phase| {
                    state
                        .mutations
                        .record_activity_mode(audit_client, name, mode, phase)
                };
                if !record(AuditPhase::Intent) {
                    return Some(tool_text(true, "Audit intent unavailable"));
                }
                let result = match crate::tools::extensions::run(
                    tool,
                    args,
                    state.policy.path(),
                    settings,
                    client,
                ) {
                    Ok(value) => tool_text(false, &value.to_string()),
                    Err(err) => tool_text(true, &err),
                };
                let phase = if result["isError"] == true {
                    AuditPhase::Failure
                } else {
                    AuditPhase::Success
                };
                return Some(if record(phase) {
                    result
                } else {
                    tool_text(true, "Audit outcome unavailable")
                });
            }
            #[cfg(target_os = "linux")]
            if tool.is_goal() {
                if tool == Tool::GoalUpdate
                    && args.is_some_and(|a| a.get("handoff").is_some_and(|h| !h.is_null()))
                    && permits(Tool::GoalCheckpoint).is_err()
                {
                    return Some(tool_text(true, "Atomic handoff requires the existing goal_checkpoint grant"));
                }
                let owner = oauth_owner.unwrap_or(&client.id);
                let result = crate::goals::execute(
                    state.policy.path(),
                    Some(&crate::goals::Owner { id:owner, workspace:&client.root }),
                    tool,
                    args.cloned().unwrap_or_else(|| serde_json::json!({})),
                    |id, phase| state.mutations.record_activity_mode(
                        owner, &format!("{name}/{id}"), client.mode.audit_mode().unwrap_or("standard"), phase,
                    ),
                    settings.job_state_path(),
                    |owner, job| settings.job_state_path()
                        .is_some_and(|path| crate::jobs::owns_job(path, owner, job)),
                );
                let result = result.and_then(|goal| {
                    if let Some(jobs) = state.jobs.as_ref() {
                        crate::goals::stop_active_runner(jobs, tool, &goal)?;
                    }
                    Ok(goal)
                });
                return Some(match result {
                    Ok(goal) => tool_text(false, &goal.to_string()),
                    Err(error) => tool_text(true, &error),
                });
            }
            #[cfg(target_os = "linux")]
            if (oauth_owner.is_none() || client.mode == ExecutionMode::Yolo)
                && (client.mode.audit_mode().is_some() || tool.process_control())
            {
                return Some(privileged_tool(
                    state,
                    settings,
                    client,
                    oauth_owner,
                    oauth_identity,
                    tool,
                    name,
                    args,
                    now,
                ));
            }
            #[cfg(target_os = "linux")]
            if tool == Tool::ReadFile {
                let read = || client_file_tool(state, settings, client, tool, args, now)
                    .unwrap_or_else(|| tool_text(true, "Operation outside an approved scope"));
                let project_read = client.explicit_extra_roots && !client.extra_roots.is_empty()
                    && args.and_then(|a| a.get("path")).and_then(Value::as_str)
                        .is_some_and(|path| std::path::Path::new(path).is_absolute());
                if !project_read {
                    return Some(read());
                }
                let record = |phase| state.mutations.record_activity_mode(
                    &client.id, "read_file", "standard", phase
                );
                if !record(AuditPhase::Intent) {
                    return Some(tool_text(true, "Project read audit intent unavailable"));
                }
                let result = read();
                let phase = if result["isError"] == false { AuditPhase::Success } else { AuditPhase::Failure };
                return Some(if record(phase) { result } else { tool_text(true, "Project read audit outcome unavailable") });
            }
            #[cfg(not(target_os = "linux"))]
            if tool == Tool::ReadFile {
                let files = FileAccess::new(&client.root);
                return Some(match files {
                    Ok(files) => read_file(&files, args),
                    Err(_) => tool_text(true, "Client root unavailable"),
                });
            }
            if tool.action().is_job() {
                #[cfg(target_os = "linux")]
                if let (Some(jobs), Some(root)) = (state.jobs.as_ref(), client.job_root.as_ref()) {
                    if oauth_identity.is_some() && oauth_owner.is_none() {
                        return Some(tool_text(true,"OAuth job owner unavailable"));
                    }
                    if oauth_owner.is_some() && tool == Tool::JobWait
                        && args.and_then(|a|a.get("timeout_seconds")).and_then(Value::as_u64).is_none_or(|v|v>2) {
                        return Some(tool_text(true,"OAuth job_wait requires timeout_seconds in 0..=2"));
                    }
                    let session = if tool.process_control() {
                        if let Some(identity) = oauth_identity {
                            let Some(oauth) = state.oauth.as_ref().filter(|o| o.workspace_interactive) else {
                                return Some(tool_text(true, "Interactive OAuth sessions are not enabled"));
                            };
                            let Some(state_dir) = oauth.durable_state_dir.as_deref() else {
                                return Some(tool_text(true, "Durable OAuth state unavailable"));
                            };
                            Some(SessionAuthorization {
                                config: state.policy.path(),
                                digest: &settings.digest,
                                expires_at: identity.expires_at.min(client.expires_at),
                                oauth: Some(OAuthSessionAuthorization {
                                    config: state.policy.path(),
                                    state_dir,
                                    oauth_client: &identity.oauth_client,
                                    local_client: &identity.local_client,
                                    family: &identity.family,
                                }),
                            })
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let owner = oauth_owner.unwrap_or(&client.id);
                    if oauth_owner.is_some()
                        && tool.process_control()
                        && !state.mutations.record_activity_mode(owner, name, "standard", AuditPhase::Intent)
                    {
                        return Some(tool_text(true, "Audit intent unavailable"));
                    }
                    let oauth_grant = oauth_identity.and_then(|identity| {
                        state
                            .oauth
                            .as_ref()
                            .and_then(|o| o.durable_state_dir.as_deref())
                            .map(|state_dir| OAuthSessionAuthorization {
                                config: state.policy.path(),
                                state_dir,
                                oauth_client: &identity.oauth_client,
                                local_client: &identity.local_client,
                                family: &identity.family,
                            })
                    });
                    let result = jobs.call(
                        tool,
                        args,
                        owner,
                        root,
                        JobPolicy {
                            scoped_operation: None,
                            goal_binding: None,
                            confined_authority: None,
                            oauth_family:oauth_owner.is_some(),
                            native_authority: None,
                            oauth_bounded_workspace:oauth_owner.is_some() && state.oauth.as_ref().is_some_and(|o| o.bounded_workspace),
                            yolo: false,
                            session,
                            oauth: oauth_grant,
                            full: false,
                            job_runtime_limit_seconds: client.job_runtime_limit_seconds,
                            native_default_timeout: client.native_default_timeout,
                            job_cpu_percent_limit: client.job_cpu_percent_limit,
                            job_memory_bytes_limit: client.job_memory_bytes_limit,
                            job_output_limit_bytes: client.job_output_limit_bytes,
                            job_retention_count: client.job_retention_count,
                            broad: None,
                            workspace_mounts: Some(&client.job_extra_roots),
                        },
                    );
                    if oauth_owner.is_some() && tool.process_control() {
                        let phase = if result["isError"].as_bool() == Some(true) {
                            AuditPhase::Failure
                        } else {
                            AuditPhase::Success
                        };
                        if !state.mutations.record_activity_mode(owner, name, "standard", phase) {
                            return Some(crate::jobs::audit_outcome_failure(args, &result));
                        }
                    }
                    return Some(result);
                }
                return Some(tool_text(true, "Jobs unavailable"));
            }
            #[cfg(target_os = "linux")]
            if tool.is_rewind() || client.explicit_extra_roots && !client.extra_roots.is_empty() {
                return Some(
                    client_file_tool(state, settings, client, tool, args, now)
                        .unwrap_or_else(|| tool_text(true, "Operation outside an approved scope")),
                );
            }
            #[cfg(target_os = "linux")]
            if let Some(root) = client.mutation_root.as_ref() {
                let strict;
                let root=if oauth_identity.is_some() {
                    strict=match root.strict_alias_scope() {
                        Ok(root)=>root,
                        Err(_)=>return Some(tool_text(true,"OAuth workspace identity unavailable")),
                    };
                    &strict
                } else {root};
                return Some(state.mutations.call(
                    tool,
                    args,
                    root,
                    &client.id,
                    now,
                    (client.mode, timeshift_limit(client, settings)),
                ));
            }
            Some(tool_text(true, "Mutation unavailable"))
            })();
            #[cfg(target_os = "linux")]
            return provider_turn::finish_read(signed_read,result);
            #[cfg(not(target_os = "linux"))]
            result
          };
          let invoke = || {
          #[cfg(target_os = "linux")]
          if name == Tool::BatchRead.name() {
              if permit_tool(Tool::BatchRead, client, state, settings, audit("policy.checked"),
                  unix_seconds(), oauth_identity.is_some()).is_err()
              {
                  return Some(tool_text(true, "Batch access denied"));
              }
              let owner = oauth_owner.unwrap_or(&client.id);
              let mode = client.mode.audit_mode().unwrap_or("standard");
              let record = |phase| state.mutations.record_activity_mode(owner, name, mode, phase);
              if !record(AuditPhase::Intent) {
                  return Some(tool_text(true, "Batch audit unavailable"));
              }
              let signed_read = if client.automatic_project_checkpoints
                  && (client.tools.contains(&Tool::CosExecCommand) || client.tools.contains(&Tool::CosCodeMode) || client.tools.contains(&Tool::CosSaveImage) || client.tools.iter().any(|tool| tool.is_cos_session()))
                  && let Some(verified) = verified_turn
              {
                  match provider_turn::observe_signed_read(state,settings,client,verified,transport,args) {
                      Ok(lease) => lease,
                      Err(denied) => { let _=record(AuditPhase::Failure); return Some(denied); }
                  }
              } else { None };
              let result = batch::execute(args, |child, child_args| call_one(child, Some(child_args), false));
              let phase = if result["isError"] == true { AuditPhase::Failure } else { AuditPhase::Success };
              return provider_turn::finish_read(signed_read,Some(if record(phase) { result } else { tool_text(true, "Batch audit outcome unavailable") }));
          }
          call_one(name, args, true)
          };
          #[cfg(target_os = "linux")]
          let event = verified_turn.and_then(|verified| {
              let tool = resolve_tool(name, args)?;
              let now = unix_seconds();
              if permit_tool(tool, client, state, settings, true, now, oauth_identity.is_some()).is_err() {
                  return None;
              }
              let owner = crate::goals::Owner {
                  id: oauth_owner.unwrap_or(&client.id), workspace: &client.root,
              };
              crate::goals::chronological::start(state.policy.path(), &owner,
                  &verified.claims().conversation, &settings.digest, tool).inspect_err(|_| {
                      event_log::optional("Veyl goal tool call event unavailable".into());
                  }).ok().flatten()
          });
          let result = invoke();
          #[cfg(target_os = "linux")]
          if let Some(event) = event {
              let success = result.as_ref().is_some_and(|value| value["isError"] != true
                  && value.get("content").is_some());
              if event.finish(state.policy.path(), success).is_err() {
                  event_log::optional("Veyl goal tool result event unavailable".into());
              }
          }
          result
        },
    );

    #[cfg(target_os = "linux")]
    if let Some((id, started)) = trace
        && let Some(admin) = &state.admin
        && let Ok(mut trace) = admin.trace.lock()
    {
        trace.finish(&id, started, response.as_ref());
    }
    mcp_json_reply(
        response,
        #[cfg(target_os = "linux")]
        upstream_outcome.get(),
    )
}

#[cfg(target_os = "linux")]
fn fast_read_file_dispatch(
    protocol: &mut Protocol,
    payload: Value,
    state: &State,
    client: &Client,
    settings: &Configuration,
    audited: bool,
    now: u64,
) -> Option<Value> {
    protocol.dispatch_with_tools(payload, Vec::new, |_, _, args| {
        if let Err(reason) =
            permit_tool(Tool::ReadFile, client, state, settings, audited, now, false)
        {
            return Some(tool_text(true, reason));
        }
        Some(
            client_file_tool(state, settings, client, Tool::ReadFile, args, now)
                .unwrap_or_else(|| tool_text(true, "Operation outside an approved scope")),
        )
    })
}

fn mcp_json_reply(
    response: Option<Value>,
    #[cfg(target_os = "linux")] upstream_outcome: Option<activity::Outcome>,
) -> Reply {
    match response {
        None => simple(StatusCode::ACCEPTED, ""),
        Some(response) => {
            #[cfg(target_os = "linux")]
            let outcome =
                if response.get("error").is_some() || response["result"]["isError"] == true {
                    upstream_outcome.unwrap_or(activity::Outcome::plain(activity::Status::Failure))
                } else {
                    activity::Outcome::plain(activity::Status::Success)
                };
            let reply = json_response(StatusCode::OK, response, None);
            #[cfg(target_os = "linux")]
            {
                let mut reply = reply;
                reply.extensions_mut().insert(outcome);
                reply
            }
            #[cfg(not(target_os = "linux"))]
            reply
        }
    }
}

#[cfg(target_os = "linux")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn privileged_tool(
    state: &State,
    settings: &Configuration,
    client: &Client,
    oauth_owner: Option<&str>,
    oauth_identity: Option<&mcp_gateway::http_common::oauth_http::Identity>,
    tool: Tool,
    name: &str,
    args: Option<&Value>,
    now: u64,
) -> Value {
    let mode = client.mode.audit_mode().unwrap_or("standard");
    let full = client.mode == ExecutionMode::Yolo;
    let owner = oauth_owner.unwrap_or(&client.id);
    if !state
        .mutations
        .record_activity_mode(owner, name, mode, AuditPhase::Intent)
    {
        return tool_text(true, "Audit intent unavailable");
    }
    let result = if tool.action().is_job() {
        if oauth_owner.is_some()
            && tool == Tool::JobWait
            && args
                .and_then(|a| a.get("timeout_seconds"))
                .and_then(Value::as_u64)
                .is_none_or(|v| v > 2)
        {
            tool_text(true, "OAuth job_wait requires timeout_seconds in 0..=2")
        } else {
            match (state.jobs.as_ref(), client.job_root.as_ref()) {
                (Some(jobs), Some(root)) => {
                    let oauth_grant = oauth_identity.and_then(|identity| {
                        state
                            .oauth
                            .as_ref()
                            .and_then(|o| o.durable_state_dir.as_deref())
                            .map(|state_dir| OAuthSessionAuthorization {
                                config: state.policy.path(),
                                state_dir,
                                oauth_client: &identity.oauth_client,
                                local_client: &identity.local_client,
                                family: &identity.family,
                            })
                    });
                    jobs.call(
                        tool,
                        args,
                        owner,
                        root,
                        JobPolicy {
                            scoped_operation: None,
                            goal_binding: None,
                            confined_authority: None,
                            native_authority: if full && oauth_grant.is_none() {
                                client
                                    .yolo_revision
                                    .as_deref()
                                    .map(|revision| (state.policy.path(), revision))
                            } else {
                                None
                            },

                            oauth_family: oauth_owner.is_some(),
                            oauth_bounded_workspace: false,
                            yolo: client.mode.audit_mode().is_some() && !full,
                            session: tool.process_control().then_some(SessionAuthorization {
                                config: state.policy.path(),
                                digest: &settings.digest,
                                expires_at: oauth_identity.map_or(client.expires_at, |id| {
                                    id.expires_at.min(client.expires_at)
                                }),
                                oauth: oauth_grant,
                            }),
                            oauth: oauth_grant,
                            full,
                            job_runtime_limit_seconds: client.job_runtime_limit_seconds,
                            native_default_timeout: client.native_default_timeout,
                            job_cpu_percent_limit: client.job_cpu_percent_limit,
                            job_memory_bytes_limit: client.job_memory_bytes_limit,
                            job_output_limit_bytes: client.job_output_limit_bytes,
                            job_retention_count: client.job_retention_count,
                            broad: None,
                            workspace_mounts: (!full).then_some(&client.job_extra_roots),
                        },
                    )
                }
                _ => tool_text(true, "Jobs unavailable"),
            }
        }
    } else if let Some(result) = oauth_owner
        .and_then(|owner| oauth_timeshift_file(state, settings, client, owner, tool, args, now))
    {
        result
    } else {
        client_file_tool(state, settings, client, tool, args, now).unwrap_or_else(|| {
            tool_text(true, "Operation unavailable or outside an approved scope")
        })
    };

    let phase = if result["isError"].as_bool() == Some(true) {
        AuditPhase::Failure
    } else {
        AuditPhase::Success
    };
    if !state
        .mutations
        .record_activity_mode(owner, name, mode, phase)
    {
        if tool.action().is_job() {
            return crate::jobs::audit_outcome_failure(args, &result);
        }
        return tool_text(
            true,
            "Audit outcome unavailable; operation status uncertain",
        );
    }
    result
}

/// Explicitly enabled OAuth TimeShift covers only native text mutations in the
/// configured OAuth workspace. Use the grant-family owner, never the shared
/// OAuth backing client identifier. Outside-workspace YOLO writes remain
/// unchanged and untracked; rewind never falls back to broad native access.
#[cfg(target_os = "linux")]
fn oauth_timeshift_file(
    state: &State,
    settings: &Configuration,
    client: &Client,
    owner: &str,
    tool: Tool,
    args: Option<&Value>,
    now: u64,
) -> Option<Value> {
    let limit = oauth_timeshift_limit(client, settings)?;
    if !matches!(tool, Tool::WriteFile | Tool::ApplyPatch | Tool::EditFile) && !tool.is_rewind() {
        return None;
    }
    let deny = || {
        Some(tool_text(
            true,
            "TimeShift requires the approved OAuth workspace",
        ))
    };
    let Some(map) = args.and_then(Value::as_object) else {
        return deny();
    };
    if tool == Tool::Rewind && map.get("action").and_then(Value::as_str) == Some("inventory") {
        if settings
            .validate_oauth_timeshift_scope(state.policy.path())
            .is_err()
        {
            return deny();
        }
        let Some(root) = client
            .mutation_root
            .as_ref()
            .and_then(|r| r.strict_alias_scope().ok())
        else {
            return deny();
        };
        return Some(state.mutations.call(
            tool,
            args,
            &root,
            owner,
            now,
            (client.mode, Some(limit)),
        ));
    }
    let Some(path) = map
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
    else {
        return deny();
    };
    let absolute = client.root.join(path);
    let Ok(relative) = absolute.strip_prefix(&client.root) else {
        return if tool.is_rewind() { deny() } else { None };
    };
    if relative.as_os_str().is_empty()
        || path.split('/').any(|p| p == "." || p == "..")
        || !relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        || settings
            .validate_oauth_timeshift_scope(state.policy.path())
            .is_err()
    {
        return deny();
    }
    let Some(relative) = relative.to_str() else {
        return deny();
    };
    let Some(root) = client
        .mutation_root
        .as_ref()
        .and_then(|r| r.strict_alias_scope().ok())
    else {
        return deny();
    };
    let mut map = map.clone();
    map.insert("path".into(), relative.into());
    Some(state.mutations.call(
        tool,
        Some(&Value::Object(map)),
        &root,
        owner,
        now,
        (client.mode, Some(limit)),
    ))
}

#[cfg(target_os = "linux")]
fn oauth_timeshift_limit(client: &Client, settings: &Configuration) -> Option<usize> {
    if client.mode == ExecutionMode::Yolo
        && settings.managed
        && client.tools.contains(&Tool::Rewind)
        && client.tools.contains(&Tool::ReadFile)
    {
        client.oauth_timeshift_retention
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn client_file_tool(
    state: &State,
    settings: &Configuration,
    client: &Client,
    tool: Tool,
    args: Option<&Value>,
    now: u64,
) -> Option<Value> {
    use std::path::{Component, Path};

    if tool == Tool::Rewind
        && args.and_then(|a| a.get("action")).and_then(Value::as_str) == Some("inventory")
    {
        let primary = client.mutation_root.as_ref()?;
        let requested = args
            .and_then(|a| a.get("path"))
            .and_then(Value::as_str)
            .map(Path::new);
        // Preserve explicitly approved extra-root inventory without making it
        // part of the default workspace or granting arbitrary host access.
        let root = match requested {
            Some(path) if path.is_absolute() && !path.starts_with(primary.path()) => {
                if !client.explicit_extra_roots {
                    return None;
                }
                client
                    .extra_roots
                    .iter()
                    .find(|root| path.starts_with(root.path()))?
            }
            _ => primary,
        }
        .strict_alias_scope()
        .ok()?;
        if requested
            .is_some_and(|path| operator::policy_path(state.policy.path(), &root.path().join(path)))
        {
            return None;
        }
        return Some(state.mutations.call(
            tool,
            args,
            &root,
            &client.id,
            now,
            (client.mode, timeshift_limit(client, settings)),
        ));
    }
    let args = args?.as_object()?;
    let raw_path = args.get("path")?.as_str()?;
    let path = Path::new(raw_path);
    let native = client.mode == ExecutionMode::Yolo;
    if !native && raw_path.split('/').any(|part| part == ".." || part == ".") {
        return None;
    }
    let full_root;
    let project_root;
    let absolute;
    let (root, relative) = if native {
        if raw_path.is_empty() || raw_path.ends_with('/') {
            return None;
        }
        absolute = client.root.join(path);
        full_root = crate::tools::MutationRoot::open_host_parent(absolute.parent()?).ok()?;
        (&full_root, Path::new(absolute.file_name()?))
    } else if path.is_absolute() {
        if !(client.explicit_extra_roots && !client.extra_roots.is_empty()) {
            return None;
        }
        let (root, relative) = client
            .mutation_root
            .iter()
            .chain(&client.extra_roots)
            .find_map(|root| {
                path.strip_prefix(root.path())
                    .ok()
                    .map(|relative| (root, relative))
            })?;
        if tool == Tool::ReadFile && root.path() != client.root.as_path() {
            if !crate::inspection::remote_project_allowed(
                root.path(),
                state.policy.path(),
                settings,
            ) || crate::protected_paths::denies_host_path(
                path,
                state.policy.path(),
                settings,
                true,
            ) {
                return None;
            }
            project_root = root.strict_alias_scope().ok()?;
            (&project_root, relative)
        } else {
            (root, relative)
        }
    } else {
        (client.mutation_root.as_ref()?, path)
    };
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let denied_policy = if native {
        let target = root.path().join(relative);
        crate::protected_paths::denies_host_path(
            &target,
            state.policy.path(),
            settings,
            tool == Tool::ReadFile,
        )
    } else {
        state.policy.path().parent().is_some_and(|parent| {
            (root.path().starts_with(parent) || parent.starts_with(root.path()))
                && operator::policy_path(state.policy.path(), &root.path().join(relative))
        })
    };
    if denied_policy {
        return None;
    }
    let relative = relative.to_str()?;
    if tool == Tool::ViewImage {
        if args.len() != 1 {
            return None;
        }
        return Some(
            crate::tools::image_view::view(root, relative)
                .unwrap_or_else(|message| tool_text(true, message)),
        );
    }
    if tool == Tool::ReadFile {
        if args.keys().any(|key| key != "path" && key != "format") {
            return Some(tool_text(true, "Unexpected read_file argument"));
        }
        let json_format = match args.get("format") {
            None => false,
            Some(Value::String(format)) if format == "text" => false,
            Some(Value::String(format)) if format == "json" => true,
            _ => return Some(tool_text(true, "read_file format must be text or json")),
        };
        return Some(match root.read(relative) {
            Ok(content) if json_format => {
                let size_bytes = content.len();
                tool_text(
                    false,
                    &serde_json::json!({
                        "text": content, "size_bytes": size_bytes
                    })
                    .to_string(),
                )
            }
            Ok(content) => tool_text(false, &content),
            Err(message) => tool_text(true, message),
        });
    }
    let mut args = args.clone();
    args.insert("path".into(), relative.into());
    Some(state.mutations.call(
        tool,
        Some(&Value::Object(args)),
        root,
        &client.id,
        now,
        (client.mode, timeshift_limit(client, settings)),
    ))
}

// Deliberate deny-by-default allowlist. New tools must not become implicit
// mutation bypasses merely because their Action is classified as read-only.
#[cfg(target_os = "linux")]
const PROVIDER_TURN_UNVERIFIED: &str = r#"{"code":"PROVIDER_TURN_UNVERIFIED","message":"Trusted provider-turn evidence unavailable; operation denied"}"#;

#[cfg(target_os = "linux")]
type CommandFence<'a> = (
    &'a crate::tools::MutationRoot,
    &'a str,
    &'a str,
    &'a dyn Fn(&str) -> bool,
    u64,
);

#[cfg(target_os = "linux")]
#[allow(clippy::too_many_arguments)]
fn cos_command(
    state: &State,
    settings: &Configuration,
    client: &Client,
    tool: Tool,
    args: Option<&Value>,
    owner: crate::jobs::cos_exec::Owner,
    request: Option<&str>,
    fence: Option<CommandFence<'_>>,
    cancellation: Option<&crate::upstream::Cancellation>,
) -> Value {
    use crate::jobs::cos_exec::{self, Input, Prepared};
    let result = (|| {
        let request = request.ok_or("INVALID_ARGUMENTS")?;
        // Fenced dispatch already holds the same admission gate through
        // durable turn publication and capture.
        let _guard = if fence.is_none() {
            Some(state.cos_commands.admission()?)
        } else {
            None
        };
        if tool == Tool::CosWriteStdin {
            return state
                .cos_commands
                .poll(&owner, Input::parse(args)?, request, cancellation);
        }
        if cancellation.is_some_and(|c| c.check().is_err()) {
            return Err("EXEC_CANCELLED");
        }
        let jobs = state.jobs.as_ref().ok_or("EXEC_UNAVAILABLE")?;
        let root = client.job_root.as_ref().ok_or("PATH_DENIED")?;
        let expires = fence
            .as_ref()
            .map_or(client.expires_at, |f| f.4.min(client.expires_at));
        let prepared = Prepared::parse(
            args,
            root,
            client.job_runtime_limit_seconds,
            client.job_cpu_percent_limit,
            client.job_memory_bytes_limit,
            client.job_output_limit_bytes,
            expires,
        )?;
        if let Some((mutation_root, checkpoint_owner, checkpoint_request, allowed, _)) = fence
            && !state.mutations.capture_command_turn(
                mutation_root,
                &client.id,
                unix_seconds(),
                (checkpoint_owner, checkpoint_request, allowed),
            )
        {
            return Err("PROVIDER_CAPTURE_FAILED");
        }
        state.cos_commands.start(
            jobs,
            prepared,
            owner,
            request,
            state.policy.path(),
            &state.mutations,
            cancellation,
        )
    })();
    let _ = settings;
    result.unwrap_or_else(cos_exec::error)
}

fn allowed_without_provider_turn(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::ReadFile
            | Tool::ViewImage
            | Tool::SearchFiles
            | Tool::CosRead
            | Tool::CosFind
            | Tool::GitInspect
            | Tool::GitStatus
            | Tool::GitDiff
            | Tool::GitLog
            | Tool::SystemInfo
            | Tool::SystemInspect
            | Tool::ProjectContext
            | Tool::SystemContext
            | Tool::LoadPathRules
            | Tool::ChezmoiInspect
            | Tool::ProjectSkillsList
            | Tool::ProjectSkillLoad
            | Tool::ServiceStatus
            | Tool::JobStatus
            | Tool::JobLogs
            | Tool::ListJobs
            | Tool::JobWait
            | Tool::SkillsList
            | Tool::SkillsRead
            | Tool::SkillsValidate
            | Tool::ExtensionsList
            | Tool::ExtensionsInfo
            | Tool::ExtensionsSearch
            | Tool::McpList
            | Tool::McpInfo
            | Tool::McpStatus
            | Tool::UpstreamsList
            | Tool::ListDirectory
            | Tool::DirectoryTree
            | Tool::FileInfo
            | Tool::ShellStatus
            | Tool::GoalGet
            | Tool::GoalList
            | Tool::BatchRead
            | Tool::CancelJob
            | Tool::JobCancel
    )
}

#[cfg(target_os = "linux")]
fn unified_oauth_client(state: &State, is_oauth: bool) -> bool {
    is_oauth && state.oauth.as_ref().is_some_and(|oauth| oauth.unified)
}

fn permit_tool(
    tool: Tool,
    client: &Client,
    state: &State,
    settings: &Configuration,
    audited: bool,
    now: u64,
    is_oauth: bool,
) -> Result<(), &'static str> {
    #[cfg(target_os = "linux")]
    if client.automatic_project_checkpoints
        && (tool == Tool::CosSaveImage || !unified_oauth_client(state, is_oauth))
        && !tool.is_goal()
        && !allowed_without_provider_turn(tool)
        && !provider_turn::supported(tool, client)
    {
        return Err(PROVIDER_TURN_UNVERIFIED);
    }
    permit_tool_grant(tool, client, state, settings, audited, now, is_oauth)
}

fn permit_tool_grant(
    tool: Tool,
    client: &Client,
    state: &State,
    settings: &Configuration,
    audited: bool,
    now: u64,
    is_oauth: bool,
) -> Result<(), &'static str> {
    const DENIED: &str = "Not authorized or capability unavailable";
    if !client.tools.contains(&tool) || !authorized(client, tool.action(), state, audited, now) {
        return Err(DENIED);
    }
    if matches!(
        tool,
        Tool::ProcessInput | Tool::ProcessResize | Tool::ShellStatus | Tool::ShellReset
    ) && (!client.tools.contains(&Tool::ProcessStart)
        || !authorized(client, Action::ProcessStart, state, audited, now))
    {
        return Err(DENIED);
    }
    if tool == Tool::ShellReset && !authorized(client, Action::CancelJob, state, audited, now) {
        return Err(DENIED);
    }
    if matches!(tool, Tool::CosExecCommand | Tool::CosWriteStdin)
        && (!client.tools.contains(&Tool::ReadFile)
            || !client.tools.contains(&Tool::WriteFile)
            || !authorized(client, Action::ReadFile, state, audited, now)
            || !authorized(client, Action::WriteFile, state, audited, now)
            || tool == Tool::CosWriteStdin
                && (!client.tools.contains(&Tool::CosExecCommand)
                    || !authorized(client, Action::RunShortJob, state, audited, now)))
    {
        return Err(DENIED);
    }
    #[cfg(target_os = "linux")]
    if is_oauth
        && state.oauth.as_ref().is_some_and(|oauth| {
            tool.process_control()
                && client.mode != ExecutionMode::Yolo
                && !oauth.workspace_interactive
        })
    {
        return Err(DENIED);
    }
    if tool_available(tool, client, state, settings, is_oauth) {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if matches!(tool.action(), Action::WriteFile | Action::ApplyPatch)
        && !state.mutations.available()
    {
        return Err("Audit intent unavailable");
    }
    Err(DENIED)
}

#[cfg(target_os = "linux")]
fn timeshift_limit(client: &Client, settings: &Configuration) -> Option<usize> {
    (settings.managed
        && client.mode != ExecutionMode::Yolo
        && client.tools.contains(&Tool::Rewind)
        && client.tools.contains(&Tool::ReadFile))
    .then_some(client.timeshift_retention_count)
}

fn tool_available(
    tool: Tool,
    client: &Client,
    state: &State,
    settings: &Configuration,
    is_oauth: bool,
) -> bool {
    if tool == Tool::CosSaveImage {
        #[cfg(target_os = "linux")]
        return settings.managed
            && provider_turn::image_export_granted(client)
            && !state.mutations.read_only()
            && (!is_oauth || state.oauth.as_ref().is_some_and(|oauth| oauth.workspace_edit))
            && tool_available(Tool::ProjectCheckpoint, client, state, settings, false);
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool == Tool::CosCodeMode {
        #[cfg(target_os = "linux")]
        return settings.managed
            && !is_oauth
            && client.automatic_project_checkpoints
            && provider_turn::supported(tool, client)
            && !state.mutations.read_only()
            && client.tools.contains(&Tool::ReadFile)
            && client.tools.contains(&Tool::ProjectCheckpoint)
            && tool_available(Tool::ProjectCheckpoint, client, state, settings, is_oauth);
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool.is_cos_session() {
        #[cfg(target_os = "linux")]
        return settings.managed
            && !is_oauth
            && client.automatic_project_checkpoints
            && provider_turn::supported(tool, client)
            && client.tools.contains(&Tool::ProjectCheckpoint)
            && client.tools.contains(&Tool::ReadFile)
            && tool_available(Tool::ProjectCheckpoint, client, state, settings, is_oauth);
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if matches!(tool, Tool::CosExecCommand | Tool::CosWriteStdin) {
        #[cfg(target_os = "linux")]
        return settings.managed
            && !is_oauth
            && client.mode == ExecutionMode::Standard
            && client.extra_roots.is_empty()
            && client.job_extra_roots.is_empty()
            && client.mutation_root.is_some()
            && client.job_root.is_some()
            && !state.mutations.read_only()
            && state.mutations.available()
            && state.jobs.as_ref().is_some_and(Jobs::cos_launch_available)
            && crate::protected_paths::cos_workspace_allowed(
                &client.root,
                state.policy.path(),
                settings,
            );
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool == Tool::CosApplyPatch {
        #[cfg(target_os = "linux")]
        return settings.managed
            && !is_oauth
            && client.mode == ExecutionMode::Standard
            && client.extra_roots.is_empty()
            && client.job_extra_roots.is_empty()
            && client.mutation_root.is_some()
            && !state.mutations.read_only()
            && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if matches!(tool, Tool::CosRead | Tool::CosFind) {
        #[cfg(target_os = "linux")]
        return settings.managed
            && !is_oauth
            && client.mode == ExecutionMode::Standard
            && client.extra_roots.is_empty()
            && client.job_extra_roots.is_empty()
            && client.mutation_root.is_some()
            && state.mutations.available()
            && if tool == Tool::CosRead {
                [Tool::ReadFile, Tool::ListDirectory, Tool::FileInfo]
                    .iter()
                    .any(|t| client.tools.contains(t))
            } else {
                client.tools.contains(&Tool::SearchFiles)
                    && ![
                        Tool::ExecCommand,
                        Tool::CosExecCommand,
                        Tool::RunCommand,
                        Tool::TaskRun,
                        Tool::StartJob,
                        Tool::JobStart,
                        Tool::ProcessStart,
                    ]
                    .iter()
                    .any(|t| client.tools.contains(t))
            };
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool == Tool::ProjectCheckpoint {
        #[cfg(target_os = "linux")]
        return settings.managed
            && !is_oauth
            && client.mode == ExecutionMode::Standard
            && client.tools.contains(&Tool::ReadFile)
            && client.extra_roots.is_empty()
            && client.job_extra_roots.is_empty()
            && client.mutation_root.is_some()
            && !crate::protected_paths::is_mandatory(state.policy.path(), settings, &client.root)
            && !settings.oauth.as_ref().is_some_and(|o| {
                o.state_dir.starts_with(&client.root) || client.root.starts_with(&o.state_dir)
            })
            && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool == Tool::ViewImage {
        #[cfg(target_os = "linux")]
        return settings.managed
            && client.mode == ExecutionMode::Standard
            && (!is_oauth
                || state.oauth.as_ref().is_some_and(|o| o.unified)
                    && settings.oauth.as_ref().is_some_and(|o| o.workspace_images))
            && client.mutation_root.is_some()
            && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if matches!(tool, Tool::SshProject | Tool::SshProjectMutate | Tool::SshProjectJob) {
        #[cfg(target_os = "linux")]
        return settings.managed
            && (!is_oauth || client.oauth_ssh_principal.is_some())
            && client.mode == ExecutionMode::Standard
            && !client.automatic_project_checkpoints
            && (match tool {
                Tool::SshProject => settings.ssh_projects.has_client(client.ssh_principal()),
                Tool::SshProjectMutate => settings.ssh_projects.has_writer(client.ssh_principal()) && !state.mutations.read_only(),
                Tool::SshProjectJob => settings.ssh_projects.has_job_client(client.ssh_principal()) && !state.mutations.read_only(),
                _ => false,
            })
            && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if matches!(tool, Tool::WorkerInbox | Tool::ReviewRun) {
        #[cfg(target_os = "linux")]
        return settings.managed
            && !is_oauth
            && client.mode == ExecutionMode::Standard
            && client.extra_roots.is_empty()
            && client.job_extra_roots.is_empty()
            && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool == Tool::BatchRead {
        #[cfg(target_os = "linux")]
        return settings.managed && !is_oauth && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool.is_goal() {
        #[cfg(target_os = "linux")]
        return settings.managed && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool.is_rewind() {
        #[cfg(target_os = "linux")]
        return (timeshift_limit(client, settings).is_some()
            || is_oauth
                && state.oauth.as_ref().is_some_and(|o| o.unified)
                && oauth_timeshift_limit(client, settings).is_some())
            && state.mutations.available()
            && (tool == Tool::Rewind || client.tools.contains(&Tool::WriteFile));
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool.process_control() {
        #[cfg(target_os = "linux")]
        return settings.managed
            && client.job_root.is_some()
            && state
                .jobs
                .as_ref()
                .is_some_and(|jobs| jobs.sessions_available(client.mode == ExecutionMode::Yolo))
            && state.mutations.available()
            && (!is_oauth
                || state.oauth.as_ref().is_none_or(|oauth| {
                    client.mode == ExecutionMode::Yolo
                        || (oauth.workspace_interactive
                            && state
                                .jobs
                                .as_ref()
                                .is_some_and(Jobs::oauth_launch_available))
                }));
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if matches!(tool, Tool::SkillsList | Tool::SkillsRead) {
        #[cfg(target_os = "linux")]
        return settings.skills.is_some() && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        {
            let _ = settings;
            return false;
        }
    }
    if matches!(tool, Tool::UpstreamsList | Tool::UpstreamsCall) {
        #[cfg(target_os = "linux")]
        return !settings.upstreams.empty() && state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool.is_extension() {
        #[cfg(target_os = "linux")]
        return state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool.inspection() {
        #[cfg(target_os = "linux")]
        return state.mutations.available();
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool.is_git() {
        #[cfg(target_os = "linux")]
        return state.mutations.available()
            && (client.mutation_root.is_some() || client.mode == ExecutionMode::Yolo);
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    if tool == Tool::ReadFile {
        return true;
    }
    if tool.action().is_job() {
        #[cfg(target_os = "linux")]
        {
            if is_oauth
                && client.mode != ExecutionMode::Yolo
                && matches!(
                    tool,
                    Tool::RunCommand | Tool::JobStart | Tool::ExecCommand | Tool::TaskRun
                )
            {
                return client.job_root.is_some()
                    && state
                        .jobs
                        .as_ref()
                        .is_some_and(Jobs::oauth_launch_available);
            }
            return client.job_root.is_some() && state.jobs.as_ref().is_some_and(Jobs::available);
        }
        #[cfg(not(target_os = "linux"))]
        return false;
    }
    mutation_available(client, &state.mutations)
}

fn authorized(
    client: &Client,
    action: Action,
    state: &State,
    audit_available: bool,
    now: u64,
) -> bool {
    if client.is_disabled() {
        return false;
    }
    let audit_available =
        audit_available && (client.mode.audit_mode().is_none() || state.mutations.available());
    let grant = Grant {
        principal: &client.id,
        root: &client.root,
        actions: &client.actions,
        expires_at_unix_seconds: client.expires_at,
    };
    policy::authorize(&PolicyInput {
        principal: Some(&client.id),
        action,
        requested_root: &client.root,
        grant: Some(&grant),
        mode: client.mode,
        audit_available,
        now_unix_seconds: now,
    })
    .is_ok()
}

fn mutation_available(client: &Client, mutations: &MutationAudit) -> bool {
    #[cfg(target_os = "linux")]
    {
        client.mutation_root.is_some() && mutations.available()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (client, mutations);
        false
    }
}

async fn bounded_body(mut body: Incoming, limit: usize) -> Result<Vec<u8>, StatusCode> {
    let mut data = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| StatusCode::BAD_REQUEST)?;
        if let Ok(chunk) = frame.into_data() {
            if chunk.len() > limit.saturating_sub(data.len()) {
                return Err(StatusCode::PAYLOAD_TOO_LARGE);
            }
            data.extend_from_slice(&chunk);
        }
    }
    Ok(data)
}

fn simple(status: StatusCode, message: &'static str) -> Reply {
    if status == StatusCode::SERVICE_UNAVAILABLE {
        // Fixed labels only: never log an arbitrary error string, token,
        // session ID, command, path or request body.
        let reason = match message {
            "Session capacity reached" => "session_capacity",
            "Tool workers busy" => "tool_worker_capacity",
            "Authorization state unavailable or restart required" => "policy_admission",
            "Gateway audit unavailable" | "Audit unavailable" => "audit_admission",
            "Client root unavailable" => "client_root",
            "Session unavailable" => "session_allocation",
            "Session activity unavailable" => "session_activity",
            "Tool operation unavailable" => "tool_worker_failure",
            _ => "client_resolution_or_policy",
        };
        event_log::optional(format!("<4>MCP_UNAVAILABLE reason={reason}"));
    }
    let mut response = Response::new(Full::new(Bytes::from_static(message.as_bytes())));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

#[cfg(target_os = "linux")]
fn copy_clipboard(text: &str) -> bool {
    use std::process::{Command, Stdio};
    let copy_with = |program: &str, args: &[&str]| -> bool {
        let Ok(mut child) = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take()
            && stdin.write_all(text.as_bytes()).is_err()
        {
            return false;
        }
        child.wait().is_ok_and(|status| status.success())
    };
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && copy_with("wl-copy", &["--trim-newline"]) {
        return true;
    }
    if std::env::var_os("DISPLAY").is_some() {
        return copy_with("xclip", &["-selection", "clipboard", "-in"])
            || copy_with("xsel", &["--clipboard", "--input"]);
    }
    false
}

fn json_response(status: StatusCode, body: Value, session: Option<&str>) -> Reply {
    let bytes = serde_json::to_vec(&body).unwrap_or_default();
    let mut response = Response::new(Full::new(Bytes::from(bytes)));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    if let Some(id) = session
        && let Ok(value) = HeaderValue::from_str(id)
    {
        response.headers_mut().insert("Mcp-Session-Id", value);
    }
    response
}

pub(crate) fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn audit(event: &'static str) -> bool {
    event_log::required(format!("MCP_HTTP_EVENT={event}"))
}
