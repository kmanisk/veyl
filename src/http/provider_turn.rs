//! HTTP adapter for independent provider attestations. The configured public
//! keys are operator authority; the MCP bearer alone cannot create evidence.
use super::{Client, Configuration, SessionScope, State};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hyper::HeaderMap;
use mcp_gateway::core::{
    credential::decode_sha256,
    provider_turn::{Binding, CLAIM_BYTES, Claims, Id, TrustedProvider, VerifiedTurn},
};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub(super) const EVIDENCE_HEADER: &str = "veyl-provider-evidence";
pub(super) const BINDING_HEADER: &str = "veyl-provider-binding";
const WIRE_BYTES: usize = CLAIM_BYTES + 64;
const ENCODED_BYTES: usize = (WIRE_BYTES * 4).div_ceil(3);

pub(super) fn parse_keys(raw: Option<&Value>) -> Result<Vec<TrustedProvider>, String> {
    let Some(raw) = raw else {
        return Ok(Vec::new());
    };
    let map = raw
        .as_object()
        .filter(|m| !m.is_empty() && m.len() <= 16)
        .ok_or("Expected 1..=16 trusted provider keys")?;
    let mut keys = Vec::with_capacity(map.len());
    let mut seen = Vec::with_capacity(map.len());
    for (provider, value) in map {
        let provider = decode_sha256(provider)?;
        let public = decode_sha256(value.as_str().ok_or("Expected Ed25519 public key hex")?)?;
        if provider == [0; 32] || public == [0; 32] || seen.contains(&public) {
            return Err("Invalid or duplicate provider trust anchor".into());
        }
        seen.push(public);
        keys.push(TrustedProvider::new(provider, public));
    }
    Ok(keys)
}

// Bind to the actual policy, credential, transport grant and random session.
// A policy change invalidates the old session's proof context. The binding
// challenge is public to that authenticated client; the signing key is not.
pub(super) fn binding(
    client: &Client,
    settings: &Configuration,
    scope: &SessionScope,
    session: &str,
) -> Option<Binding> {
    if session.len() != 48 || !session.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')) {
        return None;
    }
    let mut id = [0u8; 24];
    for (i, byte) in id.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&session[i * 2..i * 2 + 2], 16).ok()?;
    }
    let mut hash = Sha256::new();
    hash.update(b"VEYL-HTTP-PROVIDER-BINDING-V1\0");
    hash.update(settings.digest);
    hash.update(client.credential_digest());
    hash.update([u8::from(scope.0)]);
    if let Some((family, registration)) = &scope.1 {
        hash.update([1]);
        hash.update(family);
        hash.update(registration.as_bytes());
    } else {
        hash.update([0]);
    }
    Some(Binding {
        client: Sha256::digest(client.id.as_bytes()).into(),
        session: id,
        authorization: hash.finalize().into(),
    })
}

pub(super) fn challenge(b: &Binding) -> String {
    let mut raw = [0u8; 88];
    raw[..32].copy_from_slice(&b.client);
    raw[32..56].copy_from_slice(&b.session);
    raw[56..].copy_from_slice(&b.authorization);
    URL_SAFE_NO_PAD.encode(raw)
}

pub(super) struct Evidence {
    wire: [u8; WIRE_BYTES],
    body_hash: Id,
}
impl Evidence {
    pub(super) fn parse(headers: &HeaderMap) -> Option<Self> {
        let header = super::one(headers, EVIDENCE_HEADER)?;
        if header.len() != ENCODED_BYTES {
            return None;
        }
        let mut wire = [0; WIRE_BYTES];
        if URL_SAFE_NO_PAD.decode_slice(header, &mut wire).ok()? != WIRE_BYTES {
            return None;
        }
        Some(Self {
            wire,
            body_hash: [0; 32],
        })
    }
    pub(super) fn bind_body(&mut self, body: &[u8]) {
        self.body_hash = Sha256::digest(body).into();
    }
    pub(super) fn verify(
        &self,
        binding: Binding,
        client: &Client,
        now: u64,
    ) -> Option<VerifiedTurn> {
        let (wire, signature) = self.wire.split_at(CLAIM_BYTES);
        let claims = Claims::decode(wire).ok()?;
        let provider = client
            .provider_turn_keys
            .iter()
            .find(|p| p.provider() == claims.provider)?;
        provider
            .verify(&binding, &self.body_hash, wire, signature, now)
            .ok()
    }
}

use crate::tools::{
    provider_sessions::{self, Control},
    registry::{Tool, tool_text},
};
use mcp_gateway::security::policy::ExecutionMode;

pub(super) fn session_schema(schema: &mut Value) {
    schema["description"] = serde_json::json!(
        "Provider-bound checkpoint and continuation control. Requires fresh signed provider evidence. Automatic capture precedes mutations. Compact freezes the source until a signed resume or abort; recover rebinds the same conversation after disconnect. Cursors and briefs are private context, not authorization."
    );
    let props = &mut schema["inputSchema"]["properties"];
    props["action"]["enum"] = serde_json::json!([
        "list",
        "preview",
        "restore",
        "clear",
        "recover_delete",
        "prune_dirs",
        "preview_tree",
        "restore_tree",
        "batch_status",
        "recover_batch_delete",
        "session_status",
        "compact_session",
        "resume_session",
        "recover_session",
        "abort_session_handoff"
    ]);
    if let Some(obj) = props.as_object_mut() {
        obj.remove("paths");
        obj.remove("request_id");
    }
    props["cursor"] = serde_json::json!({"type":"string","maxLength":130});
    props["brief"] = serde_json::json!({"type":"string","minLength":200,"maxLength":48000});
}

/// Only scoped mutations and the separately granted ephemeral supervisor are
/// covered. Detached jobs and native host writes remain outside this fence.
pub(super) fn supported(tool: Tool, client: &Client) -> bool {
    !client.provider_turn_keys.is_empty()
        && client.mode == ExecutionMode::Standard
        && client.extra_roots.is_empty()
        && client.job_extra_roots.is_empty()
        && matches!(
            tool,
            Tool::WriteFile
                | Tool::ApplyPatch
                | Tool::CosApplyPatch
                | Tool::EditFile
                | Tool::CreateDirectory
                | Tool::ProjectCheckpoint
                | Tool::CosExecCommand
                | Tool::CosWriteStdin
                | Tool::CosUpdatePlan
                | Tool::CosSessionFinish
                | Tool::CosUsage
                | Tool::CosAgents
                | Tool::CosCodeMode
                | Tool::CosAskUser
                | Tool::CosUserRequestStatus
                | Tool::CosSaveImage
                | Tool::ViewImage
        )
}

/// An explicitly granted Standard provider client can supply the same
/// image-export authority to its matching OAuth workspace.
pub(super) fn image_export_granted(client: &Client) -> bool {
    supported(Tool::CosSaveImage, client)
        && client.automatic_project_checkpoints
        && [Tool::ReadFile, Tool::WriteFile, Tool::ProjectCheckpoint, Tool::CosUsage, Tool::CosSaveImage]
            .iter().all(|tool| client.tools.contains(tool) && client.actions.contains(&tool.action()))
}

fn account(client: &Client, args: Option<&Value>) -> Result<Option<u64>, Value> {
    if !client.tools.contains(&Tool::CosUsage) {
        return Ok(None);
    }
    args.map(provider_sessions::json_bytes)
        .transpose()
        .map(|n| Some(n.unwrap_or(0)))
        .map_err(session_error)
}

/// Signed reads from command- or usage-enabled clients advance the durable turn.
/// Unsigned reads remain compatible with the existing read-only surface.
pub(super) fn observe_signed_read(
    state: &State,
    settings: &Configuration,
    client: &Client,
    verified: &VerifiedTurn,
    transport: &str,
    args: Option<&Value>,
) -> Result<Option<provider_sessions::Lease>, Value> {
    let _gate = state
        .cos_commands
        .admission()
        .map_err(crate::jobs::cos_exec::error)?;
    let now = super::unix_seconds();
    if verified.claims().expires_at <= now {
        return Err(session_error(provider_sessions::Error::Unverified));
    }
    let bytes = account(client, args)?;
    let lease =
        provider_sessions::begin(state.policy.path(), verified, None, now, settings.digest, bytes, |owner| {
            let owner = crate::jobs::cos_exec::Owner {
                client: client.id.clone(),
                transport: transport.to_owned(),
                turn: Some(verified.turn_digest_for(owner)),
                fence_owner: Some(owner),
                revision: settings.digest,
            };
            if state.cos_commands.quiesce(&client.root, &owner, true) {
                Ok(())
            } else {
                Err(provider_sessions::Error::CommandBusy)
            }
        })
        .map_err(session_error)?;
    if bytes.is_some() {
        Ok(Some(lease))
    } else {
        lease.finish(true, None).map_err(session_error)?;
        Ok(None)
    }
}

pub(super) fn finish_read(
    lease: Option<provider_sessions::Lease>,
    result: Option<Value>,
) -> Option<Value> {
    if let Some(lease) = lease
        && lease
            .finish(
                result.as_ref().is_some_and(|v| v["isError"] == false),
                result.as_ref(),
            )
            .is_err()
    {
        return Some(tool_text(
            true,
            r#"{"code":"PROVIDER_OUTCOME_UNCERTAIN","message":"Session outcome publication failed; inspect before retrying"}"#,
        ));
    }
    result
}

#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch(
    state: &State,
    settings: &Configuration,
    client: &Client,
    verified: &VerifiedTurn,
    tool: Tool,
    args: Option<&Value>,
    now: u64,
    oauth_identity: Option<&mcp_gateway::http_common::oauth_http::Identity>,
    transport: &str,
    command_request: Option<&str>,
    cancellation: Option<&crate::upstream::Cancellation>,
) -> Value {
    let deny = || tool_text(true, super::PROVIDER_TURN_UNVERIFIED);
    let is_oauth = oauth_identity.is_some();
    if is_oauth && tool != Tool::CosSaveImage || !supported(tool, client) {
        return deny();
    }
    let audited = super::audit("policy.checked");
    let permits =
        |tool| super::permit_tool(tool, client, state, settings, audited, now, is_oauth).is_ok();
    // OAuth export uses checkpoint capture internally without advertising the
    // standalone checkpoint or usage tools to the OAuth connection.
    let capture = |tool| super::permit_tool(tool, client, state, settings, audited, now, false).is_ok();
    if !permits(tool) || !capture(Tool::ProjectCheckpoint) || !permits(Tool::ReadFile) {
        return deny();
    }
    let Some(root) = client
        .mutation_root
        .as_ref()
        .and_then(|root| root.strict_alias_scope().ok())
    else {
        return deny();
    };
    let allowed = |relative: &str| {
        let path = root.path().join(relative);
        !crate::protected_paths::denies_host_path(&path, state.policy.path(), settings, false)
            && !settings
                .oauth
                .as_ref()
                .is_some_and(|o| path.starts_with(&o.state_dir))
    };
    let workspace_str = root.path().to_string_lossy();
    let control = if tool.is_cos_session() {
        match Control::session_tool(tool, args, &root, &allowed, client.max_workers, &workspace_str) {
            Ok(control) => Some(control),
            Err(error) => return session_error(error),
        }
    } else if tool == Tool::ProjectCheckpoint {
        match args.map(Control::parse).transpose() {
            Ok(control) => control.flatten(),
            Err(error) => return session_error(error),
        }
    } else {
        None
    };
    let _command_gate = match state.cos_commands.admission() {
        Ok(guard) => guard,
        Err(code) => return crate::jobs::cos_exec::error(code),
    };
    let now = super::unix_seconds();
    if verified.claims().expires_at <= now {
        return deny();
    }
    let command_owner = |owner| crate::jobs::cos_exec::Owner {
        client: client.id.clone(),
        transport: transport.to_owned(),
        turn: Some(verified.turn_digest_for(owner)),
        fence_owner: Some(owner),
        revision: settings.digest,
    };
    // The durable registry lock spans admission, checkpoint capture, mutation,
    // and outcome publication. It also serializes continuation rebinds against
    // any old frontend request, including a disconnected HTTP caller.
    let keep_turn = matches!(
        tool,
        Tool::CosWriteStdin
            | Tool::CosUpdatePlan
            | Tool::CosUsage
            | Tool::CosAgents
            | Tool::CosAskUser
            | Tool::CosUserRequestStatus
    ) || tool == Tool::ProjectCheckpoint
        && args.and_then(|a| a.get("action")).and_then(Value::as_str) == Some("list");
    let bytes = match account(client, args) {
        Ok(bytes) => bytes,
        Err(error) => return error,
    };
    let record = |phase| {
        state
            .mutations
            .record_activity_mode(&client.id, tool.name(), "standard", phase)
    };
    let audit_operation = tool.is_cos_session() || tool == Tool::ViewImage;
    if audit_operation && !record(super::AuditPhase::Intent) {
        return tool_text(true, "Audit intent unavailable");
    }
    let mut lease = match provider_sessions::begin(
        state.policy.path(),
        verified,
        control,
        now,
        settings.digest,
        bytes,
        |owner| {
            if state
                .cos_commands
                .quiesce(root.path(), &command_owner(owner), keep_turn)
            {
                Ok(())
            } else {
                Err(provider_sessions::Error::CommandBusy)
            }
        },
    ) {
        Ok(lease) => lease,
        Err(error) => {
            if audit_operation {
                let _ = record(super::AuditPhase::Failure);
            }
            return session_error(error);
        }
    };
    if let Some(reply) = lease.take_reply() {
        let notification = lease.take_notification();
        drop(lease);
        if tool.is_cos_session() && !record(super::AuditPhase::Success) {
            return tool_text(
                true,
                r#"{"code":"PROVIDER_OUTCOME_UNCERTAIN","message":"Session control published; audit outcome unavailable"}"#,
            );
        }
        if let Some(event) = notification {
            crate::notifications::enqueue(state.policy.path(), event);
        }
        return tool_text(false, &reply.to_string());
    }
    let owner = format!("provider-turn-v1-{}", hex(&lease.owner()));
    let request = format!("auto:{}", hex(&verified.turn_digest_for(lease.owner())));
    let result = (|| {
        if tool == Tool::ViewImage {
            return provider_artifact(args, &root, &allowed, cancellation, verified.claims().expires_at);
        }
        if tool == Tool::CosSaveImage {
            if !permits(Tool::WriteFile) || !capture(Tool::CosUsage) {
                return deny();
            }
            let owner_id = oauth_identity.map(super::oauth::job_owner);
            let principal = owner_id.as_deref().unwrap_or(&client.id);
            let original = match crate::tools::image_export::generated_index(args, &allowed) {
                Ok(None) => None,
                Ok(Some(nth)) => {
                    let owner = crate::goals::Owner { id: principal, workspace: &client.root };
                    match crate::goals::browser::image_export::request(state.policy.path(), &owner,
                        (&verified.claims().conversation, &settings.digest), nth,
                        verified.claims().expires_at, cancellation)
                    {
                        Ok(bytes) => Some(bytes),
                        Err(error) => return tool_text(true, error),
                    }
                }
                Err(error) => return tool_text(true, error),
            };
            let now = super::unix_seconds();
            if cancellation.is_some_and(|token| token.check().is_err())
                || oauth_identity.is_some_and(|identity| now >= identity.expires_at
                    || !state.oauth.as_ref()
                        .and_then(|oauth| oauth.admit_family(settings, identity, now))
                        .is_some_and(|(_, current)| current == *identity && now < current.expires_at))
            {
                return deny();
            }
            return state.mutations.save_image(
                (args, original),
                &root,
                principal,
                now,
                (&owner, &request, &allowed),
                verified.claims().expires_at,
            );
        }
        if tool == Tool::CosCodeMode {
            return super::code_mode::dispatch(
                state,
                settings,
                client,
                &root,
                args,
                &owner,
                &request,
                &allowed,
                verified.claims().expires_at,
                verified.claims().request_number,
                cancellation,
            );
        }
        if matches!(tool, Tool::CosExecCommand | Tool::CosWriteStdin) {
            return super::cos_command(
                state,
                settings,
                client,
                tool,
                args,
                command_owner(lease.owner()),
                command_request,
                Some((
                    &root,
                    &owner,
                    &request,
                    &allowed,
                    verified.claims().expires_at,
                )),
                cancellation,
            );
        }
        if tool == Tool::ProjectCheckpoint {
            let Some(action) = args.and_then(|a| a.get("action")).and_then(Value::as_str) else {
                return deny();
            };
            let mutation = matches!(
                action,
                "restore"
                    | "restore_tree"
                    | "recover_delete"
                    | "recover_batch_delete"
                    | "prune_dirs"
                    | "reconstruct_subtree"
                    | "recover_reconstruction"
                    | "undo_reconstruction"
            );
            if mutation
                && (!permits_grant(Tool::RewindRestore, client, state, settings, audited, now)
                    || !permits(Tool::WriteFile))
                || action == "clear"
                    && !permits_grant(Tool::RewindClear, client, state, settings, audited, now)
                || !matches!(
                    action,
                    "list"
                        | "preview"
                        | "preview_tree"
                        | "batch_status"
                        | "reconstruct_status"
                        | "restore"
                        | "restore_tree"
                        | "recover_delete"
                        | "recover_batch_delete"
                        | "prune_dirs"
                        | "reconstruct_subtree"
                        | "recover_reconstruction"
                        | "undo_reconstruction"
                        | "clear"
                )
            {
                return deny();
            }
            return state.mutations.project_checkpoint_scoped(
                args,
                &root,
                &client.id,
                now,
                allowed,
                Some((&owner, &request, mutation)),
            );
        }
        if tool == Tool::CosApplyPatch {
            return state.mutations.cos_patch(
                args,
                &root,
                &client.id,
                now,
                crate::tools::cos_patch::Permissions {
                    read: permits(Tool::ReadFile),
                    edit: permits(Tool::EditFile),
                    write: permits(Tool::WriteFile),
                },
                &allowed,
                Some((&owner, &request, &allowed)),
            );
        }
        let Some(path) = args.and_then(|a| a.get("path")).and_then(Value::as_str) else {
            return deny();
        };
        if !allowed(path) {
            return deny();
        }
        state.mutations.call_fenced(
            tool,
            args,
            &root,
            &client.id,
            now,
            (&owner, &request, &allowed),
        )
    })();
    let success = result["isError"] == false
        || (tool == Tool::CosApplyPatch && result.get("isError").is_none());
    let session = hex(&lease.owner());
    if lease
        .finish(
            success,
            Some(&result),
        )
        .is_err()
    {
        if matches!(tool, Tool::CosExecCommand | Tool::CosWriteStdin) {
            let _ = state
                .cos_commands
                .cancel(&client.id, transport, command_request);
        }
        return tool_text(
            true,
            r#"{"code":"PROVIDER_OUTCOME_UNCERTAIN","message":"Session outcome publication failed; inspect before retrying"}"#,
        );
    }
    if tool == Tool::ViewImage {
        let phase = if result["isError"] == false {
            super::AuditPhase::Success
        } else {
            super::AuditPhase::Failure
        };
        if !record(phase) {
            return tool_text(true, "Provider artifact audit outcome unavailable");
        }
    }
    if !success {
        use crate::notifications::{Event, Kind};
        crate::notifications::enqueue(state.policy.path(), Event {
            kind: Kind::Failure, session, elapsed: None, detail: None,
        });
    }
    result
}

fn provider_artifact(
    args: Option<&Value>,
    root: &crate::tools::MutationRoot,
    allowed: &impl Fn(&str) -> bool,
    cancellation: Option<&crate::upstream::Cancellation>,
    expires_at: u64,
) -> Value {
    let refused = || tool_text(true, "Provider artifact unavailable or denied");
    let Some(args) = args.and_then(Value::as_object).filter(|args| args.len() == 2) else {
        return refused();
    };
    let Some(path) = args.get("path").and_then(Value::as_str).filter(|path| {
        !path.is_empty() && path.len() <= 1024 && !path.chars().any(char::is_control)
            && path.split('/').all(|part| !part.is_empty()
                && !matches!(part, "." | ".." | ".git")
                && !part.starts_with(".mcp-"))
    }) else {
        return refused();
    };
    let Some(digest) = args.get("provider_artifact_sha256").and_then(Value::as_str).filter(|digest| {
        digest.len() == 64 && digest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }) else {
        return refused();
    };
    let live = || super::unix_seconds() < expires_at && cancellation.is_none_or(|c| c.check().is_ok());
    if !allowed(path) || !live() {
        return refused();
    }
    match crate::tools::image_view::provider_artifact(root, path, digest) {
        Ok(image) if live() => image,
        _ => refused(),
    }
}

fn session_error(error: provider_sessions::Error) -> Value {
    tool_text(
        true,
        &serde_json::json!({"code":error.code(),"message":"Provider session admission denied"})
            .to_string(),
    )
}

// Rewind is an authorization prerequisite of ProjectCheckpoint, not a second
// unfenced dispatch path. The old standalone rewind tools stay contained.
fn permits_grant(
    tool: Tool,
    client: &Client,
    state: &State,
    settings: &Configuration,
    audited: bool,
    now: u64,
) -> bool {
    super::permit_tool_grant(tool, client, state, settings, audited, now, false).is_ok()
}

fn hex(bytes: &Id) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for byte in bytes {
        let _ = write!(result, "{byte:02x}");
    }
    result
}
