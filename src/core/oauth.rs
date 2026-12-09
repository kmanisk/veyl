//! Bounded OAuth authorization-code/PKCE grant lifecycle.
//! Transport, local approval UI, persistence, and live native policy
//! checks are deliberately outside this component.
//! Nothing in this module enables an HTTP route or authorizes an MCP tool.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

use super::{credential::token_digest, session::random_id};

#[cfg(target_os = "linux")]
pub(crate) mod persistence;

const PENDING_TTL: Duration = Duration::from_secs(300);
const CODE_TTL: Duration = Duration::from_secs(60);
const ACCESS_TTL: Duration = Duration::from_secs(900);
const FAMILY_TTL: Duration = Duration::from_secs(86_400);
const MAX_GRANTS: usize = 128;
const MAX_ROTATIONS: usize = 256;

type Digest32 = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidRequest,
    InvalidGrant,
    Capacity,
    Unavailable,
}

/// Constructed only by the registered-client validation layer. No URL
/// matching by prefix or trust in a request-supplied Host belongs here.
#[derive(Clone, PartialEq, Eq)]
pub struct Binding {
    client_id: String,
    redirect_uri: String,
    resource: String,
}

pub(crate) fn bounded(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}

impl Binding {
    pub(crate) fn new(client_id: &str, redirect_uri: &str, resource: &str) -> Result<Self, Error> {
        if !bounded(client_id, 256) || !bounded(redirect_uri, 2048) || !bounded(resource, 2048) {
            return Err(Error::InvalidRequest);
        }
        Ok(Self {
            client_id: client_id.into(),
            redirect_uri: redirect_uri.into(),
            resource: resource.into(),
        })
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    pub fn resource(&self) -> &str {
        &self.resource
    }
}

fn verifier_digest(verifier: &str) -> Option<Digest32> {
    let valid = (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_' | b'~'));
    valid.then(|| Sha256::digest(verifier.as_bytes()).into())
}

/// RFC 7636 S256 only; reject padded, non-canonical and wrong-sized challenges.
pub(crate) fn challenge_digest(challenge: &str) -> Option<Digest32> {
    if challenge.len() != 43 {
        return None;
    }
    let digest: Digest32 = URL_SAFE_NO_PAD.decode(challenge).ok()?.try_into().ok()?;
    (URL_SAFE_NO_PAD.encode(digest) == challenge).then_some(digest)
}

fn same(a: &Digest32, b: &Digest32) -> bool {
    bool::from(a.ct_eq(b))
}

pub struct AuthorizationRequest {
    binding: Binding,
    challenge: Digest32,
    state: Option<String>,
}

impl AuthorizationRequest {
    pub fn new(
        binding: Binding,
        challenge: &str,
        method: &str,
        state: Option<&str>,
    ) -> Result<Self, Error> {
        if method != "S256" || state.is_some_and(|s| !bounded(s, 1024)) {
            return Err(Error::InvalidRequest);
        }
        Ok(Self {
            binding,
            challenge: challenge_digest(challenge).ok_or(Error::InvalidRequest)?,
            state: state.map(str::to_owned),
        })
    }

    pub fn binding(&self) -> &Binding {
        &self.binding
    }

    pub fn state(&self) -> Option<&str> {
        self.state.as_deref()
    }
}

/// Returned only after approval by the future authenticated local operator UI.
/// No Debug implementation: codes/tokens must not be printed in diagnostics.
pub struct ApprovedCode {
    pub code: String,
    pub binding: Binding,
    pub state: Option<String>,
}

pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

/// Per-OAuth-connection effective execution mode. Registrations and new approvals
/// default to Standard; YOLO requires explicit local approval or escalation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    #[default]
    #[serde(alias = "yolo")]
    Standard,
    #[serde(rename = "native_yolo")]
    Yolo,
}

impl ConnectionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Yolo => "yolo",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "standard" => Some(Self::Standard),
            "yolo" => Some(Self::Yolo),
            _ => None,
        }
    }
}

#[cfg(test)]
#[test]
fn persisted_old_oauth_yolo_has_only_standard_authority() {
    assert_eq!(
        serde_json::from_str::<ConnectionMode>(r#""yolo""#).unwrap(),
        ConnectionMode::Standard
    );
    let native = serde_json::to_string(&ConnectionMode::Yolo).unwrap();
    assert_eq!(native, r#""native_yolo""#);
    assert_eq!(
        serde_json::from_str::<ConnectionMode>(&native).unwrap(),
        ConnectionMode::Yolo
    );
}

/// Identity, not execution permission. Native policy must revalidate this
/// local client (activation, grants, mode and protected paths) on every call.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YoloOptionalScope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeshift_retention_count: Option<usize>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub workspace_roots: std::collections::BTreeMap<String, serde_json::Value>,
}

impl YoloOptionalScope {
    pub fn is_empty(&self) -> bool {
        self.timeshift_retention_count.is_none() && self.workspace_roots.is_empty()
    }

    /// Extract operator-reviewed optional YOLO scopes from the inspected native_scope JSON.
    pub fn from_effective_scope(scope: &serde_json::Value) -> Self {
        let timeshift_retention_count = scope
            .get("timeshift_retention_count")
            .and_then(|v| v.as_u64())
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| (1..=256).contains(n));
        let workspace_roots = scope
            .get("upstream_workspace_roots")
            .and_then(|v| v.as_object())
            .map(|obj| obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        Self {
            timeshift_retention_count,
            workspace_roots,
        }
    }

    /// Tighten or revoke previously approved optional scopes without ever widening them.
    pub fn clamp(
        &mut self,
        max_timeshift: Option<usize>,
        retained_roots: &std::collections::BTreeMap<String, serde_json::Value>,
    ) {
        self.timeshift_retention_count = self
            .timeshift_retention_count
            .zip(max_timeshift)
            .map(|(approved, max)| approved.min(max));
        self.workspace_roots
            .retain(|id, grant| retained_roots.get(id) == Some(grant));
    }
}

pub struct AccessIdentity<'a> {
    pub local_client: &'a str,
    pub oauth_client: &'a str,
    pub resource: &'a str,
    /// Stable within one grant family, including refresh. Not a bearer.
    pub family: [u8; 32],
    pub mode: ConnectionMode,
    pub optional_scopes: &'a YoloOptionalScope,
    pub access_remaining: Duration,
    pub persistent: bool,
}

enum Stage {
    Pending {
        handle: Digest32,
        until: Instant,
    },
    Approved {
        code: Digest32,
        local_client: String,
        mode: ConnectionMode,
        optional_scopes: YoloOptionalScope,
        persistent: bool,
        until: Instant,
    },
    Active {
        code: Digest32,
        local_client: String,
        mode: ConnectionMode,
        optional_scopes: YoloOptionalScope,
        access: Digest32,
        refresh: Digest32,
        spent_refresh: Vec<Digest32>,
        access_until: Instant,
        family_until: Option<Instant>,
    },
}

struct Entry {
    request: AuthorizationRequest,
    stage: Stage,
}

impl Entry {
    fn live(&self, now: Instant) -> bool {
        match &self.stage {
            Stage::Pending { until, .. } | Stage::Approved { until, .. } => now < *until,
            Stage::Active { family_until, .. } => family_until.is_none_or(|until| now < until),
        }
    }

    fn contains_digest(&self, digest: &Digest32) -> bool {
        match &self.stage {
            Stage::Pending { handle, .. } => same(handle, digest),
            Stage::Approved { code, .. } => same(code, digest),
            Stage::Active {
                code,
                access,
                refresh,
                spent_refresh,
                ..
            } => {
                same(code, digest)
                    || same(access, digest)
                    || same(refresh, digest)
                    || spent_refresh.iter().any(|old| same(old, digest))
            }
        }
    }
}

/// In-memory preview. Restart invalidates all pending requests and tokens.
/// The HTTP adapter must serialize transitions and add durable owner-private
/// state, audit and abuse controls before exposure. Time is server-supplied.
#[derive(Default)]
pub struct GrantStore {
    entries: Vec<Entry>,
}

impl GrantStore {
    fn prune(&mut self, now: Instant) {
        self.entries.retain(|entry| entry.live(now));
    }

    fn fresh(&self) -> Result<(String, Digest32), Error> {
        let raw = random_id::<32>().map_err(|_| Error::Unavailable)?;
        let digest = token_digest(&raw).ok_or(Error::Unavailable)?;
        if self
            .entries
            .iter()
            .any(|entry| entry.contains_digest(&digest))
        {
            return Err(Error::Unavailable);
        }
        Ok((raw, digest))
    }

    fn pending_index(&self, handle: &str) -> Result<usize, Error> {
        let digest = token_digest(handle).ok_or(Error::InvalidGrant)?;
        self.pending_digest_index(&digest).ok_or(Error::InvalidGrant)
    }

    fn pending_digest_index(&self, digest: &Digest32) -> Option<usize> {
        self.entries.iter().position(|entry| {
            matches!(&entry.stage, Stage::Pending { handle, .. } if same(handle, digest))
        })
    }

    pub(crate) fn pending_digest(&self, digest: &Digest32, now: Instant) -> bool {
        self.pending_digest_index(digest)
            .is_some_and(|index| self.entries[index].live(now))
    }

    pub fn begin(&mut self, request: AuthorizationRequest, now: Instant) -> Result<String, Error> {
        self.prune(now);
        if self.entries.len() >= MAX_GRANTS {
            return Err(Error::Capacity);
        }
        let (raw, handle) = self.fresh()?;
        self.entries.push(Entry {
            request,
            stage: Stage::Pending {
                handle,
                until: now + PENDING_TTL,
            },
        });
        Ok(raw)
    }

    /// For the authenticated local approval UI, not an unauthenticated route.
    pub fn pending(&self, handle: &str, now: Instant) -> Result<&AuthorizationRequest, Error> {
        let entry = &self.entries[self.pending_index(handle)?];
        if !entry.live(now) {
            return Err(Error::InvalidGrant);
        }
        Ok(&entry.request)
    }

    /// The caller must already be a trusted local operator and resolve the
    /// exact existing local client ID. Defaults to Standard connection mode.
    pub fn approve_local(
        &mut self,
        handle: &str,
        local_client: &str,
        now: Instant,
    ) -> Result<ApprovedCode, Error> {
        self.approve_local_with_mode(handle, local_client, ConnectionMode::Standard, now)
    }

    pub fn approve_local_with_mode(
        &mut self,
        handle: &str,
        local_client: &str,
        mode: ConnectionMode,
        now: Instant,
    ) -> Result<ApprovedCode, Error> {
        self.approve_local_connection(handle, local_client, mode, now, false)
    }

    pub(crate) fn approve_local_connection(
        &mut self,
        handle: &str,
        local_client: &str,
        mode: ConnectionMode,
        now: Instant,
        persistent: bool,
    ) -> Result<ApprovedCode, Error> {
        self.approve_local_connection_with_scopes(
            handle,
            local_client,
            mode,
            YoloOptionalScope::default(),
            now,
            persistent,
        )
    }

    pub(crate) fn approve_local_connection_with_scopes(
        &mut self,
        handle: &str,
        local_client: &str,
        mode: ConnectionMode,
        optional_scopes: YoloOptionalScope,
        now: Instant,
        persistent: bool,
    ) -> Result<ApprovedCode, Error> {
        self.prune(now);
        if !bounded(local_client, 128) {
            return Err(Error::InvalidRequest);
        }
        let optional_scopes = if mode == ConnectionMode::Yolo {
            optional_scopes
        } else {
            YoloOptionalScope::default()
        };
        let index = self.pending_index(handle)?;
        let (raw, code) = self.fresh()?;
        let entry = &mut self.entries[index];
        entry.stage = Stage::Approved {
            code,
            local_client: local_client.into(),
            mode,
            optional_scopes,
            persistent,
            until: now + CODE_TTL,
        };
        Ok(ApprovedCode {
            code: raw,
            binding: entry.request.binding.clone(),
            state: entry.request.state.take(),
        })
    }

    pub fn deny_local(
        &mut self,
        handle: &str,
        now: Instant,
    ) -> Result<AuthorizationRequest, Error> {
        self.prune(now);
        let index = self.pending_index(handle)?;
        Ok(self.entries.swap_remove(index).request)
    }

    fn issue(
        &self,
        now: Instant,
        family_until: Option<Instant>,
    ) -> Result<(Tokens, Digest32, Digest32, Instant), Error> {
        let (access_token, access) = self.fresh()?;
        let (refresh_token, refresh) = self.fresh()?;
        if same(&access, &refresh) {
            return Err(Error::Unavailable);
        }
        let until = now + ACCESS_TTL;
        let access_until = family_until.map_or(until, |family| until.min(family));
        Ok((
            Tokens {
                access_token,
                refresh_token,
                expires_in: access_until.duration_since(now).as_secs(),
            },
            access,
            refresh,
            access_until,
        ))
    }

    pub fn exchange(
        &mut self,
        code: &str,
        binding: &Binding,
        verifier: &str,
        now: Instant,
    ) -> Result<Tokens, Error> {
        self.prune(now);
        let digest = token_digest(code).ok_or(Error::InvalidGrant)?;
        let verifier = verifier_digest(verifier).ok_or(Error::InvalidGrant)?;
        let index = self
            .entries
            .iter()
            .position(|entry| {
                entry.request.binding == *binding
                    && same(&entry.request.challenge, &verifier)
                    && matches!(&entry.stage,
                    Stage::Approved { code, .. } | Stage::Active { code, .. }
                    if same(code, &digest))
            })
            .ok_or(Error::InvalidGrant)?;
        if matches!(self.entries[index].stage, Stage::Active { .. }) {
            // A correctly bound code replay invalidates the issued family.
            self.entries.swap_remove(index);
            return Err(Error::InvalidGrant);
        }
        let Stage::Approved {
            code,
            local_client,
            mode,
            optional_scopes,
            persistent,
            ..
        } = &self.entries[index].stage
        else {
            return Err(Error::InvalidGrant);
        };
        let code = *code;
        let local_client = local_client.clone();
        let mode = *mode;
        let optional_scopes = optional_scopes.clone();
        let family_until = (!persistent).then_some(now + FAMILY_TTL);
        let (tokens, access, refresh, access_until) = self.issue(now, family_until)?;
        self.entries[index].stage = Stage::Active {
            code,
            local_client,
            mode,
            optional_scopes,
            access,
            refresh,
            spent_refresh: Vec::new(),
            access_until,
            family_until,
        };
        Ok(tokens)
    }

    pub fn refresh(
        &mut self,
        token: &str,
        client_id: &str,
        resource: &str,
        now: Instant,
    ) -> Result<Tokens, Error> {
        self.prune(now);
        let digest = token_digest(token).ok_or(Error::InvalidGrant)?;
        let index = self
            .entries
            .iter()
            .position(|entry| {
                entry.request.binding.client_id == client_id
                    && entry.request.binding.resource == resource
                    && matches!(&entry.stage, Stage::Active { refresh, spent_refresh, .. }
                    if same(refresh, &digest) || spent_refresh.iter().any(|old| same(old, &digest)))
            })
            .ok_or(Error::InvalidGrant)?;
        let Stage::Active {
            refresh,
            spent_refresh,
            family_until,
            ..
        } = &self.entries[index].stage
        else {
            return Err(Error::InvalidGrant);
        };
        if !same(refresh, &digest)
            || (family_until.is_some() && spent_refresh.len() >= MAX_ROTATIONS)
        {
            // Known replay invalidates the family. Legacy sessions also retain
            // their original absolute lifetime and rotation ceiling.
            self.entries.swap_remove(index);
            return Err(Error::InvalidGrant);
        }
        let (tokens, new_access, new_refresh, new_until) = self.issue(now, *family_until)?;
        let Stage::Active {
            access,
            refresh,
            spent_refresh,
            access_until,
            family_until,
            ..
        } = &mut self.entries[index].stage
        else {
            return Err(Error::InvalidGrant);
        };
        if family_until.is_none() && spent_refresh.len() == MAX_ROTATIONS {
            spent_refresh.remove(0);
        }
        spent_refresh.push(*refresh);
        *access = new_access;
        *refresh = new_refresh;
        *access_until = new_until;
        Ok(tokens)
    }

    pub fn authenticate(
        &self,
        token: &str,
        resource: &str,
        now: Instant,
    ) -> Option<AccessIdentity<'_>> {
        let digest = token_digest(token)?;
        self.entries.iter().find_map(|entry| {
            if resource != entry.request.binding.resource {
                return None;
            }
            let Stage::Active {
                code,
                access,
                local_client,
                mode,
                optional_scopes,
                access_until,
                family_until,
                ..
            } = &entry.stage
            else {
                return None;
            };
            (now < *access_until
                && family_until.is_none_or(|until| now < until)
                && same(access, &digest))
            .then_some(
                AccessIdentity {
                    local_client,
                    oauth_client: &entry.request.binding.client_id,
                    resource: &entry.request.binding.resource,
                    family: *code,
                    mode: *mode,
                    optional_scopes,
                    access_remaining: access_until.saturating_duration_since(now),
                    persistent: family_until.is_none(),
                },
            )
        })
    }

    /// Re-verify grant-family liveness for an HTTP request that already passed
    /// bearer authentication at admission, so a concurrent refresh rotation
    /// cannot race the request's dispatch worker into a spurious 401.
    pub fn authenticate_family(
        &self,
        family: &Digest32,
        oauth_client: &str,
        resource: &str,
        now: Instant,
    ) -> Option<AccessIdentity<'_>> {
        self.entries.iter().find_map(|entry| {
            if entry.request.binding.client_id != oauth_client
                || entry.request.binding.resource != resource
            {
                return None;
            }
            let Stage::Active {
                code,
                local_client,
                mode,
                optional_scopes,
                access_until,
                family_until,
                ..
            } = &entry.stage
            else {
                return None;
            };
            (now < *access_until
                && family_until.is_none_or(|until| now < until)
                && same(code, family))
            .then_some(AccessIdentity {
                local_client,
                oauth_client: &entry.request.binding.client_id,
                resource: &entry.request.binding.resource,
                family: *code,
                mode: *mode,
                optional_scopes,
                access_remaining: access_until.saturating_duration_since(now),
                persistent: family_until.is_none(),
            })
        })
    }

    pub(crate) fn matches_active_refresh(
        &self,
        family: &Digest32,
        oauth_client: &str,
        resource: &str,
        expected_refresh_digest: &Digest32,
        now: Instant,
    ) -> bool {
        self.entries.iter().any(|entry| {
            entry.request.binding.client_id == oauth_client
                && entry.request.binding.resource == resource
                && matches!(
                    &entry.stage,
                    Stage::Active {
                        code,
                        refresh,
                        family_until,
                        ..
                    } if same(code, family)
                        && same(refresh, expected_refresh_digest)
                        && family_until.is_none_or(|until| now < until)
                )
        })
    }

    /// Advance all monotonic OAuth deadlines by time spent suspended (`CLOCK_BOOTTIME` -
    /// `CLOCK_MONOTONIC`) and prune expired non-persistent entries.
    pub(crate) fn advance_suspended(&mut self, suspend: Duration, now: Instant) {
        fn shift(deadline: &mut Instant, suspend: Duration, now: Instant) {
            let remaining = deadline.saturating_duration_since(now).saturating_sub(suspend);
            *deadline = now + remaining;
        }

        if suspend.is_zero() {
            return;
        }
        for entry in &mut self.entries {
            match &mut entry.stage {
                Stage::Pending { until, .. } | Stage::Approved { until, .. } => {
                    shift(until, suspend, now);
                }
                Stage::Active {
                    access_until,
                    family_until,
                    ..
                } => {
                    shift(access_until, suspend, now);
                    if let Some(until) = family_until.as_mut() {
                        shift(until, suspend, now);
                    }
                }
            }
        }
        self.prune(now);
    }

    /// Local operator revocation applies to pending issued codes and all
    /// active families of this native client. Unapproved requests cannot
    /// acquire this client without a subsequent explicit local approval.
    pub fn revoke_local_client(&mut self, local_client: &str) {
        self.entries.retain(|entry| {
            !matches!(&entry.stage, Stage::Approved { local_client: id, .. }
                | Stage::Active { local_client: id, .. } if id == local_client)
        });
    }

    pub(crate) fn revoke_oauth_client(&mut self, client_id: &str) {
        self.entries
            .retain(|entry| entry.request.binding.client_id != client_id);
    }

    pub(crate) fn invalidate_unredeemed(&mut self, client_id: &str) {
        self.entries.retain(|entry| {
            entry.request.binding.client_id != client_id || matches!(entry.stage, Stage::Active { .. })
        });
    }

    pub(crate) fn invalidate_pending(&mut self, client_id: &str) {
        self.entries.retain(|entry| {
            entry.request.binding.client_id != client_id || !matches!(entry.stage, Stage::Pending { .. })
        });
    }

    /// Explicit local mode escalation for already redeemed persistent connections.
    /// Pending codes and legacy expiring grants never gain native authority.
    /// Return whether any legacy active family had to be revoked.
    pub(crate) fn elevate_persistent_oauth_client(&mut self, client_id: &str, now: Instant) -> bool {
        self.prune(now);
        let mut reauth = false;
        self.entries.retain_mut(|entry| {
            if entry.request.binding.client_id != client_id {
                return true;
            }
            match &mut entry.stage {
                Stage::Active { mode, family_until: None, .. } => {
                    *mode = ConnectionMode::Yolo;
                    true
                }
                Stage::Active { .. } => {
                    reauth = true;
                    false
                }
                _ => false,
            }
        });
        reauth
    }

    /// Immediately downgrade any approved or active grant families for `client_id`
    /// back to Standard. Persistent grants may later be elevated only by an explicit local mode switch.
    pub fn downgrade_oauth_client(&mut self, client_id: &str) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            if entry.request.binding.client_id != client_id {
                continue;
            }
            match &mut entry.stage {
                Stage::Approved { mode, .. } | Stage::Active { mode, .. }
                    if *mode != ConnectionMode::Standard =>
                {
                    *mode = ConnectionMode::Standard;
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }

    pub fn client_family_modes(&self, client_id: &str, now: Instant) -> Vec<ConnectionMode> {
        self.entries
            .iter()
            .filter_map(|entry| {
                if entry.request.binding.client_id != client_id {
                    return None;
                }
                match &entry.stage {
                    Stage::Active {
                        mode, family_until, ..
                    } if family_until.is_none_or(|until| now < until) => Some(*mode),
                    _ => None,
                }
            })
            .collect()
    }

    /// Tighten or revoke approved optional scopes across pending approved codes
    /// and active families without ever silently widening an existing family.
    pub(crate) fn clamp_optional_scopes(
        &mut self,
        max_timeshift: Option<usize>,
        retained_roots: &std::collections::BTreeMap<String, serde_json::Value>,
    ) {
        for entry in &mut self.entries {
            match &mut entry.stage {
                Stage::Approved { optional_scopes, .. } | Stage::Active { optional_scopes, .. } => {
                    optional_scopes.clamp(max_timeshift, retained_roots);
                }
                Stage::Pending { .. } => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    const RESOURCE: &str = "https://veyl.example/mcp";

    fn binding(client: &str, redirect: &str, resource: &str) -> Binding {
        Binding::new(client, redirect, resource).unwrap()
    }

    fn registered() -> Binding {
        binding("chat", "https://client.example/callback", RESOURCE)
    }

    fn request() -> AuthorizationRequest {
        AuthorizationRequest::new(registered(), CHALLENGE, "S256", Some("opaque-state")).unwrap()
    }

    fn approved(store: &mut GrantStore, now: Instant, local: &str) -> ApprovedCode {
        let pending = store.begin(request(), now).unwrap();
        assert!(store.pending(&pending, now).is_ok());
        store.approve_local(&pending, local, now).unwrap()
    }

    #[test]
    fn rfc7636_known_vector_and_strict_challenge() {
        assert_eq!(
            URL_SAFE_NO_PAD.encode(verifier_digest(VERIFIER).unwrap()),
            CHALLENGE
        );
        for invalid in [
            "",
            "plain",
            &"x".repeat(42),
            &"x".repeat(44),
            &format!("{CHALLENGE}="),
        ] {
            assert!(AuthorizationRequest::new(registered(), invalid, "S256", None).is_err());
        }
        assert!(AuthorizationRequest::new(registered(), CHALLENGE, "plain", None).is_err());
        assert!(verifier_digest(&"a".repeat(42)).is_none());
        assert!(verifier_digest(&"a".repeat(129)).is_none());
        assert!(verifier_digest(&format!("{}+", "a".repeat(42))).is_none());
        assert!(verifier_digest(&"a".repeat(128)).is_some());
    }

    #[test]
    fn approval_is_required_one_use_and_state_bound() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let pending = store.begin(request(), now).unwrap();
        assert!(
            store
                .exchange(&pending, &registered(), VERIFIER, now)
                .is_err()
        );
        let code = store.approve_local(&pending, "local-a", now).unwrap();
        assert!(store.approve_local(&pending, "local-b", now).is_err());
        assert_eq!(code.state.as_deref(), Some("opaque-state"));
        assert_eq!(
            code.binding.redirect_uri(),
            "https://client.example/callback"
        );
        let tokens = store
            .exchange(&code.code, &registered(), VERIFIER, now)
            .unwrap();
        let identity = store
            .authenticate(&tokens.access_token, RESOURCE, now)
            .unwrap();
        assert_eq!(identity.local_client, "local-a");
        assert_eq!(identity.oauth_client, "chat");
        assert_eq!(tokens.expires_in, ACCESS_TTL.as_secs());
        assert!(
            store
                .exchange(&code.code, &registered(), VERIFIER, now)
                .is_err()
        );
        assert!(
            store
                .authenticate(&tokens.access_token, RESOURCE, now)
                .is_none()
        );
        assert!(
            store
                .refresh(&tokens.refresh_token, "chat", RESOURCE, now)
                .is_err()
        );
    }

    #[test]
    fn exact_binding_and_pkce_no_token_on_mismatch() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let code = approved(&mut store, now, "local-a");
        for other in [
            binding("other", "https://client.example/callback", RESOURCE),
            binding("chat", "https://client.example/callback/evil", RESOURCE),
            binding(
                "chat",
                "https://client.example/callback",
                "https://other.example/mcp",
            ),
        ] {
            assert!(store.exchange(&code.code, &other, VERIFIER, now).is_err());
        }
        assert!(
            store
                .exchange(&code.code, &registered(), &"a".repeat(43), now)
                .is_err()
        );
        let tokens = store
            .exchange(&code.code, &registered(), VERIFIER, now)
            .unwrap();
        assert!(
            store
                .authenticate(&tokens.access_token, "https://other.example/mcp", now)
                .is_none()
        );
        assert!(
            store
                .authenticate(&tokens.refresh_token, RESOURCE, now)
                .is_none()
        );
        assert!(
            store
                .authenticate(&tokens.access_token, RESOURCE, now)
                .is_some()
        );
    }

    #[test]
    fn expiry_and_denial_are_fail_closed() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let pending = store.begin(request(), now).unwrap();
        assert!(store.pending(&pending, now + PENDING_TTL).is_err());
        assert!(
            store
                .approve_local(&pending, "local-a", now + PENDING_TTL)
                .is_err()
        );
        let t = now + PENDING_TTL;
        let pending = store.begin(request(), t).unwrap();
        store.deny_local(&pending, t).unwrap();
        assert!(store.approve_local(&pending, "local-a", t).is_err());
        let code = approved(&mut store, t, "local-a");
        assert!(
            store
                .exchange(&code.code, &registered(), VERIFIER, t + CODE_TTL)
                .is_err()
        );
        let t = t + CODE_TTL;
        let code = approved(&mut store, t, "local-a");
        let tokens = store
            .exchange(&code.code, &registered(), VERIFIER, t)
            .unwrap();
        assert!(
            store
                .authenticate(&tokens.access_token, RESOURCE, t + ACCESS_TTL)
                .is_none()
        );
        assert!(
            store
                .refresh(&tokens.refresh_token, "chat", RESOURCE, t + FAMILY_TTL)
                .is_err()
        );
    }

    #[test]
    fn refresh_rotates_both_tokens_and_replay_revokes_family() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let code = approved(&mut store, now, "local-a");
        let first = store
            .exchange(&code.code, &registered(), VERIFIER, now)
            .unwrap();
        let t = now + ACCESS_TTL;
        assert!(
            store
                .refresh(&first.refresh_token, "other", RESOURCE, t)
                .is_err()
        );
        assert!(
            store
                .refresh(&first.refresh_token, "chat", "https://other.example/mcp", t)
                .is_err()
        );
        assert!(
            store
                .refresh(&first.access_token, "chat", RESOURCE, t)
                .is_err()
        );
        let second = store
            .refresh(&first.refresh_token, "chat", RESOURCE, t)
            .unwrap();
        assert_ne!(first.access_token, second.access_token);
        assert_ne!(first.refresh_token, second.refresh_token);
        assert!(
            store
                .authenticate(&first.access_token, RESOURCE, t)
                .is_none()
        );
        assert!(
            store
                .authenticate(&second.access_token, RESOURCE, t)
                .is_some()
        );
        assert!(
            store
                .refresh(&first.refresh_token, "chat", RESOURCE, t)
                .is_err()
        );
        assert!(
            store
                .authenticate(&second.access_token, RESOURCE, t)
                .is_none()
        );
        assert!(
            store
                .refresh(&second.refresh_token, "chat", RESOURCE, t)
                .is_err()
        );
    }

    #[test]
    fn revoke_scoped_to_native_client_and_restart_invalidates() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let a = approved(&mut store, now, "local-a");
        let b = approved(&mut store, now, "local-b");
        let still_pending_code = approved(&mut store, now, "local-a");
        let a = store
            .exchange(&a.code, &registered(), VERIFIER, now)
            .unwrap();
        let b = store
            .exchange(&b.code, &registered(), VERIFIER, now)
            .unwrap();
        store.revoke_local_client("local-a");
        assert!(store.authenticate(&a.access_token, RESOURCE, now).is_none());
        assert!(
            store
                .refresh(&a.refresh_token, "chat", RESOURCE, now)
                .is_err()
        );
        assert!(
            store
                .exchange(&still_pending_code.code, &registered(), VERIFIER, now)
                .is_err()
        );
        assert_eq!(
            store
                .authenticate(&b.access_token, RESOURCE, now)
                .unwrap()
                .local_client,
            "local-b"
        );
        assert!(
            GrantStore::default()
                .authenticate(&b.access_token, RESOURCE, now)
                .is_none()
        );
    }

    #[test]
    fn capacity_and_family_lifetime_are_bounded() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        for _ in 0..MAX_GRANTS {
            store.begin(request(), now).unwrap();
        }
        assert_eq!(store.begin(request(), now), Err(Error::Capacity));
        let t = now + PENDING_TTL;
        let code = approved(&mut store, t, "local-a");
        let tokens = store
            .exchange(&code.code, &registered(), VERIFIER, t)
            .unwrap();
        let near_end = t + FAMILY_TTL - Duration::from_secs(1);
        let renewed = store
            .refresh(&tokens.refresh_token, "chat", RESOURCE, near_end)
            .unwrap();
        assert_eq!(renewed.expires_in, 1);
        assert!(
            store
                .authenticate(&renewed.access_token, RESOURCE, t + FAMILY_TTL)
                .is_none()
        );
    }

    #[test]
    fn rotation_budget_requires_new_approval() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let code = approved(&mut store, now, "local-a");
        let mut tokens = store
            .exchange(&code.code, &registered(), VERIFIER, now)
            .unwrap();
        for _ in 0..MAX_ROTATIONS {
            tokens = store
                .refresh(&tokens.refresh_token, "chat", RESOURCE, now)
                .unwrap();
        }
        assert!(
            store
                .refresh(&tokens.refresh_token, "chat", RESOURCE, now)
                .is_err()
        );
        assert!(
            store
                .authenticate(&tokens.access_token, RESOURCE, now)
                .is_none()
        );
    }

    #[test]
    fn connection_mode_defaults_to_standard_and_downgrades_immediately() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let std_req = store.begin(request(), now).unwrap();
        let std_code = store.approve_local(&std_req, "local-a", now).unwrap();
        let std_tokens = store
            .exchange(&std_code.code, &registered(), VERIFIER, now)
            .unwrap();
        assert_eq!(
            store
                .authenticate(&std_tokens.access_token, RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Standard
        );

        let yolo_req = store.begin(request(), now).unwrap();
        let yolo_code = store
            .approve_local_with_mode(&yolo_req, "local-a", ConnectionMode::Yolo, now)
            .unwrap();
        let yolo_tokens = store
            .exchange(&yolo_code.code, &registered(), VERIFIER, now)
            .unwrap();
        assert_eq!(
            store
                .authenticate(&yolo_tokens.access_token, RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Yolo
        );
        let refreshed = store
            .refresh(&yolo_tokens.refresh_token, "chat", RESOURCE, now)
            .unwrap();
        assert_eq!(
            store
                .authenticate(&refreshed.access_token, RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Yolo
        );

        assert!(store.downgrade_oauth_client("chat"));
        assert_eq!(
            store
                .authenticate(&refreshed.access_token, RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Standard
        );
        assert_eq!(
            store.client_family_modes("chat", now),
            vec![ConnectionMode::Standard, ConnectionMode::Standard]
        );
    }

    #[test]
    fn reconsent_to_standard_clamps_old_yolo_families_across_later_yolo_grant() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let old_req = store.begin(request(), now).unwrap();
        let old_code = store
            .approve_local_with_mode(&old_req, "local-a", ConnectionMode::Yolo, now)
            .unwrap();
        let old_tokens = store
            .exchange(&old_code.code, &registered(), VERIFIER, now)
            .unwrap();
        assert_eq!(
            store
                .authenticate(&old_tokens.access_token, RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Yolo
        );

        let std_req = store.begin(request(), now).unwrap();
        let std_code = store
            .approve_local_with_mode(&std_req, "local-a", ConnectionMode::Standard, now)
            .unwrap();
        assert!(store.downgrade_oauth_client("chat"));
        let _std_tokens = store
            .exchange(&std_code.code, &registered(), VERIFIER, now)
            .unwrap();

        let new_req = store.begin(request(), now).unwrap();
        let new_code = store
            .approve_local_with_mode(&new_req, "local-a", ConnectionMode::Yolo, now)
            .unwrap();
        let new_tokens = store
            .exchange(&new_code.code, &registered(), VERIFIER, now)
            .unwrap();
        assert_eq!(
            store
                .authenticate(&new_tokens.access_token, RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Yolo
        );
        // Old family stays permanently Standard even after fresh YOLO grant.
        assert_eq!(
            store
                .authenticate(&old_tokens.access_token, RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Standard
        );
    }

    #[test]
    fn optional_scopes_bind_per_family_never_widen_and_clamp_on_narrow() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let req_old = store.begin(request(), now).unwrap();
        let code_old = store
            .approve_local_connection(&req_old, "local-a", ConnectionMode::Yolo, now, true)
            .unwrap();
        let mut old_tokens = store
            .exchange(&code_old.code, &registered(), VERIFIER, now)
            .unwrap();

        let mut scope = YoloOptionalScope {
            timeshift_retention_count: Some(12),
            workspace_roots: std::collections::BTreeMap::from([(
                "rea".to_owned(),
                serde_json::json!({"root": "/tmp/ws-a", "provider_only": true}),
            )]),
        };
        let req_new = store.begin(request(), now).unwrap();
        let code_new = store
            .approve_local_connection_with_scopes(
                &req_new,
                "local-a",
                ConnectionMode::Yolo,
                scope.clone(),
                now,
                true,
            )
            .unwrap();
        let mut new_tokens = store
            .exchange(&code_new.code, &registered(), VERIFIER, now)
            .unwrap();

        assert!(store.authenticate(&old_tokens.access_token, RESOURCE, now).unwrap().optional_scopes.is_empty());
        assert_eq!(
            store.authenticate(&new_tokens.access_token, RESOURCE, now).unwrap().optional_scopes,
            &scope
        );

        // Widening policy later must not grant old family any new optional scopes, even after refresh.
        old_tokens = store.refresh(&old_tokens.refresh_token, "chat", RESOURCE, now).unwrap();
        new_tokens = store.refresh(&new_tokens.refresh_token, "chat", RESOURCE, now).unwrap();
        let wide_roots = std::collections::BTreeMap::from([
            ("rea".to_owned(), serde_json::json!({"root": "/tmp/ws-a", "provider_only": true})),
            ("rust-anything".to_owned(), serde_json::json!({"root": "/tmp/ws-b", "provider_only": true})),
        ]);
        store.clamp_optional_scopes(Some(32), &wide_roots);
        assert!(store.authenticate(&old_tokens.access_token, RESOURCE, now).unwrap().optional_scopes.is_empty());
        assert_eq!(store.authenticate(&new_tokens.access_token, RESOURCE, now).unwrap().optional_scopes, &scope);

        // Narrowing immediately clamps retention and revokes removed folders.
        let narrowed = std::collections::BTreeMap::from([
            ("rust-anything".to_owned(), serde_json::json!({"root": "/tmp/ws-b", "provider_only": true})),
        ]);
        store.clamp_optional_scopes(Some(4), &narrowed);
        scope.timeshift_retention_count = Some(4);
        scope.workspace_roots.clear();
        assert_eq!(store.authenticate(&new_tokens.access_token, RESOURCE, now).unwrap().optional_scopes, &scope);
        store.clamp_optional_scopes(None, &narrowed);
        assert!(store.authenticate(&new_tokens.access_token, RESOURCE, now).unwrap().optional_scopes.is_empty());
    }

    #[test]
    fn suspend_advances_access_and_preserves_persistent_refresh_while_family_check_survives_rotation() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let req = store.begin(request(), now).unwrap();
        let code = store
            .approve_local_connection(&req, "local-a", ConnectionMode::Yolo, now, true)
            .unwrap();
        let first = store.exchange(&code.code, &registered(), VERIFIER, now).unwrap();
        let admitted = store.authenticate(&first.access_token, RESOURCE, now).unwrap();
        let family = admitted.family;

        let rotated = store.refresh(&first.refresh_token, "chat", RESOURCE, now).unwrap();
        assert!(store.authenticate(&first.access_token, RESOURCE, now).is_none());
        assert_eq!(
            store
                .authenticate_family(&family, "chat", RESOURCE, now)
                .unwrap()
                .mode,
            ConnectionMode::Yolo
        );

        // Short suspend keeps current access token active with reduced TTL.
        store.advance_suspended(Duration::from_secs(300), now);
        let after_short = store.authenticate(&rotated.access_token, RESOURCE, now).unwrap();
        assert!(after_short.access_remaining <= ACCESS_TTL - Duration::from_secs(300));

        // Suspend past 15-min access TTL expires the access token (and unrotated family checks),
        // yet persistent refresh survives.
        store.advance_suspended(Duration::from_secs(900), now);
        assert!(store.authenticate(&rotated.access_token, RESOURCE, now).is_none());
        assert!(store.authenticate_family(&family, "chat", RESOURCE, now).is_none());
        let recovered = store.refresh(&rotated.refresh_token, "chat", RESOURCE, now).unwrap();
        assert!(store.authenticate(&recovered.access_token, RESOURCE, now).is_some());
        assert!(store.authenticate_family(&family, "chat", RESOURCE, now).is_some());

        // Revocation invalidates authenticate_family immediately.
        store.revoke_oauth_client("chat");
        assert!(store.authenticate_family(&family, "chat", RESOURCE, now).is_none());
    }
}
