//! Explicit local enrollment of a separate, expiring Standard reviewer.
use super::{USAGE, hex, resolve_config, validate_root};
use crate::http::{admission::{REVIEWER_PREFIX, REVIEWER_TOOLS, parse_clients}, operator::policy_sha256, unix_seconds};
use crate::http::operator::{PolicyFile, verify_approvals};
use mcp_gateway::security::audit::AuditSink;
use serde_json::{Value, json};
use std::{ffi::OsString, io, path::PathBuf};

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    let mut words = args.iter().map(|s| s.to_str().ok_or(USAGE));
    let name = words.next().ok_or(USAGE)??;
    let root = PathBuf::from(words.next().ok_or(USAGE)??);
    let verifier = words.next().ok_or(USAGE)??;
    let expires: u64 = words.next().ok_or(USAGE)??.parse().map_err(|_| USAGE)?;
    if !name.strip_prefix(REVIEWER_PREFIX).is_some_and(|suffix| (1..=36).contains(&suffix.len()))
        || !name.bytes().all(|c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')
    }) || !hex(verifier, 64) {
        return Err("Expected a veyl-review- ID and lowercase SHA-256 token verifier".into());
    }
    let (mut config, mut confirmed) = (None, false);
    while let Some(word) = words.next() {
        match word? {
            "--config" if config.is_none() => config = Some(PathBuf::from(words.next().ok_or(USAGE)??)),
            "--confirm-review" if !confirmed => confirmed = true,
            _ => return Err(USAGE.into()),
        }
    }
    if !confirmed {
        return Err("Explicit --confirm-review is required to persist reviewer authority".into());
    }
    let config = resolve_config(config)?;
    let policy = PolicyFile::lock(&config, true)?;
    let bytes = policy.bytes()?;
    let settings = parse_clients(&config, &bytes)?;
    if settings.policy_version != Some(4) || settings.jobs.is_none() {
        return Err("Reviewer enrollment requires a managed Standard job policy".into());
    }
    verify_approvals(&settings)?;
    let entry = json!({
        "id": name, "mode": "standard", "disabled": false, "root": root,
        "token_sha256": verifier, "expires_at_unix_seconds": expires,
        "tools": REVIEWER_TOOLS.map(crate::tools::registry::Tool::name),
    });
    let marker = format!("@reviewer-{}", policy_sha256(entry.to_string().as_bytes()));
    let recovery = match policy.pending_client()? {
        None => false,
        Some(pending) if pending == marker => true,
        Some(_) => return Err("Recover the existing policy edit first".into()),
    };
    let now = unix_seconds();
    if !recovery && (expires <= now || expires > now.saturating_add(86_400)) {
        return Err("Reviewer credential must expire within 24 hours".into());
    }
    // Recovery republishes an identical entry even if its approval has since
    // expired or its Git snapshot disappeared. Dispatch still checks both.
    if !recovery {
        validate_root(&config, &settings, &root)?;
        crate::jobs::review_snapshot(&root).map_err(|_| "Reviewer requires a clean Git root")?;
    }
    let mut document: Value = serde_json::from_slice(&bytes).map_err(|_| "Invalid policy")?;
    let clients = document["clients"].as_array_mut().ok_or("Missing client registry")?;
    match clients.iter().find(|client| client["id"] == name) {
        Some(existing) if recovery && existing == &entry => {}
        Some(_) => return Err("Reviewer ID already exists".into()),
        None => clients.push(entry),
    }
    let candidate = parse_clients(&config, &serde_json::to_vec(&document).map_err(|_| "Invalid policy")?)?;
    if !crate::jobs::scoped_root_safe(&candidate) {
        return Err("Private review snapshots overlap configured Standard roots".into());
    }
    let audit = AuditSink::open_with_limits(settings.audit_log.as_ref().ok_or("Review audit unavailable")?, settings.audit_limits)
        .map_err(|_| "Review audit unavailable")?;
    let operation = format!("goal_reviewer_grant/{name}");
    policy.commit_edit(&document, &marker, |phase| {
        if audit.record_runtime_mode("local_operator", &operation, "standard", phase, unix_seconds()).is_ok() {
            Ok(())
        } else {
            Err(io::Error::other("Cannot record reviewer grant"))
        }
    })?;
    println!("{}", json!({"reviewer":name,"root":root,"expires_at_unix_seconds":expires}));
    Ok(())
}
