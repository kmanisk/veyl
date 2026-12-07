//! Administration of the persistent upstream catalog and grants.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use mcp_gateway::http_common::oauth_http;
use mcp_gateway::security::audit::{AuditPhase, AuditSink};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{server_name, tool_name};
use crate::http::admission::{Configuration, UnifiedOAuthSettings, parse_clients, parse_document};
use crate::http::operator::{PolicyFile, policy_sha256, verify_approvals};

pub(crate) const OAUTH_SCOPE_REBIND_MARKER: &str = "@oauth-scope-rebind";

const HELP: &str = "usage: veyl mcp-servers list | status ID | credential-paths ID | probe ID | config-plan /absolute/FILE | config-import APPROVAL_JSON SHA256 [APPROVAL_JSON SHA256 ...] | native-plan /absolute/BINARY | register-native ID /absolute/BINARY VERSION | probe-native ID | approve-native ID TOOLS_SHA256 | update-native ID CURRENT_VERSION /absolute/BINARY VERSION | rollback-native ID CURRENT_VERSION RETAINED_VERSION | purge-native ID VERSION | discard-native-stage NAME | register-stdio ID /absolute/COMMAND [ARGS...] | add-stdio ID /absolute/COMMAND [ARGS...] | add-bundle ID /absolute/COMMAND [ARGS...] | add-http ID URL [CONNECT_IP] | register-http ID URL [CONNECT_IP] | enable ID | disable ID | remove ID | restrict CLIENT | grant CLIENT ID TOOL | revoke CLIENT ID TOOL | workspace CLIENT ID ROOT | workspace-folder CLIENT ID ROOT | unworkspace CLIENT ID | oauth-workspace-folder ID ROOT [metadata (REA only)] [--reauthorize [--yes]] | oauth-unworkspace ID [--reauthorize [--yes]] | oauth-signin ID CLIENT | oauth-refresh ID CLIENT | oauth-recover ID CLIENT | oauth-timeshift COUNT|off [--reauthorize [--yes]] [--config PATH]";

pub(crate) fn run(args: &[OsString]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    let raw = args
        .iter()
        .map(|arg| arg.to_str().ok_or(HELP))
        .collect::<Result<Vec<_>, _>>()?;
    let mut config_arg: Option<PathBuf> = None;
    let mut params = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == "--config" {
            let Some(next) = raw.get(i + 1) else {
                return Err(HELP.into());
            };
            if config_arg.is_some() {
                return Err(HELP.into());
            }
            config_arg = Some(PathBuf::from(next));
            i += 2;
        } else {
            params.push(raw[i]);
            i += 1;
        }
    }
    if params.is_empty() {
        return Err(HELP.into());
    }
    let config = match config_arg {
        Some(path) => path,
        None => crate::unified::config_path(&crate::unified::home_dir()?),
    };
    let result = if let ["credential-paths", id] = params.as_slice() {
        credential_paths(&config, id)?
    } else if matches!(params.first(), Some(&"oauth-signin" | &"oauth-refresh" | &"oauth-recover")) {
        super::oauth::run(&config, &params)?
    } else if params.first().is_some_and(|op| {
        matches!(
            *op,
            "oauth-workspace-folder" | "oauth-unworkspace" | "oauth-timeshift"
        )
    }) {
        configure_oauth_scope(&config, &params)?
    } else {
        extension_manage(&config, &params)?
    };
    println!("{result}");
    Ok(())
}

pub(crate) fn extension_manage(config: &Path, params: &[&str]) -> Result<Value, String> {
    match params {
        ["config-plan", source] => super::config_import::plan(Path::new(source)),
        ["native-plan", source] => {
            let (identity, _) = super::native::inspect(Path::new(source)).map_err(|_| "Native executable rejected")?;
            let managed = identity.clone().into_managed();
            Ok(json!({"source":source,"identity":identity,"managed_identity":managed,"version":managed.version()}))
        }
        _ => manage(config, params),
    }
}

/// Local CLI only: report provisionable paths, never read or display secrets.
fn credential_paths(config: &Path, id: &str) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the local unprivileged operator identity".into());
    }
    let policy = PolicyFile::lock(config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let server = settings.upstreams.0.get(id).ok_or("Unknown upstream server")?;
    let super::Transport::Http { uri, use_token, private_ca, .. } = &server.transport else {
        return Err("Expected an HTTPS upstream".into());
    };
    if uri.scheme_str() != Some("https") {
        return Err("Expected an HTTPS upstream".into());
    }
    let path = |suffix| super::sidecar(config, id, server, suffix)
        .map_err(|_| "Invalid credential path".to_owned());
    Ok(json!({
        "token": if *use_token { Some(path("token")?) } else { None },
        "ca": if *private_ca { Some(path("ca.pem")?) } else { None },
    }))
}

fn split_oauth_flags<'a>(params: &[&'a str]) -> Result<(bool, bool, Vec<&'a str>), String> {
    let mut reauthorize = false;
    let mut yes = false;
    let mut core = Vec::with_capacity(params.len());
    for &arg in params {
        match arg {
            "--reauthorize" => reauthorize = true,
            "--yes" => yes = true,
            _ if arg.starts_with("--") => return Err(HELP.into()),
            _ => core.push(arg),
        }
    }
    if yes && !reauthorize {
        return Err("--yes requires --reauthorize".into());
    }
    Ok((reauthorize, yes, core))
}

pub(crate) fn validate_oauth_state_dir(home: &Path, oauth: &UnifiedOAuthSettings) -> Result<bool, String> {
    let root = crate::unified::state_root(home);
    let canon_root = root.canonicalize().ok();
    let expected_parent = oauth
        .state_dir
        .parent()
        .is_some_and(|parent| parent == root || canon_root.as_deref() == Some(parent));
    if !expected_parent {
        return Err("Unexpected OAuth state directory".into());
    }
    let uid = rustix::process::geteuid().as_raw();
    match std::fs::symlink_metadata(&oauth.state_dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Ok(meta)
            if meta.is_dir()
                && !meta.file_type().is_symlink()
                && meta.uid() == uid
                && (meta.mode() & 0o077) == 0 =>
        {
            match std::fs::symlink_metadata(oauth.state_dir.join("oauth-state.json")) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
                Ok(state_meta)
                    if state_meta.is_file()
                        && !state_meta.file_type().is_symlink()
                        && state_meta.uid() == uid =>
                {
                    Ok(true)
                }
                _ => Err("Cannot verify OAuth state".into()),
            }
        }
        _ => Err("Cannot verify OAuth state directory".into()),
    }
}

pub(crate) fn retained_roots_for_rebind(
    old: Option<&Configuration>,
    next: &Configuration,
) -> BTreeMap<String, Value> {
    let Some(next_raw) = next.oauth.as_ref().and_then(|o| o.yolo_workspace_roots.as_ref()) else {
        return BTreeMap::new();
    };
    let Ok(grants) = next.upstreams.native_oauth_grants(Some(next_raw)) else {
        return BTreeMap::new();
    };
    let Value::Object(meta) = grants.workspace_metadata() else {
        return BTreeMap::new();
    };
    let old_raw = old
        .and_then(|cfg| cfg.oauth.as_ref())
        .and_then(|o| o.yolo_workspace_roots.as_ref())
        .and_then(Value::as_object);
    let next_raw_map = next_raw.as_object();
    meta.into_iter()
        .filter(|(id, _)| match (old_raw, next_raw_map) {
            (Some(prev), Some(curr)) => prev.get(id) == curr.get(id),
            _ => true,
        })
        .collect()
}

pub(crate) struct PreparedOAuthScopeUpdate {
    pub candidate: Vec<u8>,
    pub next: Configuration,
    pub max_timeshift: Option<usize>,
    pub retained_roots: BTreeMap<String, Value>,
}

pub(crate) fn prepare_oauth_scope_update(
    path: &Path,
    bytes: &[u8],
    settings: &Configuration,
    params: &[&str],
) -> Result<PreparedOAuthScopeUpdate, String> {
    let mut doc = parse_document(bytes)?;
    let section = doc["oauth"]
        .as_object_mut()
        .ok_or("OAuth configuration unavailable")?;
    match params {
        ["oauth-workspace-folder", id, root] | ["oauth-workspace-folder", id, root, "metadata"] => {
            if params.len() == 4 && *id != "rea" { return Err("Expanded metadata is REA-only".into()); }
            let selected = super::workspace::Grant::parse(&json!(root))?;
            let durable = selected.durable.ok_or("Durable workspace identity unavailable")?;
            let map = section.entry("yolo_workspace_roots").or_insert_with(|| json!({}));
            let map = map.as_object_mut().ok_or("Invalid OAuth workspace map")?;
            let mut grant = json!({"root":selected.root,"device":selected.identity[0],"inode":selected.identity[1],"durable":durable});
            if params.len() == 4 { grant["artifact_metadata"] = json!(true); }
            map.insert((*id).into(), grant);
        }
        ["oauth-unworkspace", id] => {
            if let Some(map) = section
                .get_mut("yolo_workspace_roots")
                .and_then(Value::as_object_mut)
            {
                map.remove(*id);
                if map.is_empty() {
                    section.remove("yolo_workspace_roots");
                }
            }
        }
        ["oauth-timeshift", "off"] => {
            section.remove("yolo_timeshift_retention_count");
        }
        ["oauth-timeshift", count] => {
            let count = count
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=256).contains(n))
                .ok_or("Expected retention 1..=256 or off")?;
            section.insert("yolo_timeshift_retention_count".into(), json!(count));
        }
        _ => return Err(HELP.into()),
    }
    let mut candidate = serde_json::to_vec_pretty(&doc).map_err(|_| "Cannot encode policy")?;
    candidate.push(b'\n');
    if candidate.len() > 65_536 {
        return Err("Credential configuration exceeds size limit".into());
    }
    let next = parse_clients(path, &candidate)?;
    verify_approvals(&next)?;
    let max_timeshift = next
        .oauth
        .as_ref()
        .and_then(|o| o.yolo_timeshift_retention_count);
    let retained_roots = retained_roots_for_rebind(Some(settings), &next);
    Ok(PreparedOAuthScopeUpdate {
        candidate,
        next,
        max_timeshift,
        retained_roots,
    })
}

pub(crate) fn recover_oauth_scope_rebind(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let policy = PolicyFile::lock(path, true)?;
    if policy.pending_client()?.as_deref() != Some(OAUTH_SCOPE_REBIND_MARKER) {
        return Ok(());
    }
    let bytes = policy.bytes()?;
    let settings = parse_clients(path, &bytes)?;
    verify_approvals(&settings)?;
    if let Some(oauth) = settings.oauth.as_ref().filter(|o| o.enabled)
        && oauth.state_dir.join("oauth-state.json").exists()
    {
        let (binding, _) = crate::http::oauth::unified_state_binding(&settings, path)?;
        let retained_roots = retained_roots_for_rebind(None, &settings);
        oauth_http::recover_stopped_scope_rebind(
            &oauth.state_dir,
            &oauth.local_client,
            &binding,
            oauth.yolo_timeshift_retention_count,
            &retained_roots,
        )?;
    }
    if let Some(ledger) = settings.audit_log.as_deref() {
        let audit =
            AuditSink::open_with_limits(ledger, settings.audit_limits).map_err(|_| "Audit unavailable")?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        audit
            .record_runtime_mode(
                "local_operator",
                "oauth-scope-recover",
                settings.default_mode.as_str(),
                AuditPhase::Success,
                now,
            )
            .map_err(|_| "Cannot record durable OAuth scope recovery")?;
    }
    policy
        .finish()
        .map_err(|_| "Cannot clear OAuth scope rebind marker".into())
}

fn confirm_reauthorization(operation: &str, core: &[&str]) -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err("OAuth scope reauthorization requires local confirmation or '--yes'".into());
    }
    eprintln!(
        "Updating OAuth optional scope ({}): existing OAuth registrations keep their prior scopes until disconnected and re-paired via 'veyl connect'; narrowed or removed optional scopes take effect immediately.",
        core.join(" ")
    );
    eprint!("Apply OAuth scope reauthorization ({operation})? [y/N] ");
    io::stderr()
        .flush()
        .map_err(|_| "Cannot display OAuth reauthorization prompt")?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|_| "Cannot read confirmation")?;
    if !crate::mode_cli::affirmative(&answer) {
        return Err("OAuth scope reauthorization cancelled".into());
    }
    Ok(())
}

/// Local CLI only. Existing initialized OAuth registries require the explicit
/// `--reauthorize` two-phase binding update workflow.
fn configure_oauth_scope(path: &Path, params: &[&str]) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the local unprivileged operator identity".into());
    }
    let home = crate::unified::home_dir()?;
    if path != crate::unified::config_path(&home) {
        return Err("OAuth scopes require the canonical unified policy".into());
    }
    let (reauthorize, yes, core) = split_oauth_flags(params)?;
    let is_live = crate::unified::is_serve_live(&home)?;

    let (initialized, expected_sha) = if !is_live {
        let _lifetime = crate::unified::acquire_serve_lock(&home)?;
        recover_oauth_scope_rebind(path)?;
        let policy = PolicyFile::lock(path, true)?;
        let bytes = policy.bytes()?;
        let settings = parse_clients(path, &bytes)?;
        verify_approvals(&settings)?;
        let oauth = settings
            .oauth
            .as_ref()
            .filter(|o| o.enabled)
            .ok_or("Configure unified OAuth first")?;
        let initialized = validate_oauth_state_dir(&home, oauth)?;
        if !initialized {
            if reauthorize {
                return Err("--reauthorize applies only to an initialized OAuth registry".into());
            }
            let PreparedOAuthScopeUpdate { candidate, next, .. } =
                prepare_oauth_scope_update(path, &bytes, &settings, &core)?;
            let doc = parse_document(&candidate)?;
            let ledger = next
                .audit_log
                .as_deref()
                .ok_or("OAuth scope edits require audit logging")?;
            let audit =
                AuditSink::open_with_limits(ledger, next.audit_limits).map_err(|_| "Audit unavailable")?;
            let marker = format!("oauth-scope:{:x}", Sha256::digest(json!(core).to_string()));
            policy.commit_edit(&doc, &marker, |phase| {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                audit.record_runtime_mode(
                    "local_operator",
                    core[0],
                    next.default_mode.as_str(),
                    phase,
                    now,
                )
            })?;
            return Ok(json!({"operation":core[0],"status":"configured_before_pairing"}));
        }
        (true, policy_sha256(&bytes))
    } else {
        let policy = PolicyFile::lock(path, false)?;
        let bytes = policy.bytes()?;
        let settings = parse_clients(path, &bytes)?;
        verify_approvals(&settings)?;
        let oauth = settings
            .oauth
            .as_ref()
            .filter(|o| o.enabled)
            .ok_or("Configure unified OAuth first")?;
        let initialized = validate_oauth_state_dir(&home, oauth)?;
        (initialized, policy_sha256(&bytes))
    };

    if !reauthorize {
        return Err(
            "Existing OAuth binding requires explicit '--reauthorize' confirmation workflow"
                .into(),
        );
    }
    if !initialized && is_live {
        return Err("Running Veyl OAuth state is not initialized yet".into());
    }
    if !yes {
        confirm_reauthorization(core[0], &core)?;
    }

    if is_live {
        let (status, body) = crate::unified::send_control_command(
            &home,
            &json!({
                "action": "oauth_scope_reauthorize",
                "config": path,
                "params": core,
                "expected_policy_sha256": expected_sha,
                "confirm": true,
            }),
        )?;
        if status != 200 {
            return Err(body["error"]
                .as_str()
                .unwrap_or("OAuth scope reauthorization rejected")
                .to_owned());
        }
        return Ok(json!({
            "operation": core[0],
            "status": "reauthorized_requires_connect",
            "reauthorization_required": true,
        }));
    }

    let _lifetime = crate::unified::acquire_serve_lock(&home)?;
    recover_oauth_scope_rebind(path)?;
    let policy = PolicyFile::lock(path, true)?;
    if policy.pending_client()?.is_some() {
        return Err("Resolve the interrupted policy transaction first".into());
    }
    let bytes = policy.bytes()?;
    if policy_sha256(&bytes) != expected_sha {
        return Err("Policy changed before reauthorization was applied; retry".into());
    }
    let settings = parse_clients(path, &bytes)?;
    verify_approvals(&settings)?;
    let oauth = settings
        .oauth
        .as_ref()
        .filter(|o| o.enabled)
        .ok_or("Configure unified OAuth first")?;
    if !validate_oauth_state_dir(&home, oauth)? {
        return Err("OAuth state disappeared before reauthorization".into());
    }
    let PreparedOAuthScopeUpdate {
        candidate,
        next,
        max_timeshift,
        retained_roots,
    } = prepare_oauth_scope_update(path, &bytes, &settings, &core)?;
    let (old_binding, _) = crate::http::oauth::unified_state_binding(&settings, path)?;
    let (new_binding, _) = crate::http::oauth::unified_state_binding(&next, path)?;
    let ledger = settings
        .audit_log
        .as_deref()
        .ok_or("OAuth scope edits require audit logging")?;
    let audit =
        AuditSink::open_with_limits(ledger, settings.audit_limits).map_err(|_| "Audit unavailable")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    audit
        .record_runtime_mode(
            "local_operator",
            core[0],
            next.default_mode.as_str(),
            AuditPhase::Intent,
            now,
        )
        .map_err(|_| "Cannot persist OAuth scope intent")?;
    policy
        .begin(OAUTH_SCOPE_REBIND_MARKER)
        .map_err(|_| "Cannot persist OAuth scope marker")?;
    let publish_result = oauth_http::rebind_stopped_scopes(
        &oauth.state_dir,
        &oauth.local_client,
        &old_binding,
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
            core[0],
            next.default_mode.as_str(),
            AuditPhase::Uncertain,
            now,
        );
        return Err(err);
    }
    audit
        .record_runtime_mode(
            "local_operator",
            core[0],
            next.default_mode.as_str(),
            AuditPhase::Success,
            now,
        )
        .map_err(|_| "Cannot record durable OAuth scope reauthorization")?;
    policy
        .finish()
        .map_err(|_| "Cannot confirm OAuth scope reauthorization")?;
    Ok(json!({
        "operation": core[0],
        "status": "reauthorized_requires_connect",
        "reauthorization_required": true,
    }))
}

pub(crate) fn manage(path: &Path, params: &[&str]) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the local unprivileged operator identity".into());
    }
    let exclusive = !matches!(params, ["list"] | ["status", _] | ["probe", _] | ["probe-native" | "probe-package", _]);
    let policy = PolicyFile::lock(path, exclusive)?;
    let bytes = policy.bytes()?;
    let settings = parse_clients(path, &bytes)?;
    verify_approvals(&settings)?;
    let marker = format!("upstream:{:x}", Sha256::digest(json!(params).to_string()));
    let pending = policy.pending_client()?;
    if pending.as_deref().is_some_and(|prior| prior != marker) {
        return Err("Repeat the original local command to recover interrupted policy".into());
    }
    if params == ["list"] {
        return Ok(json!({"servers":settings.upstreams.listing(None)}));
    }
    if let ["status", id] = params {
        if !server_name(id) {
            return Err("Invalid upstream server identifier".into());
        }
        return settings.upstreams.status(id);
    }
    let ledger = settings
        .audit_log
        .as_deref()
        .ok_or("Upstream operations require audit logging")?;
    let audit = AuditSink::open_with_limits(ledger, settings.audit_limits)
        .map_err(|_| "Upstream operations require a healthy audit ledger")?;
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    };
    if let [op @ ("probe-native" | "probe-package"), id] = params {
        if !server_name(id) { return Err("Invalid upstream server identifier".into()); }
        let record = |phase| audit.record_upstream_change(op, id, None, None, phase, now());
        record(AuditPhase::Intent).map_err(|_| "Cannot audit native probe")?;
        let result = settings.upstreams.managed_probe(path, id, *op == "probe-package");
        record(if result.is_ok() { AuditPhase::Success } else { AuditPhase::Failure })
            .map_err(|_| "Cannot audit native probe outcome")?;
        return result;
    }
    if let ["probe", id] = params {
        if !server_name(id) {
            return Err("Invalid upstream server identifier".into());
        }
        let record = |phase| audit.record_upstream_change("probe", id, None, None, phase, now());
        record(AuditPhase::Intent).map_err(|_| "Cannot audit upstream probe")?;
        let result = settings.upstreams.probe(path, id);
        let ready = result
            .as_ref()
            .is_ok_and(|value| value["health"] == "ready");
        record(if ready {
            AuditPhase::Success
        } else {
            AuditPhase::Failure
        })
        .map_err(|_| "Cannot audit upstream probe outcome")?;
        return result;
    }
    let mut document = parse_document(&bytes)?;
    if let ["config-import", pairs @ ..] = params {
        return super::config_import::apply(path, &policy, document, (&marker, pending.is_some()), pairs, &audit, now());
    }
    if let ["purge-native", id, version] = params {
        if pending.is_some() { return Err("Recover pending policy before purging".into()); }
        let (file, _) = super::native::retained(path, id, version).map_err(|_| "Retained native version rejected")?;
        if document["mcp_servers"].as_object().is_some_and(|servers| servers.values().any(|s|
            s["command"].as_str().is_some_and(|command| Path::new(command) == file))) {
            return Err("Cannot purge a registered native version".into());
        }
        let record = |phase| audit.record_native_provider_change("purge-native", id, None, version, phase, now());
        record(AuditPhase::Intent).map_err(|_| "Cannot audit native purge")?;
        let result = super::native::purge(path, id, version);
        record(if result.is_ok() { AuditPhase::Success } else { AuditPhase::Failure })
            .map_err(|_| "Cannot audit native purge outcome")?;
        result.map_err(|_| "Native purge refused or outcome uncertain")?;
        return Ok(json!({"id":id,"operation":"purge-native","version":version}));
    }
    if let ["discard-native-stage", name] = params {
        if pending.is_some() { return Err("Recover pending policy before discarding a stage".into()); }
        if !name.strip_prefix(".mcp-publish-").is_some_and(|suffix| suffix.len() == 32 && suffix.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) {
            return Err("Invalid native stage name".into());
        }
        let record = |phase| audit.record_upstream_change("discard-native-stage", "", None, Some(name), phase, now());
        record(AuditPhase::Intent).map_err(|_| "Cannot audit stage cleanup")?;
        let result = super::native::discard_stage(path, name);
        record(if result.is_ok() { AuditPhase::Success } else { AuditPhase::Failure })
            .map_err(|_| "Cannot audit stage cleanup outcome")?;
        result.map_err(|_| "Native stage cleanup refused or outcome uncertain")?;
        return Ok(json!({"operation":"discard-native-stage","stage":name}));
    }
    if document.get("mcp_servers").is_none() {
        document["mcp_servers"] = json!({});
    }
    let servers = document["mcp_servers"].as_object_mut().ok_or(HELP)?;
    let (op, id, client, tool) = match params {
        ["restrict", principal] => {
            let entry = document["clients"]
                .as_array_mut()
                .and_then(|entries| entries.iter_mut().find(|entry| entry["id"] == *principal))
                .ok_or("Unknown client")?;
            if entry.get("allowed_server_tools").is_some() && pending.is_none() {
                return Err("Client already uses per-tool upstream grants".into());
            }
            entry["allowed_server_tools"] = json!({});
            ("restrict", "", Some(*principal), None)
        }
        ["register-native", id, source, version] => {
            if !server_name(id) || !super::native::valid_hash(version) { return Err("Invalid native provider identity".into()); }
            if servers.contains_key(*id) && pending.is_none() { return Err("Upstream server already exists".into()); }
            let (command, identity) = super::native::stage(path, id, Path::new(source), version, pending.is_some())
                .map_err(|_| "Native version staging rejected")?;
            let mut candidate = json!({"transport":"stdio","command":command,"enabled":false,"native_identity":identity});
            if let Some(previous) = servers.get(*id) {
                candidate["registration_id"] = previous["registration_id"].clone();
                if *previous != candidate { return Err("Native registration recovery mismatch".into()); }
            } else {
                candidate["registration_id"] = json!(super::new_registration_id()?);
            }
            servers.insert((*id).into(), candidate);
            ("register-native", *id, None, None)
        }
        ["update-native", id, old, source, version] => {
            if !server_name(id) || !super::native::valid_hash(old) || !super::native::valid_hash(version) || old == version {
                return Err("Invalid native version transition".into());
            }
            let current = settings.upstreams.0.get(*id).and_then(|s| s.native_identity.as_ref()).ok_or("Unknown native provider")?;
            let published = pending.is_some() && current.version() == *version;
            if !published && current.version() != *old { return Err("Native current version changed".into()); }
            let (command, identity) = super::native::stage(path, id, Path::new(source), version, pending.is_some())
                .map_err(|_| "Native version staging rejected")?;
            let registration = if published { servers[*id]["registration_id"].clone() } else { json!(super::new_registration_id()?) };
            let args = servers[*id].get("args").cloned().unwrap_or_else(|| json!([]));
            servers.insert((*id).into(), json!({"transport":"stdio","command":command,"args":args,"enabled":false,"native_identity":identity,"registration_id":registration}));
            super::remove_server_grants(&mut document, id);
            ("update-native", *id, None, None)
        }
        ["rollback-native", id, old, version] => {
            if !server_name(id) || !super::native::valid_hash(old) || !super::native::valid_hash(version) || old == version {
                return Err("Invalid native version transition".into());
            }
            let current = settings.upstreams.0.get(*id).and_then(|s| s.native_identity.as_ref()).ok_or("Unknown native provider")?;
            let published = pending.is_some() && current.version() == *version;
            if !published && current.version() != *old { return Err("Native current version changed".into()); }
            let (command, identity) = super::native::retained(path, id, version).map_err(|_| "Retained native version rejected")?;
            let registration = if published { servers[*id]["registration_id"].clone() } else { json!(super::new_registration_id()?) };
            let args = servers[*id].get("args").cloned().unwrap_or_else(|| json!([]));
            servers.insert((*id).into(), json!({"transport":"stdio","command":command,"args":args,"enabled":false,"native_identity":identity,"registration_id":registration}));
            super::remove_server_grants(&mut document, id);
            ("rollback-native", *id, None, None)
        }
        [op @ ("approve-native" | "approve-package"), id, digest] => {
            if !server_name(id) || !super::native::valid_hash(digest) { return Err("Invalid native approval identity".into()); }
            let bundle = *op == "approve-package";
            let server = settings.upstreams.0.get(*id).filter(|s| if bundle {s.bundle_sha256.is_some()}else{s.native_identity.is_some()}).ok_or("Unknown managed provider")?;
            let published = pending.is_some() && !server.disabled && server.native_tools_sha256.as_deref() == Some(*digest);
            if !published {
                if !server.disabled { return Err("Disable native provider before reapproval".into()); }
                let record = |phase| audit.record_upstream_change(if bundle {"probe-package"}else{"probe-native"}, id, None, None, phase, now());
                record(AuditPhase::Intent).map_err(|_| "Cannot audit native approval probe")?;
                let probe = settings.upstreams.managed_probe(path, id, bundle);
                let matches = probe.as_ref().is_ok_and(|result| result["tools_sha256"] == *digest);
                record(if matches { AuditPhase::Success } else { AuditPhase::Failure }).map_err(|_| "Cannot audit native approval probe outcome")?;
                if !matches { return Err("Native tool inventory approval mismatch".into()); }
            }
            let candidate = servers.get_mut(*id).ok_or("Unknown native provider")?;
            candidate[if bundle {"bundle_tools_sha256"}else{"native_tools_sha256"}] = json!(digest);
            candidate["enabled"] = json!(true);
            (*op, *id, None, None)
        }
        [
            op @ ("register-stdio" | "register-http" | "add-stdio" | "add-bundle" | "add-http"),
            id,
            command,
            args @ ..,
        ] => {
            let mut candidate = match (*op, args) {
                ("add-http", []) => json!({"transport":"http","url":command}),
                ("add-http", [address]) => {
                    json!({"transport":"http","url":command,"connect_ip":address})
                }
                ("register-http", []) => json!({"transport":"http","url":command,"enabled":false}),
                ("register-http", [address]) => {
                    json!({"transport":"http","url":command,"connect_ip":address,"enabled":false})
                }
                ("register-stdio", _) => json!({
                    "transport": "stdio",
                    "command": command,
                    "args": args,
                    "enabled": false,
                }),
                ("add-stdio", _) => json!({"transport":"stdio","command":command,"args":args}),
                ("add-bundle", _) => {
                    json!({"transport":"stdio","command":command,"args":args,"runtime_bundle":true})
                }
                _ => return Err(HELP.into()),
            };
            if let Some(previous) = servers.get(*id) {
                if pending.is_none() {
                    return Err("Upstream server already exists".into());
                }
                // Preserve a published incarnation on an exact recovery retry.
                if let Some(registration_id) = previous.get("registration_id") {
                    candidate["registration_id"] = registration_id.clone();
                }
                if *previous != candidate {
                    return Err("Upstream server already exists".into());
                }
            }
            if candidate.get("registration_id").is_none() {
                candidate["registration_id"] = json!(super::new_registration_id()?);
            }
            servers.insert((*id).into(), candidate);
            (*op, *id, None, None)
        }
        [op @ ("enable" | "disable"), id] => {
            let server = servers.get_mut(*id).ok_or("Unknown upstream server")?;
            let native = server.get("native_identity").is_some();
            let bundle = server.get("bundle_sha256").is_some();
            if (native || bundle) && *op == "enable" { return Err("Explicit managed tool inventory approval required".into()); }
            server["enabled"] = json!(*op == "enable");
            if native || bundle {
                server.as_object_mut().ok_or("Invalid managed provider")?.remove(if bundle {"bundle_tools_sha256"}else{"native_tools_sha256"});
                super::remove_server_grants(&mut document, id);
            }
            (*op, *id, None, None)
        }
        [op @ ("workspace" | "workspace-folder"), principal, id, root] => {
            if !servers.contains_key(*id) {
                return Err("Unknown upstream server".into());
            }
            let entry = document["clients"]
                .as_array_mut()
                .and_then(|entries| entries.iter_mut().find(|entry| entry["id"] == *principal))
                .ok_or("Unknown client")?;
            if entry.get("upstream_workspace_roots").is_none() {
                entry["upstream_workspace_roots"] = json!({});
            }
            let grant = if *op == "workspace-folder" {
                if !settings.managed {
                    return Err("Provider-only workspace requires managed policy".into());
                }
                let selected = super::workspace::Grant::parse(&json!(root))?;
                match selected.durable {
                    Some(durable) => {
                        json!({"root":selected.root,"device":selected.identity[0],"inode":selected.identity[1],"durable":durable})
                    }
                    None => {
                        json!({"root":selected.root,"device":selected.identity[0],"inode":selected.identity[1]})
                    }
                }
            } else {
                json!(root)
            };
            entry["upstream_workspace_roots"][*id] = grant;
            (*op, *id, Some(*principal), None)
        }
        ["unworkspace", principal, id] => {
            let entry = document["clients"]
                .as_array_mut()
                .and_then(|entries| entries.iter_mut().find(|entry| entry["id"] == *principal))
                .ok_or("Unknown client")?;
            if let Some(map) = entry
                .get_mut("upstream_workspace_roots")
                .and_then(Value::as_object_mut)
            {
                map.remove(*id);
            }
            ("unworkspace", *id, Some(*principal), None)
        }
        ["remove", id] => {
            if servers.get(*id).is_some_and(|s|s.get("bundle_sha256").is_some()) {return Err("Use reviewed package uninstall".into());}
            if servers.remove(*id).is_none() && policy.pending_client()?.is_none() {
                return Err("Unknown upstream server".into());
            }
            super::remove_server_grants(&mut document, id);
            ("remove", *id, None, None)
        }
        [op @ ("grant" | "revoke"), principal, id, tool] => {
            if !servers.contains_key(*id) || !tool_name(tool) {
                return Err("Unknown server or invalid upstream tool name".into());
            }
            let client = settings
                .clients
                .iter()
                .find(|client| client.id == *principal)
                .ok_or("Unknown client")?;
            if !client
                .actions
                .contains(&mcp_gateway::security::policy::Action::CallUpstream)
            {
                return Err("Client requires the mcp_servers_call tool grant".into());
            }
            if client.upstreams.tools.is_none() && !client.upstreams.servers.is_empty() {
                return Err("First migrate the client's server-wide grants with mcp-servers restrict CLIENT".into());
            }
            let mut allowed = client.upstreams.servers.clone();
            let mut tools = client.upstreams.tools.clone().unwrap_or_default();
            if *op == "grant" {
                allowed.insert((*id).into());
                tools
                    .entry((*id).into())
                    .or_default()
                    .insert((*tool).into());
            } else if let Some(names) = tools.get_mut(*id) {
                names.remove(*tool);
            }
            let entry = document["clients"]
                .as_array_mut()
                .and_then(|entries| entries.iter_mut().find(|entry| entry["id"] == *principal))
                .ok_or("Unknown client")?;
            entry["allowed_servers"] = json!(allowed);
            entry["allowed_server_tools"] = json!(tools);
            (*op, *id, Some(*principal), Some(*tool))
        }
        _ => return Err(HELP.into()),
    };
    if op != "restrict" && !server_name(id) {
        return Err("Invalid upstream server identifier".into());
    }
    policy.commit_edit(&document, &marker, |phase| {
        match params {
            ["register-native", _, _, version] => audit.record_native_provider_change(op, id, None, version, phase, now()),
            ["update-native", _, old, _, version] | ["rollback-native", _, old, version] =>
                audit.record_native_provider_change(op, id, Some(old), version, phase, now()),
            ["approve-native", _, digest] => audit.record_native_provider_change(op, id, None, digest, phase, now()),
            _ => audit.record_upstream_change(op, id, client, tool, phase, now()),
        }
    })?;
    Ok(json!({"id":id,"operation":op,"client":client,"tool":tool}))
}
