//! Marketplace bundle publication and repeatable rollback under an exclusive
//! operator policy lease. The journal is the recovery authority, not a missing
//! pathname. A committed journal is finalized, never rolled back.
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use mcp_gateway::security::audit::{AuditPhase, AuditSink};
use mcp_gateway::security::linux_fs::{open_absolute_dir, reopen_regular};
use rustix::fd::OwnedFd;
use rustix::fs::{self as rfs, AtFlags, FileType, FlockOperation, Mode, OFlags, RenameFlags};
use rustix::io::Errno;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::{
    InstallReceipt, InstallRequest, MarketplaceManager, PreparedBundle, now_secs, state_root_of,
};
use crate::http::admission::{parse_clients, parse_document};
use crate::http::operator::{PolicyFile, verify_approvals};

const PRIVATE: Mode = Mode::RUSR.union(Mode::WUSR);
const CREATE: OFlags = OFlags::WRONLY
    .union(OFlags::CREATE)
    .union(OFlags::EXCL)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const JSON_LIMIT: u64 = 262_144;
type Identity = [u64; 2];

/// Nonblocking, cross-process lease, shared by CLI and dashboard. The policy
/// lock is acquired only after this lease, never in the opposite order.
pub(super) fn lease(root: &Path) -> Result<Option<OwnedFd>, String> {
    let dir = open_absolute_dir(root).map_err(|_| "Unsafe marketplace state directory")?;
    let meta = rfs::fstat(&dir).map_err(|_| "Cannot inspect marketplace state directory")?;
    if meta.st_uid != rustix::process::geteuid().as_raw() || meta.st_mode & 0o7022 != 0 {
        return Err("Unsafe marketplace state directory".into());
    }
    let name = ".marketplace-lock";
    let lock = match rfs::openat(&dir, name, CREATE, PRIVATE) {
        Ok(fd) => {
            rfs::fsync(&fd)
                .and_then(|()| rfs::fsync(&dir))
                .map_err(|_| "Cannot persist marketplace lease")?;
            fd
        }
        Err(Errno::EXIST) => {
            let fd = rfs::openat(
                &dir,
                name,
                OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| "Cannot open marketplace lease")?;
            private_file(&fd, true)?;
            reopen_regular(fd, OFlags::RDONLY).map_err(|_| "Cannot reopen marketplace lease")?
        }
        Err(_) => return Err("Cannot create marketplace lease".into()),
    };
    match rfs::flock(&lock, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => (),
        Err(Errno::WOULDBLOCK) => return Ok(None),
        Err(_) => return Err("Cannot lock marketplace state".into()),
    }
    private_file(&lock, true)?;
    let held = rfs::fstat(&lock).map_err(|_| "Cannot inspect marketplace lease")?;
    let named = rfs::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| "Cannot verify marketplace lease")?;
    if (held.st_dev, held.st_ino) != (named.st_dev, named.st_ino) {
        return Err("Marketplace lease replaced".into());
    }
    Ok(Some(lock))
}

fn private_file(fd: &OwnedFd, exact: bool) -> Result<(), String> {
    let st = rfs::fstat(fd).map_err(|_| "Cannot inspect marketplace record")?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || st.st_uid != rustix::process::geteuid().as_raw()
        || st.st_nlink != 1
        || st.st_mode & 0o7022 != 0
        || exact && st.st_mode & 0o7777 != 0o600
    {
        return Err("Unsafe marketplace record".into());
    }
    Ok(())
}

pub(super) fn read_json<T: DeserializeOwned>(dir: &Path, name: &str) -> Result<Option<T>, String> {
    let dir = open_absolute_dir(dir).map_err(|_| "Unsafe marketplace records directory")?;
    let fd = match rfs::openat(
        &dir,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(None),
        Err(_) => return Err("Cannot open marketplace record".into()),
    };
    private_file(&fd, false)?;
    let mut bytes = Vec::new();
    File::from(reopen_regular(fd, OFlags::RDONLY).map_err(|_| "Cannot reopen marketplace record")?)
        .take(JSON_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read marketplace record")?;
    if bytes.len() as u64 > JSON_LIMIT {
        return Err("Marketplace record exceeds size limit".into());
    }
    let value = crate::http::operator::parse_unique_json(&bytes)?;
    serde_json::from_value(value)
        .map(Some)
        .map_err(|_| "Invalid marketplace record".into())
}

fn persist_json(dir: &Path, name: &str, value: &impl Serialize) -> Result<(), String> {
    let dir = open_absolute_dir(dir).map_err(|_| "Unsafe marketplace records directory")?;
    let temporary = format!(
        ".tmp-marketplace-{}",
        crate::http::operator::revision().map_err(|_| "Random bytes unavailable")?
    );
    let mut bytes =
        serde_json::to_vec_pretty(value).map_err(|_| "Cannot encode marketplace record")?;
    bytes.push(b'\n');
    if bytes.len() as u64 > JSON_LIMIT {
        return Err("Marketplace record exceeds size limit".into());
    }
    let mut file = File::from(
        rfs::openat(&dir, temporary.as_str(), CREATE, PRIVATE)
            .map_err(|_| "Cannot stage marketplace record")?,
    );
    let result = file
        .write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| "Cannot sync marketplace record")
        .and_then(|()| {
            rfs::renameat(&dir, temporary.as_str(), &dir, name)
                .map_err(|_| "Cannot publish marketplace record")
        })
        .and_then(|()| rfs::fsync(&dir).map_err(|_| "Cannot sync marketplace records directory"));
    if result.is_err() {
        // Only our uniquely created temporary name may be discarded.
        let _ = rfs::unlinkat(&dir, temporary.as_str(), AtFlags::empty());
    }
    result.map_err(str::to_owned)
}

pub(super) fn remove_record(dir: &Path, name: &str) -> Result<(), String> {
    let dir = open_absolute_dir(dir).map_err(|_| "Unsafe marketplace records directory")?;
    match rfs::unlinkat(&dir, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => (),
        Err(_) => return Err("Cannot remove marketplace record".into()),
    }
    rfs::fsync(&dir).map_err(|_| "Cannot sync marketplace records directory".into())
}

fn sync_dir(path: &Path) -> Result<(), String> {
    let dir = open_absolute_dir(path).map_err(|_| "Unsafe marketplace directory")?;
    rfs::fsync(&dir).map_err(|_| "Cannot sync marketplace directory".into())
}

pub(super) fn identity(path: &Path) -> Result<Option<Identity>, String> {
    let fd = match open_absolute_dir(path) {
        Ok(fd) => fd,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Unsafe marketplace bundle directory".into()),
    };
    let st = rfs::fstat(&fd).map_err(|_| "Cannot inspect marketplace bundle identity")?;
    if st.st_uid != rustix::process::geteuid().as_raw() || st.st_mode & 0o7022 != 0 {
        return Err("Unsafe marketplace bundle ownership".into());
    }
    Ok(Some([st.st_dev, st.st_ino]))
}

fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    let src = open_absolute_dir(from.parent().ok_or("Invalid source bundle")?)
        .map_err(|_| "Cannot open source directory")?;
    let dst = open_absolute_dir(to.parent().ok_or("Invalid target bundle")?)
        .map_err(|_| "Cannot open target directory")?;
    rfs::renameat_with(
        &src,
        from.file_name().ok_or("Invalid source bundle")?,
        &dst,
        to.file_name().ok_or("Invalid target bundle")?,
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| "Cannot move marketplace bundle")?;
    rfs::fsync(&src)
        .and_then(|()| rfs::fsync(&dst))
        .map_err(|_| "Cannot sync bundle move".into())
}

pub(super) fn remove_tree(path: &Path, expected: Identity) -> Result<(), String> {
    if identity(path)? != Some(expected) {
        return Err("Marketplace bundle identity changed".into());
    }
    fs::remove_dir_all(path).map_err(|_| "Cannot remove marketplace bundle")?;
    sync_dir(path.parent().ok_or("Invalid bundle parent")?)
}

fn valid_op(id: &str) -> bool {
    id.starts_with("op-")
        && (4..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Deserialize, Serialize)]
struct Journal {
    // Older journals have no identities. Only migrate a legacy record when
    // its required backup is actually present; never guess missing identity.
    #[serde(default)]
    version: u8,
    op_id: String,
    id: String,
    kind: String,
    phase: String,
    is_skill: bool,
    skill_name: Option<String>,
    had_previous_bundle: bool,
    previous_server: Option<Value>,
    previous_receipt: Option<InstallReceipt>,
    started_at: u64,
    #[serde(default)]
    previous_bundle: Option<Identity>,
    #[serde(default)]
    staged_bundle: Option<Identity>,
    #[serde(default)]
    next_server: Option<Value>,
    #[serde(default)]
    next_receipt: Option<InstallReceipt>,
}

impl Journal {
    fn name(&self) -> String {
        format!(".journal-{}.json", self.op_id)
    }
    fn receipt_name(&self) -> String {
        format!("{}.json", self.id)
    }
    fn install_marker(&self) -> String {
        format!("marketplace:install:{}:{}", self.id, self.op_id)
    }
    fn rollback_marker(&self) -> String {
        format!("marketplace:rollback:{}:{}", self.id, self.op_id)
    }

    fn validate(&self, name: &str) -> Result<(), String> {
        if !super::server_name(&self.id)
            || !valid_op(&self.op_id)
            || self.name() != name
            || self.is_skill
            || self.skill_name.is_some()
            || !matches!(self.kind.as_str(), "npm" | "pypi" | "binary")
            || !matches!(self.phase.as_str(), "swapping" | "committed")
            || !matches!(self.version, 0 | 1)
            || self
                .previous_receipt
                .as_ref()
                .is_some_and(|r| r.id != self.id)
            || self.next_receipt.as_ref().is_some_and(|r| r.id != self.id)
            || self.version == 1 && self.had_previous_bundle != self.previous_bundle.is_some()
            || self.previous_bundle.is_some() && self.previous_bundle == self.staged_bundle
            || self.version == 0
                && (self.phase != "swapping"
                    || self.previous_bundle.is_some()
                    || self.staged_bundle.is_some()
                    || self.next_server.is_some()
                    || self.next_receipt.is_some())
            || self.phase == "committed"
                && (self.staged_bundle.is_none()
                    || self.next_server.is_none()
                    || self.next_receipt.is_none())
        {
            return Err(
                "Invalid marketplace recovery journal; preserved for operator review".into(),
            );
        }
        Ok(())
    }
}

struct Paths {
    installs: PathBuf,
    bundles: PathBuf,
    staging: PathBuf,
}
impl Paths {
    fn new(root: &Path) -> Self {
        Self {
            installs: root.join("upstream-installs"),
            bundles: root.join("upstream-bundles"),
            staging: root.join("upstream-staging"),
        }
    }
    fn bundle(&self, j: &Journal) -> PathBuf {
        self.bundles.join(&j.id)
    }
    fn backup(&self, j: &Journal) -> PathBuf {
        self.bundles.join(format!(".backup-{}", j.id))
    }
    fn persist(&self, j: &Journal) -> Result<(), String> {
        persist_json(&self.installs, &j.name(), j)
    }
    fn journals(&self) -> Result<Vec<String>, String> {
        if identity(&self.installs)?.is_none() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.installs).map_err(|_| "Cannot list marketplace journals")? {
            let entry = entry.map_err(|_| "Cannot read marketplace directory")?;
            let name = entry.file_name();
            if let Some(name) = name.to_str()
                && name.starts_with(".journal-")
                && name.ends_with(".json")
            {
                names.push(name.to_owned());
            }
        }
        names.sort_unstable();
        Ok(names)
    }
}

pub(super) fn require_no_journal(root: &Path) -> Result<(), String> {
    if !Paths::new(root).journals()?.is_empty() {
        return Err("Interrupted marketplace operation; run marketplace recover first".into());
    }
    Ok(())
}

fn encode(config: &Path, document: &Value) -> Result<Vec<u8>, String> {
    let mut bytes =
        serde_json::to_vec_pretty(document).map_err(|_| "Cannot encode marketplace policy")?;
    bytes.push(b'\n');
    if bytes.len() > 65_536 {
        return Err("Credential configuration exceeds size limit".into());
    }
    parse_clients(config, &bytes)?;
    Ok(bytes)
}

fn record(audit: &AuditSink, id: &str, action: &str, phase: AuditPhase) -> Result<(), String> {
    audit
        .record_upstream_change(action, id, None, None, phase, now_secs())
        .map_err(|_| "Cannot audit marketplace transaction".into())
}

#[cfg(feature = "test-hooks")]
fn pause(marker: &str, phase: &str) -> Result<(), String> {
    crate::http::operator::pause_upstream_policy_edit(marker, phase)
        .map_err(|_| "Cannot publish marketplace crash-test marker".into())
}
#[cfg(not(feature = "test-hooks"))]
fn pause(_marker: &str, _phase: &str) -> Result<(), String> {
    Ok(())
}

fn current_server<'a>(doc: &'a Value, id: &str) -> Option<&'a Value> {
    doc.get("mcp_servers")
        .and_then(Value::as_object)
        .and_then(|s| s.get(id))
}

fn check_pending(policy: &PolicyFile, j: &Journal) -> Result<Option<String>, String> {
    let pending = policy.pending_client()?;
    if pending
        .as_ref()
        .is_some_and(|p| *p != j.install_marker() && *p != j.rollback_marker())
    {
        return Err("Unrelated interrupted policy transaction; marketplace state preserved".into());
    }
    Ok(pending)
}

fn finish(
    policy: &PolicyFile,
    paths: &Paths,
    j: &Journal,
    marker: &str,
    phase: &str,
) -> Result<(), String> {
    if check_pending(policy, j)?.is_some() {
        policy
            .finish()
            .map_err(|_| "Cannot finish marketplace policy transaction")?;
    }
    pause(marker, phase)?;
    remove_record(&paths.installs, &j.name())
}

/// Commit point: a synced committed journal, written only after config,
/// successful bounded probe, receipt and audit. A crash afterward must keep
/// the new bundle, even if the backup has already been removed.
fn finalize(policy: &PolicyFile, paths: &Paths, j: &Journal) -> Result<(), String> {
    check_pending(policy, j)?;
    let document = parse_document(&policy.bytes()?)?;
    if current_server(&document, &j.id) != j.next_server.as_ref()
        || identity(&paths.bundle(j))? != j.staged_bundle
        || read_json::<InstallReceipt>(&paths.installs, &j.receipt_name())? != j.next_receipt
    {
        return Err("Committed marketplace state changed; preserved for operator review".into());
    }
    let backup = paths.backup(j);
    if let Some(found) = identity(&backup)? {
        if Some(found) != j.previous_bundle {
            return Err("Marketplace backup identity changed".into());
        }
        remove_tree(&backup, found)?;
    }
    let marker = j.install_marker();
    pause(&marker, "after_cleanup")?;
    finish(policy, paths, j, &marker, "after_finish")
}

fn rollback(
    config: &Path,
    policy: &PolicyFile,
    paths: &Paths,
    j: &mut Journal,
) -> Result<(), String> {
    let pending = check_pending(policy, j)?;
    let bytes = policy.bytes()?;
    let settings = parse_clients(config, &bytes)?;
    verify_approvals(&settings)?;
    let mut document = parse_document(&bytes)?;
    let audit = AuditSink::open_with_limits(
        settings
            .audit_log
            .as_deref()
            .ok_or("Marketplace rollback requires audit logging")?,
        settings.audit_limits,
    )
    .map_err(|_| "Marketplace rollback requires a healthy audit ledger")?;
    let bundle = paths.bundle(j);
    let backup = paths.backup(j);
    let live = identity(&bundle)?;
    let saved = identity(&backup)?;

    // Preserve compatibility with well-formed historical recovery records.
    // Upgrade the journal before any destructive operation so a second crash
    // can recognize the restored directory instead of deleting it.
    if j.version == 0 {
        if j.had_previous_bundle != saved.is_some() {
            return Err("Ambiguous legacy marketplace backup; bundle and journal preserved".into());
        }
        j.previous_bundle = saved;
        j.staged_bundle = live;
        j.next_server = current_server(&document, &j.id).cloned();
        j.version = 1;
        j.validate(&j.name())?;
        paths.persist(j)?;
    }
    let current = current_server(&document, &j.id);
    if current != j.previous_server.as_ref() && current != j.next_server.as_ref() {
        return Err("Marketplace registration changed; recovery refused".into());
    }

    // Validate the entire restore plan before changing anything. Exactly one
    // original directory may exist. A missing replacement is safe on retry.
    let restore = match j.previous_bundle {
        Some(old) if live == Some(old) && saved.is_none() => false,
        Some(old) if saved == Some(old) && (live.is_none() || live == j.staged_bundle) => true,
        None if saved.is_none() && (live.is_none() || live == j.staged_bundle) => false,
        _ => return Err("Ambiguous marketplace bundle identities; recovery refused".into()),
    };
    if let Some(servers) = document
        .get_mut("mcp_servers")
        .and_then(Value::as_object_mut)
    {
        if let Some(previous) = &j.previous_server {
            servers.insert(j.id.clone(), previous.clone());
        } else {
            servers.remove(&j.id);
            super::super::remove_server_grants(&mut document, &j.id);
        }
    } else if j.previous_server.is_some() {
        return Err("Missing marketplace policy map; recovery refused".into());
    }
    let candidate = encode(config, &document)?;
    let marker = pending.unwrap_or_else(|| j.rollback_marker());
    record(&audit, &j.id, "marketplace_rollback", AuditPhase::Intent)?;
    if policy.pending_client()?.is_none() {
        policy
            .begin(&marker)
            .map_err(|_| "Cannot persist marketplace recovery marker")?;
    }
    pause(&marker, "rollback_before_restore")?;
    if let Some(found) = live
        && Some(found) != j.previous_bundle
    {
        remove_tree(&bundle, found)?;
    }
    pause(&marker, "rollback_after_remove")?;
    if restore {
        move_dir(&backup, &bundle)?;
    }
    pause(&marker, "rollback_after_restore")?;
    if identity(&bundle)? != j.previous_bundle || identity(&backup)?.is_some() {
        return Err("Marketplace rollback bundle verification failed".into());
    }
    policy
        .replace(&candidate)
        .map_err(|_| "Cannot restore marketplace policy")?;
    pause(&marker, "rollback_after_publish")?;
    if let Some(previous) = &j.previous_receipt {
        persist_json(&paths.installs, &j.receipt_name(), previous)?;
    } else {
        remove_record(&paths.installs, &j.receipt_name())?;
    }
    record(&audit, &j.id, "marketplace_rollback", AuditPhase::Success)?;
    finish(policy, paths, j, &marker, "rollback_after_finish")
}

pub(super) fn install(
    config: &Path,
    op_id: &str,
    req: &InstallRequest,
    manager: Option<&MarketplaceManager>,
    cancelled: &AtomicBool,
    prepared: &PreparedBundle,
    stage: &Path,
) -> Result<Value, String> {
    let paths = Paths::new(&state_root_of(config)?);
    let id = &prepared.id;
    let policy = PolicyFile::lock(config, true)?;
    if policy.pending_client()?.is_some() {
        return Err("Interrupted policy update requires local operator recovery".into());
    }
    let bytes = policy.bytes()?;
    let settings = parse_clients(config, &bytes)?;
    verify_approvals(&settings)?;
    let audit = AuditSink::open_with_limits(
        settings
            .audit_log
            .as_deref()
            .ok_or("Marketplace install requires audit logging")?,
        settings.audit_limits,
    )
    .map_err(|_| "Marketplace install requires a healthy audit ledger")?;
    let mut document = parse_document(&bytes)?;
    if document.get("mcp_servers").is_none() {
        document["mcp_servers"] = json!({});
    }
    let servers = document
        .get_mut("mcp_servers")
        .and_then(Value::as_object_mut)
        .ok_or("Invalid mcp_servers configuration")?;
    let previous_server = servers.get(id).cloned();
    let previous_receipt: Option<InstallReceipt> =
        read_json(&paths.installs, &format!("{id}.json"))?;
    if previous_server.is_some() && !req.update && previous_receipt.is_none() {
        return Err("Server ID already configured; use update or choose a different ID".into());
    }
    let previous_bundle = identity(&paths.bundles.join(id))?;
    let reviewed = prepared.bundle_sha256.is_some();
    let previous_reviewed = previous_server.as_ref().is_some_and(|s| s.get("bundle_sha256").is_some());
    if previous_reviewed && !reviewed {
        return Err("Use the reviewed package lifecycle for this provider".into());
    }
    if reviewed {
        match req.reviewed_previous.as_deref() {
            None if previous_server.is_none() && previous_receipt.is_none() && previous_bundle.is_none() => {},
            Some(old) if previous_reviewed && previous_bundle.is_some() && previous_receipt.as_ref().is_some_and(|r| r.digest == old && r.kind == prepared.kind.as_str() && r.provenance.as_deref().is_some_and(|p| p.starts_with("veyl-reviewed-package-v1:"))) => {},
            _ => return Err("Reviewed package identity changed or ID already configured".into()),
        }
    }
    let staged_bundle = identity(stage)?.ok_or("Staged bundle missing")?;
    if identity(&paths.bundles.join(format!(".backup-{id}")))?.is_some() {
        return Err("Interrupted backup exists; run marketplace recover first".into());
    }
    let mut next_server = json!({"transport":"stdio","command":prepared.command,
        "args":prepared.args,"enabled":!reviewed,"runtime_bundle":true,
        "registration_id":super::super::new_registration_id()?});
    if let Some(hash) = &prepared.bundle_sha256 { next_server["bundle_sha256"] = json!(hash); }
    servers.insert(id.clone(), next_server.clone());
    if reviewed { super::super::remove_server_grants(&mut document, id); }
    let candidate = encode(config, &document)?;
    let receipt = InstallReceipt {
        id: id.clone(),
        kind: prepared.kind.as_str().to_owned(),
        version: prepared.version.clone(),
        source_url: prepared.source_url.clone(),
        digest: prepared.digest.clone(),
        installed_at: now_secs(),
        enabled: !reviewed,
        tool_families: prepared.tool_families.clone(),
        command: prepared.command.clone(),
        args: prepared.args.clone(),
        skill_name: None,
        provenance: prepared.provenance.clone(),
    };
    let mut journal = Journal {
        version: 1,
        op_id: op_id.to_owned(),
        id: id.clone(),
        kind: receipt.kind.clone(),
        phase: "swapping".into(),
        is_skill: false,
        skill_name: None,
        had_previous_bundle: previous_bundle.is_some(),
        previous_server,
        previous_receipt,
        started_at: now_secs(),
        previous_bundle,
        staged_bundle: Some(staged_bundle),
        next_server: Some(next_server),
        next_receipt: Some(receipt),
    };
    journal.validate(&journal.name())?;
    paths.persist(&journal)?;
    let marker = journal.install_marker();
    pause(&marker, "after_journal")?;
    // The marker is durable before the first rename. No admission can see a
    // configuration/bundle mismatch, even if the installer is killed.
    record(&audit, id, "marketplace_install", AuditPhase::Intent)?;
    policy
        .begin(&marker)
        .map_err(|_| "Cannot persist marketplace policy marker")?;
    let attempt = (|| {
        let bundle = paths.bundle(&journal);
        let backup = paths.backup(&journal);
        pause(&marker, "before_backup")?;
        if previous_bundle.is_some() {
            move_dir(&bundle, &backup)?;
        }
        pause(&marker, "after_backup")?;
        move_dir(stage, &bundle)?;
        pause(&marker, "before_publish")?;
        policy
            .replace(&candidate)
            .map_err(|_| "Cannot publish marketplace policy")?;
        pause(&marker, "after_publish")?;
        if cancelled.load(Ordering::Relaxed) {
            return Err("Operation cancelled during finalization".to_owned());
        }
        if let Some(m) = manager {
            m.set_phase(
                op_id,
                "probing",
                format!("Probing {id} inside Bubblewrap"),
                Some(95),
            );
        }
        // Probe locally under the exclusive policy lease, without admitting
        // an external client or releasing the pending marker.
        let refreshed = parse_clients(config, &candidate)?;
        let probe = if reviewed { json!({"health":"disabled","tools":[]}) } else { refreshed.upstreams.probe(config, id)? };
        if !reviewed && probe.get("health").and_then(Value::as_str) != Some("ready") {
            return Err(format!(
                "Provider health check returned '{}'",
                probe
                    .get("health")
                    .and_then(Value::as_str)
                    .unwrap_or("unavailable")
            ));
        }
        if cancelled.load(Ordering::Relaxed) {
            return Err("Operation cancelled during finalization".to_owned());
        }
        let receipt = journal
            .next_receipt
            .as_ref()
            .ok_or("Missing install receipt")?;
        persist_json(&paths.installs, &journal.receipt_name(), receipt)?;
        pause(&marker, "after_receipt")?;
        record(&audit, id, "marketplace_install", AuditPhase::Success)?;
        pause(&marker, "after_audit")?;
        Ok(probe)
    })();
    let probe = match attempt {
        Ok(probe) => probe,
        Err(error) => {
            return match rollback(config, &policy, &paths, &mut journal) {
                Ok(()) => Err(format!("{error}; automatically rolled back")),
                Err(rollback_error) => Err(format!("{error}; recovery required: {rollback_error}")),
            };
        }
    };
    journal.phase = "committed".into();
    // A failed sync here has an uncertain commit outcome. Leave the marker
    // and both bundles for recovery; do not blindly roll back.
    paths.persist(&journal)?;
    pause(&marker, "after_commit")?;
    finalize(&policy, &paths, &journal)?;
    let mut result=json!({"id":id,"installed":true,"version":prepared.version,"digest":prepared.digest,
        "probe":probe,"message":format!("Installed and verified {id} ({})", prepared.version)});
    if reviewed {result["enabled"]=json!(false);result["bundle_sha256"]=json!(prepared.bundle_sha256);}
    Ok(result)
}

pub(super) fn recover(config: &Path, explicit: bool) -> Result<Vec<String>, String> {
    let root = state_root_of(config)?;
    let Some(_lease) = lease(&root)? else {
        return if explicit {
            Err("Marketplace operation already active".into())
        } else {
            Ok(Vec::new())
        };
    };
    let paths = Paths::new(&root);
    let mut recovered = Vec::new();
    for name in paths.journals()? {
        let mut j: Journal =
            read_json(&paths.installs, &name)?.ok_or("Marketplace recovery journal disappeared")?;
        j.validate(&name)?;
        let policy = PolicyFile::lock(config, true)?;
        if j.phase == "committed" {
            let settings = parse_clients(config, &policy.bytes()?)?;
            verify_approvals(&settings)?;
            let ledger = settings
                .audit_log
                .as_deref()
                .ok_or("Marketplace recovery requires audit logging")?;
            AuditSink::open_with_limits(ledger, settings.audit_limits)
                .map_err(|_| "Marketplace recovery requires a healthy audit ledger")?;
            finalize(&policy, &paths, &j)?;
        } else {
            rollback(config, &policy, &paths, &mut j)?;
        }
        recovered.push(j.id);
    }
    if identity(&paths.staging)?.is_some() {
        for entry in fs::read_dir(&paths.staging).map_err(|_| "Cannot list marketplace staging")? {
            let entry = entry.map_err(|_| "Cannot read marketplace staging")?;
            if entry.file_name().to_str().is_some_and(valid_op)
                && let Some(found) = identity(&entry.path())?
            {
                remove_tree(&entry.path(), found)?;
            }
        }
    }
    Ok(recovered)
}
