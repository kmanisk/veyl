//! Remote-only mutation admission and separate audit storage.
use super::{Metadata, absolute, open_workspace, scoped_open};
use crate::tools::{MutationRoot, ssh_mutation};
use mcp_gateway::security::audit::{AuditPhase, AuditSink};
use mcp_gateway::security::linux_fs::open_operator_dir;
use rustix::fs::{self, OFlags};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) fn apply(
    root: &str,
    audit: &str,
    path: &str,
    request: ssh_mutation::Request,
) -> Result<String, String> {
    request.validate()?;
    if !absolute(audit) {
        return Err("Expected an explicit absolute remote audit file".into());
    }
    let audit = Path::new(audit);
    let workspace = Path::new(root);
    let audit_directory = audit.parent().ok_or("Remote audit directory unavailable")?;
    if audit_directory.starts_with(workspace) || workspace.starts_with(audit_directory) {
        return Err("Remote audit directory must be separate from the workspace".into());
    }
    let audit_fd =
        open_operator_dir(audit_directory).map_err(|_| "Remote audit directory unavailable")?;
    let audit_meta = fs::fstat(audit_fd).map_err(|_| "Remote audit directory unavailable")?;
    if audit_meta.st_uid != rustix::process::geteuid().as_raw()
        || audit_meta.st_mode & 0o7777 != 0o700
    {
        return Err("Remote audit directory must be private (0700)".into());
    }
    let root_fd = open_workspace(root)?;
    let mut parent = String::new();
    if let Some((ancestors, _)) = path.rsplit_once('/') {
        for name in ancestors.split('/') {
            if !parent.is_empty() {
                parent.push('/');
            }
            parent.push_str(name);
            let handle = scoped_open(&root_fd, &parent, OFlags::PATH | OFlags::DIRECTORY)?;
            Metadata::checked(handle)?;
        }
    }
    let root = MutationRoot::open_owned(workspace)
        .and_then(|root| root.strict_alias_scope())
        .map_err(|_| "Remote mutation workspace unavailable")?;
    let original = fs::fstat(root_fd).map_err(|_| "Remote workspace identity unavailable")?;
    let current =
        fs::fstat(root.directory()).map_err(|_| "Remote workspace identity unavailable")?;
    if (original.st_dev, original.st_ino) != (current.st_dev, current.st_ino) {
        return Err("Remote workspace identity changed".into());
    }

    let audit = AuditSink::open(audit).map_err(|_| "Remote audit unavailable")?;
    let operation = format!("ssh_mutation/{:x}", Sha256::digest(path.as_bytes()));
    let record = |phase| {
        audit.record_runtime_mode(
            "remote_operator",
            &operation,
            "standard",
            phase,
            crate::http::unix_seconds(),
        )
    };
    record(AuditPhase::Intent).map_err(|_| "Remote audit intent unavailable")?;
    let result = ssh_mutation::execute(&root, path, &request);
    let phase = match &result {
        Ok(_) => AuditPhase::Success,
        Err((_, true)) => AuditPhase::Uncertain,
        Err((_, false)) => AuditPhase::Failure,
    };
    record(phase).map_err(|_| "Remote audit outcome unavailable; inspect the remote file")?;
    result.map_err(|(error, _)| error)
}
