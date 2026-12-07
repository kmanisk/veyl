//! Explicit cleanup of inactive managed versions and abandoned private stages.
//! No recursive path-based deletion, no implicit garbage collection.
use super::{
    lifecycle::{STORE, dir, exists, stored_receipt},
    linux_inspect::{portable, trusted},
    snapshot,
};
use crate::http::{
    admission::{parse_clients, parse_document},
    operator::{PolicyFile, verify_approvals},
};
use mcp_gateway::security::{
    audit::{AuditPhase, AuditSink},
    linux_fs::open_beneath_dir,
};
use rustix::{
    fd::OwnedFd,
    fs::{self, AtFlags, FileType, Mode, OFlags, RenameFlags, ResolveFlags, Stat},
};
use serde_json::{Value, json};
use std::path::Path;

const MAX_ENTRIES: usize = 2048;
const MAX_DEPTH: usize = 16;

fn identity(a: &Stat, b: &Stat) -> bool {
    (a.st_dev, a.st_ino, a.st_mode, a.st_uid, a.st_gid)
        == (b.st_dev, b.st_ino, b.st_mode, b.st_uid, b.st_gid)
}
fn names(parent: &OwnedFd, budget: &mut usize) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for entry in fs::Dir::read_from(parent).map_err(|_| "Cannot enumerate cleanup directory")? {
        let entry = entry.map_err(|_| "Cannot enumerate cleanup directory")?;
        let n = entry
            .file_name()
            .to_str()
            .map_err(|_| "Invalid cleanup entry")?;
        if matches!(n, "." | "..") {
            continue;
        }
        *budget += 1;
        if *budget > MAX_ENTRIES || !portable(n) {
            return Err("Unsafe cleanup name or entry budget exceeded".into());
        }
        names.push(n.to_owned());
    }
    names.sort();
    Ok(names)
}
fn walk(parent: &OwnedFd, depth: usize, budget: &mut usize, remove: bool) -> Result<(), String> {
    let before = fs::fstat(parent).map_err(|_| "Cleanup directory unavailable")?;
    if depth > MAX_DEPTH || !trusted(&before) {
        return Err("Unsafe cleanup directory".into());
    }
    for n in names(parent, budget)? {
        let handle = fs::openat2(
            parent,
            n.as_str(),
            OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH
                | ResolveFlags::NO_XDEV
                | ResolveFlags::NO_SYMLINKS
                | ResolveFlags::NO_MAGICLINKS,
        )
        .map_err(|_| "Unsafe linked or mounted cleanup entry")?;
        let st = fs::fstat(&handle).map_err(|_| "Cleanup entry unavailable")?;
        if !trusted(&st) {
            return Err("Untrusted cleanup entry".into());
        }
        let flags = match FileType::from_raw_mode(st.st_mode) {
            FileType::Directory => {
                let child = open_beneath_dir(parent, Path::new(&n))
                    .map_err(|_| "Unsafe cleanup directory")?;
                if !identity(
                    &st,
                    &fs::fstat(&child).map_err(|_| "Cleanup directory changed")?,
                ) {
                    return Err("Cleanup directory changed".into());
                }
                walk(&child, depth + 1, budget, remove)?;
                AtFlags::REMOVEDIR
            }
            FileType::RegularFile if st.st_nlink == 1 => AtFlags::empty(),
            _ => return Err("Refuse linked or special cleanup entry".into()),
        };
        let named = fs::statat(parent, n.as_str(), AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|_| "Cleanup entry changed")?;
        if !identity(&st, &named) || named.st_nlink != st.st_nlink && flags == AtFlags::empty() {
            return Err("Cleanup entry changed".into());
        }
        if remove {
            fs::unlinkat(parent, n.as_str(), flags)
                .map_err(|_| "Cleanup interrupted; inspect quarantine and repeat discard")?;
        }
    }
    if remove {
        fs::fsync(parent).map_err(|_| "Cannot sync cleanup directory")?;
    }
    Ok(())
}
fn validate_tree(parent: &OwnedFd) -> Result<(), String> {
    walk(parent, 0, &mut 0, false)
}
fn erase(parent: &OwnedFd, name: &str) -> Result<(), String> {
    let target = dir(parent, name)?;
    validate_tree(&target)?;
    let before = fs::fstat(&target).map_err(|_| "Cleanup target unavailable")?;
    walk(&target, 0, &mut 0, true)?;
    let named = fs::statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| "Cleanup target changed")?;
    if !identity(&before, &named) {
        return Err("Cleanup target changed".into());
    }
    fs::unlinkat(parent, name, AtFlags::REMOVEDIR)
        .map_err(|_| "Cleanup interrupted; repeat exact discard")?;
    fs::fsync(parent).map_err(|_| "Cleanup durability uncertain")?;
    Ok(())
}

pub(super) fn manage(config: &Path, params: &[&str]) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use local unprivileged operator identity".into());
    }
    let (op, name, digest) = match params {
        ["purge", name, digest] if crate::skills::valid_name(name) => {
            ("purge", Some(*name), *digest)
        }
        ["discard-stage", digest] => ("discard-stage", None, *digest),
        ["discard-purge", digest] => ("discard-purge", None, *digest),
        _ => {
            return Err(
                "Expected purge NAME SHA256, discard-stage SHA256 or discard-purge SHA256".into(),
            );
        }
    };
    if !snapshot::valid_digest(digest) {
        return Err("Invalid cleanup digest".into());
    }
    let policy = PolicyFile::lock(config, true)?;
    if policy.pending_client()?.is_some() {
        return Err("Resolve pending policy before cleanup".into());
    }
    let bytes = policy.bytes()?;
    let settings = parse_clients(config, &bytes)?;
    verify_approvals(&settings)?;
    let managed = super::lifecycle::managed_map(parse_document(&bytes)?.get("skills_managed"))?;
    if managed.values().any(|active| active == digest) {
        return Err("Cannot purge or discard active skill version".into());
    }
    let skills = settings
        .skills
        .as_ref()
        .ok_or("No configured skills directory")?;
    let root = skills.managed_root();
    let store = dir(root, STORE)?;
    let (target, audit_name, source_hash) = if let Some(name) = name {
        let (version, receipt) = stored_receipt(root, digest)?;
        if receipt.name != name {
            return Err("Cleanup name differs from verified receipt".into());
        }
        snapshot::verify(&version, &receipt)?;
        validate_tree(&version)?;
        (
            format!(".purge-{digest}"),
            name.to_owned(),
            snapshot::digest(receipt.source.as_bytes()),
        )
    } else {
        let prefix = if op == "discard-stage" {
            ".stage-"
        } else {
            ".purge-"
        };
        let target = format!("{prefix}{digest}");
        if !exists(&store, &target)? {
            return Err("No matching abandoned stage or purge quarantine".into());
        }
        validate_tree(&dir(&store, &target)?)?;
        (
            target,
            "abandoned-stage".into(),
            snapshot::digest(op.as_bytes()),
        )
    };
    if op == "purge" && exists(&store, &target)? {
        return Err("Existing purge quarantine; explicitly discard it first".into());
    }
    let audit = AuditSink::open_with_limits(
        settings
            .audit_log
            .as_deref()
            .ok_or("Cleanup requires audit logging")?,
        settings.audit_limits,
    )
    .map_err(|_| "Cleanup requires healthy audit ledger")?;
    let record = |phase| {
        audit.record_managed_skill_change(
            op,
            &audit_name,
            (digest, None, &source_hash),
            phase,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        )
    };
    record(AuditPhase::Intent).map_err(|_| "Cannot audit cleanup intent")?;
    let result = (|| {
        if op == "purge" {
            fs::renameat_with(
                &store,
                digest,
                &store,
                target.as_str(),
                RenameFlags::NOREPLACE,
            )
            .map_err(|_| "Cannot quarantine inactive version")?;
            fs::fsync(&store)
                .map_err(|_| "Quarantine publication uncertain; inspect before retry")?;
        }
        #[cfg(feature = "test-hooks")]
        if op == "purge" {
            crate::http::operator::pause_upstream_policy_edit(
                "managed-skill:purge",
                "after_quarantine",
            )
            .map_err(|_| "Cannot publish cleanup crash fixture")?;
        }
        erase(&store, &target)
    })();
    if let Err(e) = result {
        let _ = record(AuditPhase::Uncertain);
        return Err(e);
    }
    record(AuditPhase::Success)
        .map_err(|_| "Cleanup finished but audit outcome uncertain; inspect store")?;
    Ok(json!({"operation":op,"sha256":digest,"removed":true,"active":false}))
}
