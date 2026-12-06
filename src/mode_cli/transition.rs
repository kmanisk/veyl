//! Atomic, audited mode selection and compatibility with the older schemas.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use mcp_gateway::security::audit::{AuditPhase, AuditSink};
use serde_json::Value;

use crate::http::admission::{Configuration, parse_clients, parse_document};
use crate::http::operator::{
    Mode, PolicyFile, require_completed_legacy_jobs, revision, verify_approvals,
    verify_approvals_except,
};

use super::Operation;

struct ModeChange {
    id: String,
    previous: &'static str,
    requested: &'static str,
    revision: String,
}

impl ModeChange {
    fn new(id: &str, previous: &'static str, requested: &'static str) -> Result<Self, String> {
        Ok(Self {
            id: id.to_owned(),
            previous,
            requested,
            revision: revision().map_err(|_| "Cannot allocate an authorization revision")?,
        })
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn audit(settings: &Configuration) -> Result<AuditSink, String> {
    AuditSink::open_with_limits(
        settings
            .audit_log
            .as_ref()
            .ok_or("Mode changes require a private audit ledger")?,
        settings.audit_limits,
    )
    .map_err(|_| "Mode changes require a healthy private audit ledger".into())
}

fn require_operator() -> Result<(), String> {
    if rustix::process::geteuid().is_root() {
        return Err("Mode administration requires the unprivileged gateway owner".into());
    }
    Ok(())
}

fn migrate_document(document: &mut Value, settings: &Configuration) -> Result<Vec<ModeChange>, String> {
    let version = document["policy_version"].as_u64();
    let mut changes = Vec::new();
    for (entry, client) in document["clients"]
        .as_array_mut()
        .ok_or("Invalid clients")?
        .iter_mut()
        .zip(&settings.clients)
    {
        let old = Mode::from_entry(entry, version)?;
        let preserve_native = old == Mode::Full && !client.is_disabled();
        let requested = if preserve_native { "native_yolo" } else { "standard" };
        let object = entry.as_object_mut().ok_or("Invalid client")?;
        object.remove("yolo_revision");
        object.remove("native_tool_preset");
        object.remove("yolo_roots");
        object.remove("yolo_shared_roots");
        if let Some(previous) = client.approval_mode {
            let change = ModeChange::new(&client.id, previous, requested)?;
            if preserve_native {
                object.insert("yolo_revision".into(), change.revision.as_str().into());
            }
            changes.push(change);
        }
        entry["mode"] = if preserve_native { "yolo" } else { "standard" }.into();
        entry["disabled"] = client.is_disabled().into();
    }
    document["policy_version"] = 4.into();
    Ok(changes)
}

fn commit(
    policy: &PolicyFile,
    document: &Value,
    settings: &Configuration,
    marker: &str,
    migrated: bool,
    state_event: Option<(&str, &'static str, &'static str)>,
    changes: &[ModeChange],
) -> Result<(), String> {
    let audit = audit(settings)?;
    policy.commit_edit(document, marker, |phase| {
        let now = now();
        if migrated {
            audit.record_runtime_mode(
                "local_operator",
                mcp_gateway::security::audit::POLICY_SCHEMA_FOUR,
                "standard",
                phase,
                now,
            )?;
        }
        if let Some((id, operation, mode)) = state_event {
            audit.record_runtime_mode(id, operation, mode, phase, now)?;
        }
        for change in changes {
            audit.record_mode(
                &change.id,
                change.previous,
                change.requested,
                &change.revision,
                phase,
                now,
            )?;
        }
        Ok(())
    })?;
    verify_approvals(&policy.snapshot()?)
}

const MIGRATION: &str = "@mode-migration";
const BULK: &str = "@mode-all";

pub(super) fn migrate(path: &Path) -> Result<(), String> {
    require_operator()?;
    let policy = PolicyFile::lock(path, true)?;
    let bytes = policy.bytes()?;
    let mut document = parse_document(&bytes)?;
    if policy.pending_client()?.is_some() {
        return Err("Interrupted policy update. Use local Standard recovery before migration".into());
    }
    let settings = parse_clients(path, &bytes)?;
    verify_approvals(&settings)?;
    if document["policy_version"] != 4 {
        require_completed_legacy_jobs(&settings)?;
        let changes = migrate_document(&mut document, &settings)?;
        // Quarantine before recording the durable format boundary. Recovery
        // can demote safely even when only the intent reached the ledger.
        policy.begin(MIGRATION).map_err(|_| "Cannot begin policy migration")?;
        commit(&policy, &document, &settings, MIGRATION, true, None, &changes)?;
    }
    println!("policy_version=4");
    Ok(())
}

fn select(
    entry: &mut Value,
    client: &crate::http::admission::Client,
    mode: Mode,
) -> Result<ModeChange, String> {
    let change = ModeChange::new(
        &client.id,
        client.approval_mode.unwrap_or("standard"),
        if mode == Mode::NativeYolo { "native_yolo_preset" } else { mode.label() },
    )?;
    let object = entry.as_object_mut().ok_or("Invalid client")?;
    object.remove("native_tool_preset");
    object.remove("yolo_revision");
    if mode == Mode::NativeYolo {
        object.insert("yolo_revision".into(), change.revision.as_str().into());
        object.insert("native_tool_preset".into(), true.into());
        object.insert("mode".into(), "yolo".into());
    } else {
        object.insert("mode".into(), "standard".into());
    }
    Ok(change)
}

pub(super) fn apply(path: &Path, id: &str, operation: Operation) -> Result<(), String> {
    require_operator()?;
    let policy = PolicyFile::lock(path, true)?;
    let bytes = policy.bytes()?;
    let mut document = parse_document(&bytes)?;
    if document["policy_version"] != 4 {
        return Err("Run veyl mode migrate --config PATH first".into());
    }
    let settings = parse_clients(path, &bytes)?;
    let index = settings.clients.iter().position(|client| client.id == id).ok_or("Unknown client")?;
    let client = &settings.clients[index];
    let pending = policy.pending_client()?;
    let safely_reset = matches!(operation, Operation::Select(Mode::Standard) | Operation::SetDisabled(true));
    if pending.as_deref().is_some_and(|prior| prior != id || !safely_reset) {
        return Err("Interrupted policy update requires a local Standard reset".into());
    }
    if safely_reset {
        verify_approvals_except(&settings, Some(id))?;
    } else {
        verify_approvals(&settings)?;
    }
    let entry = &mut document["clients"][index];
    let mut changes = Vec::new();
    let mut state_event = None;
    match operation {
        Operation::Select(mode) => {
            if mode == Mode::NativeYolo && client.dedicated_reviewer() {
                return Err("Dedicated review credentials remain in Standard mode".into());
            }
            if client.is_disabled() && mode == Mode::NativeYolo {
                return Err("Enable the client before selecting YOLO".into());
            }
            changes.push(select(entry, client, mode)?);
        }
        Operation::SetDisabled(disabled) => {
            if disabled || client.is_disabled() {
                // Repair disabled native entries produced by earlier candidates too.
                changes.push(select(entry, client, Mode::Standard)?);
            }
            entry["disabled"] = disabled.into();
            let event = if disabled { "schema4_client_disable" } else { "schema4_client_enable" };
            state_event = Some((id, event, entry["mode"].as_str().map_or("standard", |mode| {
                if mode == "yolo" { "native_yolo" } else { "standard" }
            })));
        }
        _ => return Err("Invalid local mode operation".into()),
    }
    if pending.is_some() {
        // A possibly interrupted enable must never reopen admission.
        entry["disabled"] = true.into();
        state_event = Some((id, "schema4_client_disable", "standard"));
    }
    commit(&policy, &document, &settings, id, false, state_event, &changes)
}

const GLOBAL: &str = "@global-authorization";

pub(super) fn global_recovery_pending(path: &Path) -> Result<bool, String> {
    Ok(PolicyFile::lock(path, false)?
        .pending_client()?
        .is_some_and(|marker| marker == GLOBAL || marker.starts_with("@global-authorization:")))
}

fn last_interrupted_global_generation(audit_path: &Path) -> Option<String> {
    use std::io::{BufRead, BufReader};
    let file = std::fs::File::open(audit_path).ok()?;
    BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| {
            let val = serde_json::from_str::<serde_json::Value>(&line).ok()?;
            (val["tool"] == "global_authorization" && val["phase"] == "intent")
                .then(|| val["policy_revision"].as_str().map(ToOwned::to_owned))
                .flatten()
        })
        .last()
}

pub(crate) fn set_default_and_apply_all(path: &Path, mode: Mode) -> Result<(), String> {
    apply_global(path, mode, false, None, &|settings, target, recovering| {
        super::update_stopped_oauth(path, settings, target, recovering)
    }).map(|_| ())
}

/// The policy lock is outermost. The callback may access the local OAuth
/// store, but must never call the control socket or reacquire the policy lock.
pub(crate) fn apply_global(
    path: &Path,
    mode: Mode,
    recover_only: bool,
    precondition: Option<(Option<&str>, &str)>,
    update_oauth: &dyn Fn(&Configuration, Mode, bool) -> Result<bool, String>,
) -> Result<bool, String> {
    require_operator()?;
    let policy = PolicyFile::lock(path, true)?;
    let pending = policy.pending_client()?;
    let interrupted_from_marker = pending
        .as_deref()
        .and_then(|marker| marker.strip_prefix("@global-authorization:"))
        .map(ToOwned::to_owned);
    let recovering = pending.as_deref() == Some(GLOBAL) || interrupted_from_marker.is_some();
    if recover_only && !recovering {
        return Ok(false);
    }
    if recovering && mode != Mode::Standard {
        return Err("Interrupted global authorization requires Standard recovery".into());
    }
    let bytes = policy.bytes()?;
    if !recovering
        && let Some((expected_generation, expected_sha)) = precondition
    {
        let current_generation = policy.authorization_generation()?;
        let current_sha = crate::http::operator::policy_sha256(&bytes);
        if current_generation.as_deref() != expected_generation || current_sha != expected_sha {
            return Err("Stale global authorization decision; inspect current mode and retry".into());
        }
    }
    let mut document = parse_document(&bytes)?;
    let settings = parse_clients(path, &bytes)?;
    let interrupted_generation = interrupted_from_marker.or_else(|| {
        recovering
            .then(|| {
                settings
                    .audit_log
                    .as_deref()
                    .and_then(last_interrupted_global_generation)
                    .or_else(|| policy.authorization_generation().ok().flatten())
            })
            .flatten()
    });
    let recovery = recovering || mode == Mode::Standard
        && matches!(pending.as_deref(), Some(BULK | MIGRATION));
    if pending.is_some() && !recovery {
        return Err("Interrupted policy update requires a local Standard reset".into());
    }
    let migrated = document["policy_version"] != 4;
    if migrated && !recovery {
        return Err("Run veyl mode migrate --config PATH first".into());
    }
    if !recovery {
        verify_approvals(&settings)?;
    }
    let mut changes = if migrated {
        migrate_document(&mut document, &settings)?
    } else {
        Vec::new()
    };
    let mode_str = if mode == Mode::NativeYolo {
        "yolo"
    } else {
        "standard"
    };
    document["default_mode"] = mode_str.into();
    let generation = revision().map_err(|_| "Cannot allocate authorization generation")?;
    for (entry, client) in document["clients"]
        .as_array_mut()
        .ok_or("Invalid clients")?
        .iter_mut()
        .zip(&settings.clients)
    {
        if mode == Mode::Standard || !client.is_disabled() && !client.dedicated_reviewer() {
            changes.push(select(entry, client, mode)?);
        }
    }
    let mut candidate = serde_json::to_vec_pretty(&document).map_err(|_| "Cannot encode policy")?;
    candidate.push(b'\n');
    if candidate.len() > 65_536 {
        return Err("Credential configuration exceeds size limit".into());
    }
    let next = parse_clients(path, &candidate)?;
    let audit = audit(&settings)?;
    let record_static = |phase| -> std::io::Result<()> {
        if migrated {
            audit.record_runtime_mode(
                "local_operator",
                mcp_gateway::security::audit::POLICY_SCHEMA_FOUR,
                "standard", phase, now(),
            )?;
        }
        for change in &changes {
            audit.record_mode(
                &change.id, change.previous, change.requested, &change.revision, phase, now(),
            )?;
        }
        Ok(())
    };
    let record = |phase| {
        audit.record_global_authorization(&generation, mode_str, interrupted_generation.as_deref(), phase, now())
    };
    record_static(AuditPhase::Intent).and_then(|()| record(AuditPhase::Intent)).map_err(|_| "Cannot persist global authorization intent")?;
    if !recovering {
        policy.begin(GLOBAL).map_err(|_| "Cannot persist global authorization marker")?;
    }
    use mcp_gateway::http_common::oauth_http::global_authorization_test_boundary as boundary;
    let result = (|| {
        boundary("pending");
        let reauth = update_oauth(&settings, mode, recovering)?;
        boundary("oauth");
        policy.replace(&candidate).map_err(|_| "Cannot publish global policy")?;
        boundary("policy");
        policy.publish_authorization_generation(&generation)
            .map_err(|_| "Cannot publish authorization generation")?;
        boundary("generation");
        record_static(AuditPhase::Success).map_err(|_| "Cannot record durable static authorization")?;
        verify_approvals(&next)?;
        record(AuditPhase::Success).map_err(|_| "Cannot record durable global authorization")?;
        boundary("audited");
        policy.finish().map_err(|_| "Cannot confirm global authorization completion")?;
        Ok(reauth)
    })();
    if result.is_err() {
        let _ = record(AuditPhase::Uncertain);
    }
    result
}

pub(crate) fn set_static_mode(path: &Path, id: &str, mode: Mode) -> Result<(), String> {
    apply(path, id, Operation::Select(mode))
}

/// Immediately disable a static client and demote any native YOLO grant while
/// preserving its audit history and verifier record.
pub(crate) fn revoke_static_client(path: &Path, id: &str) -> Result<(), String> {
    apply(path, id, Operation::SetDisabled(true))
}

/// Remove an already revoked static credential without deleting audit history.
/// A pending removal may be retried after the registry replacement.
pub(crate) fn remove_disabled_static_client(path: &Path, id: &str) -> Result<(), String> {
    require_operator()?;
    if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)) {
        return Err("Invalid static client ID".into());
    }
    let marker = format!("@remove-client:{id}");
    let policy = PolicyFile::lock(path, true)?;
    let pending = policy.pending_client()?;
    if pending.as_deref().is_some_and(|p| p != marker) {
        return Err("Resolve the interrupted policy transaction first".into());
    }
    let bytes = policy.bytes()?;
    let settings = parse_clients(path, &bytes)?;
    verify_approvals(&settings)?;
    if settings.policy_version != Some(4) {
        return Err("Migrate the policy before removing a client".into());
    }
    let mut document = parse_document(&bytes)?;
    if let Some(index) = settings.clients.iter().position(|c| c.id == id) {
        let client = &settings.clients[index];
        if !client.is_disabled() || client.mode != Mode::Standard.into() {
            return Err("Disconnect the static client before removing it".into());
        }
        document["clients"].as_array_mut().ok_or("Invalid clients")?.remove(index);
    } else if pending.as_deref() != Some(marker.as_str()) {
        return Err("Unknown static client".into());
    }
    // Conservatively refuse references in any remaining registry data, including
    // OAuth binding, tunnel configuration, other grants, and future fields.
    fn references(value: &Value, id: &str) -> bool {
        match value {
            Value::String(s) => s == id,
            Value::Array(items) => items.iter().any(|v| references(v, id)),
            Value::Object(fields) => fields.values().any(|v| references(v, id)),
            _ => false,
        }
    }
    if references(&document, id) {
        return Err("Client is still referenced by the configuration; remove the dependency first".into());
    }
    if let Some(state) = settings.job_state_path()
        && crate::jobs::has_active_jobs(state).map_err(|_| "Cannot verify signed job state")?
    {
        return Err("Wait for active or uncertain jobs before removing a client".into());
    }
    // Keep the successful disable transition as a tombstone so a replayed
    // enabled policy for this principal still conflicts with the audit ledger.
    commit(&policy, &document, &settings, &marker, false,
           Some((id, "schema4_client_disable", "standard")), &[])
}
