//! Local operator-only activation. Content-addressed, inert versions are
//! staged before the existing policy transaction's atomic commit point.
use super::snapshot::{self, Receipt, Snapshot};
use crate::http::{
    admission::{parse_clients, parse_document},
    operator::{PolicyFile, verify_approvals},
};
use mcp_gateway::security::{audit::AuditSink, linux_fs::open_beneath_dir};
use rustix::{
    fd::OwnedFd,
    fs::{self, AtFlags, Mode, RenameFlags},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub(super) const STORE: &str = ".veyl-managed";
const MAX_VERSIONS: usize = 128;
const MAX_STORE_BYTES: usize = 64 * 1024 * 1024;

pub(crate) fn managed_map(raw: Option<&Value>) -> Result<BTreeMap<String, String>, String> {
    let Some(raw) = raw else {
        return Ok(BTreeMap::new());
    };
    let entries = raw.as_object().ok_or("Invalid managed skills map")?;
    if entries.len() > 128 {
        return Err("Too many managed skills".into());
    }
    entries
        .iter()
        .map(|(name, val)| {
            let digest = val
                .as_str()
                .filter(|s| snapshot::valid_digest(s))
                .ok_or("Invalid managed skill digest")?;
            if !crate::skills::valid_name(name) {
                return Err("Invalid managed skill name".into());
            }
            Ok((name.clone(), digest.to_owned()))
        })
        .collect()
}
pub(super) fn dir(parent: &OwnedFd, name: &str) -> Result<OwnedFd, &'static str> {
    let d =
        open_beneath_dir(parent, Path::new(name)).map_err(|_| "Unsafe managed skill directory")?;
    let st = fs::fstat(&d).map_err(|_| "Managed skill directory unavailable")?;
    if !super::linux_inspect::trusted(&st) || st.st_mode & 0o777 != 0o700 {
        return Err("Managed skill directory must be private");
    }
    Ok(d)
}
pub(super) fn stored_receipt(
    root: &OwnedFd,
    digest: &str,
) -> Result<(OwnedFd, Receipt), &'static str> {
    if !snapshot::valid_digest(digest) {
        return Err("Invalid managed skill digest");
    }
    let store = dir(root, STORE)?;
    let version = dir(&store, digest)?;
    let r = snapshot::receipt(&version)?;
    if r.sha256 != digest {
        return Err("Managed skill identity changed");
    }
    Ok((version, r))
}
fn read_receipt(
    root: &OwnedFd,
    name: &str,
    digest: &str,
) -> Result<(OwnedFd, Receipt), &'static str> {
    if !crate::skills::valid_name(name) {
        return Err("Invalid managed skill name");
    }
    let (version, r) = stored_receipt(root, digest)?;
    if r.name != name {
        return Err("Managed skill name changed");
    }
    Ok((version, r))
}
pub(crate) fn managed_read(
    root: &OwnedFd,
    name: &str,
    digest: &str,
    resource: &str,
) -> Result<String, &'static str> {
    let (version, r) = read_receipt(root, name, digest)?;
    snapshot::read_indexed(&version, &r, resource)
}

pub(super) fn exists(root: &OwnedFd, name: &str) -> Result<bool, String> {
    match fs::statat(root, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(true),
        Err(rustix::io::Errno::NOENT) => Ok(false),
        Err(_) => Err("Cannot inspect managed store".into()),
    }
}

fn stage(root: &OwnedFd, snap: &Snapshot) -> Result<(), String> {
    match fs::mkdirat(root, STORE, Mode::RWXU) {
        Ok(()) => fs::fsync(root).map_err(|_| "Cannot sync managed store")?,
        Err(rustix::io::Errno::EXIST) => (),
        Err(_) => return Err("Cannot create managed store".into()),
    }
    let store = dir(root, STORE)?;
    let digest = &snap.receipt.sha256;
    if exists(&store, digest)? {
        return snapshot::verify(&dir(&store, digest)?, &snap.receipt);
    }
    // Refuse growth when any incomplete stage is present. Do not guess what
    // can be removed after a crash. Completed stages can be resumed by digest.
    let staging = format!(".stage-{digest}");
    let mut count = 0;
    let mut bytes = 0usize;
    for entry in fs::Dir::read_from(&store).map_err(|_| "Cannot inspect managed store")? {
        let entry = entry.map_err(|_| "Cannot inspect managed store")?;
        let name = entry
            .file_name()
            .to_str()
            .map_err(|_| "Invalid managed store entry")?;
        if matches!(name, "." | "..") {
            continue;
        }
        count += 1;
        if count > MAX_VERSIONS {
            return Err("Managed version retention limit; operator cleanup required".into());
        }
        if name == staging {
            let pending = dir(&store, name)?;
            snapshot::verify(&pending, &snap.receipt)
                .map_err(|_| "Incomplete skill stage; preserve for operator cleanup")?;
            continue;
        }
        if !snapshot::valid_digest(name) {
            return Err(
                "Unexpected or incomplete managed version; operator cleanup required".into(),
            );
        }
        let saved = dir(&store, name)?;
        let receipt = snapshot::receipt(&saved)?;
        if receipt.sha256 != name {
            return Err("Managed store identity mismatch".into());
        }
        snapshot::verify(&saved, &receipt)?;
        bytes += receipt.files.iter().map(|e| e.bytes).sum::<usize>();
    }
    let resumed = exists(&store, &staging)?;
    if count + usize::from(!resumed) > MAX_VERSIONS
        || bytes + snap.receipt.files.iter().map(|e| e.bytes).sum::<usize>() > MAX_STORE_BYTES
    {
        return Err("Managed retention budget exhausted; operator cleanup required".into());
    }
    if !resumed {
        fs::mkdirat(&store, staging.as_str(), Mode::RWXU)
            .map_err(|_| "Cannot create managed skill stage")?;
        fs::fsync(&store).map_err(|_| "Cannot persist managed stage")?;
        snap.write(&dir(&store, &staging)?)?;
    }
    fs::renameat_with(
        &store,
        staging.as_str(),
        &store,
        digest.as_str(),
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| "Cannot publish staged version")?;
    fs::fsync(&store).map_err(|_| "Version publication uncertain; repeat exact command")?;
    snapshot::verify(&dir(&store, digest)?, &snap.receipt)
}

enum Source<'a> {
    Local(&'a str),
    Repository(super::repository::Spec, &'a str, &'a str),
}
impl Source<'_> {
    fn capture(&self) -> Result<Snapshot, String> {
        match self {
            Self::Local(path) => Snapshot::from_source(Path::new(path)),
            Self::Repository(spec, sha, folder) => spec.snapshot(sha, folder),
        }
    }
    fn matches(&self, receipt: &Receipt) -> bool {
        match self {
            Self::Local(path) => receipt.provenance.is_none() && receipt.source == *path,
            Self::Repository(spec, sha, folder) => spec
                .provenance(sha, folder)
                .is_ok_and(|p| receipt.provenance.as_ref() == Some(&p)),
        }
    }
}
pub(super) fn manage(config: &Path, params: &[&str]) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the local unprivileged operator identity".into());
    }
    let (op, explicit_name, source, expected, next) = match params {
        ["install", source, digest] => ("install", None, Some(Source::Local(source)), None, Some(*digest)),
        ["update", source, old, digest] => ("update", None, Some(Source::Local(source)), Some(*old), Some(*digest)),
        [verb @ ("github-install" | "git-install"), repo, commit, archive, folder, digest] => {
            let kind = if *verb == "github-install" {"github"} else {"git"};
            let spec=super::repository::Spec::new(kind,repo,commit)?;
            spec.provenance(archive,folder)?;
            ("install",None,Some(Source::Repository(spec,archive,folder)),None,Some(*digest))
        }
        [verb @ ("github-update" | "git-update"), repo, commit, archive, folder, old, digest] => {
            let kind = if *verb == "github-update" {"github"} else {"git"};
            let spec=super::repository::Spec::new(kind,repo,commit)?;
            spec.provenance(archive,folder)?;
            ("update",None,Some(Source::Repository(spec,archive,folder)),Some(*old),Some(*digest))
        }
        ["rollback", name, old, digest] => ("rollback", Some(*name), None, Some(*old), Some(*digest)),
        ["remove", name, digest] => ("remove", Some(*name), None, Some(*digest), None),
        _ => return Err("Expected install FOLDER SHA256, update FOLDER OLD_SHA256 NEW_SHA256, rollback NAME OLD_SHA256 RETAINED_SHA256 or remove NAME SHA256".into()),
    };
    if explicit_name.is_some_and(|n| !crate::skills::valid_name(n))
        || expected.is_some_and(|s| !snapshot::valid_digest(s))
        || next.is_some_and(|s| !snapshot::valid_digest(s))
    {
        return Err("Invalid managed skill identity".into());
    }
    if matches!(op, "update" | "rollback") && expected == next {
        return Err("Choose a different approved version".into());
    }
    let marker = format!(
        "managed-skill:{}",
        snapshot::digest(&serde_json::to_vec(params).map_err(|_| "Cannot encode operation")?)
    );
    // A pending operation has a durable, already verified staged version.
    // Skip reading the original source in that case. The exact old command
    // is the recovery capability (not an MCP-client approval token).
    let pending_hint = PolicyFile::lock(config, false)?.pending_client()?;
    if pending_hint.as_deref().is_some_and(|p| p != marker) {
        return Err("Resolve unrelated interrupted policy transaction first".into());
    }
    let prepared = if pending_hint.is_none() {
        source.as_ref().map(Source::capture).transpose()?
    } else {
        None
    };
    let policy = PolicyFile::lock(config, true)?;
    let pending = policy.pending_client()?;
    if pending.as_deref().is_some_and(|p| p != marker) {
        return Err("Resolve unrelated interrupted policy transaction first".into());
    }
    if pending_hint.is_some() && pending.is_none() {
        return Err("Pending operation was resolved concurrently; inspect current version".into());
    }
    let bytes = policy.bytes()?;
    let settings = parse_clients(config, &bytes)?;
    verify_approvals(&settings)?;
    let skills = settings
        .skills
        .as_ref()
        .ok_or("No configured skills directory")?;
    let root = skills.managed_root();
    let mut document = parse_document(&bytes)?;
    let mut managed = managed_map(document.get("skills_managed"))?;

    let (name, new_receipt) = if let Some(source) = source {
        let digest = next.ok_or("Missing approved digest")?;
        if pending.is_some() {
            let (version, receipt) = stored_receipt(root, digest)?;
            if !source.matches(&receipt) {
                return Err("Interrupted operation source identity changed".into());
            }
            snapshot::verify(&version, &receipt)?;
            (receipt.name.clone(), Some(receipt))
        } else {
            let snap = prepared.as_ref().ok_or("Missing source snapshot")?;
            if snap.receipt.sha256 != digest {
                return Err("Source differs from approved plan digest; inspect again".into());
            }
            (snap.receipt.name.clone(), Some(snap.receipt.clone()))
        }
    } else {
        let name = explicit_name.ok_or("Missing skill name")?;
        let receipt = next
            .map(|digest| {
                let (version, receipt) = read_receipt(root, name, digest)?;
                snapshot::verify(&version, &receipt)?;
                Ok::<_, String>(receipt)
            })
            .transpose()?;
        (name.to_owned(), receipt)
    };

    let current = managed.get(&name).map(String::as_str);
    if exists(root, &name)? {
        return Err("Legacy skill name already exists; no automatic takeover".into());
    }
    if current != expected && current != next {
        return Err("Active skill differs from expected version".into());
    }
    // Replaying a completed operation with the same active version does
    // not revoke subsequently granted access. For removal, require proof
    // that the explicitly named version was managed in the first place.
    if current == next && pending.is_none() {
        if let Some(d) = next.or(expected) {
            let (version, r) = read_receipt(root, &name, d)?;
            snapshot::verify(&version, &r)?;
        }
        return Ok(
            json!({"name":name,"sha256":next,"replayed":true,"active":next.is_some(),"retained_versions":true}),
        );
    }
    let old_receipt = expected.map(|d| read_receipt(root, &name, d)).transpose()?;
    if let Some((old_dir, r)) = &old_receipt {
        snapshot::verify(old_dir, r)?;
    }
    if let Some(r) = &new_receipt {
        let local_source = match &r.provenance {
            Some(p) if p.kind == "git" => Some(Path::new(&p.repository)),
            Some(_) => None,
            None => Some(Path::new(&r.source)),
        };
        if local_source.is_some_and(|source| {
            source.starts_with(skills.path()) || skills.path().starts_with(source)
        }) {
            return Err("Source must be outside the managed catalog".into());
        }
        if old_receipt
            .as_ref()
            .is_some_and(|(_, old)| old.source != r.source)
        {
            return Err("Source identity changed; remove and explicitly reinstall".into());
        }
        if current.is_none() && skills.catalog()?.len() >= 128 {
            return Err("Skills catalog is full".into());
        }
    }
    let audit = AuditSink::open_with_limits(
        settings
            .audit_log
            .as_deref()
            .ok_or("Skill changes require audit logging")?,
        settings.audit_limits,
    )
    .map_err(|_| "Skill changes require a healthy audit ledger")?;
    let receipt = new_receipt
        .as_ref()
        .or_else(|| old_receipt.as_ref().map(|(_, r)| r))
        .ok_or("Missing operation identity")?;
    let source_digest = snapshot::digest(receipt.source.as_bytes());
    // A private stage is not visible to any client until the existing policy
    // pointer commits. Recovery does not fetch or stage changed source bytes.
    if pending.is_none()
        && let Some(s) = &prepared
    {
        stage(root, s)?;
    }
    if let Some(d) = next {
        managed.insert(name.clone(), d.to_owned());
    } else {
        managed.remove(&name);
    }
    document["skills_managed"] = json!(managed);
    let mut disabled = skills.disabled.clone();
    disabled.insert(name.clone());
    document["skills_disabled"] = json!(disabled);
    for client in document["clients"]
        .as_array_mut()
        .ok_or("Invalid clients")?
    {
        if let Some(names) = client.get_mut("skills").and_then(Value::as_array_mut) {
            names.retain(|v| v.as_str() != Some(&name));
        }
    }
    let digest = receipt.sha256.as_str();
    policy.commit_edit(&document, &marker, |phase| {
        audit.record_managed_skill_change(
            op,
            &name,
            (digest, expected, &source_digest),
            phase,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        )
    })?;
    Ok(
        json!({"name":name,"sha256":next,"active":next.is_some(),"enabled":false,"previous_grants_revoked":true,"retained_versions":true}),
    )
}
