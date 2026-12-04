//! Local-only, restart-bound changes to the unified OAuth workspace.
//! The signed OAuth binding includes the workspace identity. Never live-swap
//! that root or retarget existing grants, jobs, goals or TimeShift records.
use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use mcp_gateway::http_common::oauth_http;
use mcp_gateway::security::{
    audit::{AuditPhase, AuditSink},
    linux_fs::open_absolute_dir,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::{
    admission::{Configuration, parse_clients, parse_document},
    oauth::unified_state_binding,
    operator::{PolicyFile, policy_sha256, verify_approvals},
};

const HELP: &str = "Usage: veyl workspace show | set /absolute/DIR [--yes] | cancel [--yes]\nChanges are staged locally and take effect on the next gateway start. Existing OAuth connections must be approved again. Static client roots and checkpoint records are not changed. Reapproval creates new grant families; earlier private checkpoints are retained but not accessible to the new family. Preview/export needed snapshots before changing the workspace.";
const MARKER: &str = "@workspace-rebind";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    old_root: PathBuf,
    new_root: PathBuf,
    old_sha: String,
    new_sha: String,
    old_binding: String,
    new_binding: String,
    generation: Option<String>,
}

fn canonical_policy(path: &Path) -> Result<PathBuf, String> {
    let home = crate::unified::home_dir()?;
    if rustix::process::geteuid().is_root() || path != crate::unified::config_path(&home) {
        return Err("Workspace changes require the local unprivileged unified-policy owner".into());
    }
    Ok(home)
}

fn current(policy: &PolicyFile) -> Result<(Vec<u8>, Configuration), String> {
    let bytes = policy.bytes()?;
    let settings = parse_clients(policy.path(), &bytes)?;
    verify_approvals(&settings)?;
    Ok((bytes, settings))
}

fn binding(settings: &Configuration, path: &Path) -> Result<String, String> {
    if settings.oauth.as_ref().is_none_or(|o| !o.enabled) || settings.policy_version != Some(4) {
        return Err("Configure unified OAuth before changing its workspace".into());
    }
    unified_state_binding(settings, path).map(|(binding, _)| binding)
}

fn candidate(
    path: &Path,
    bytes: &[u8],
    root: &Path,
) -> Result<(Vec<u8>, Configuration, String), String> {
    if !root.is_absolute()
        || root == Path::new("/")
        || root.to_str().is_none()
        || root.as_os_str().len() > 2048
    {
        return Err("Choose an absolute existing workspace directory".into());
    }
    // Require the actual directory, not a symlink or a path containing aliases.
    let fd = open_absolute_dir(root)
        .map_err(|_| "Workspace must be an existing non-symlink directory")?;
    let canonical = root.canonicalize().map_err(|_| "Workspace unavailable")?;
    if canonical.as_os_str() != root.as_os_str() {
        return Err("Use the exact canonical directory path".into());
    }
    let stat = rustix::fs::fstat(&fd).map_err(|_| "Workspace unavailable")?;
    if stat.st_uid != rustix::process::geteuid().as_raw() || stat.st_mode & 0o7022 != 0 {
        return Err(
            "Workspace must be owned by the operator and not writable by other users".into(),
        );
    }
    let mut document = parse_document(bytes)?;
    document["workspace"] = json!(root);
    let mut next =
        serde_json::to_vec_pretty(&document).map_err(|_| "Cannot encode workspace policy")?;
    next.push(b'\n');
    let settings = parse_clients(path, &next)?;
    verify_approvals(&settings)?;
    settings.validate_oauth_timeshift_scope(path)?;
    let (digest, identity) = unified_state_binding(&settings, path)?;
    if identity != (stat.st_dev, stat.st_ino) {
        return Err("Workspace identity changed during validation".into());
    }
    Ok((next, settings, digest))
}

fn pending(policy: &PolicyFile) -> Result<Option<(Request, String)>, String> {
    policy
        .read_workspace_request()?
        .map(|bytes| {
            let request: Request =
                serde_json::from_slice(&bytes).map_err(|_| "Invalid staged workspace request")?;
            if !request.old_root.is_absolute()
                || !request.new_root.is_absolute()
                || request.old_root == request.new_root
                || [
                    &request.old_sha,
                    &request.new_sha,
                    &request.old_binding,
                    &request.new_binding,
                ]
                .iter()
                .any(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err("Invalid staged workspace request".into());
            }
            Ok((request, policy_sha256(&bytes)))
        })
        .transpose()
}

fn audit(settings: &Configuration) -> Result<AuditSink, String> {
    AuditSink::open_with_limits(
        settings
            .audit_log
            .as_deref()
            .ok_or("Workspace changes require audit logging")?,
        settings.audit_limits,
    )
    .map_err(|_| "Audit unavailable".into())
}

fn record(
    audit: &AuditSink,
    settings: &Configuration,
    operation: &str,
    phase: AuditPhase,
) -> Result<(), String> {
    audit
        .record_runtime_mode(
            "local_operator",
            operation,
            settings.default_mode.as_str(),
            phase,
            crate::http::unix_seconds(),
        )
        .map_err(|_| "Cannot persist workspace audit event".into())
}

fn clear(policy: &PolicyFile) -> Result<(), String> {
    if policy.pending_client()?.is_some() {
        return Err("Resolve the interrupted policy transaction first".into());
    }
    Ok(())
}

pub(crate) fn show(path: &Path) -> Result<Value, String> {
    canonical_policy(path)?;
    let policy = PolicyFile::lock(path, false)?;
    let (bytes, settings) = current(&policy)?;
    let staged = pending(&policy)?;
    Ok(json!({
        "workspace": settings.workspace,
        "supported": settings.policy_version == Some(4) && settings.oauth.as_ref().is_some_and(|o| o.enabled),
        "policy_sha256": policy_sha256(&bytes),
        "generation": policy.authorization_generation()?,
        "pending": staged.map(|(request, id)| json!({"path": request.new_root, "id": id})),
        "transaction_pending": policy.pending_client()?.is_some(),
    }))
}

pub(crate) fn stage(
    path: &Path,
    root: &Path,
    expected_sha: &str,
    expected_generation: Option<&str>,
) -> Result<Value, String> {
    canonical_policy(path)?;
    let policy = PolicyFile::lock(path, true)?;
    clear(&policy)?;
    let (bytes, settings) = current(&policy)?;
    let generation = policy.authorization_generation()?;
    if policy_sha256(&bytes) != expected_sha || generation.as_deref() != expected_generation {
        return Err("Policy changed; refresh and confirm the workspace again".into());
    }
    if pending(&policy)?.is_some() {
        return Err(
            "A workspace change is already staged; cancel it before selecting another".into(),
        );
    }
    let old_root = settings
        .workspace
        .clone()
        .ok_or("No unified workspace configured")?;
    let old_binding = binding(&settings, path)?;
    let (next, _, new_binding) = candidate(path, &bytes, root)?;
    if root == old_root {
        return Ok(json!({"changed": false, "workspace": old_root, "restart_required": false}));
    }
    let request = Request {
        old_root,
        new_root: root.to_owned(),
        old_sha: policy_sha256(&bytes),
        new_sha: policy_sha256(&next),
        old_binding,
        new_binding,
        generation,
    };
    let data = serde_json::to_vec(&request).map_err(|_| "Cannot encode workspace request")?;
    let audit = audit(&settings)?;
    record(&audit, &settings, "workspace_stage", AuditPhase::Intent)?;
    policy.write_workspace_request(&data)?;
    record(&audit, &settings, "workspace_stage", AuditPhase::Success)?;
    Ok(
        json!({"staged": true, "workspace": request.old_root, "pending": request.new_root,
        "restart_required": true, "oauth_reauthorization_required": true}),
    )
}

pub(crate) fn cancel(path: &Path, expected_id: &str) -> Result<Value, String> {
    canonical_policy(path)?;
    let policy = PolicyFile::lock(path, true)?;
    clear(&policy)?;
    let (_, settings) = current(&policy)?;
    let (_, id) = pending(&policy)?.ok_or("No staged workspace change")?;
    if id != expected_id {
        return Err("Staged workspace changed; refresh before cancelling".into());
    }
    let audit = audit(&settings)?;
    record(&audit, &settings, "workspace_cancel", AuditPhase::Intent)?;
    policy.remove_workspace_request()?;
    record(&audit, &settings, "workspace_cancel", AuditPhase::Success)?;
    Ok(json!({"cancelled": true}))
}

/// Called only while holding the unified serve lifetime lock. Recover the
/// published old or new policy against its exact approved binding.
pub(crate) fn recover(home: &Path, path: &Path) -> Result<(), String> {
    if path != crate::unified::config_path(home) {
        return Ok(());
    }
    let policy = PolicyFile::lock(path, true)?;
    if policy.pending_client()?.as_deref() != Some(MARKER) {
        return Ok(());
    }
    let (request, _) = pending(&policy)?.ok_or("Interrupted workspace change has no request")?;
    let (bytes, settings) = current(&policy)?;
    let sha = policy_sha256(&bytes);
    let current_binding = binding(&settings, path)?;
    let applied = sha == request.new_sha && current_binding == request.new_binding;
    if !applied && !(sha == request.old_sha && current_binding == request.old_binding) {
        return Err("Interrupted workspace policy no longer matches its approved request".into());
    }
    let oauth = settings.oauth.as_ref().ok_or("OAuth unavailable")?;
    if crate::upstream::admin::validate_oauth_state_dir(home, oauth)? {
        oauth_http::recover_stopped_workspace(
            &oauth.state_dir,
            &oauth.local_client,
            &current_binding,
        )?;
    }
    record(
        &audit(&settings)?,
        &settings,
        "workspace_recover",
        AuditPhase::Success,
    )?;
    policy
        .finish()
        .map_err(|_| "Cannot clear workspace recovery marker")?;
    if applied {
        policy.remove_workspace_request()?;
    }
    Ok(())
}

/// No live clients or cached OAuth roots exist here. Hold the exclusive
/// admission lock through the signed-receipt check and durable publication.
pub(crate) fn apply_pending(home: &Path, path: &Path) -> Result<(), String> {
    if path != crate::unified::config_path(home) {
        return Ok(());
    }
    let policy = PolicyFile::lock(path, true)?;
    let Some((request, _)) = pending(&policy)? else {
        return Ok(());
    };
    clear(&policy)?;
    let (bytes, settings) = current(&policy)?;
    let sha = policy_sha256(&bytes);
    let old_binding = binding(&settings, path)?;
    if sha == request.new_sha && old_binding == request.new_binding {
        // Publication and recovery finished before request unlink.
        return policy.remove_workspace_request();
    }
    if sha != request.old_sha
        || old_binding != request.old_binding
        || policy.authorization_generation()? != request.generation
    {
        return Err(
            "Staged workspace approval is stale; use 'veyl workspace cancel' and select it again"
                .into(),
        );
    }
    if settings
        .job_state_path()
        .is_some_and(|p| crate::jobs::has_active_jobs(p).unwrap_or(true))
    {
        return Err("Workspace change refused while active or uncertain jobs exist".into());
    }
    let (next, new_settings, new_binding) = candidate(path, &bytes, &request.new_root)?;
    if policy_sha256(&next) != request.new_sha || new_binding != request.new_binding {
        return Err("Selected workspace identity or policy changed; confirm again".into());
    }
    let oauth = settings.oauth.as_ref().ok_or("OAuth unavailable")?;
    let initialized = crate::upstream::admin::validate_oauth_state_dir(home, oauth)?;
    let audit = audit(&settings)?;
    record(&audit, &settings, "workspace_change", AuditPhase::Intent)?;
    policy
        .begin(MARKER)
        .map_err(|_| "Cannot persist workspace transaction marker")?;
    let publish = || {
        #[cfg(feature = "test-hooks")]
        workspace_crash("before_publish");
        policy
            .replace(&next)
            .map_err(|_| "Cannot publish workspace policy".to_owned())?;
        #[cfg(feature = "test-hooks")]
        workspace_crash("after_publish");
        Ok(())
    };
    if initialized {
        oauth_http::rebind_stopped_workspace(
            &oauth.state_dir,
            &oauth.local_client,
            &old_binding,
            &new_binding,
            publish,
        )?;
    } else {
        publish()?;
    }
    record(
        &audit,
        &new_settings,
        "workspace_change",
        AuditPhase::Success,
    )?;
    policy
        .finish()
        .map_err(|_| "Cannot finish workspace transaction")?;
    policy.remove_workspace_request()?;
    Ok(())
}

#[cfg(feature = "test-hooks")]
fn workspace_crash(phase: &str) {
    if std::env::var("VEYL_TEST_WORKSPACE_REBIND").ok().as_deref() == Some(phase) {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

fn confirm(message: &str, yes: bool) -> Result<(), String> {
    if yes {
        return Ok(());
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err("Explicit local confirmation is required (--yes)".into());
    }
    eprint!("{message} [y/N] ");
    io::stderr()
        .flush()
        .map_err(|_| "Cannot display confirmation")?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|_| "Cannot read confirmation")?;
    if !crate::mode_cli::affirmative(&answer) {
        return Err("Workspace change cancelled".into());
    }
    Ok(())
}

pub(crate) fn run(args: &[OsString]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    let path = crate::unified::config_path(&crate::unified::home_dir()?);
    let value = show(&path)?;
    let output = match args {
        [] => value,
        [op] if op == "show" => value,
        [op, root] | [op, root, _] if op == "set" && (args.len() == 2 || args[2] == "--yes") => {
            let target = Path::new(root);
            confirm(
                &format!(
                    "Stage workspace change from {} to {}? The next start requires OAuth clients to re-pair; old family checkpoints remain private and will not transfer. Preview needed snapshots first",
                    value["workspace"],
                    target.display()
                ),
                args.len() == 3,
            )?;
            stage(
                &path,
                target,
                value["policy_sha256"]
                    .as_str()
                    .ok_or("Missing policy digest")?,
                value["generation"].as_str(),
            )?
        }
        [op] | [op, _] if op == "cancel" && (args.len() == 1 || args[1] == "--yes") => {
            let id = value["pending"]["id"]
                .as_str()
                .ok_or("No staged workspace change")?;
            confirm("Cancel the staged workspace change?", args.len() == 2)?;
            cancel(&path, id)?
        }
        _ => return Err(HELP.into()),
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&output).map_err(|_| "Cannot encode workspace response")?
    );
    Ok(())
}
