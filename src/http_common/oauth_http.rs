//! Shared loopback OAuth HTTP preview. No public tunnel activation.
mod diagnostics;
mod durable;
use crate::platform::private_store::Store;
use crate::{
    core::{
        credential::{decode_sha256, token_digest},
        oauth::{
            ApprovedCode, AuthorizationRequest, ConnectionMode, Error, GrantStore, Tokens,
            YoloOptionalScope,
        },
    },
    http_common::{
        bearer_text,
        oauth::{AuthorizationParameters, ClientRegistry, Resource, Route, SCOPE, public_route},
        one,
    },
};
use bytes::Bytes;
use diagnostics::Event;
pub use diagnostics::{
    TraceId, TracedBody, TransportDiagnostics, dropped_output as dropped_diagnostic_output,
};
use durable::{Durable, Transition};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Body, Incoming},
    header,
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use serde::de::{self, MapAccess, Visitor};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt,
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;
use tokio::{net::TcpListener, sync::Semaphore};

pub use durable::{
    active_family_guard, active_family_guard_with_mode, active_goal_owner_guard,
    verify_active_family, verify_active_family_with_mode,
};

type Reply = Response<Full<Bytes>>;
type Fields = BTreeMap<String, String>;
const BODY_LIMIT: usize = 16_384;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const DELIVERY_TTL: Duration = Duration::from_secs(60);
const RECENT_REFRESH_TTL: Duration = Duration::from_secs(15);
const MAX_RECENT_REFRESHES: usize = 64;
const PUBLIC_CONCURRENCY: usize = 64;
const MCP_AUTH_BUDGET: usize = 600;
const ALLOW_CORS_HEADERS: &str =
    "Accept, Authorization, Content-Type, Mcp-Session-Id, Mcp-Protocol-Version";
const MAX_PREFLIGHT_HEADER_BYTES: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FunnelOrigin {
    Absent,
    Same,
    ChatGpt,
    OpenAi,
    Rejected,
}

impl FunnelOrigin {
    fn parse(headers: &header::HeaderMap, authority: &str) -> Self {
        let mut origins = headers.get_all(header::ORIGIN).iter();
        let Some(origin) = origins.next() else {
            return Self::Absent;
        };
        if origins.next().is_some() {
            return Self::Rejected;
        }
        match origin.as_bytes() {
            b"https://chatgpt.com" => Self::ChatGpt,
            b"https://chat.openai.com" => Self::OpenAi,
            value if value.strip_prefix(b"https://") == Some(authority.as_bytes()) => Self::Same,
            _ => Self::Rejected,
        }
    }

    fn allow_header(self) -> Option<header::HeaderValue> {
        match self {
            Self::ChatGpt => Some(header::HeaderValue::from_static("https://chatgpt.com")),
            Self::OpenAi => Some(header::HeaderValue::from_static("https://chat.openai.com")),
            _ => None,
        }
    }
}

fn options_preflight_allowed(headers: &header::HeaderMap) -> bool {
    let mut methods = headers
        .get_all(header::ACCESS_CONTROL_REQUEST_METHOD)
        .iter();
    if !methods.next().is_some_and(|method| method == "POST") || methods.next().is_some() {
        return false;
    }
    let mut requested = headers
        .get_all(header::ACCESS_CONTROL_REQUEST_HEADERS)
        .iter();
    let Some(value) = requested.next() else {
        return true;
    };
    requested.next().is_none()
        && value.len() <= MAX_PREFLIGHT_HEADER_BYTES
        && value.to_str().is_ok_and(|names| {
            names.split(',').all(|name| {
                ALLOW_CORS_HEADERS
                    .split(", ")
                    .any(|allowed| name.trim().eq_ignore_ascii_case(allowed))
            })
        })
}

fn apply_cors_headers(headers: &mut header::HeaderMap, origin: FunnelOrigin, preflight: bool) {
    headers.append(header::VARY, header::HeaderValue::from_static("Origin"));
    if preflight {
        headers.append(
            header::VARY,
            header::HeaderValue::from_static("Access-Control-Request-Method"),
        );
        headers.append(
            header::VARY,
            header::HeaderValue::from_static("Access-Control-Request-Headers"),
        );
    }
    if let Some(value) = origin.allow_header() {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
        headers.insert(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            header::HeaderValue::from_static(
                "Mcp-Session-Id, Mcp-Protocol-Version, WWW-Authenticate",
            ),
        );
    }
}

fn apply_preflight_headers(headers: &mut header::HeaderMap) {
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        header::HeaderValue::from_static("POST"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        header::HeaderValue::from_static(ALLOW_CORS_HEADERS),
    );
}

/// An authenticated OAuth grant family, not native execution authority.
#[derive(Clone)]
pub struct Identity {
    pub local_client: String,
    pub oauth_client: String,
    pub family: [u8; 32],
    pub mode: ConnectionMode,
    pub optional_scopes: YoloOptionalScope,
    pub expires_at: u64,
    pub persistent: bool,
}

pub fn family_job_owner(local_client: &str, oauth_client: &str, family: &[u8; 32]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(
        json!([
            "veyl-oauth-job-owner-v1",
            local_client,
            oauth_client,
            family
        ])
        .to_string()
        .as_bytes(),
    );
    format!("oauth-job-v1-{digest:x}")
}

impl PartialEq for Identity {
    fn eq(&self, other: &Self) -> bool {
        self.local_client == other.local_client
            && self.oauth_client == other.oauth_client
            && self.family == other.family
    }
}

impl Eq for Identity {}

fn identity(state: &mut State, bearer: Option<&str>) -> Option<Identity> {
    if state.failed {
        return None;
    }
    let raw = bearer?.strip_prefix("Bearer ")?;
    let id =
        state
            .grants
            .authenticate(raw, state.registry.resource().resource(), Instant::now())?;
    let family = id.family;
    let registration = state.registry.get(id.oauth_client)?;
    if id.local_client != state.local_client {
        return None;
    }
    let mode = if registration.mode() == ConnectionMode::Yolo && id.mode == ConnectionMode::Yolo {
        ConnectionMode::Yolo
    } else {
        ConnectionMode::Standard
    };
    let expires_at = (SystemTime::now() + id.access_remaining)
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    let result = Identity {
        local_client: id.local_client.into(),
        oauth_client: id.oauth_client.into(),
        family,
        mode,
        optional_scopes: id.optional_scopes.clone(),
        expires_at,
        persistent: id.persistent,
    };
    // Receiving a request bearing the newly rotated access token proves
    // delivery; subsequent replays of its predecessor refresh token revoke.
    state
        .recent_refreshes
        .retain(|_, cached| cached.family != family);
    Some(result)
}

fn identity_for_family(state: &State, expected: &Identity) -> Option<Identity> {
    if state.failed {
        return None;
    }
    let id = state.grants.authenticate_family(
        &expected.family,
        &expected.oauth_client,
        state.registry.resource().resource(),
        Instant::now(),
    )?;
    let registration = state.registry.get(id.oauth_client)?;
    if id.local_client != state.local_client {
        return None;
    }
    let mode = if registration.mode() == ConnectionMode::Yolo && id.mode == ConnectionMode::Yolo {
        ConnectionMode::Yolo
    } else {
        ConnectionMode::Standard
    };
    if mode != expected.mode || id.optional_scopes != &expected.optional_scopes {
        return None;
    }
    let expires_at = (SystemTime::now() + id.access_remaining)
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(Identity {
        local_client: id.local_client.into(),
        oauth_client: id.oauth_client.into(),
        family: id.family,
        mode,
        optional_scopes: id.optional_scopes.clone(),
        expires_at,
        persistent: id.persistent,
    })
}

fn unauthorized(state: &State) -> Reply {
    let mut response = error(StatusCode::UNAUTHORIZED, "invalid_token");
    if let Ok(challenge) = header::HeaderValue::from_str(&state.registry.resource().challenge()) {
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, challenge);
    }
    response
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IngressKind {
    Direct,
    TailscaleFunnel,
    CloudflareTunnel,
}

/// Discrete publication barriers for isolated crash and concurrency fixtures.
#[doc(hidden)]
pub fn global_authorization_test_boundary(_boundary: &str) {
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_GLOBAL_AUTH_BOUNDARY")
        .ok()
        .as_deref()
        == Some(_boundary)
        && let Some(path) = std::env::var_os("VEYL_TEST_GLOBAL_AUTH_MARKER")
    {
        use std::io::Write;
        let path = Path::new(&path);
        // Create once so the queued competing decision cannot pause again.
        if let Ok(mut marker) = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            && marker.write_all(_boundary.as_bytes()).is_ok()
        {
            while !path.with_extension("release").exists() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

#[derive(Clone)]
pub struct Server {
    shared: Arc<Shared>,
    authority: String,
    origin: String,
    local_client: String,
    operator_digest: [u8; 32],
    ingress: IngressKind,
}

// Separate bounded slots for public and operator work. A timed-out HTTP
// future cannot release a slot while its blocking transaction still runs.
// This preserves serialization and commit-before-response without blocking
// the async runtime on disk or on the state mutex.
type PolicyAdmission = dyn Fn() -> Result<Box<dyn Send>, Error> + Send + Sync;

struct Shared {
    policy_admission: Option<Box<PolicyAdmission>>,
    state: Mutex<State>,
    public: Arc<Semaphore>,
    admin: Arc<Semaphore>,
}

impl Shared {
    fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, State>> {
        self.state.lock()
    }
    async fn blocking<T: Send + 'static>(
        &self,
        admin: bool,
        run: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Error> {
        let slots = if admin { &self.admin } else { &self.public };
        let permit = slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Capacity)?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            run()
        })
        .await
        .map_err(|_| Error::Unavailable)
    }
    async fn work<T: Send + 'static>(
        self: &Arc<Self>,
        admin: bool,
        run: impl FnOnce(&mut State) -> T + Send + 'static,
    ) -> Result<T, Error> {
        let shared = self.clone();
        self.blocking(admin, move || {
            let _policy = shared
                .policy_admission
                .as_ref()
                .map(|guard| guard())
                .transpose()
                .inspect_err(|_| {
                    crate::http_common::event_log::optional(
                        "<4>MCP_UNAVAILABLE reason=oauth_policy_admission".into(),
                    );
                })?;
            let mut state = shared.lock().map_err(|_| {
                crate::http_common::event_log::optional(
                    "<4>MCP_UNAVAILABLE reason=oauth_state_lock".into(),
                );
                Error::Unavailable
            })?;
            if !state.clock_valid() {
                crate::http_common::event_log::optional(
                    "<4>MCP_UNAVAILABLE reason=oauth_clock_or_storage".into(),
                );
                return Err(Error::Unavailable);
            }
            Ok(run(&mut state))
        })
        .await?
    }
}

fn apply_global_modes(
    registry: &mut ClientRegistry,
    grants: &mut GrantStore,
    target: ConnectionMode,
    now: Instant,
) -> bool {
    let mut reauth = false;
    for (client, _) in registry.set_all_modes(target) {
        if target == ConnectionMode::Yolo {
            reauth |= grants.elevate_persistent_oauth_client(&client, now);
        } else {
            grants.downgrade_oauth_client(&client);
        }
    }
    reauth
}

impl Server {
    /// Unified runtimes use terminal onboarding and durable connections.
    pub fn with_connection_codes(self) -> Self {
        self.shared
            .lock()
            .expect("new OAuth server")
            .connection_codes = true;
        self
    }

    pub fn with_policy_admission(
        mut self,
        guard: impl Fn() -> Result<Box<dyn Send>, Error> + Send + Sync + 'static,
    ) -> Self {
        Arc::get_mut(&mut self.shared)
            .expect("new OAuth server")
            .policy_admission = Some(Box::new(guard));
        self
    }

    /// The native adapter holds the exclusive policy guard and durable
    /// global marker throughout this update.
    pub fn apply_global_mode(
        &self,
        target: ConnectionMode,
        recovering: bool,
    ) -> Result<bool, String> {
        let mut state = self.shared.lock().map_err(|_| "OAuth state unavailable")?;
        if state.durable.is_none() || !state.connection_codes {
            return Err("Durable OAuth authorization unavailable".into());
        }
        if state.failed {
            if !recovering || target != ConnectionMode::Standard {
                return Err("Durable OAuth authorization unavailable".into());
            }
            let resource = Resource::new(&self.origin)
                .map_err(|_| "Durable OAuth authorization unavailable".to_owned())?;
            let durable = state
                .durable
                .as_mut()
                .ok_or_else(|| "Durable OAuth authorization unavailable".to_owned())?;
            let (mut registry, mut grants) = durable
                .recover_global(resource, &self.local_client)
                .map_err(|_| {
                "Global OAuth publication requires Standard recovery".to_owned()
            })?;
            let now = Instant::now();
            let reauth =
                apply_global_modes(&mut registry, &mut grants, ConnectionMode::Standard, now);
            let epoch = durable
                .begin("global_mode", now)
                .map_err(|_| "Global OAuth publication requires Standard recovery".to_owned())?;
            durable
                .finish(
                    Transition {
                        operation: "global_mode",
                        status: 200,
                        client: None,
                        now,
                        epoch,
                    },
                    &registry,
                    &grants,
                )
                .map_err(|_| "Global OAuth publication requires Standard recovery".to_owned())?;
            state.registry = registry;
            state.grants = grants;
            state.deliveries.clear();
            state.pending_handles.clear();
            state.recent_refreshes.clear();
            state.failed = false;
            return Ok(reauth);
        }
        if !state.clock_valid() {
            return Err("Durable OAuth authorization unavailable".into());
        }
        let mut reauth = false;
        let response = state.transaction("global_mode", None, |s, now| {
            reauth = apply_global_modes(&mut s.registry, &mut s.grants, target, now);
            s.deliveries.clear();
            s.pending_handles.clear();
            s.recent_refreshes.clear();
            json_reply(StatusCode::OK, json!({"ok": true}))
        });
        if response.status() != StatusCode::OK {
            return Err("Global OAuth publication requires Standard recovery".into());
        }
        Ok(reauth)
    }

    /// Reauthorize optional YOLO scopes on a live durable OAuth server while
    /// preserving existing registrations, unrelated grants, and static clients
    /// and never silently widening previously approved token families.
    pub fn reauthorize_policy_scopes(
        &self,
        new_binding: &str,
        max_timeshift: Option<usize>,
        retained_roots: &BTreeMap<String, Value>,
        publish_policy: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let mut state = self.shared.lock().map_err(|_| "OAuth state unavailable")?;
        if state.durable.is_none()
            || !state.connection_codes
            || state.failed
            || !state.clock_valid()
        {
            return Err("Durable OAuth reauthorization unavailable".into());
        }
        let now = Instant::now();
        let epoch = state
            .durable
            .as_mut()
            .expect("checked durable")
            .begin("oauth_scope_rebind", now)
            .map_err(|_| "Cannot publish OAuth scope rebind intent")?;
        if let Err(err) = publish_policy() {
            let state_ref = &mut *state;
            if let Some(durable) = state_ref.durable.as_mut()
                && durable
                    .finish(
                        Transition {
                            operation: "oauth_scope_rebind",
                            status: 409,
                            client: None,
                            now,
                            epoch,
                        },
                        &state_ref.registry,
                        &state_ref.grants,
                    )
                    .is_err()
            {
                state_ref.fail_storage();
            }
            return Err(err);
        }
        state
            .grants
            .clamp_optional_scopes(max_timeshift, retained_roots);
        state.deliveries.clear();
        state.pending_handles.clear();
        state.recent_refreshes.clear();
        let state_ref = &mut *state;
        let finish_ok = state_ref
            .durable
            .as_mut()
            .expect("checked durable")
            .set_binding_and_finish(
                new_binding,
                Transition {
                    operation: "oauth_scope_rebind",
                    status: 200,
                    client: None,
                    now,
                    epoch,
                },
                &state_ref.registry,
                &state_ref.grants,
            );
        if finish_ok.is_err() {
            state_ref.fail_storage();
            return Err("Policy update requires local OAuth scope recovery".into());
        }
        Ok(())
    }

    /// Only the isolated native foreground provider may select this
    /// ingress shape. Proxy metadata never supplies authentication.
    pub fn with_funnel_ingress(mut self) -> Self {
        self.ingress = IngressKind::TailscaleFunnel;
        self
    }

    pub fn with_cloudflare_ingress(mut self) -> Self {
        self.ingress = IngressKind::CloudflareTunnel;
        self
    }
    /// Run native policy/admission work off the HTTP runtime, using the
    /// same bounded worker slots as OAuth requests. The caller must not
    /// hold the OAuth state mutex when calling this.
    pub async fn admission_work<T: Send + 'static>(
        &self,
        admin: bool,
        run: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Error> {
        self.shared.blocking(admin, run).await
    }
    /// Called only by the authenticated local dashboard adapter, after
    /// its own session and CSRF checks. Never wire to the public listener.
    pub fn local_consent(&self, body: &[u8], eligible: bool, native_scope: Value) -> Reply {
        self.local_consent_with_default(
            body,
            eligible,
            native_scope,
            None,
            ConnectionMode::Standard,
        )
    }

    /// Local consent with optional Broad YOLO scope when explicitly supported
    /// by the isolated gateway runtime. Never wire to the public listener.
    pub fn local_consent_with_modes(
        &self,
        body: &[u8],
        eligible: bool,
        native_scope: Value,
        yolo_scope: Option<Value>,
    ) -> Reply {
        self.local_consent_with_default(
            body,
            eligible,
            native_scope,
            yolo_scope,
            ConnectionMode::Standard,
        )
    }

    /// Local consent with an explicit configured default mode for initial
    /// unapproved DCR consent preselection. Never wire to the public listener.
    pub fn local_consent_with_default(
        &self,
        body: &[u8],
        eligible: bool,
        native_scope: Value,
        yolo_scope: Option<Value>,
        default_mode: ConnectionMode,
    ) -> Reply {
        self.local_consent_with_generation(
            body,
            eligible,
            native_scope,
            yolo_scope,
            default_mode,
            None,
        )
    }

    pub fn local_consent_with_generation(
        &self,
        body: &[u8],
        eligible: bool,
        native_scope: Value,
        yolo_scope: Option<Value>,
        default_mode: ConnectionMode,
        generation: Option<&str>,
    ) -> Reply {
        let Ok(mut state) = self.shared.lock() else {
            return oauth_error(Error::Unavailable);
        };
        if !state.clock_valid() {
            return oauth_error(Error::Unavailable);
        }
        if !state.admin_budget.take(30) {
            return oauth_error(Error::Capacity);
        }
        consent(
            &mut state,
            body,
            eligible,
            native_scope,
            yolo_scope.as_ref(),
            default_mode,
            generation,
        )
    }
    pub fn local_client(&self) -> &str {
        &self.local_client
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn authority(&self) -> &str {
        &self.authority
    }

    pub fn authenticate(&self, bearer: Option<&str>) -> Option<Identity> {
        let mut state = self.shared.lock().ok()?;
        if !state.clock_valid() {
            return None;
        }
        identity(&mut state, bearer)
    }

    pub fn authenticate_family(&self, expected: &Identity) -> Option<Identity> {
        let mut state = self.shared.lock().ok()?;
        if !state.clock_valid() {
            return None;
        }
        identity_for_family(&state, expected)
    }

    pub fn operator_matches(&self, verifier: &[u8; 32]) -> bool {
        bool::from(verifier.ct_eq(&self.operator_digest))
    }

    pub async fn handle<F, Fut>(
        &self,
        request: Request<Incoming>,
        admin_authority: Option<&str>,
        native: F,
    ) -> Reply
    where
        F: FnOnce(Request<Incoming>) -> Fut,
        Fut: std::future::Future<Output = Reply>,
    {
        handle(
            request,
            self.shared.clone(),
            admin_authority.unwrap_or(&self.authority),
            admin_authority.is_some(),
            if admin_authority.is_some() {
                IngressKind::Direct
            } else {
                self.ingress
            },
            native,
        )
        .await
    }
}

struct Budget {
    until: Instant,
    count: usize,
}
impl Budget {
    fn new() -> Self {
        Self {
            until: Instant::now(),
            count: 0,
        }
    }
    fn take(&mut self, limit: usize) -> bool {
        let now = Instant::now();
        if now >= self.until {
            self.until = now + Duration::from_secs(10);
            self.count = 0;
        }
        if self.count >= limit {
            return false;
        }
        self.count += 1;
        true
    }
}
enum Decision {
    Approved(ApprovedCode),
    Denied(AuthorizationRequest),
}
impl Decision {
    fn client_id(&self) -> &str {
        match self {
            Self::Approved(code) => code.binding.client_id(),
            Self::Denied(request) => request.binding().client_id(),
        }
    }
    fn callback(self) -> Reply {
        match self {
            Self::Approved(code) => callback(
                code.binding.redirect_uri(),
                code.state.as_deref(),
                Some(&code.code),
            ),
            Self::Denied(request) => {
                callback(request.binding().redirect_uri(), request.state(), None)
            }
        }
    }
}
struct Delivery {
    decision: Decision,
    until: Instant,
}
struct RecentRefresh {
    oauth_client: String,
    resource: String,
    family: [u8; 32],
    new_refresh_digest: [u8; 32],
    access_token: String,
    refresh_token: String,
    expires_in: u64,
    access_until: Instant,
    until: Instant,
}
struct State {
    registry: ClientRegistry,
    grants: GrantStore,
    deliveries: BTreeMap<[u8; 32], Delivery>,
    pending_handles: BTreeMap<[u8; 32], (String, Instant)>,
    recent_refreshes: BTreeMap<[u8; 32], RecentRefresh>,
    connection_codes: bool,
    operator: [u8; 32],
    local_client: String,
    public_budget: Budget,
    mcp_budget: Budget,
    admin_budget: Budget,
    persistence: Option<(Store, Value)>,
    durable: Option<Durable>,
    failed: bool,
}
impl State {
    fn clock_valid(&mut self) -> bool {
        if self.failed {
            return false;
        }
        let now = Instant::now();
        let sync = {
            let grants = &mut self.grants;
            self.durable
                .as_mut()
                .map(|durable| durable.sync_clock(grants, now))
        };
        match sync {
            None => true,
            Some(Ok(suspend)) => {
                if !suspend.is_zero() {
                    self.shift_transient_deadlines(suspend, now);
                }
                true
            }
            Some(Err(_)) => {
                audit("clock_discontinuity");
                crate::http_common::event_log::optional("Veyl OAuth: host clock changed unexpectedly; synchronize the clock and restart Veyl. Existing security checks remain enforced.".into());
                self.fail_storage();
                false
            }
        }
    }

    fn shift_transient_deadlines(&mut self, suspend: Duration, now: Instant) {
        self.deliveries.retain(|_, delivery| {
            let remaining = delivery
                .until
                .saturating_duration_since(now)
                .saturating_sub(suspend);
            if remaining.is_zero() {
                false
            } else {
                delivery.until = now + remaining;
                true
            }
        });
        self.pending_handles.retain(|_, (_, until)| {
            let remaining = until.saturating_duration_since(now).saturating_sub(suspend);
            if remaining.is_zero() {
                false
            } else {
                *until = now + remaining;
                true
            }
        });
        self.recent_refreshes.retain(|_, cached| {
            let remaining = cached
                .until
                .saturating_duration_since(now)
                .saturating_sub(suspend);
            if remaining.is_zero() {
                false
            } else {
                cached.until = now + remaining;
                cached.access_until = now
                    + cached
                        .access_until
                        .saturating_duration_since(now)
                        .saturating_sub(suspend);
                true
            }
        });
    }

    fn transaction(
        &mut self,
        operation: &str,
        client: Option<String>,
        run: impl FnOnce(&mut Self, Instant) -> Reply,
    ) -> Reply {
        if !self.clock_valid() {
            return oauth_error(Error::Unavailable);
        }
        let now = Instant::now();
        let Some(durable) = self.durable.as_mut() else {
            return run(self, now);
        };
        let Ok(epoch) = durable.begin(operation, now) else {
            self.fail_storage();
            return oauth_error(Error::Unavailable);
        };
        let response = run(self, now);
        let transition = Transition {
            operation,
            status: response.status().as_u16(),
            client,
            now,
            epoch,
        };
        let result = self.durable.as_mut().expect("transaction state").finish(
            transition,
            &self.registry,
            &self.grants,
        );
        if result.is_err() {
            self.fail_storage();
            return oauth_error(Error::Unavailable);
        }
        response
    }
    fn prune_deliveries(&mut self, now: Instant) {
        self.deliveries.retain(|_, v| now < v.until);
        self.pending_handles.retain(|_, (_, until)| now < *until);
        self.recent_refreshes.retain(|_, v| now < v.until);
    }

    fn fail_storage(&mut self) {
        self.failed = true;
        self.grants = GrantStore::default();
        self.deliveries.clear();
        self.pending_handles.clear();
        self.recent_refreshes.clear();
        audit("storage_failed");
    }

    fn persist(&mut self) -> Result<(), Error> {
        let Some((store, previous)) = &mut self.persistence else {
            return Ok(());
        };
        let snapshot = self.registry.snapshot();
        let result = (|| -> Result<(), String> {
            if store.read()? != *previous {
                return Err("Registry changed outside preview".into());
            }
            store.write(&snapshot, false)?;
            if store.read()? != snapshot {
                return Err("Registry verification failed".into());
            }
            Ok(())
        })();
        if result.is_err() {
            self.fail_storage();
            return Err(Error::Unavailable);
        }
        *previous = snapshot;
        Ok(())
    }
}

fn reply(status: StatusCode, content_type: &'static str, body: impl Into<Bytes>) -> Reply {
    let mut response = Response::new(Full::new(body.into()));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static(content_type),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    headers.insert("pragma", header::HeaderValue::from_static("no-cache"));
    headers.insert(
        "referrer-policy",
        header::HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        "x-content-type-options",
        header::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        "content-security-policy",
        header::HeaderValue::from_static(
            "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    );
    response
}
fn json_reply(status: StatusCode, value: Value) -> Reply {
    reply(status, "application/json", value.to_string())
}
fn error(status: StatusCode, name: &'static str) -> Reply {
    json_reply(status, json!({"error":name}))
}
fn oauth_error(e: Error) -> Reply {
    match e {
        Error::InvalidRequest => error(StatusCode::BAD_REQUEST, "invalid_request"),
        Error::InvalidGrant => error(StatusCode::BAD_REQUEST, "invalid_grant"),
        Error::Capacity => error(StatusCode::TOO_MANY_REQUESTS, "temporarily_unavailable"),
        Error::Unavailable => error(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable"),
    }
}
fn tokens(t: Tokens) -> Reply {
    json_reply(
        StatusCode::OK,
        json!({"access_token":t.access_token,"token_type":"Bearer",
        "refresh_token":t.refresh_token,"expires_in":t.expires_in,"scope":SCOPE}),
    )
}
fn audit(event: &'static str) {
    // Preview diagnostics only. Never log raw inputs, redirect, handle, or token.
    crate::http_common::event_log::optional(format!("OAUTH_PREVIEW_EVENT={event}"));
}

fn decode_component(raw: &str) -> Option<String> {
    let mut out = Vec::with_capacity(raw.len());
    let mut bytes = raw.bytes();
    while let Some(c) = bytes.next() {
        match c {
            b'+' => out.push(b' '),
            b'%' => {
                let hi = (bytes.next()? as char).to_digit(16)?;
                let lo = (bytes.next()? as char).to_digit(16)?;
                out.push((hi * 16 + lo) as u8);
            }
            c => out.push(c),
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    (!decoded.chars().any(char::is_control)).then_some(decoded)
}
pub fn parse_oauth_form(raw: &[u8]) -> Option<BTreeMap<String, String>> {
    form(raw)
}

fn form(raw: &[u8]) -> Option<Fields> {
    if raw.len() > BODY_LIMIT {
        return None;
    }
    let raw = std::str::from_utf8(raw).ok()?;
    let mut values = Fields::new();
    for pair in raw.split('&') {
        let (k, v) = pair.split_once('=')?;
        let key = decode_component(k)?;
        let value = decode_component(v)?;
        if key.is_empty() || values.len() >= 16 || values.insert(key, value).is_some() {
            return None;
        }
    }
    Some(values)
}
fn field<'a>(fields: &'a Fields, name: &str) -> Option<&'a str> {
    fields.get(name).map(String::as_str)
}
fn allowed(fields: &Fields, names: &[&str]) -> bool {
    fields.keys().all(|key| names.contains(&key.as_str()))
}
pub fn encode_oauth_component(value: &str) -> String {
    encode(value)
}

fn encode(value: &str) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            result.push(byte as char);
        } else {
            let _ = write!(result, "%{byte:02X}");
        }
    }
    result
}
fn callback(redirect: &str, state: Option<&str>, code: Option<&str>) -> Reply {
    let mut location = match code {
        Some(code) => format!("{redirect}?code={}", encode(code)),
        None => format!("{redirect}?error=access_denied"),
    };
    if let Some(state) = state {
        location.push_str("&state=");
        location.push_str(&encode(state));
    }
    let Ok(location) = header::HeaderValue::from_str(&location) else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable");
    };
    let mut response = reply(
        StatusCode::SEE_OTHER,
        "text/plain; charset=utf-8",
        "Authorization complete.",
    );
    response.headers_mut().insert(header::LOCATION, location);
    response
}
fn legacy_waiting(handle: &str) -> Reply {
    // Only validated, generated lowercase hex enters HTML. No script,
    // external assets, redirect supplied by the client, or admin action.
    reply(
        StatusCode::OK,
        "text/html; charset=utf-8",
        format!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Veyl authorization preview</title><h1>Local approval required</h1><p>Inspect and approve this request on the machine running Veyl. This page cannot grant access.</p><code id=\"request\">{handle}</code><p><a href=\"?request={handle}\">Check approval</a></p></html>"
        ),
    )
}

fn waiting(handle: &str, connection_codes: bool) -> Reply {
    if !connection_codes {
        return legacy_waiting(handle);
    }
    let proof = token_digest(handle).expect("only generated handles reach the connection page");
    use std::fmt::Write as _;
    let mut proof_hex = String::with_capacity(64);
    for byte in proof {
        let _ = write!(proof_hex, "{byte:02x}");
    }
    // Only generated lowercase hex enters this document. The script polls
    // with its digest, so the CLI code stays out of continuation URLs.
    let html = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Connect Veyl</title>
<style nonce="{proof_hex}">
:root {{ color-scheme: light dark }}
body {{ font: 1rem/1.55 system-ui, sans-serif; max-width: 34rem; margin: 4rem auto; padding: 0 1rem }}
code {{ overflow-wrap: anywhere; user-select: all }}
button {{ font: inherit; margin-top: .65rem }}
</style></head><body>
<main><h1>Connect Veyl</h1>
<p>Run <code>veyl connect</code> in your local terminal, then paste this connection code.</p>
<p><code id="request">{handle}</code><br><button id="copy" type="button">Copy code</button></p>
<p id="status" role="status">Waiting for the terminal. This page will return you to your app.</p>
<noscript><p><a href="?continue={proof_hex}">Continue after connecting in the terminal</a></p></noscript>
</main>
<script nonce="{proof_hex}">
const poll = "{proof_hex}";
const code = document.getElementById("request");
const status = document.getElementById("status");
document.getElementById("copy").addEventListener("click", async () => {{
    try {{
        await navigator.clipboard.writeText(code.textContent);
        document.getElementById("copy").textContent = "Copied";
    }} catch {{
        const selection = window.getSelection();
        selection.selectAllChildren(code);
    }}
}});
try {{ window.history.replaceState(null, "", "?wait=" + poll); }} catch {{}}
const deadline = Date.now() + 300000;
async function check() {{
    if (Date.now() >= deadline) {{
        status.textContent = "This code expired. Start the connection again in your app.";
        return;
    }}
    try {{
        const response = await fetch("?status=" + poll, {{ cache: "no-store", signal: AbortSignal.timeout(4500) }});
        if (response.status === 200) {{
            window.location.replace("?continue=" + poll);
            return;
        }}
        if (response.status === 400) {{
            status.textContent = "This code is no longer available. Start the connection again in your app.";
            return;
        }}
    }} catch {{
        // Temporary local or network failure can recover on the next poll.
    }}
    window.setTimeout(check, 3000);
}}
window.setTimeout(check, 1000);
</script></body></html>"#
    );
    let mut response = reply(StatusCode::OK, "text/html; charset=utf-8", html);
    let policy = format!(
        "default-src 'none'; script-src 'nonce-{proof_hex}'; style-src 'nonce-{proof_hex}'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        header::HeaderValue::from_str(&policy).expect("valid generated CSP"),
    );
    response
}

// Registration and operator requests are flat objects. Reject repeated
// decoded JSON property names; nested arbitrary objects are never accepted.
struct StrictObject(BTreeMap<String, Value>);
impl<'de> serde::Deserialize<'de> for StrictObject {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor;
        impl<'de> Visitor<'de> for ObjectVisitor {
            type Value = StrictObject;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a unique-key JSON object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut values = BTreeMap::new();
                while let Some((key, value)) = map.next_entry::<String, Value>()? {
                    if values.len() >= 16 || values.insert(key, value).is_some() {
                        return Err(de::Error::custom("invalid object"));
                    }
                }
                Ok(StrictObject(values))
            }
        }
        deserializer.deserialize_map(ObjectVisitor)
    }
}
fn object(body: &[u8]) -> Option<BTreeMap<String, Value>> {
    serde_json::from_slice::<StrictObject>(body)
        .ok()
        .map(|o| o.0)
}

/// CLI input uses the same strict flat JSON parser as the local consent API.
pub fn consent_input(action: &str, body: &[u8]) -> Result<Value, Error> {
    if !matches!(
        action,
        "list" | "inspect" | "approve" | "deny" | "revoke" | "mode"
    ) || body.len() > 8192
    {
        return Err(Error::InvalidRequest);
    }
    let mut fields = object(body).ok_or(Error::InvalidRequest)?;
    if fields.insert("action".into(), json!(action)).is_some() {
        return Err(Error::InvalidRequest);
    }
    Ok(json!(fields))
}
fn strings<'a>(values: &'a BTreeMap<String, Value>, key: &str) -> Option<Vec<&'a str>> {
    values
        .get(key)?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect()
}
fn register(state: &mut State, body: &[u8]) -> Reply {
    let Some(values) = object(body) else {
        return error(StatusCode::BAD_REQUEST, "invalid_client_metadata");
    };
    if !values.keys().all(|k| {
        [
            "client_name",
            "redirect_uris",
            "token_endpoint_auth_method",
            "grant_types",
            "response_types",
            "scope",
        ]
        .contains(&k.as_str())
    }) {
        return error(StatusCode::BAD_REQUEST, "invalid_client_metadata");
    }
    let (Some(redirects), Some(grants), Some(responses), Some(auth)) = (
        strings(&values, "redirect_uris"),
        strings(&values, "grant_types"),
        strings(&values, "response_types"),
        values
            .get("token_endpoint_auth_method")
            .and_then(Value::as_str),
    ) else {
        return error(StatusCode::BAD_REQUEST, "invalid_client_metadata");
    };
    let name = match values.get("client_name") {
        Some(v) => v.as_str(),
        None => Some("Unnamed client"),
    };
    let scope = match values.get("scope") {
        Some(v) => v.as_str(),
        None => Some(SCOPE),
    };
    let (Some(name), Some(scope)) = (name, scope) else {
        return error(StatusCode::BAD_REQUEST, "invalid_client_metadata");
    };
    match state
        .registry
        .register(name, &redirects, auth, &grants, &responses, scope)
    {
        Ok(registration) => {
            let response = registration.response();
            if let Err(e) = state.persist() {
                return oauth_error(e);
            }
            audit("registration");
            json_reply(StatusCode::CREATED, response)
        }
        Err(Error::InvalidRequest) => error(StatusCode::BAD_REQUEST, "invalid_client_metadata"),
        Err(e) => oauth_error(e),
    }
}

fn authorization_followup(state: &mut State, query: &str, now: Instant) -> Option<Reply> {
    let (kind, _) = query.split_once('=')?;
    if !matches!(kind, "request" | "status" | "continue" | "wait") {
        return None;
    }
    let fields = form(query.as_bytes());
    let Some(value) = fields
        .as_ref()
        .filter(|fields| fields.len() == 1)
        .and_then(|fields| field(fields, kind))
    else {
        return Some(oauth_error(Error::InvalidRequest));
    };
    let digest = match kind {
        "request" => token_digest(value),
        "status" | "continue" | "wait" if state.connection_codes => decode_sha256(value).ok(),
        _ => return None,
    };
    let Some(digest) = digest else {
        return Some(oauth_error(Error::InvalidRequest));
    };
    state.prune_deliveries(now);
    let ready = state.deliveries.contains_key(&digest);
    if kind != "status"
        && let Some(delivery) = state.deliveries.remove(&digest)
    {
        state.pending_handles.remove(&digest);
        return Some(delivery.decision.callback());
    }
    if kind == "status" && ready {
        return Some(json_reply(StatusCode::OK, json!({"ready": true})));
    }
    if state.grants.pending_digest(&digest, now) {
        return Some(match kind {
            "request" => waiting(value, state.connection_codes),
            "wait" => match state.pending_handles.get(&digest) {
                Some((handle, _)) => waiting(handle, state.connection_codes),
                None => reply(
                    StatusCode::CONFLICT,
                    "text/plain; charset=utf-8",
                    "Finish in the terminal, then reload this page.",
                ),
            },
            "continue" => reply(
                StatusCode::CONFLICT,
                "text/plain; charset=utf-8",
                "Finish in the terminal, then reload this page.",
            ),
            _ => reply(StatusCode::NO_CONTENT, "text/plain; charset=utf-8", ""),
        });
    }
    Some(error(StatusCode::BAD_REQUEST, "invalid_or_expired_request"))
}

fn authorize(state: &mut State, query: &str, now: Instant) -> Reply {
    let Some(fields) = form(query.as_bytes()) else {
        return oauth_error(Error::InvalidRequest);
    };
    state.prune_deliveries(now);
    if !allowed(
        &fields,
        &[
            "response_type",
            "client_id",
            "redirect_uri",
            "resource",
            "scope",
            "code_challenge",
            "code_challenge_method",
            "state",
            // OIDC UI language hint (used by ChatGPT). Intentionally ignored:
            // never participates in authorization, consent, or token binding.
            "ui_locales",
        ],
    ) || field(&fields, "response_type") != Some("code")
    {
        return oauth_error(Error::InvalidRequest);
    }
    let (Some(client_id), Some(redirect), Some(resource), Some(challenge), Some(method)) = (
        field(&fields, "client_id"),
        field(&fields, "redirect_uri"),
        field(&fields, "resource"),
        field(&fields, "code_challenge"),
        field(&fields, "code_challenge_method"),
    ) else {
        return oauth_error(Error::InvalidRequest);
    };
    let request = state.registry.authorization(AuthorizationParameters {
        client_id,
        redirect,
        resource,
        scope: field(&fields, "scope").unwrap_or(SCOPE),
        challenge,
        method,
        state: field(&fields, "state"),
    });
    match request.and_then(|r| state.grants.begin(r, now)) {
        Ok(handle) => {
            if let Some(digest) = token_digest(&handle) {
                state
                    .pending_handles
                    .insert(digest, (handle.clone(), now + Duration::from_secs(300)));
            }
            audit("pending");
            waiting(&handle, state.connection_codes)
        }
        Err(e) => oauth_error(e),
    }
}

fn token(state: &mut State, body: &[u8], now: Instant) -> Reply {
    let Some(fields) = form(body) else {
        return oauth_error(Error::InvalidRequest);
    };
    let grant_type = field(&fields, "grant_type");
    let Some(client) = field(&fields, "client_id") else {
        return oauth_error(Error::InvalidRequest);
    };
    let canonical_resource = state.registry.resource().resource().to_owned();
    let resource_owned = match (grant_type, field(&fields, "resource")) {
        (_, Some(resource)) => resource.to_owned(),
        (Some("refresh_token"), None) => canonical_resource.clone(),
        _ => return oauth_error(Error::InvalidRequest),
    };
    let resource = resource_owned.as_str();
    if state.registry.get(client).is_none() || resource != canonical_resource {
        return oauth_error(Error::InvalidGrant);
    }
    let result = match grant_type {
        Some("authorization_code")
            if allowed(
                &fields,
                &[
                    "grant_type",
                    "client_id",
                    "resource",
                    "code",
                    "redirect_uri",
                    "code_verifier",
                ],
            ) =>
        {
            let (Some(code), Some(redirect), Some(verifier)) = (
                field(&fields, "code"),
                field(&fields, "redirect_uri"),
                field(&fields, "code_verifier"),
            ) else {
                return oauth_error(Error::InvalidRequest);
            };
            state
                .registry
                .binding(client, redirect, resource)
                .map_err(|_| Error::InvalidGrant)
                .and_then(|binding| state.grants.exchange(code, &binding, verifier, now))
        }
        Some("refresh_token")
            if allowed(
                &fields,
                &[
                    "grant_type",
                    "client_id",
                    "resource",
                    "refresh_token",
                    "scope",
                ],
            ) =>
        {
            if field(&fields, "scope").is_some_and(|scope| scope != SCOPE) {
                return oauth_error(Error::InvalidRequest);
            }
            let Some(refresh) = field(&fields, "refresh_token") else {
                return oauth_error(Error::InvalidRequest);
            };
            state.prune_deliveries(now);
            let retry_tokens = token_digest(refresh).and_then(|old_digest| {
                let cached = state.recent_refreshes.get(&old_digest)?;
                (cached.oauth_client == client
                    && cached.resource == resource
                    && state.grants.matches_active_refresh(
                        &cached.family,
                        client,
                        resource,
                        &cached.new_refresh_digest,
                        now,
                    ))
                .then(|| Tokens {
                    access_token: cached.access_token.clone(),
                    refresh_token: cached.refresh_token.clone(),
                    expires_in: cached
                        .access_until
                        .saturating_duration_since(now)
                        .as_secs()
                        .min(cached.expires_in)
                        .max(1),
                })
            });
            if let Some(tokens) = retry_tokens {
                Ok(tokens)
            } else {
                let res = state.grants.refresh(refresh, client, resource, now);
                if let Ok(ref issued) = res
                    && let (Some(old_digest), Some(new_refresh_digest), Some(family)) = (
                        token_digest(refresh),
                        token_digest(&issued.refresh_token),
                        state
                            .grants
                            .authenticate(&issued.access_token, resource, now)
                            .map(|id| id.family),
                    )
                {
                    state.recent_refreshes.retain(|_, v| v.family != family);
                    if state.recent_refreshes.len() >= MAX_RECENT_REFRESHES
                        && let Some(oldest_key) = state
                            .recent_refreshes
                            .iter()
                            .min_by_key(|(_, v)| v.until)
                            .map(|(k, _)| *k)
                    {
                        state.recent_refreshes.remove(&oldest_key);
                    }
                    state.recent_refreshes.insert(
                        old_digest,
                        RecentRefresh {
                            oauth_client: client.to_owned(),
                            resource: resource.to_owned(),
                            family,
                            new_refresh_digest,
                            access_token: issued.access_token.clone(),
                            refresh_token: issued.refresh_token.clone(),
                            expires_in: issued.expires_in,
                            access_until: now + Duration::from_secs(issued.expires_in),
                            until: now + RECENT_REFRESH_TTL,
                        },
                    );
                }
                res
            }
        }
        _ => return error(StatusCode::BAD_REQUEST, "unsupported_or_invalid_grant_type"),
    };
    match result {
        Ok(t) => {
            audit("token_issued");
            tokens(t)
        }
        Err(e) => {
            audit("token_denied");
            oauth_error(e)
        }
    }
}

fn scope_digest(scope: &Value, generation: Option<&str>, handle: &str) -> String {
    use sha2::{Digest, Sha256};
    let encoded = match generation {
        Some(generation) => json!(["veyl-consent-v1", generation, handle, scope]).to_string(),
        None => scope.to_string(),
    };
    format!("{:x}", Sha256::digest(encoded.as_bytes()))
}

// The new operator surface requires an exact reviewed binding. Legacy
// fixture-only /approve etc. remain for existing isolated regression tests.
fn consent(
    state: &mut State,
    body: &[u8],
    eligible: bool,
    native_scope: Value,
    yolo_scope: Option<&Value>,
    default_mode: ConnectionMode,
    generation: Option<&str>,
) -> Reply {
    let supports_yolo = yolo_scope.is_some();
    let Some(values) = object(body) else {
        return oauth_error(Error::InvalidRequest);
    };
    let Some(action) = values.get("action").and_then(Value::as_str) else {
        return oauth_error(Error::InvalidRequest);
    };
    let now = Instant::now();
    if action == "list" && values.len() == 1 {
        let registrations: Vec<Value> = state
            .registry
            .clients()
            .iter()
            .map(|client| {
                let modes = state.grants.client_family_modes(client.client_id(), now);
                let active_families = modes.len();
                let active_yolo_families = modes
                    .iter()
                    .filter(|mode| **mode == ConnectionMode::Yolo)
                    .count();
                json!({
                    "client_id": client.client_id(),
                    "client_name": client.client_name(),
                    "redirect_uris": client.redirects(),
                    "mode": client.mode().as_str(),
                    "active_families": active_families,
                    "active_yolo_families": active_yolo_families,
                })
            })
            .collect();
        return json_reply(
            StatusCode::OK,
            json!({
                "local_client": state.local_client,
                "eligible": eligible,
                "supports_yolo": supports_yolo,
                "default_mode": default_mode.as_str(),
                "registrations": registrations,
            }),
        );
    }
    if action == "mode"
        && values.len() == 4
        && values.get("confirm") == Some(&json!(true))
        && values
            .keys()
            .all(|k| matches!(k.as_str(), "action" | "client_id" | "mode" | "confirm"))
    {
        let Some(client) = values
            .get("client_id")
            .and_then(Value::as_str)
            .filter(|id| state.registry.get(id).is_some())
            .map(str::to_owned)
        else {
            return error(StatusCode::NOT_FOUND, "unknown_client");
        };
        let Some(target_mode) = values
            .get("mode")
            .and_then(Value::as_str)
            .and_then(ConnectionMode::parse)
        else {
            return oauth_error(Error::InvalidRequest);
        };
        if target_mode == ConnectionMode::Yolo && (!supports_yolo || !eligible) {
            return error(StatusCode::FORBIDDEN, "yolo_authorization_unavailable");
        }
        return state.transaction("mode", Some(client.clone()), |s, now| {
            let Some(previous) = s.registry.set_mode(&client, target_mode) else {
                return oauth_error(Error::InvalidRequest);
            };
            let mut reauth_required = false;
            match target_mode {
                ConnectionMode::Yolo => {
                    if previous != ConnectionMode::Yolo {
                        reauth_required = if s.connection_codes {
                            s.grants.elevate_persistent_oauth_client(&client, now)
                        } else {
                            s.grants.revoke_oauth_client(&client);
                            true
                        };
                        s.deliveries.retain(|_, v| v.decision.client_id() != client);
                        s.recent_refreshes.retain(|_, v| v.oauth_client != client);
                    }
                }
                ConnectionMode::Standard => {
                    s.grants.downgrade_oauth_client(&client);
                    s.recent_refreshes.retain(|_, v| v.oauth_client != client);
                }
            }
            if s.connection_codes {
                s.grants.invalidate_unredeemed(&client);
                s.deliveries.retain(|_, v| v.decision.client_id() != client);
            }
            if let Err(e) = s.persist() {
                return oauth_error(e);
            }
            audit(if target_mode == ConnectionMode::Yolo {
                "mode_yolo"
            } else {
                "mode_standard"
            });
            json_reply(
                StatusCode::OK,
                json!({
                    "ok": true,
                    "client_id": client,
                    "previous_mode": previous.as_str(),
                    "mode": target_mode.as_str(),
                    "reauthorization_required": reauth_required,
                    "downgraded_active_grants": target_mode == ConnectionMode::Standard,
                }),
            )
        });
    }
    if action == "revoke" && values.len() == 3 && values.get("confirm") == Some(&json!(true)) {
        let Some(client) = values
            .get("client_id")
            .and_then(Value::as_str)
            .filter(|id| state.registry.get(id).is_some())
            .map(str::to_owned)
        else {
            return oauth_error(Error::InvalidRequest);
        };
        let args = json!({"client_id":client}).to_string();
        return state.transaction("revoke", Some(client), |s, t| {
            operator(s, "/revoke", args.as_bytes(), t)
        });
    }
    let Some(handle) = values.get("request").and_then(Value::as_str) else {
        return oauth_error(Error::InvalidRequest);
    };
    let Ok(pending) = state.grants.pending(handle, now) else {
        return oauth_error(Error::InvalidGrant);
    };
    let binding = pending.binding();
    let Some(registration) = state.registry.get(binding.client_id()) else {
        return oauth_error(Error::InvalidGrant);
    };
    if action == "inspect"
        && (values.len() == 2 || (values.len() == 3 && values.contains_key("mode")))
    {
        let selected_mode = match values.get("mode") {
            None => {
                if supports_yolo && eligible {
                    if registration.has_explicit_mode() {
                        registration.mode()
                    } else {
                        default_mode
                    }
                } else {
                    ConnectionMode::Standard
                }
            }
            Some(raw) => match raw.as_str().and_then(ConnectionMode::parse) {
                Some(m) => m,
                None => return oauth_error(Error::InvalidRequest),
            },
        };
        let effective_scope = match selected_mode {
            ConnectionMode::Standard => &native_scope,
            ConnectionMode::Yolo => match yolo_scope {
                Some(scope) if eligible => scope,
                _ => return error(StatusCode::FORBIDDEN, "yolo_authorization_unavailable"),
            },
        };
        let scope_fingerprint = scope_digest(effective_scope, generation, handle);
        return json_reply(
            StatusCode::OK,
            json!({
                "client_id": binding.client_id(),
                "unverified_client_name": registration.client_name(),
                "redirect_uri": binding.redirect_uri(),
                "resource": binding.resource(),
                "local_client": state.local_client,
                "scope": SCOPE,
                "mode": selected_mode.as_str(),
                "default_mode": default_mode.as_str(),
                "registered_mode": registration.mode().as_str(),
                "explicit_mode": registration.has_explicit_mode(),
                "supports_yolo": supports_yolo,
                "eligible": eligible,
                "native_scope": effective_scope,
                "scope_fingerprint": scope_fingerprint,
            }),
        );
    }
    if !matches!(action, "approve" | "deny")
        || !values.keys().all(|k| {
            matches!(
                k.as_str(),
                "action"
                    | "request"
                    | "confirm"
                    | "client_id"
                    | "redirect_uri"
                    | "resource"
                    | "local_client"
                    | "scope_fingerprint"
                    | "mode"
            )
        })
        || values.get("confirm") != Some(&json!(true))
        || values.get("client_id").and_then(Value::as_str) != Some(binding.client_id())
        || values.get("redirect_uri").and_then(Value::as_str) != Some(binding.redirect_uri())
        || values.get("resource").and_then(Value::as_str) != Some(binding.resource())
        || values.get("local_client").and_then(Value::as_str) != Some(state.local_client.as_str())
    {
        return oauth_error(Error::InvalidRequest);
    }
    let selected_mode = match values.get("mode") {
        None => ConnectionMode::Standard,
        Some(raw) => {
            if action != "approve" {
                return oauth_error(Error::InvalidRequest);
            }
            match raw.as_str().and_then(ConnectionMode::parse) {
                Some(m) => m,
                None => return oauth_error(Error::InvalidRequest),
            }
        }
    };
    if action == "approve" && selected_mode == ConnectionMode::Yolo && !supports_yolo {
        return error(StatusCode::FORBIDDEN, "yolo_authorization_unavailable");
    }
    if action == "approve" && !eligible {
        return error(StatusCode::FORBIDDEN, "native_authorization_unavailable");
    }
    let effective_scope = match selected_mode {
        ConnectionMode::Standard => &native_scope,
        ConnectionMode::Yolo => match yolo_scope {
            Some(scope) => scope,
            None => return error(StatusCode::FORBIDDEN, "yolo_authorization_unavailable"),
        },
    };
    let scope_fingerprint = scope_digest(effective_scope, generation, handle);
    if action == "approve"
        && (generation.is_some()
            || selected_mode == ConnectionMode::Yolo
            || effective_scope["workspace_edit"] == true
            || effective_scope["workspace_jobs"] == true
            || effective_scope["workspace_interactive"] == true
            || effective_scope["workspace_upstreams"] == true
            || values.contains_key("scope_fingerprint"))
        && values.get("scope_fingerprint").and_then(Value::as_str)
            != Some(scope_fingerprint.as_str())
    {
        return oauth_error(Error::InvalidRequest);
    }
    let client = binding.client_id().to_owned();
    if action == "approve" {
        let optional_scopes = if selected_mode == ConnectionMode::Yolo {
            YoloOptionalScope::from_effective_scope(effective_scope)
        } else {
            YoloOptionalScope::default()
        };
        let handle_owned = handle.to_owned();
        return state.transaction(action, Some(client), |s, t| {
            approve_request(s, &handle_owned, selected_mode, optional_scopes, t)
        });
    }
    let args = json!({"request": handle}).to_string();
    state.transaction(action, Some(client), |s, t| {
        operator(s, "/deny", args.as_bytes(), t)
    })
}

fn approve_request(
    state: &mut State,
    handle: &str,
    approved_mode: ConnectionMode,
    optional_scopes: YoloOptionalScope,
    now: Instant,
) -> Reply {
    state.prune_deliveries(now);
    let Some(digest) = token_digest(handle) else {
        return oauth_error(Error::InvalidRequest);
    };
    if state.deliveries.contains_key(&digest) {
        return oauth_error(Error::InvalidGrant);
    }
    if state.deliveries.len() >= 128 {
        return oauth_error(Error::Capacity);
    }
    let Ok(pending) = state.grants.pending(handle, now) else {
        return oauth_error(Error::InvalidGrant);
    };
    let oauth_client_id = pending.binding().client_id().to_owned();
    if state.registry.get(&oauth_client_id).is_none() {
        return oauth_error(Error::InvalidGrant);
    }
    match state.grants.approve_local_connection_with_scopes(
        handle,
        &state.local_client,
        approved_mode,
        optional_scopes,
        now,
        state.connection_codes,
    ) {
        Ok(code) => {
            state.registry.set_mode(&oauth_client_id, approved_mode);
            if approved_mode == ConnectionMode::Standard {
                state.grants.downgrade_oauth_client(&oauth_client_id);
                state
                    .recent_refreshes
                    .retain(|_, v| v.oauth_client != oauth_client_id);
                if state.connection_codes {
                    state.grants.invalidate_pending(&oauth_client_id);
                }
            }
            if let Err(e) = state.persist() {
                return oauth_error(e);
            }
            state.deliveries.insert(
                digest,
                Delivery {
                    decision: Decision::Approved(code),
                    until: now + DELIVERY_TTL,
                },
            );
            audit("approved");
            json_reply(
                StatusCode::OK,
                json!({"approved":true,"mode":approved_mode.as_str()}),
            )
        }
        Err(e) => oauth_error(e),
    }
}

fn operator(state: &mut State, path: &str, body: &[u8], now: Instant) -> Reply {
    let Some(values) = object(body) else {
        return oauth_error(Error::InvalidRequest);
    };
    state.prune_deliveries(now);
    if path == "/revoke" {
        let Some(client) = values.get("client_id").and_then(Value::as_str) else {
            return oauth_error(Error::InvalidRequest);
        };
        if values.len() != 1 || state.registry.get(client).is_none() {
            return oauth_error(Error::InvalidRequest);
        }
        state.registry.revoke_local(client, &mut state.grants);
        state
            .deliveries
            .retain(|_, v| v.decision.client_id() != client);
        state
            .pending_handles
            .retain(|_, (h, _)| state.grants.pending(h, now).is_ok());
        state
            .recent_refreshes
            .retain(|_, v| v.oauth_client != client);
        if let Err(e) = state.persist() {
            return oauth_error(e);
        }
        audit("revoked");
        return json_reply(StatusCode::OK, json!({"revoked":true}));
    }
    let Some(handle) = values.get("request").and_then(Value::as_str) else {
        return oauth_error(Error::InvalidRequest);
    };
    let Some(digest) = token_digest(handle) else {
        return oauth_error(Error::InvalidRequest);
    };
    match path {
        "/inspect" if values.len() == 1 => {
            let Ok(pending) = state.grants.pending(handle, now) else {
                return oauth_error(Error::InvalidGrant);
            };
            let b = pending.binding();
            let Some(c) = state.registry.get(b.client_id()) else {
                return oauth_error(Error::InvalidGrant);
            };
            json_reply(
                StatusCode::OK,
                json!({"client_id":b.client_id(),"unverified_client_name":c.client_name(),
                "redirect_uri":b.redirect_uri(),"resource":b.resource(),"local_fixture_client":state.local_client}),
            )
        }
        "/approve"
            if (values.len() == 2 || (values.len() == 3 && values.contains_key("mode")))
                && values.get("local_client").and_then(Value::as_str)
                    == Some(state.local_client.as_str()) =>
        {
            let approved_mode = match values.get("mode") {
                None => ConnectionMode::Standard,
                Some(raw) => match raw.as_str().and_then(ConnectionMode::parse) {
                    Some(m) => m,
                    None => return oauth_error(Error::InvalidRequest),
                },
            };
            approve_request(
                state,
                handle,
                approved_mode,
                YoloOptionalScope::default(),
                now,
            )
        }
        "/deny" if values.len() == 1 => {
            if state.deliveries.contains_key(&digest) {
                return oauth_error(Error::InvalidGrant);
            }
            if state.deliveries.len() >= 128 {
                return oauth_error(Error::Capacity);
            }
            match state.grants.deny_local(handle, now) {
                Ok(request) => {
                    state.deliveries.insert(
                        digest,
                        Delivery {
                            decision: Decision::Denied(request),
                            until: now + DELIVERY_TTL,
                        },
                    );
                    audit("denied");
                    json_reply(StatusCode::OK, json!({"denied":true}))
                }
                Err(e) => oauth_error(e),
            }
        }
        _ => oauth_error(Error::InvalidRequest),
    }
}

async fn handle<F, Fut>(
    req: Request<Incoming>,
    shared: Arc<Shared>,
    authority: &str,
    admin: bool,
    ingress: IngressKind,
    native: F,
) -> Reply
where
    F: FnOnce(Request<Incoming>) -> Fut,
    Fut: std::future::Future<Output = Reply>,
{
    let method_label = match *req.method() {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::OPTIONS => "OPTIONS",
        Method::DELETE => "DELETE",
        _ => "OTHER",
    };
    let route_label = match (!admin).then(|| public_route(req.uri().path())).flatten() {
        Some(Route::Mcp) => "mcp",
        Some(Route::GoalEvents) => "goal_events",
        Some(Route::ProtectedResource) => "protected_resource",
        Some(Route::AuthorizationServer) => "authorization_server",
        Some(Route::Register) => "register",
        Some(Route::Authorize) => "authorize",
        Some(Route::Token) => "token",
        None => {
            if admin {
                "admin"
            } else {
                "other"
            }
        }
    };
    let had_auth = req.headers().contains_key(header::AUTHORIZATION);
    let mut trace = Event::start(&req, ingress);
    let response = handle_request(req, shared, authority, admin, ingress, native, &mut trace).await;
    let status = response.status();
    if let Some(trace) = &mut trace {
        trace.finish(status);
    }
    if !admin
        && status.as_u16() >= 400
        && !(route_label == "mcp" && status == StatusCode::UNAUTHORIZED && !had_auth)
    {
        crate::http_common::event_log::optional(format!(
            "<4>MCP_OAUTH_HTTP route={route_label} method={method_label} status={}",
            status.as_u16()
        ));
    }
    response
}

async fn handle_request<F, Fut>(
    req: Request<Incoming>,
    shared: Arc<Shared>,
    authority: &str,
    admin: bool,
    ingress: IngressKind,
    native: F,
    trace: &mut Option<Event>,
) -> Reply
where
    F: FnOnce(Request<Incoming>) -> Fut,
    Fut: std::future::Future<Output = Reply>,
{
    let headers = req.headers();
    // A dedicated Funnel/Tunnel backend accepts the known proxy envelope but
    // never uses source IP or tunnel identity as execution authority.
    let forwarding = match ingress {
        IngressKind::TailscaleFunnel => {
            // A browser inside the tailnet may resolve this same HTTPS name
            // privately. Neither kind of proxy envelope authenticates a user.
            let marked = headers.contains_key("tailscale-funnel-request");
            (!marked || one(headers, "tailscale-funnel-request") == Some("?1"))
                && one(headers, "x-forwarded-host") == Some(authority)
                && one(headers, "x-forwarded-proto") == Some("https")
                && one(headers, "x-forwarded-for").is_some_and(|v| {
                    !v.is_empty()
                        && v.split(',')
                            .all(|hop| hop.trim().parse::<std::net::IpAddr>().is_ok())
                })
                && !headers.contains_key("forwarded")
                && ![
                    "tailscale-user-login",
                    "tailscale-user-name",
                    "tailscale-user-profile-pic",
                    "tailscale-app-capabilities",
                ]
                .iter()
                .any(|h| {
                    marked && headers.contains_key(*h) || headers.get_all(*h).iter().count() > 1
                })
        }
        IngressKind::CloudflareTunnel => {
            !headers.contains_key("tailscale-funnel-request")
                && !headers.contains_key("forwarded")
                && one(headers, "x-forwarded-host").is_none_or(|h| h == authority)
                && one(headers, "x-forwarded-proto") == Some("https")
                && (one(headers, "cf-connecting-ip")
                    .is_some_and(|v| v.parse::<std::net::IpAddr>().is_ok())
                    || one(headers, "x-forwarded-for")
                        .and_then(|v| v.split(',').next())
                        .is_some_and(|v| v.trim().parse::<std::net::IpAddr>().is_ok()))
        }
        IngressKind::Direct => ![
            "tailscale-funnel-request",
            "forwarded",
            "x-forwarded-host",
            "x-forwarded-proto",
            "x-forwarded-for",
        ]
        .iter()
        .any(|h| headers.contains_key(*h)),
    };
    let origin = FunnelOrigin::parse(headers, authority);
    if req.uri().authority().is_some()
        || one(headers, "host") != Some(authority)
        || (admin && origin != FunnelOrigin::Absent)
        || (!admin && origin == FunnelOrigin::Rejected)
        || !forwarding
    {
        return error(StatusCode::FORBIDDEN, "invalid_origin_or_host");
    }
    let path = req.uri().path().to_owned();
    let query = req.uri().query().map(str::to_owned);
    let method = req.method().clone();
    let auth = one(headers, "authorization").map(str::to_owned);
    let has_auth_header = headers.contains_key(header::AUTHORIZATION);
    let route = (!admin).then(|| public_route(&path)).flatten();
    if !admin && matches!(route, Some(Route::Mcp)) && method == Method::OPTIONS {
        if !options_preflight_allowed(headers) || !req.body().is_end_stream() {
            return error(StatusCode::FORBIDDEN, "invalid_origin_or_host");
        }
        let mut response = Response::new(Full::new(Bytes::new()));
        *response.status_mut() = StatusCode::NO_CONTENT;
        let resp_headers = response.headers_mut();
        resp_headers.insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
        resp_headers.insert("pragma", header::HeaderValue::from_static("no-cache"));
        resp_headers.insert(
            "referrer-policy",
            header::HeaderValue::from_static("no-referrer"),
        );
        apply_cors_headers(resp_headers, origin, true);
        apply_preflight_headers(resp_headers);
        return response;
    }
    if !admin && matches!(route, Some(Route::Mcp)) {
        Event::stage(trace, "mcp_authentication");
    } else {
        Event::stage(trace, "admission");
    }
    enum AdmissionOutcome {
        Reply(Reply),
        Admin,
        Mcp(String),
        Public(Route),
    }
    let check_path = path.clone();
    let has_query = query.is_some();
    let admitted = shared
        .work(admin, move |state| {
            if admin {
                if !state.admin_budget.take(30) {
                    return AdmissionOutcome::Reply(oauth_error(Error::Capacity));
                }
                if !auth
                    .as_deref()
                    .and_then(bearer_text)
                    .is_some_and(|v| bool::from(v.ct_eq(&state.operator)))
                {
                    return AdmissionOutcome::Reply(error(
                        StatusCode::UNAUTHORIZED,
                        "unauthorized",
                    ));
                }
                if !matches!(
                    check_path.as_str(),
                    "/inspect" | "/approve" | "/deny" | "/revoke"
                ) || has_query
                {
                    return AdmissionOutcome::Reply(error(StatusCode::NOT_FOUND, "not_found"));
                }
                return AdmissionOutcome::Admin;
            }
            let Some(route) = route else {
                if !state.public_budget.take(60) {
                    return AdmissionOutcome::Reply(oauth_error(Error::Capacity));
                }
                return AdmissionOutcome::Reply(error(StatusCode::NOT_FOUND, "not_found"));
            };
            if matches!(route, Route::Mcp | Route::GoalEvents) {
                if has_query && route == Route::Mcp {
                    if !state.public_budget.take(60) {
                        return AdmissionOutcome::Reply(oauth_error(Error::Capacity));
                    }
                    return AdmissionOutcome::Reply(oauth_error(Error::InvalidRequest));
                }
                if identity(state, auth.as_deref()).is_some() {
                    if !state.mcp_budget.take(MCP_AUTH_BUDGET) {
                        return AdmissionOutcome::Reply(oauth_error(Error::Capacity));
                    }
                    return AdmissionOutcome::Mcp(state.registry.resource().challenge());
                }
                if !state.public_budget.take(60) {
                    return AdmissionOutcome::Reply(oauth_error(Error::Capacity));
                }
                return AdmissionOutcome::Reply(unauthorized(state));
            }
            if !state.public_budget.take(60) {
                return AdmissionOutcome::Reply(oauth_error(Error::Capacity));
            }
            if has_auth_header {
                return AdmissionOutcome::Reply(oauth_error(Error::InvalidRequest));
            }
            if route != Route::Authorize && has_query {
                return AdmissionOutcome::Reply(oauth_error(Error::InvalidRequest));
            }
            AdmissionOutcome::Public(route)
        })
        .await;
    let attach_cors = |mut response: Reply| -> Reply {
        if !admin && origin != FunnelOrigin::Absent {
            apply_cors_headers(response.headers_mut(), origin, false);
        }
        response
    };
    let route = match admitted {
        Ok(AdmissionOutcome::Reply(response)) => return attach_cors(response),
        Ok(AdmissionOutcome::Admin) => None,
        Ok(AdmissionOutcome::Mcp(challenge)) => {
            Event::stage(trace, "mcp_dispatch");
            let mut response = native(req).await;
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("no-store"),
            );
            response.headers_mut().insert(
                "referrer-policy",
                header::HeaderValue::from_static("no-referrer"),
            );
            if response.status() == StatusCode::UNAUTHORIZED
                && let Ok(value) = header::HeaderValue::from_str(&challenge)
            {
                response
                    .headers_mut()
                    .insert(header::WWW_AUTHENTICATE, value);
            }
            return attach_cors(response);
        }
        Ok(AdmissionOutcome::Public(route)) => Some(route),
        Err(e) => return attach_cors(oauth_error(e)),
    };
    Event::stage(trace, "route_validation");
    if let Some(route) = route
        && matches!(
            route,
            Route::ProtectedResource | Route::AuthorizationServer | Route::Authorize
        )
    {
        let read_only = route != Route::Authorize;
        if !(method == Method::GET || read_only && method == Method::HEAD)
            || !req.body().is_end_stream()
        {
            return attach_cors(error(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed"));
        }
        Event::stage(
            trace,
            if read_only {
                "metadata"
            } else {
                "authorization"
            },
        );
        let response = shared
            .work(false, move |state| match route {
                Route::ProtectedResource => json_reply(
                    StatusCode::OK,
                    state.registry.resource().protected_metadata(),
                ),
                Route::AuthorizationServer => json_reply(
                    StatusCode::OK,
                    state.registry.resource().authorization_metadata(),
                ),
                Route::Authorize => {
                    let query = query.as_deref().unwrap_or("");
                    if let Some(response) = authorization_followup(state, query, Instant::now()) {
                        return response;
                    }
                    let client = form(query.as_bytes()).and_then(|f| {
                        field(&f, "client_id")
                            .filter(|id| state.registry.get(id).is_some())
                            .map(str::to_owned)
                    });
                    state.transaction("authorize", client, |state, now| {
                        authorize(state, query, now)
                    })
                }
                _ => unreachable!(),
            })
            .await
            .unwrap_or_else(oauth_error);
        return attach_cors(response);
    }
    if method != Method::POST {
        return attach_cors(error(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed"));
    }
    let content = if path == "/oauth/token" {
        "application/x-www-form-urlencoded"
    } else {
        "application/json"
    };
    let content_type = one(req.headers(), "content-type");
    let supported = if admin {
        content_type == Some(content)
    } else {
        content_type.is_some_and(|value| oauth_content_type(value, content))
    };
    if !supported {
        return attach_cors(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "invalid_content_type",
        ));
    }
    Event::stage(trace, "body");
    let body = match tokio::time::timeout(
        REQUEST_TIMEOUT,
        Limited::new(req.into_body(), BODY_LIMIT).collect(),
    )
    .await
    {
        Ok(Ok(body)) => body.to_bytes(),
        _ => return attach_cors(error(StatusCode::BAD_REQUEST, "invalid_or_oversized_body")),
    };
    Event::stage(trace, "transaction");
    let response = shared
        .work(admin, move |state| {
            if admin {
                if path == "/inspect" {
                    return operator(state, &path, &body, Instant::now());
                }
                let client = object(&body).and_then(|v| {
                    if path == "/revoke" {
                        v.get("client_id")
                            .and_then(Value::as_str)
                            .filter(|id| state.registry.get(id).is_some())
                            .map(str::to_owned)
                    } else {
                        v.get("request")
                            .and_then(Value::as_str)
                            .and_then(|h| state.grants.pending(h, Instant::now()).ok())
                            .map(|r| r.binding().client_id().to_owned())
                    }
                });
                state.transaction(path.trim_start_matches('/'), client, |state, now| {
                    operator(state, &path, &body, now)
                })
            } else if path == "/oauth/register" {
                state.transaction("register", None, |state, _| register(state, &body))
            } else {
                let fields = form(&body);
                let client = fields
                    .as_ref()
                    .and_then(|f| field(f, "client_id"))
                    .filter(|id| state.registry.get(id).is_some())
                    .map(str::to_owned);
                let operation = match fields.as_ref().and_then(|f| field(f, "grant_type")) {
                    Some("authorization_code") => "exchange",
                    Some("refresh_token") => "refresh",
                    _ => "token",
                };
                state.transaction(operation, client, |state, now| token(state, &body, now))
            }
        })
        .await
        .unwrap_or_else(oauth_error);
    attach_cors(response)
}

pub fn oauth_content_type(value: &str, expected: &str) -> bool {
    let Some((media_type, parameter)) = value.split_once(';') else {
        return value.eq_ignore_ascii_case(expected);
    };
    if !media_type.trim().eq_ignore_ascii_case(expected) {
        return false;
    }
    let Some((name, charset)) = parameter.split_once('=') else {
        return false;
    };
    name.trim().eq_ignore_ascii_case("charset")
        && (charset.trim().eq_ignore_ascii_case("utf-8")
            || charset.trim().eq_ignore_ascii_case("\"utf-8\""))
}

async fn listener(
    socket: TcpListener,
    state: Arc<Shared>,
    authority: String,
    admin: bool,
) -> Result<(), String> {
    let permits = Arc::new(Semaphore::new(if admin { 4 } else { 16 }));
    let diagnostics = if admin {
        None
    } else {
        TransportDiagnostics::from_env()
    };
    loop {
        let (stream, peer) = socket.accept().await.map_err(|_| "Accept failed")?;
        if !peer.ip().is_loopback() {
            continue;
        }
        let trace = diagnostics.as_ref().and_then(TransportDiagnostics::accept);
        let Ok(permit) = permits.clone().try_acquire_owned() else {
            if let Some(trace) = trace {
                trace.reject("max_connections");
            }
            continue;
        };
        let shared = state.clone();
        let host = authority.clone();
        tokio::spawn(async move {
            let id = trace.as_ref().map(|trace| trace.id());
            let service = service_fn(move |mut req: Request<Incoming>| {
                let shared = shared.clone();
                let host = host.clone();
                async move {
                    let head = req.method() == Method::HEAD;
                    if let Some(id) = id {
                        req.extensions_mut().insert(id);
                    }
                    let response =
                        handle(req, shared, &host, admin, IngressKind::Direct, |_| async {
                            error(
                                StatusCode::SERVICE_UNAVAILABLE,
                                "native_admission_not_enabled",
                            )
                        })
                        .await;
                    Ok::<_, Infallible>(TracedBody::response(response, id, head, "handler"))
                }
            });
            let result = tokio::time::timeout(
                Duration::from_secs(10),
                http1::Builder::new()
                    .keep_alive(false)
                    .serve_connection(TokioIo::new(stream), service),
            )
            .await;
            if let Some(trace) = trace {
                match result {
                    Ok(result) => trace.close(result),
                    Err(_) => trace.timeout(),
                }
            }
            drop(permit);
        });
    }
}

pub fn init_state(dir: &Path, origin: &str) -> Result<(), String> {
    let resource = Resource::new(origin).map_err(|_| "Invalid HTTPS resource origin")?;
    Store::open_oauth(dir)?.write(&ClientRegistry::new(resource).snapshot(), true)?;
    println!("OAUTH_REGISTRY_INITIALIZED");
    Ok(())
}

pub fn open(origin: &str, config: Value, dir: Option<&Path>) -> Result<Server, String> {
    open_inner(origin, config, dir, None)
}

pub fn open_durable(
    origin: &str,
    config: Value,
    dir: &Path,
    binding: &str,
    initialize: bool,
) -> Result<Server, String> {
    open_inner(origin, config, None, Some((dir, binding, None, initialize)))
}

pub fn open_durable_with_legacy(
    origin: &str,
    config: Value,
    dir: &Path,
    binding: &str,
    legacy_binding: Option<&str>,
    initialize: bool,
) -> Result<Server, String> {
    open_inner(
        origin,
        config,
        None,
        Some((dir, binding, legacy_binding, initialize)),
    )
}

pub fn revoke_stopped_profile(dir: &Path, local: &str) -> Result<(), String> {
    durable::revoke_stopped_profile(dir, local)
}

pub fn inspect_stopped_state(dir: &Path) -> Result<Value, String> {
    durable::inspect_stopped_state(dir)
}

pub fn revoke_stopped_client(dir: &Path, local: &str, client_id: &str) -> Result<bool, String> {
    durable::revoke_stopped_client(dir, local, client_id)
}

pub fn switch_stopped_client_mode(
    dir: &Path,
    local: &str,
    client_id: &str,
    mode: ConnectionMode,
) -> Result<(ConnectionMode, bool), String> {
    durable::switch_stopped_client_mode(dir, local, client_id, mode, None)
}

pub fn switch_bound_stopped_client_mode(
    dir: &Path,
    local: &str,
    client_id: &str,
    mode: ConnectionMode,
    binding: &str,
) -> Result<(ConnectionMode, bool), String> {
    durable::switch_stopped_client_mode(dir, local, client_id, mode, Some(binding))
}

pub fn switch_global_stopped_clients_mode(
    dir: &Path,
    local: &str,
    mode: ConnectionMode,
    recovering: bool,
    binding: &str,
) -> Result<bool, String> {
    durable::switch_global_stopped_clients_mode(dir, local, mode, recovering, binding)
}

pub fn rebind_migrated_state(
    source_dir: &Path,
    dest_dir: &Path,
    local: &str,
    expected_old_bindings: &[&str],
    new_binding: &str,
) -> Result<String, String> {
    durable::rebind_migrated_state(
        source_dir,
        dest_dir,
        local,
        expected_old_bindings,
        new_binding,
    )
}

pub fn rebind_stopped_scopes(
    dir: &Path,
    local: &str,
    old_binding: &str,
    new_binding: &str,
    max_timeshift: Option<usize>,
    retained_roots: &BTreeMap<String, Value>,
    publish_policy: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    durable::rebind_stopped_scopes(
        dir,
        local,
        old_binding,
        new_binding,
        durable::ScopeRebind::Optional {
            max_timeshift,
            retained_roots,
        },
        publish_policy,
    )
}

pub fn recover_stopped_scope_rebind(
    dir: &Path,
    local: &str,
    current_binding: &str,
    max_timeshift: Option<usize>,
    retained_roots: &BTreeMap<String, Value>,
) -> Result<(), String> {
    durable::recover_stopped_scope_rebind(
        dir,
        local,
        current_binding,
        durable::ScopeRebind::Optional {
            max_timeshift,
            retained_roots,
        },
    )
}

pub fn rebind_stopped_workspace(
    dir: &Path,
    local: &str,
    old_binding: &str,
    new_binding: &str,
    publish_policy: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    durable::rebind_stopped_scopes(
        dir,
        local,
        old_binding,
        new_binding,
        durable::ScopeRebind::Workspace,
        publish_policy,
    )
}

pub fn recover_stopped_workspace(
    dir: &Path,
    local: &str,
    current_binding: &str,
) -> Result<(), String> {
    durable::recover_stopped_scope_rebind(
        dir,
        local,
        current_binding,
        durable::ScopeRebind::Workspace,
    )
}

pub fn retire_stopped_issuer(
    dir: &Path,
    origin: &str,
    binding: &str,
    local: &str,
    publish: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    durable::retire_stopped_issuer(dir, origin, binding, local, publish)
}

pub fn lock_empty_issuer(dir: &Path, origin: &str, binding: &str) -> Result<Store, String> {
    durable::lock_empty_issuer(dir, origin, binding)
}

pub fn requires_persistent_connection_reader(dir: &Path) -> Result<bool, String> {
    durable::requires_persistent_connection_reader(dir)
}

pub fn persisted_origin(dir: &Path) -> Result<String, String> {
    durable::persisted_origin(dir)
}

fn open_inner(
    origin: &str,
    config: Value,
    dir: Option<&Path>,
    recovery: Option<(&Path, &str, Option<&str>, bool)>,
) -> Result<Server, String> {
    if config.as_object().is_none_or(|v| v.len() != 2) {
        return Err("Expected operator_token and local_fixture_client".into());
    }
    let operator = config["operator_token"]
        .as_str()
        .and_then(token_digest)
        .ok_or("Invalid operator credential")?;
    let local_client = config["local_fixture_client"]
        .as_str()
        .filter(|v| {
            !v.is_empty()
                && v.len() <= 64
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        .ok_or("Invalid fixture client")?
        .to_owned();
    let resource = Resource::new(origin).map_err(|_| "Invalid HTTPS resource origin")?;
    let (registry, persistence, durable, grants) =
        if let Some((dir, binding, legacy_binding, initialize)) = recovery {
            let (durable, registry, grants) = Durable::open_with_legacy(
                dir,
                resource,
                &local_client,
                binding,
                legacy_binding,
                initialize,
            )?;
            (registry, None, Some(durable), grants)
        } else if let Some(dir) = dir {
            let store = Store::open_oauth(dir)?;
            let snapshot = store.read()?;
            let registry = ClientRegistry::restore(resource, &snapshot)
                .map_err(|_| "Invalid OAuth registration state")?;
            (
                registry,
                Some((store, snapshot)),
                None,
                GrantStore::default(),
            )
        } else {
            (
                ClientRegistry::new(resource),
                None,
                None,
                GrantStore::default(),
            )
        };
    let uri: hyper::Uri = origin.parse().map_err(|_| "Invalid origin")?;
    let authority = uri.authority().ok_or("Invalid origin")?.to_string();
    let shared = Arc::new(Shared {
        policy_admission: None,
        public: Arc::new(Semaphore::new(PUBLIC_CONCURRENCY)),
        admin: Arc::new(Semaphore::new(4)),
        state: Mutex::new(State {
            registry,
            grants,
            deliveries: BTreeMap::new(),
            pending_handles: BTreeMap::new(),
            recent_refreshes: BTreeMap::new(),
            connection_codes: false,
            operator,
            local_client: local_client.clone(),
            public_budget: Budget::new(),
            mcp_budget: Budget::new(),
            admin_budget: Budget::new(),
            persistence,
            durable,
            failed: false,
        }),
    });
    Ok(Server {
        shared,
        authority,
        origin: origin.to_owned(),
        local_client,
        operator_digest: operator,
        ingress: IngressKind::Direct,
    })
}

pub async fn serve(
    port: u16,
    admin_port: u16,
    origin: &str,
    config: Value,
    dir: Option<&Path>,
) -> Result<(), String> {
    let Server {
        shared: state,
        authority,
        ..
    } = open(origin, config, dir)?;
    let public = TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|_| "Cannot bind preview")?;
    let admin = TcpListener::bind(("127.0.0.1", admin_port))
        .await
        .map_err(|_| "Cannot bind operator preview")?;
    let public_addr: SocketAddr = public.local_addr().map_err(|_| "Cannot inspect preview")?;
    let admin_addr = admin
        .local_addr()
        .map_err(|_| "Cannot inspect operator preview")?;
    println!("OAUTH_PREVIEW {public_addr} {admin_addr}");
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(listener(public, state.clone(), authority, false));
    tasks.spawn(listener(admin, state, admin_addr.to_string(), true));
    match tasks.join_next().await {
        Some(Ok(result)) => result,
        _ => Err("Preview listener failed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocking_slots_survive_request_cancellation_and_leave_operator_capacity() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let server = open(
                "https://node.example",
                json!({"operator_token":"a".repeat(64),"local_fixture_client":"fixture"}),
                None,
            )
            .unwrap();
            let shared = server.shared.clone();
            let mut release = Vec::new();
            let mut requests = Vec::new();
            for _ in 0..PUBLIC_CONCURRENCY {
                let (entered, ready) = tokio::sync::oneshot::channel();
                let (tx, rx) = std::sync::mpsc::channel();
                let worker = shared.clone();
                let task = tokio::spawn(async move {
                    worker
                        .blocking(false, move || {
                            let _ = entered.send(());
                            rx.recv_timeout(Duration::from_secs(5)).unwrap();
                        })
                        .await
                });
                tokio::time::timeout(Duration::from_secs(5), ready)
                    .await
                    .unwrap()
                    .unwrap();
                release.push(tx);
                requests.push(task);
            }
            assert_eq!(shared.blocking(false, || ()).await, Err(Error::Capacity));
            requests[0].abort();
            assert!(requests.remove(0).await.unwrap_err().is_cancelled());
            assert_eq!(shared.blocking(false, || ()).await, Err(Error::Capacity));
            assert_eq!(shared.blocking(true, || 42).await, Ok(42));
            for tx in release {
                tx.send(()).unwrap();
            }
            for task in requests {
                task.await.unwrap().unwrap();
            }
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if shared.public.available_permits() == PUBLIC_CONCURRENCY {
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            assert_eq!(shared.blocking(false, || 7).await, Ok(7));
        });
    }
    #[test]
    fn strict_form_and_json_reject_ambiguity() {
        assert_eq!(form(b"x=a%2Bb+c").unwrap()["x"], "a+b c");
        for invalid in [
            b"x=1&%78=2".as_slice(),
            b"x=%FF",
            b"x=%00",
            b"x=%",
            b"x=%0",
            b"x=%zz",
            b"=a",
            b"x=1&",
            b"x",
        ] {
            assert!(form(invalid).is_none());
        }
        assert!(object(br#"{"client_id":"x","client_id":"y"}"#).is_none());
        assert!(object(br#"{"client_id":"x","client_\u0069d":"y"}"#).is_none());
        assert!(object(br#"{"client_id":"x"}"#).is_some());
        assert_eq!(
            consent_input("inspect", br#"{"request":"test"}"#).unwrap(),
            json!({"action":"inspect","request":"test"})
        );
        assert!(consent_input("approve", br#"{"confirm":true,"confirm":false}"#).is_err());
        assert!(consent_input("inspect", br#"{"action":"approve"}"#).is_err());
        assert!(consent_input("unknown", b"{}").is_err());
        assert!(consent_input("inspect", &vec![b' '; 8193]).is_err());
        assert_eq!(encode("a&b=+ %/é"), "a%26b%3D%2B%20%25%2F%C3%A9");
    }

    #[test]
    fn unredeemed_refresh_retries_safely_then_revokes_after_redemption() {
        let server = open(
            "https://node.example",
            json!({"operator_token":"a".repeat(64),"local_fixture_client":"fixture"}),
            None,
        )
        .unwrap();
        let resource = "https://node.example/mcp";
        let redirect = "https://client.example/cb";
        let verifier = "v".repeat(64);
        let challenge = {
            use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
            use sha2::{Digest, Sha256};
            URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
        };
        let client_id = {
            let mut state = server.shared.lock().unwrap();
            let registered = state
                .registry
                .register(
                    "Retry Fixture",
                    &[redirect],
                    "none",
                    &["authorization_code", "refresh_token"],
                    &["code"],
                    SCOPE,
                )
                .unwrap();
            registered.client_id().to_owned()
        };
        let code = {
            let mut state = server.shared.lock().unwrap();
            let now = Instant::now();
            let binding = state
                .registry
                .binding(&client_id, redirect, resource)
                .unwrap();
            let req =
                crate::core::oauth::AuthorizationRequest::new(binding, &challenge, "S256", None)
                    .unwrap();
            let handle = state.grants.begin(req, now).unwrap();
            state
                .grants
                .approve_local_connection(&handle, "fixture", ConnectionMode::Standard, now, true)
                .unwrap()
                .code
        };
        let initial = {
            let mut state = server.shared.lock().unwrap();
            let now = Instant::now();
            let binding = state
                .registry
                .binding(&client_id, redirect, resource)
                .unwrap();
            state
                .grants
                .exchange(&code, &binding, &verifier, now)
                .unwrap()
        };
        let refresh_body = format!(
            "grant_type=refresh_token&client_id={}&resource={}&refresh_token={}",
            encode(&client_id),
            encode(resource),
            encode(&initial.refresh_token),
        );
        // First refresh rotates R1 -> (A2, R2).
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let read_json = |reply: Reply| -> (StatusCode, Value) {
            let status = reply.status();
            let bytes = rt.block_on(reply.into_body().collect()).unwrap().to_bytes();
            (status, serde_json::from_slice(&bytes).unwrap())
        };
        let (status1, first_json) = read_json({
            let mut state = server.shared.lock().unwrap();
            token(&mut state, refresh_body.as_bytes(), Instant::now())
        });
        assert_eq!(status1, StatusCode::OK);
        let a2 = first_json["access_token"].as_str().unwrap().to_owned();
        let r2 = first_json["refresh_token"].as_str().unwrap().to_owned();

        // Concurrent or retried R1 before A2/R2 delivery returns the same (A2, R2) without revoking.
        let (status_retry, retry_json) = read_json({
            let mut state = server.shared.lock().unwrap();
            token(&mut state, refresh_body.as_bytes(), Instant::now())
        });
        assert_eq!(status_retry, StatusCode::OK);
        assert_eq!(retry_json["access_token"], a2);
        assert_eq!(retry_json["refresh_token"], r2);

        // Using A2 authenticates cleanly and redeems the rotation.
        let bearer_a2 = format!("Bearer {a2}");
        let id = server.authenticate(Some(&bearer_a2)).unwrap();
        assert!(server.authenticate_family(&id).is_some());

        // Replaying R1 AFTER A2 was redeemed fails closed and revokes the family.
        let (status_replay, _) = read_json({
            let mut state = server.shared.lock().unwrap();
            token(&mut state, refresh_body.as_bytes(), Instant::now())
        });
        assert_eq!(status_replay, StatusCode::BAD_REQUEST);
        assert!(server.authenticate(Some(&bearer_a2)).is_none());
        assert!(server.authenticate_family(&id).is_none());
    }
}
