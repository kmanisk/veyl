//! Explicit, local-operator-only release and development-bundle updates.
use std::{
    ffi::OsString,
    fs::File,
    io::{Read, Write},
    path::Path,
    path::PathBuf,
    process::Command,
    sync::Arc,
    time::Duration,
};

use mcp_gateway::security::linux_fs::open_operator_dir;
use rustix::fd::OwnedFd;
use rustix::fs::{self as at, AtFlags, Mode, OFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub(crate) const PERSISTENT_FORMAT: &str = "veyl-linux-state-5";
const LEGACY_PERSISTENT_FORMAT: &str = "veyl-linux-state-4";
pub(crate) const PROVIDER_REVOCATION_FORMAT: &str = "veyl-linux-state-5-provider-revocation-1";
pub(crate) const CHECKPOINT_COVERAGE_FORMAT: &str = "veyl-linux-state-5-checkpoint-coverage-1";
pub(crate) const CHECKPOINT_METADATA_FORMAT: &str = "veyl-linux-state-5-checkpoint-metadata-1";
pub(crate) const CHECKPOINT_PLAN_FORMAT: &str = "veyl-linux-state-5-checkpoint-plan-1";
pub(crate) const CHECKPOINT_RECONSTRUCTION_FORMAT: &str =
    "veyl-linux-state-5-checkpoint-reconstruction-1";
pub(crate) const CHECKPOINT_UNDO_FORMAT: &str = "veyl-linux-state-5-checkpoint-undo-1";
pub(crate) const RECURRING_SCHEDULE_FORMAT: &str = "veyl-linux-state-5-goal-recurrence-1";
pub(crate) const GOAL_SCHEDULE_FORMAT: &str = "veyl-linux-state-5-goal-schedule-1";
pub(crate) const OAUTH_PERSISTENT_FORMAT: &str = "veyl-oauth-persistent-connections-1";
pub(crate) const MANAGED_TAILNET_FORMAT: &str = "veyl-managed-tailnet-1";
const FORMAT_FILE: &str = "persistent-format";
const FORWARD_HELP: &str =
    "Use the verified compatible bundle's veyl update --recover-forward BUNDLE";
const NAMES: [&str; 3] = ["veyl", "veyl-monitor", "mcp-gateway"];
const REMOTE_LIMIT: usize = 32 * 1024 * 1024;
const LOCAL_LIMIT: usize = 128 * 1024 * 1024;
const REPO: &str = "https://github.com/kmanisk/veyl/releases/download/";
const HELP: &str = "Usage: veyl update [--check | --reinstall | --from-dir DIR | --recover | --recover-forward DIR]\nUpdates the installed user binaries from the official GitHub release, or a trusted local bundle with SHA256SUMS. No automatic updates. Active jobs block installation. Requires curl for downloads and a standard Linux user installation.";

fn version_key(s: &str) -> Option<(u32, u32, u32, u8, u32)> {
    let (core, rank, sequence) = match s.split_once('-') {
        None => (s, 3, 0),
        Some((c, prerelease)) => {
            let (label, sequence) = match prerelease.split_once('.') {
                Some((label, n)) => (label, n.parse().ok()?),
                None => (prerelease, 0),
            };
            let rank = match label {
                "alpha" => 0,
                "beta" => 1,
                "rc" => 2,
                _ => return None,
            };
            (c, rank, sequence)
        }
    };
    let mut nums = core.split('.');
    let key = (
        nums.next()?.parse().ok()?,
        nums.next()?.parse().ok()?,
        nums.next()?.parse().ok()?,
        rank,
        sequence,
    );
    if nums.next().is_some()
        || s.len() > 48
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    Some(key)
}

fn fetch(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let mut command = Command::new("/usr/bin/curl");
    command.env_clear().args([
        "-q",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--max-redirs",
        "5",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "8",
        "--max-time",
        "60",
        "--user-agent",
        "Veyl-updater",
        "--url",
        url,
    ]);
    let (status, bytes) =
        crate::linux_command::capture(&mut command, limit, Duration::from_secs(65))
            .map_err(|_| "Release download failed or exceeded its bound (curl required)")?;
    if !status.success() {
        return Err("Official release download failed".into());
    }
    Ok(bytes)
}

fn choose_release(data: &serde_json::Value, prereleases: bool) -> Result<String, String> {
    data.as_array()
        .ok_or("Invalid release list")?
        .iter()
        .filter(|r| r["draft"] == false && (prereleases || r["prerelease"] == false))
        .filter_map(|r| {
            let v = r["tag_name"].as_str()?.strip_prefix('v')?;
            let key = version_key(v)?;
            if !prereleases && key.3 != 3 {
                return None;
            }
            Some((key, v))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, v)| v.to_owned())
        .ok_or_else(|| "No supported published release".into())
}

fn latest() -> Result<String, String> {
    let bytes = fetch(
        "https://api.github.com/repos/kmanisk/veyl/releases?per_page=100",
        2 * 1024 * 1024,
    )?;
    let data: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid release metadata")?;
    choose_release(
        &data,
        version_key(env!("CARGO_PKG_VERSION")).is_some_and(|v| v.3 != 3),
    )
}

fn checksum(manifest: &[u8], name: &str) -> Result<String, String> {
    let manifest = std::str::from_utf8(manifest).map_err(|_| "Invalid SHA256SUMS")?;
    let mut found = None;
    for line in manifest.lines() {
        let Some((hash, file)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        if file.trim_start().trim_start_matches('*') == name {
            if found.is_some() || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Invalid or duplicate binary checksum".into());
            }
            found = Some(hash.to_ascii_lowercase());
        }
    }
    found.ok_or_else(|| format!("Missing checksum for {name}"))
}

fn verify(bytes: &[u8], expected: &str, limit: usize) -> Result<(), String> {
    if bytes.len() < 64
        || bytes.len() > limit
        || !bytes.starts_with(b"\x7fELF\x02\x01")
        || bytes[18..20] != [62, 0]
        || format!("{:x}", Sha256::digest(bytes)) != expected
    {
        return Err("Binary checksum or Linux x86_64 format mismatch".into());
    }
    Ok(())
}

fn checked_dir(path: &Path) -> Result<(), String> {
    let handle = open_operator_dir(path)
        .map_err(|_| "Install or bundle directory must be real and absolute")?;
    let m = rustix::fs::fstat(&handle).map_err(|_| "Cannot inspect directory")?;
    if m.st_uid != rustix::process::geteuid().as_raw() || m.st_mode & 0o022 != 0 {
        return Err("Directory must be controlled by your user".into());
    }
    Ok(())
}

fn read_owned(path: &Path, limit: usize) -> Result<Option<(Vec<u8>, u32)>, String> {
    read_input(path, limit, false)
}

// Cargo's trusted source bundle may contain hardlinks to its own build cache.
// Installed destinations and rollback backups remain strictly single-linked.
fn read_input(path: &Path, limit: usize, source: bool) -> Result<Option<(Vec<u8>, u32)>, String> {
    // O_PATH before reading: never open a FIFO or device for I/O.
    let parent = open_operator_dir(path.parent().ok_or("Invalid file path")?)
        .map_err(|_| "Cannot open file directory")?;
    let handle = match rustix::fs::openat(
        &parent,
        path.file_name().ok_or("Invalid file name")?,
        rustix::fs::OFlags::PATH | rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    ) {
        Ok(f) => f,
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(_) => return Err("Cannot inspect binary or checksum".into()),
    };
    let m = rustix::fs::fstat(&handle).map_err(|_| "Cannot inspect file")?;
    if rustix::fs::FileType::from_raw_mode(m.st_mode) != rustix::fs::FileType::RegularFile
        || m.st_uid != rustix::process::geteuid().as_raw()
        || (!source && m.st_nlink != 1)
        || m.st_mode & 0o7022 != 0
    {
        return Err("Refusing linked, unsafe or non-owned file".into());
    }
    let mut data = Vec::new();
    File::from(
        mcp_gateway::security::linux_fs::reopen_regular(handle, rustix::fs::OFlags::RDONLY)
            .map_err(|_| "Cannot read file")?,
    )
    .take(limit as u64 + 1)
    .read_to_end(&mut data)
    .map_err(|_| "Cannot read file")?;
    if data.len() > limit {
        return Err("File exceeds update bound".into());
    }
    Ok(Some((data, m.st_mode & 0o777)))
}

fn bundle(local: Option<&Path>, version: &str) -> Result<Vec<Vec<u8>>, String> {
    let get = |name: &str, limit: usize| -> Result<Vec<u8>, String> {
        if let Some(dir) = local {
            read_input(&dir.join(name), limit, true)?
                .map(|(bytes, _)| bytes)
                .ok_or_else(|| format!("Missing bundle file {name}"))
        } else {
            fetch(&format!("{REPO}v{version}/{name}"), limit)
        }
    };
    let manifest = get("SHA256SUMS", 32 * 1024)?;
    // Legacy bundles carry three independent ELFs. New bundles contain
    // only veyl; the updater maintains old invocation names as relative
    // aliases, not duplicate distributed binaries.
    let legacy = std::str::from_utf8(&manifest)
        .map_err(|_| "Invalid SHA256SUMS")?
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .any(|(_, name)| {
            matches!(
                name.trim_start().trim_start_matches('*'),
                "mcp-gateway" | "veyl-monitor"
            )
        });
    let names = if legacy { &NAMES[..] } else { &NAMES[..1] };
    names
        .iter()
        .map(|name| {
            let limit = if local.is_some() {
                LOCAL_LIMIT
            } else {
                REMOTE_LIMIT
            };
            let bytes = get(name, limit)?;
            verify(&bytes, &checksum(&manifest, name)?, limit)?;
            Ok(bytes)
        })
        .collect()
}

#[derive(PartialEq, Eq)]
enum Installed {
    Regular(Vec<u8>, u32),
    Alias,
}

fn alias_name(name: &std::ffi::OsStr) -> bool {
    name == "mcp-gateway" || name == "veyl-monitor"
}

/// Accept only our exact relative aliases; never follow an arbitrary
/// symlink in an installation or staging directory.
fn is_alias(parent: &OwnedFd, name: &std::ffi::OsStr, stat: &at::Stat) -> Result<bool, String> {
    if !alias_name(name)
        || at::FileType::from_raw_mode(stat.st_mode) != at::FileType::Symlink
        || stat.st_uid != rustix::process::geteuid().as_raw()
        || stat.st_nlink != 1
    {
        return Ok(false);
    }
    let target = at::readlinkat(parent, name, Vec::new())
        .map_err(|_| "Cannot inspect compatibility alias")?;
    let after = at::statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| "Compatibility alias changed")?;
    Ok(target.to_bytes() == b"veyl"
        && (stat.st_dev, stat.st_ino, stat.st_ctime, stat.st_ctime_nsec)
            == (
                after.st_dev,
                after.st_ino,
                after.st_ctime,
                after.st_ctime_nsec,
            ))
}

fn read_installed(path: &Path) -> Result<Option<Installed>, String> {
    let dir = open_operator_dir(path.parent().ok_or("Invalid install path")?)
        .map_err(|_| "Cannot inspect install directory")?;
    let name = path.file_name().ok_or("Invalid install name")?;
    match at::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if at::FileType::from_raw_mode(stat.st_mode) == at::FileType::Symlink => {
            if !is_alias(&dir, name, &stat)? {
                return Err("Refusing unknown compatibility symlink".into());
            }
            Ok(Some(Installed::Alias))
        }
        Ok(_) => {
            Ok(read_owned(path, LOCAL_LIMIT)?.map(|(data, mode)| Installed::Regular(data, mode)))
        }
        Err(rustix::io::Errno::NOENT) => Ok(None),
        Err(_) => Err("Cannot inspect installed binary".into()),
    }
}

pub(crate) fn verified_gateway_alias(path: &Path) -> Result<bool, String> {
    if path.file_name().is_none_or(|n| n != "mcp-gateway") {
        return Ok(false);
    }
    let dir = open_operator_dir(path.parent().ok_or("Invalid install path")?)
        .map_err(|_| "Cannot inspect compatibility directory")?;
    let name = path.file_name().unwrap();
    match at::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => is_alias(&dir, name, &stat),
        Err(rustix::io::Errno::NOENT) => Ok(false),
        Err(_) => Err("Cannot inspect compatibility alias".into()),
    }
}

fn make_alias(dir: &OwnedFd, name: &std::ffi::OsStr) -> Result<(), String> {
    at::symlinkat("veyl", dir, name).map_err(|_| "Cannot stage compatibility alias".into())
}

fn write_at(dir: &OwnedFd, name: &std::ffi::OsStr, bytes: &[u8], mode: u32) -> Result<(), String> {
    let mut file = File::from(
        at::openat(
            dir,
            name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(|_| "Cannot create update stage")?,
    );
    file.write_all(bytes)
        .map_err(|_| "Cannot write update stage")?;
    at::fchmod(&file, Mode::from_raw_mode(mode)).map_err(|_| "Cannot set binary permissions")?;
    file.sync_all()
        .map_err(|_| "Cannot sync update stage".into())
}

#[cfg(test)]
fn write_new(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    let dir = open_operator_dir(path.parent().ok_or("Invalid stage parent")?)
        .map_err(|_| "Cannot open stage parent")?;
    write_at(
        &dir,
        path.file_name().ok_or("Invalid stage name")?,
        bytes,
        mode,
    )
}

fn sync_dir(path: &Path) -> Result<(), String> {
    let fd = open_operator_dir(path).map_err(|_| "Cannot open install directory")?;
    at::fsync(fd).map_err(|_| "Cannot sync install directory".into())
}

/// A private directory containing only files created by this transaction.
/// Preflight failures and completed installs remove staging files. Backups
/// are retained separately once any replacement is attempted.
struct PrivateStage {
    path: PathBuf,
    parent: OwnedFd,
    directory: Arc<OwnedFd>,
    names: Vec<std::ffi::OsString>,
    retain: bool,
}
impl PrivateStage {
    fn create(path: PathBuf) -> Result<Self, String> {
        let parent = open_operator_dir(path.parent().ok_or("Invalid stage parent")?)
            .map_err(|_| "Cannot open stage parent")?;
        let name = path.file_name().ok_or("Invalid stage name")?;
        at::mkdirat(&parent, name, Mode::from_raw_mode(0o700))
            .map_err(|_| "Cannot create private update directory")?;
        let directory = match at::openat(
            &parent,
            name,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(fd) => fd,
            Err(_) => {
                let _ = at::unlinkat(&parent, name, AtFlags::REMOVEDIR);
                return Err("Cannot open private update directory".into());
            }
        };
        let stage = Self {
            path,
            parent,
            directory: Arc::new(directory),
            names: Vec::new(),
            retain: false,
        };
        let m = at::fstat(&*stage.directory).map_err(|_| "Cannot inspect stage")?;
        if m.st_uid != rustix::process::geteuid().as_raw() || m.st_mode & 0o7777 != 0o700 {
            return Err("Unsafe update directory".into());
        }
        at::fsync(&stage.parent).map_err(|_| "Cannot sync update parent")?;
        Ok(stage)
    }
    fn alias(&mut self, name: &str) -> Result<PathBuf, String> {
        let name = OsString::from(name);
        self.names.push(name.clone());
        make_alias(&self.directory, &name)?;
        at::fsync(&*self.directory).map_err(|_| "Cannot sync compatibility alias")?;
        Ok(self.path.join(name))
    }

    fn write(&mut self, name: &str, bytes: &[u8], mode: u32) -> Result<PathBuf, String> {
        let name = std::ffi::OsString::from(name);
        // Register before writing so a partially written file is cleaned.
        self.names.push(name.clone());
        write_at(&self.directory, &name, bytes, mode)?;
        at::fsync(&*self.directory).map_err(|_| "Cannot sync update directory")?;
        Ok(self.path.join(name))
    }
}
impl Drop for PrivateStage {
    fn drop(&mut self) {
        if self.retain {
            return;
        }
        for name in &self.names {
            let _ = at::unlinkat(&*self.directory, name, AtFlags::empty());
        }
        let Some(name) = self.path.file_name() else {
            return;
        };
        let current = at::statat(&self.parent, name, AtFlags::SYMLINK_NOFOLLOW);
        let pinned = at::fstat(&*self.directory);
        if current
            .ok()
            .zip(pinned.ok())
            .is_some_and(|(a, b)| (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino))
        {
            if at::unlinkat(&self.parent, name, AtFlags::REMOVEDIR).is_err() {
                eprintln!("Update staging cleanup incomplete: {}", self.path.display());
            }
            let _ = at::fsync(&self.parent);
        }
    }
}

struct Change {
    dest: PathBuf,
    staged: PathBuf,
    backup: Option<PathBuf>,
    dest_dir: Arc<OwnedFd>,
    stage_dir: Arc<OwnedFd>,
    installed: bool,
    original_alias: bool,
}
impl Change {
    fn new(dest: PathBuf, staged: PathBuf, backup: Option<PathBuf>) -> Result<Self, String> {
        let dest_dir = Arc::new(
            open_operator_dir(dest.parent().ok_or("Invalid destination")?)
                .map_err(|_| "Cannot pin install directory")?,
        );
        let stage_dir = Arc::new(
            open_operator_dir(staged.parent().ok_or("Invalid stage")?)
                .map_err(|_| "Cannot pin stage directory")?,
        );
        Ok(Self {
            dest,
            staged,
            backup,
            dest_dir,
            stage_dir,
            installed: false,
            original_alias: false,
        })
    }
    fn replace(&mut self) -> Result<(), String> {
        at::renameat(
            &*self.stage_dir,
            self.staged.file_name().unwrap(),
            &*self.dest_dir,
            self.dest.file_name().unwrap(),
        )
        .map_err(|_| "Cannot publish binary")?;
        self.installed = true;
        at::fsync(&*self.dest_dir).map_err(|_| "Cannot sync install directory".into())
    }
    fn restore(&mut self) -> Result<(), String> {
        if self.installed {
            let name = self.dest.file_name().unwrap();
            if self.original_alias {
                let temp = self.staged.with_extension("restore");
                let tmp_name = temp.file_name().unwrap();
                make_alias(&self.stage_dir, tmp_name)?;
                if at::renameat(&*self.stage_dir, tmp_name, &*self.dest_dir, name).is_err() {
                    let _ = at::unlinkat(&*self.stage_dir, tmp_name, AtFlags::empty());
                    return Err("Cannot restore compatibility alias".into());
                }
            } else if let Some(backup) = &self.backup {
                let (bytes, mode) =
                    read_owned(backup, LOCAL_LIMIT)?.ok_or("Rollback backup missing")?;
                let temp = self.staged.with_extension("restore");
                let tmp_name = temp.file_name().unwrap();
                write_at(&self.stage_dir, tmp_name, &bytes, mode)?;
                if at::renameat(&*self.stage_dir, tmp_name, &*self.dest_dir, name).is_err() {
                    let _ = at::unlinkat(&*self.stage_dir, tmp_name, AtFlags::empty());
                    return Err("Cannot restore backup".into());
                }
            } else {
                at::unlinkat(&*self.dest_dir, name, AtFlags::empty())
                    .map_err(|_| "Cannot remove newly installed binary")?;
            }
            at::fsync(&*self.dest_dir).map_err(|_| "Cannot sync restored directory")?;
            self.installed = false;
        }
        Ok(())
    }
}

fn capture_legacy_audit(
    policy: &crate::http::operator::PolicyFile,
) -> Result<Option<LegacyAuditRollback>, String> {
    let settings = policy.snapshot()?;
    let Some(path) = settings.audit_log.as_deref() else {
        return Ok(None);
    };
    // A previously unused ledger has no checkpoint to migrate.
    let mut checkpoint = path.as_os_str().to_os_string();
    checkpoint.push(".head");
    if !PathBuf::from(checkpoint)
        .try_exists()
        .map_err(|_| "Cannot inspect audit checkpoint")?
    {
        return Ok(None);
    }
    let tip = mcp_gateway::security::audit::AuditSink::legacy_rollback_tip(path)
        .map_err(|e| format!("Cannot capture legacy audit rollback checkpoint: {e}"))?;
    let policy_sha256 = format!("{:x}", Sha256::digest(policy.bytes()?));
    Ok(tip.map(|tip| LegacyAuditRollback { policy_sha256, tip }))
}

fn restore_legacy_audit(
    policy: Option<&crate::http::operator::PolicyFile>,
    journal: &Journal,
) -> Result<(), String> {
    let Some(saved) = &journal.legacy_audit else {
        return Ok(());
    };
    let policy = policy.ok_or("Rollback policy disappeared")?;
    if format!("{:x}", Sha256::digest(policy.bytes()?)) != saved.policy_sha256 {
        return Err("Policy changed since upgrade; refusing legacy rollback".into());
    }
    let settings = policy.snapshot()?;
    let path = settings
        .audit_log
        .as_deref()
        .ok_or("Rollback audit ledger disappeared")?;
    mcp_gateway::security::audit::AuditSink::restore_legacy_tip(path, &saved.tip)
        .map_err(|e| format!("Cannot safely restore legacy audit format: {e}"))?;
    crate::http::operator::verify_approvals(&settings)
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum PersistentFloor {
    Legacy,
    Orchestration,
    ProviderRevocation,
    CheckpointCoverage,
    CheckpointMetadata,
    CheckpointPlan,
    CheckpointReconstruction,
    CheckpointUndo,
    GoalSchedule,
    RecurringSchedule,
}

impl PersistentFloor {
    fn name(self) -> &'static str {
        match self {
            Self::Legacy => LEGACY_PERSISTENT_FORMAT,
            Self::Orchestration => PERSISTENT_FORMAT,
            Self::ProviderRevocation => PROVIDER_REVOCATION_FORMAT,
            Self::CheckpointCoverage => CHECKPOINT_COVERAGE_FORMAT,
            Self::CheckpointMetadata => CHECKPOINT_METADATA_FORMAT,
            Self::CheckpointPlan => CHECKPOINT_PLAN_FORMAT,
            Self::CheckpointReconstruction => CHECKPOINT_RECONSTRUCTION_FORMAT,
            Self::CheckpointUndo => CHECKPOINT_UNDO_FORMAT,
            Self::GoalSchedule => GOAL_SCHEDULE_FORMAT,
            Self::RecurringSchedule => RECURRING_SCHEDULE_FORMAT,
        }
    }
}

fn read_floor(root: &Path) -> Result<Option<PersistentFloor>, String> {
    let Some((bytes, mode)) = read_owned(&root.join(FORMAT_FILE), 64)? else {
        return Ok(None);
    };
    [
        PersistentFloor::Legacy,
        PersistentFloor::Orchestration,
        PersistentFloor::ProviderRevocation,
        PersistentFloor::CheckpointCoverage,
        PersistentFloor::CheckpointMetadata,
        PersistentFloor::CheckpointPlan,
        PersistentFloor::CheckpointReconstruction,
        PersistentFloor::CheckpointUndo,
        PersistentFloor::GoalSchedule,
        PersistentFloor::RecurringSchedule,
    ]
    .into_iter()
    .find(|format| mode == 0o600 && format.name().as_bytes() == bytes)
    .map(Some)
    .ok_or_else(|| "Unrecognized persistent state format; use a compatible updater".into())
}

// Serialize new signed state formats with installation and recovery. The
// lock is nonblocking, including when a capture already holds policy/store locks.
pub(crate) struct PersistentStateFence {
    home: PathBuf,
    _lock: OwnedFd,
}

impl PersistentStateFence {
    pub(crate) fn lock() -> Result<Self, String> {
        let home = update_home()?;
        let lock = update_lock(&home)?;
        if let Some((root, _)) = rollback_root(&home, false)?
            && read_journal(&home, &root)?.is_some()
        {
            return Err(
                "Interrupted update; recover it before changing the persistent state format".into(),
            );
        }
        Ok(Self { home, _lock: lock })
    }

    pub(crate) fn publish_revocation(&self) -> Result<(), String> {
        self.publish(PersistentFloor::ProviderRevocation)
    }

    pub(crate) fn publish_checkpoint_plan(&self) -> Result<(), String> {
        self.publish(PersistentFloor::CheckpointPlan)
    }

    pub(crate) fn publish_checkpoint_reconstruction(&self) -> Result<(), String> {
        self.publish(PersistentFloor::CheckpointReconstruction)
    }

    pub(crate) fn publish_checkpoint_undo(&self) -> Result<(), String> {
        self.publish(PersistentFloor::CheckpointUndo)
    }

    pub(crate) fn publish_goal_schedule(&self) -> Result<(), String> {
        self.publish(PersistentFloor::GoalSchedule)
    }

    pub(crate) fn publish_recurring_schedule(&self) -> Result<(), String> {
        self.publish(PersistentFloor::RecurringSchedule)
    }

    pub(crate) fn into_lock(self) -> OwnedFd {
        self._lock
    }

    fn publish(&self, floor: PersistentFloor) -> Result<(), String> {
        let (root, _) = rollback_root(&self.home, true)?.ok_or("Cannot open rollback directory")?;
        persist_floor(&root, floor)
    }
}

fn state_floor(
    home: &Path,
    floor: Option<PersistentFloor>,
    policy: Option<&crate::http::operator::PolicyFile>,
) -> Result<bool, String> {
    if floor.is_some() {
        return Ok(true);
    }
    // Older updaters cannot inspect a managed OAuth profile for new durable
    // consent. Conservatively require a modern reader whenever it exists.
    if home
        .join(".veyl-login/profile")
        .try_exists()
        .map_err(|_| "Cannot inspect managed OAuth profile")?
    {
        return Ok(true);
    }
    policy.map_or(Ok(false), |policy| {
        let bytes = policy.bytes()?;
        let document = crate::http::operator::parse_document(&bytes)?;
        if document["policy_version"] == 4 {
            return Ok(true);
        }
        let snapshot = policy.snapshot()?;
        snapshot.audit_log.as_deref().map_or(Ok(false), |path| {
            let mut head = path.as_os_str().to_os_string();
            head.push(".head");
            if !Path::new(&head)
                .try_exists()
                .map_err(|_| "Cannot inspect audit checkpoint")?
            {
                return Ok(false);
            }
            mcp_gateway::security::audit::AuditSink::has_schema_four_migration(path)
                .map_err(|_| "Cannot verify authorization history before recovery".into())
        })
    })
}

fn supports_format(executable: &Path, probe: &str, format: &str) -> bool {
    let mut command = Command::new(executable);
    command.env_clear().arg(probe);
    crate::linux_command::capture(&mut command, 64, Duration::from_secs(5)).is_ok_and(
        |(status, output)| {
            status.success()
                && std::str::from_utf8(&output).is_ok_and(|output| output.trim() == format)
        },
    )
}

fn supports_current_state(executable: &Path) -> bool {
    supports_format(executable, "--persistent-format", PERSISTENT_FORMAT)
        || supports_format(executable, "--persistent-format", LEGACY_PERSISTENT_FORMAT)
}

// Even a registry containing both ordinary and extended goals is unreadable
// to the old strict reader. Never strip fields, rewrite history or assume
// that a matching package version proves compatibility. Conservatively
// require the new reader for existing goal state or job receipts, including
// older unmarked development installs.
fn orchestration_floor(
    floor: Option<PersistentFloor>,
    policy: Option<&crate::http::operator::PolicyFile>,
) -> Result<bool, String> {
    if floor.is_some_and(|floor| floor >= PersistentFloor::Orchestration) {
        return Ok(true);
    }
    let Some(policy) = policy else {
        return Ok(false);
    };
    let config = policy.path();
    let mut name = OsString::from(".");
    name.push(config.file_name().ok_or("Missing policy filename")?);
    name.push(".goals");
    let goals = config.parent().ok_or("Missing policy parent")?.join(name);
    match goals.symlink_metadata() {
        Ok(_) => {
            checked_dir(&goals)?;
            if read_owned(&goals.join("goals.json"), 2 * 1024 * 1024)?.is_some() {
                return Ok(true);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(_) => return Err("Cannot inspect goal state before replacement".into()),
    }
    let settings = policy.snapshot()?;
    if let Some(path) = settings.job_state_path() {
        match path.symlink_metadata() {
            Ok(_) => {
                checked_dir(path)?;
                for entry in std::fs::read_dir(path).map_err(|_| "Cannot inspect job state")? {
                    let entry = entry.map_err(|_| "Cannot inspect job entry")?;
                    if !entry.file_name().to_string_lossy().starts_with('.') {
                        return Ok(true);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err("Cannot inspect job state before replacement".into()),
        }
    }
    Ok(false)
}

fn has_persistent_oauth_connections(
    policy: Option<&crate::http::operator::PolicyFile>,
) -> Result<bool, String> {
    let Some(policy) = policy else {
        return Ok(false);
    };
    let Some(oauth) = policy.snapshot()?.oauth else {
        return Ok(false);
    };
    match std::fs::symlink_metadata(&oauth.state_dir) {
        Ok(_) => mcp_gateway::http_common::oauth_http::requires_persistent_connection_reader(
            &oauth.state_dir,
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("Cannot verify OAuth state compatibility".into()),
    }
}

fn has_managed_tailnet(policy: Option<&crate::http::operator::PolicyFile>) -> Result<bool, String> {
    Ok(policy
        .map(|policy| policy.snapshot())
        .transpose()?
        .and_then(|settings| settings.tailnet)
        .is_some_and(|tailnet| tailnet.managed_node))
}

fn supports_compatible_state(
    executable: &Path,
    persistent_oauth: bool,
    managed_tailnet: bool,
    orchestration: bool,
    floor: Option<PersistentFloor>,
) -> bool {
    let required = |minimum| floor.is_some_and(|current| current >= minimum);
    (if orchestration {
        supports_format(executable, "--persistent-format", PERSISTENT_FORMAT)
    } else {
        supports_current_state(executable)
    }) && (!required(PersistentFloor::ProviderRevocation)
        || supports_format(
            executable,
            "--provider-session-revocation-format",
            PROVIDER_REVOCATION_FORMAT,
        ))
        && (!required(PersistentFloor::CheckpointCoverage)
            || supports_format(
                executable,
                "--checkpoint-coverage-format",
                CHECKPOINT_COVERAGE_FORMAT,
            ))
        && (!required(PersistentFloor::CheckpointMetadata)
            || supports_format(
                executable,
                "--checkpoint-metadata-format",
                CHECKPOINT_METADATA_FORMAT,
            ))
        && (!required(PersistentFloor::CheckpointPlan)
            || supports_format(
                executable,
                "--checkpoint-plan-format",
                CHECKPOINT_PLAN_FORMAT,
            ))
        && (!required(PersistentFloor::CheckpointReconstruction)
            || supports_format(
                executable,
                "--checkpoint-reconstruction-format",
                CHECKPOINT_RECONSTRUCTION_FORMAT,
            ))
        && (!required(PersistentFloor::CheckpointUndo)
            || supports_format(
                executable,
                "--checkpoint-undo-format",
                CHECKPOINT_UNDO_FORMAT,
            ))
        && (!required(PersistentFloor::GoalSchedule)
            || supports_format(executable, "--goal-schedule-format", GOAL_SCHEDULE_FORMAT))
        && (!required(PersistentFloor::RecurringSchedule)
            || supports_format(executable, "--recurring-schedule-format", RECURRING_SCHEDULE_FORMAT))
        && (!managed_tailnet
            || supports_format(
                executable,
                "--managed-tailnet-format",
                MANAGED_TAILNET_FORMAT,
            ))
        && (!persistent_oauth
            || supports_format(
                executable,
                "--oauth-persistent-format",
                OAUTH_PERSISTENT_FORMAT,
            ))
}

fn persist_floor(root: &Path, floor: PersistentFloor) -> Result<(), String> {
    let dir = open_operator_dir(root).map_err(|_| "Cannot open format marker directory")?;
    if read_floor(root)?.is_some_and(|current| current >= floor) {
        // Sync again on retry in case the earlier writer stopped after rename.
        return at::fsync(&dir).map_err(|_| "Cannot sync format marker".into());
    }
    let name = format!(
        ".format-{}",
        crate::http::operator::revision().map_err(|_| "Cannot allocate format marker")?
    );
    let temp = std::ffi::OsStr::new(&name);
    let result = (|| {
        write_at(&dir, temp, floor.name().as_bytes(), 0o600)?;
        at::renameat(&dir, temp, &dir, std::ffi::OsStr::new(FORMAT_FILE))
            .map_err(|_| "Cannot publish format marker")?;
        at::fsync(&dir).map_err(|_| "Cannot sync format marker".into())
    })();
    if result.is_err() {
        let _ = at::unlinkat(&dir, temp, AtFlags::empty());
    }
    result
}

fn policy_digest(policy: &crate::http::operator::PolicyFile) -> Result<String, String> {
    Ok(format!("{:x}", Sha256::digest(policy.bytes()?)))
}

fn check_rollback(
    home: &Path,
    root: &Path,
    policy: Option<&crate::http::operator::PolicyFile>,
    journal: &Journal,
    backups: impl IntoIterator<Item = PathBuf>,
) -> Result<(), String> {
    let incompatible =
        || format!("Rollback refused after persistent state changed. {FORWARD_HELP}");
    let digest = read_owned(&journal.backup_dir.join("policy.sha256"), 64)?;
    if let Some((expected, mode)) = &digest
        && (*mode != 0o600
            || policy
                .map(policy_digest)
                .transpose()?
                .as_deref()
                .map(str::as_bytes)
                != Some(expected.as_slice()))
    {
        return Err(incompatible());
    }
    let persistent_oauth = has_persistent_oauth_connections(policy)?;
    let managed_tailnet = has_managed_tailnet(policy)?;
    let floor = read_floor(root)?;
    let orchestration = orchestration_floor(floor, policy)?;
    if state_floor(home, floor, policy)? || persistent_oauth || managed_tailnet || orchestration {
        let mut verified = false;
        for path in backups {
            if !supports_compatible_state(
                &path,
                persistent_oauth,
                managed_tailnet,
                orchestration,
                floor,
            ) {
                return Err(format!(
                    "Rollback executable cannot read the current persistent state. {FORWARD_HELP}"
                ));
            }
            verified = true;
        }
        if !verified || digest.is_none() && policy.is_some() {
            return Err(incompatible());
        }
    }
    Ok(())
}

// Keep the journal schema readable by the previous executable during rollback.
// New transactions pin the exact service family in a private backup sidecar.
fn verify_update_service_kind(
    home: &Path,
    config: Option<&Path>,
    journal: &Journal,
) -> Result<(), String> {
    if !journal.service_active {
        return Ok(());
    }
    let expected = read_owned(&journal.backup_dir.join("service.unit"), 64)?;
    let name = match expected.as_ref() {
        None => "mcp-gateway.service", // pre-unified updater journals
        Some((bytes, 0o600)) if bytes == b"veyl.service" => "veyl.service",
        Some((bytes, 0o600)) if bytes == b"mcp-gateway.service" => "mcp-gateway.service",
        _ => return Err("Invalid update service identity".into()),
    };
    if crate::service_cli::update_unit(home, config) != name {
        return Err("Managed service identity changed since update; recovery refused".into());
    }
    Ok(())
}

fn require_idle(policy: &crate::http::operator::PolicyFile) -> Result<(), String> {
    let settings = policy.snapshot()?;
    crate::http::operator::verify_approvals(&settings)?;
    if let Some(state) = settings.job_state_path()
        && crate::jobs::has_active_jobs(state).map_err(|_| "Cannot verify signed job state")?
    {
        return Err("Wait for active or uncertain jobs to finish before updating".into());
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    nonce: String,
    phase: String,
    dirs: Vec<PathBuf>,
    backup_dir: PathBuf,
    service_executable: Option<PathBuf>,
    service_active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    legacy_audit: Option<LegacyAuditRollback>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyAuditRollback {
    policy_sha256: String,
    tip: (u64, String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestEntry {
    destination: PathBuf,
    backup: Option<PathBuf>,
    original_mode: Option<u32>,
    original_sha256: Option<String>,
    #[serde(default)]
    original_alias: bool,
}

fn update_lock(home: &Path) -> Result<OwnedFd, String> {
    checked_dir(home)?;
    let parent = open_operator_dir(home).map_err(|_| "Cannot open update lock directory")?;
    let fd = at::openat(
        &parent,
        ".veyl-update.lock",
        OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::from_raw_mode(0o600),
    )
    .map_err(|_| "Cannot open update lock")?;
    let m = at::fstat(&fd).map_err(|_| "Cannot inspect update lock")?;
    if at::FileType::from_raw_mode(m.st_mode) != at::FileType::RegularFile
        || m.st_nlink != 1
        || m.st_uid != rustix::process::geteuid().as_raw()
        || m.st_mode & 0o7777 != 0o600
    {
        return Err("Unsafe update lock".into());
    }
    at::flock(&fd, at::FlockOperation::NonBlockingLockExclusive)
        .map_err(|_| "Another update is in progress")?;
    Ok(fd)
}

fn rollback_root(home: &Path, create: bool) -> Result<Option<(PathBuf, OwnedFd)>, String> {
    let path = home.join(".veyl-update-backups");
    if create {
        let parent = open_operator_dir(home).map_err(|_| "Cannot open home")?;
        match at::mkdirat(&parent, ".veyl-update-backups", Mode::from_raw_mode(0o700)) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => (),
            Err(_) => return Err("Cannot create rollback directory".into()),
        }
        at::fsync(&parent).map_err(|_| "Cannot sync home")?;
    } else if !path
        .try_exists()
        .map_err(|_| "Cannot inspect rollback directory")?
    {
        return Ok(None);
    }
    checked_dir(&path)?;
    let fd = open_operator_dir(&path).map_err(|_| "Cannot open rollback directory")?;
    if at::fstat(&fd)
        .map_err(|_| "Cannot inspect rollback directory")?
        .st_mode
        & 0o7777
        != 0o700
    {
        return Err("Rollback directory must be private".into());
    }
    Ok(Some((path, fd)))
}

fn read_journal(home: &Path, root: &Path) -> Result<Option<Journal>, String> {
    let Some((data, mode)) = read_owned(&root.join("active.json"), 64 * 1024)? else {
        return Ok(None);
    };
    if mode != 0o600 {
        return Err("Unsafe update journal mode".into());
    }
    let j: Journal = serde_json::from_slice(&data).map_err(|_| "Invalid update journal")?;
    if j.nonce.is_empty()
        || !j.nonce.bytes().all(|b| b.is_ascii_hexdigit())
        || j.backup_dir != root.join(&j.nonce)
        || !matches!(j.phase.as_str(), "staging" | "replacing" | "rolling_back")
        || j.dirs.is_empty()
        || j.dirs
            .iter()
            .any(|d| *d != home.join(".local/bin") && *d != home.join(".cargo/bin"))
        || (j.service_active
            && j.service_executable.as_ref().is_none_or(|e| {
                !j.dirs
                    .iter()
                    .any(|d| *e == d.join("veyl") || *e == d.join("mcp-gateway"))
            }))
    {
        return Err("Invalid update journal".into());
    }
    Ok(Some(j))
}

fn write_journal(fd: &OwnedFd, j: &Journal) -> Result<(), String> {
    let data = serde_json::to_vec(j).map_err(|_| "Cannot encode update journal")?;
    // A crash may leave the private temporary file. Refuse unsafe entries.
    match at::statat(fd, ".active.json.tmp", AtFlags::SYMLINK_NOFOLLOW) {
        Ok(m)
            if at::FileType::from_raw_mode(m.st_mode) == at::FileType::RegularFile
                && m.st_uid == rustix::process::geteuid().as_raw()
                && m.st_nlink == 1
                && m.st_mode & 0o7777 == 0o600 =>
        {
            at::unlinkat(fd, ".active.json.tmp", AtFlags::empty())
                .map_err(|_| "Cannot remove journal temporary file")?
        }
        Ok(_) => return Err("Unsafe journal temporary file".into()),
        Err(rustix::io::Errno::NOENT) => (),
        Err(_) => return Err("Cannot inspect journal temporary file".into()),
    }
    write_at(fd, std::ffi::OsStr::new(".active.json.tmp"), &data, 0o600)?;
    at::renameat(fd, ".active.json.tmp", fd, "active.json")
        .map_err(|_| "Cannot publish update journal")?;
    at::fsync(fd).map_err(|_| "Cannot sync update journal".into())
}
// Integration-only fault boundaries. Never consult a fault knob in a release.
fn update_boundary(_phase: &str) {
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_UPDATE_CRASH").as_deref() == Ok(_phase) {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

#[cfg(feature = "test-hooks")]
fn injected_replace_failure() -> bool {
    std::env::var_os("VEYL_TEST_UPDATE_REPLACE_FAILURE").as_deref()
        == Some(std::ffi::OsStr::new("1"))
}

#[cfg(not(feature = "test-hooks"))]
fn injected_replace_failure() -> bool {
    false
}

fn clear_journal(fd: &OwnedFd) -> Result<(), String> {
    at::unlinkat(fd, "active.json", AtFlags::empty())
        .map_err(|_| "Cannot remove update journal")?;
    at::fsync(fd).map_err(|_| "Cannot sync update journal removal".into())
}

// Only remove single-linked regular files owned by this user from a pinned directory.
fn clean_private_dir(parent_path: &Path, name: &std::ffi::OsStr) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let parent = open_operator_dir(parent_path).map_err(|_| "Cannot open cleanup parent")?;
    let dir = match at::openat(
        &parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => return Ok(()),
        Err(_) => return Err("Unsafe update cleanup directory".into()),
    };
    let m = at::fstat(&dir).map_err(|_| "Cannot inspect cleanup directory")?;
    if m.st_uid != rustix::process::geteuid().as_raw() || m.st_mode & 0o7777 != 0o700 {
        return Err("Unsafe update cleanup directory".into());
    }
    let entries = at::Dir::read_from(&dir).map_err(|_| "Cannot list cleanup directory")?;
    for entry in entries {
        let entry = entry.map_err(|_| "Cannot list cleanup directory")?;
        let name_c = entry.file_name();
        if matches!(name_c.to_bytes(), b"." | b"..") {
            continue;
        }
        let name = std::ffi::OsStr::from_bytes(name_c.to_bytes());
        let m = at::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|_| "Cannot inspect cleanup file")?;
        let regular = at::FileType::from_raw_mode(m.st_mode) == at::FileType::RegularFile
            && m.st_uid == rustix::process::geteuid().as_raw()
            && m.st_nlink == 1;
        // Compatibility symlinks exist only inside known bin staging dirs.
        let allowed_alias = parent_path.file_name().is_some_and(|n| n == "bin")
            && (is_alias(&dir, name, &m)?
                || (matches!(
                    name.to_str(),
                    Some("mcp-gateway.restore" | "veyl-monitor.restore")
                ) && at::FileType::from_raw_mode(m.st_mode) == at::FileType::Symlink
                    && m.st_uid == rustix::process::geteuid().as_raw()
                    && m.st_nlink == 1
                    && at::readlinkat(&dir, name, Vec::new())
                        .is_ok_and(|p| p.to_bytes() == b"veyl")));
        if !regular && !allowed_alias {
            return Err("Unsafe update cleanup file".into());
        }
        at::unlinkat(&dir, name, AtFlags::empty()).map_err(|_| "Cannot remove cleanup file")?;
    }
    at::fsync(&dir).map_err(|_| "Cannot sync cleanup directory")?;
    let current = at::statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| "Cannot inspect cleanup directory")?;
    if (current.st_dev, current.st_ino) != (m.st_dev, m.st_ino) {
        return Err("Cleanup directory changed".into());
    }
    at::unlinkat(&parent, name, AtFlags::REMOVEDIR)
        .map_err(|_| "Cannot remove cleanup directory")?;
    at::fsync(&parent).map_err(|_| "Cannot sync cleanup parent".into())
}
fn clean_staging(j: &Journal, root: &Path, remove_backup: bool) -> Result<(), String> {
    for dir in &j.dirs {
        clean_private_dir(
            dir,
            std::ffi::OsStr::new(&format!(".veyl-update-{}", j.nonce)),
        )?;
    }
    if remove_backup {
        clean_private_dir(root, std::ffi::OsStr::new(&j.nonce))?;
    }
    Ok(())
}
fn sweep(dirs: &[PathBuf]) -> Result<(), String> {
    for dir in dirs {
        checked_dir(dir)?;
        for e in std::fs::read_dir(dir).map_err(|_| "Cannot list install directory")? {
            let e = e.map_err(|_| "Cannot list install directory")?;
            let name = e.file_name();
            if name.to_string_lossy().starts_with(".veyl-update-") {
                let m = std::fs::symlink_metadata(e.path())
                    .map_err(|_| "Cannot inspect orphan stage")?;
                if m.is_dir() {
                    clean_private_dir(dir, &name)?;
                }
            }
        }
    }
    Ok(())
}
fn config_path(home: &Path) -> Result<Option<PathBuf>, String> {
    let current = home.join(".local/state/veyl/clients.json");
    let legacy = home.join(".config/mcp-gateway/clients.json");
    match (current.try_exists(), legacy.try_exists()) {
        (Ok(true), Ok(false)) => Ok(Some(current)),
        (Ok(false), Ok(true)) => Ok(Some(legacy)),
        (Ok(false), Ok(false)) => Ok(None),
        _ => Err("Ambiguous or unreadable Veyl configuration".into()),
    }
}
/// A gateway started by a pre-migration updater must not silently change
/// its predecessor's audit format. Modern transactions carry a verified
/// rollback prefix. The listener may become ready, but requests must wait
/// for the updater to commit (or stop the service).
pub(crate) fn startup_transaction(
    config: &Path,
    audit: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Ok(None);
    };
    if config != home.join(".local/state/veyl/clients.json")
        && config != home.join(".config/mcp-gateway/clients.json")
    {
        return Ok(None);
    }
    let Some((root, _)) = rollback_root(&home, false)? else {
        return Ok(None);
    };
    let Some(journal) = read_journal(&home, &root)? else {
        return Ok(None);
    };
    if journal.phase == "staging" {
        return Ok(None);
    }
    if journal.legacy_audit.is_none()
        && let Some(path) = audit
    {
        // Only a verified v2 checkpoint is safe with a journal that lacks
        // the legacy rollback contract. A missing/unreadable head is not.
        let legacy = mcp_gateway::security::audit::AuditSink::legacy_rollback_tip(path)
            .map_err(|_| "Cannot establish audit rollback compatibility during update")?;
        if legacy.is_some() {
            return Err("Legacy updater cannot safely migrate audit metadata; run the verified new release's veyl update --from-dir BUNDLE".into());
        }
    }
    Ok(Some(root.join("active.json")))
}

fn existing_bins(home: &Path) -> Result<Vec<PathBuf>, String> {
    let mut dirs = Vec::new();
    for dir in [home.join(".local/bin"), home.join(".cargo/bin")] {
        match dir.symlink_metadata() {
            Ok(_) => {
                checked_dir(&dir)?;
                dirs.push(dir);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err("Cannot inspect installation".into()),
        }
    }
    Ok(dirs)
}
fn recover(home: &Path) -> Result<(), String> {
    checked_dir(home)?;
    let dirs = existing_bins(home)?;
    let _lock = update_lock(home)?;
    let Some((root, fd)) = rollback_root(home, false)? else {
        sweep(&dirs)?;
        println!("No interrupted update transaction found.");
        return Ok(());
    };
    let Some(mut j) = read_journal(home, &root)? else {
        sweep(&dirs)?;
        println!("No interrupted update transaction found.");
        return Ok(());
    };
    if j.phase == "staging" {
        clean_staging(&j, &root, true)?;
        clear_journal(&fd)?;
        println!("Cleaned interrupted update staging ({}).", j.nonce);
        return Ok(());
    }
    let config = config_path(home)?;
    let policy = config
        .as_ref()
        .map(|p| crate::http::operator::PolicyFile::lock(p, true))
        .transpose()?;
    if let Some(policy) = &policy {
        require_idle(policy)?;
    }
    let (data, _) = read_owned(&j.backup_dir.join("manifest.json"), 64 * 1024)?
        .ok_or("Rollback manifest missing")?;
    let entries: Vec<ManifestEntry> =
        serde_json::from_slice(&data).map_err(|_| "Invalid rollback manifest")?;
    let mut prepared = Vec::new();
    let mut backup_paths = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for e in entries {
        let dir = e
            .destination
            .parent()
            .ok_or("Invalid rollback destination")?;
        let name = e
            .destination
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Invalid rollback destination")?;
        if !j.dirs.iter().any(|d| d == dir)
            || !NAMES.contains(&name)
            || e.destination != dir.join(name)
            || !seen.insert(e.destination.clone())
        {
            return Err("Invalid rollback destination".into());
        }
        let original = if e.original_alias {
            if !alias_name(e.destination.file_name().ok_or("Invalid alias name")?)
                || e.backup.is_some()
                || e.original_mode.is_some()
                || e.original_sha256.is_some()
            {
                return Err("Invalid compatibility alias in rollback manifest".into());
            }
            Some(Installed::Alias)
        } else if let Some(path) = &e.backup {
            if path.parent() != Some(j.backup_dir.as_path()) || path.file_name().is_none() {
                return Err("Invalid rollback backup path".into());
            }
            let (data, mode) = read_owned(path, LOCAL_LIMIT)?.ok_or("Rollback backup missing")?;
            let expected_mode = e.original_mode.ok_or("Rollback mode missing")?;
            if mode != expected_mode
                || e.original_sha256.as_deref()
                    != Some(format!("{:x}", Sha256::digest(&data)).as_str())
            {
                return Err("Rollback backup checksum or mode mismatch".into());
            }
            backup_paths.push(path.to_owned());
            Some(Installed::Regular(data, mode))
        } else {
            if e.original_mode.is_some() || e.original_sha256.is_some() {
                return Err("Invalid rollback manifest".into());
            }
            None
        };
        prepared.push((e.destination, original));
    }
    if seen.len() != j.dirs.len() * NAMES.len() {
        return Err("Incomplete rollback manifest".into());
    }
    check_rollback(home, &root, policy.as_ref(), &j, backup_paths)?;
    verify_update_service_kind(home, config.as_deref(), &j)?;
    j.phase = "rolling_back".into();
    write_journal(&fd, &j)?;
    update_boundary("manual_rolling_back");
    if j.service_active {
        crate::service_cli::update_stop(
            home,
            config.as_deref(),
            j.service_executable
                .as_deref()
                .ok_or("Missing service executable")?,
        )?;
    }
    restore_legacy_audit(policy.as_ref(), &j)?;
    for dir in &j.dirs {
        clean_private_dir(
            dir,
            std::ffi::OsStr::new(&format!(".veyl-update-recover-{}", j.nonce)),
        )?;
        let mut stage =
            PrivateStage::create(dir.join(format!(".veyl-update-recover-{}", j.nonce)))?;
        let dest_fd = open_operator_dir(dir).map_err(|_| "Cannot open install directory")?;
        for (dest, original) in prepared
            .iter()
            .filter(|(dest, _)| dest.parent() == Some(dir.as_path()))
        {
            let name = dest.file_name().unwrap();
            if let Some(original) = original {
                match original {
                    Installed::Regular(data, mode) => {
                        stage.write(name.to_str().unwrap(), data, *mode)?;
                    }
                    Installed::Alias => {
                        stage.alias(name.to_str().unwrap())?;
                    }
                }
                at::renameat(&*stage.directory, name, &dest_fd, name)
                    .map_err(|_| "Cannot restore backup")?;
            } else {
                match at::unlinkat(&dest_fd, name, AtFlags::empty()) {
                    Ok(()) | Err(rustix::io::Errno::NOENT) => (),
                    Err(_) => return Err("Cannot remove installed binary".into()),
                }
            }
            at::fsync(&dest_fd).map_err(|_| "Cannot sync restored directory")?;
            update_boundary("manual_restored_file");
        }
    }
    clean_staging(&j, &root, false)?;
    drop(policy);
    if j.service_active {
        crate::service_cli::update_start(
            home,
            config.as_deref(),
            j.service_executable
                .as_deref()
                .ok_or("Missing service executable")?,
        )?;
    }
    update_boundary("manual_before_clear");
    clear_journal(&fd)?;
    println!("Recovered interrupted update ({}).", j.nonce);
    Ok(())
}

/// Replace the executable set for an interrupted transaction while retaining
/// its original backup and the current policy, audit, job and goal state.
fn recover_forward(home: &Path, payloads: &[Vec<u8>]) -> Result<(), String> {
    let [binary] = payloads else {
        return Err("Forward recovery requires a verified single-executable bundle".into());
    };
    let _lock = update_lock(home)?;
    let (root, fd) = rollback_root(home, false)?.ok_or("No interrupted update to recover")?;
    let mut journal = read_journal(home, &root)?
        .filter(|journal| journal.phase != "staging")
        .ok_or("No interrupted replacement. Use update --from-dir for a stopped installation")?;
    let config = config_path(home)?;
    let policy = config
        .as_ref()
        .map(|path| crate::http::operator::PolicyFile::lock(path, true))
        .transpose()?;
    if let Some(policy) = &policy {
        require_idle(policy)?;
    }
    let persistent_oauth = has_persistent_oauth_connections(policy.as_ref())?;
    let managed_tailnet = has_managed_tailnet(policy.as_ref())?;
    let floor = read_floor(&root)?;
    let orchestration = orchestration_floor(floor, policy.as_ref())?;
    let mut stages = Vec::new();
    for dir in &journal.dirs {
        checked_dir(dir)?;
        let name = format!(".veyl-update-forward-{}", journal.nonce);
        clean_private_dir(dir, std::ffi::OsStr::new(&name))?;
        let mut stage = PrivateStage::create(dir.join(name))?;
        let binary = stage.write("veyl", binary, 0o755)?;
        if !supports_compatible_state(
            &binary,
            persistent_oauth,
            managed_tailnet,
            orchestration,
            floor,
        ) {
            return Err(
                "Forward recovery executable cannot read the current persistent state".into(),
            );
        }
        stage.alias("mcp-gateway")?;
        stage.alias("veyl-monitor")?;
        stages.push(stage);
    }
    let executables: Vec<_> = journal
        .dirs
        .iter()
        .flat_map(|dir| [dir.join("veyl"), dir.join("mcp-gateway")])
        .collect();
    verify_update_service_kind(home, config.as_deref(), &journal)?;
    let service = crate::service_cli::recovery_target(home, config.as_deref(), &executables)?;
    if (journal.service_active
        && service.as_ref().map(|(path, _)| path) != journal.service_executable.as_ref())
        || (!journal.service_active && service.as_ref().is_some_and(|(_, active)| *active))
    {
        return Err("Managed service changed since update; forward recovery refused".into());
    }
    let audit = policy
        .as_ref()
        .map(|policy| {
            let settings = policy.snapshot()?;
            settings
                .audit_log
                .as_deref()
                .map(|path| {
                    mcp_gateway::security::audit::AuditSink::open_with_limits(
                        path,
                        settings.audit_limits,
                    )
                    .map_err(|_| "Forward recovery needs a healthy audit ledger".to_owned())
                })
                .transpose()
        })
        .transpose()?
        .flatten();
    let record = |phase| {
        audit.as_ref().map_or(Ok(()), |audit| {
            audit
                .record_runtime_mode(
                    "local_operator",
                    "update_forward_recovery",
                    "standard",
                    phase,
                    crate::http::unix_seconds(),
                )
                .map_err(|_| "Cannot audit forward recovery")
        })
    };
    record(mcp_gateway::security::audit::AuditPhase::Intent)?;
    journal.phase = "replacing".into();
    write_journal(&fd, &journal)?;
    update_boundary("forward_replacing");
    if journal.service_active {
        crate::service_cli::update_stop(
            home,
            config.as_deref(),
            journal
                .service_executable
                .as_deref()
                .ok_or("Missing service executable")?,
        )?;
    }
    // Ordinary update destination checks apply to any files left by the
    // interrupted replacement, including compatibility symlink ownership.
    for (dir, stage) in journal.dirs.iter().zip(&stages) {
        let dest = open_operator_dir(dir).map_err(|_| "Cannot open install directory")?;
        for name in NAMES {
            read_installed(&dir.join(name))?;
            let name = std::ffi::OsStr::new(name);
            at::renameat(&*stage.directory, name, &dest, name)
                .map_err(|_| "Cannot install forward recovery executable")?;
            update_boundary("forward_published_file");
        }
        at::fsync(&dest).map_err(|_| "Cannot sync recovered executable directory")?;
    }
    drop(policy);
    if journal.service_active {
        crate::service_cli::update_start(
            home,
            config.as_deref(),
            journal
                .service_executable
                .as_deref()
                .ok_or("Missing service executable")?,
        )?;
    }
    let floor = if supports_format(
        &journal.dirs[0].join("veyl"),
        "--persistent-format",
        PERSISTENT_FORMAT,
    ) {
        PersistentFloor::Orchestration
    } else {
        PersistentFloor::Legacy
    };
    persist_floor(&root, floor)?;
    record(mcp_gateway::security::audit::AuditPhase::Success)?;
    clean_staging(&journal, &root, false)?;
    update_boundary("forward_before_clear");
    clear_journal(&fd)?;
    println!("Forward recovery completed ({}).", journal.nonce);
    Ok(())
}

fn install(
    home: &Path,
    payloads: &[Vec<u8>],
    expected_version: Option<&str>,
) -> Result<(), String> {
    if !matches!(payloads.len(), 1 | 3) {
        return Err("Invalid update bundle layout".into());
    }
    let unified = payloads.len() == 1;
    let mut dirs = Vec::new();
    for dir in [home.join(".local/bin"), home.join(".cargo/bin")] {
        let mut found = false;
        for name in NAMES {
            match dir.join(name).symlink_metadata() {
                Ok(_) => found = true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(_) => return Err("Cannot inspect installation".into()),
            }
        }
        if found {
            checked_dir(&dir)?;
            dirs.push(dir);
        }
    }
    let running = std::env::current_exe().map_err(|_| "Cannot resolve updater executable")?;
    let installed = dirs
        .iter()
        .any(|dir| running == dir.join("veyl") || running == dir.join("mcp-gateway"));
    let bootstrap = expected_version.is_none()
        && read_input(&running, LOCAL_LIMIT, true)?.is_some_and(|(bytes, _)| bytes == payloads[0]);
    if dirs.is_empty() || !(installed || bootstrap) {
        return Err("Use the installed Veyl binary or the verified local bundle CLI; package-manager or custom installations need their own updater".into());
    }
    let _update_lock = update_lock(home)?;
    let (rollback_root, root_fd) = rollback_root(home, true)?.unwrap();
    if let Some(old) = read_journal(home, &rollback_root)? {
        if old.phase != "staging" {
            return Err(format!(
                "Interrupted update {}; run veyl update --recover",
                old.nonce
            ));
        }
        clean_staging(&old, &rollback_root, true)?;
        clear_journal(&root_fd)?;
    }
    sweep(&dirs)?;
    let executables: Vec<_> = dirs
        .iter()
        .flat_map(|d| [d.join("veyl"), d.join("mcp-gateway")])
        .collect();
    let config = config_path(home)?;
    let service_kind = crate::service_cli::update_unit(home, config.as_deref());
    let service = crate::service_cli::update_target(home, config.as_deref(), &executables)?;
    // All private staging directories are RAII-owned. A successful install
    // retains only one external rollback bundle, not staging in bin dirs.
    let nonce =
        crate::http::operator::revision().map_err(|_| "Cannot create update transaction")?;
    let mut journal = Journal {
        nonce: nonce.clone(),
        phase: "staging".into(),
        dirs: dirs.clone(),
        backup_dir: rollback_root.join(&nonce),
        service_executable: None,
        service_active: false,
        legacy_audit: None,
    };
    write_journal(&root_fd, &journal)?;
    update_boundary("staging");
    struct StagingJournalGuard<'a> {
        fd: &'a OwnedFd,
        clear_on_drop: bool,
    }
    impl Drop for StagingJournalGuard<'_> {
        fn drop(&mut self) {
            if self.clear_on_drop {
                let _ = clear_journal(self.fd);
            }
        }
    }
    let mut staging_guard = StagingJournalGuard {
        fd: &root_fd,
        clear_on_drop: true,
    };
    let mut backup = PrivateStage::create(rollback_root.join(&nonce))?;
    let mut stages = Vec::new();
    let mut changes = Vec::new();
    let mut manifest = Vec::new();
    for (index, dir) in dirs.iter().enumerate() {
        let mut stage = PrivateStage::create(dir.join(format!(".veyl-update-{nonce}")))?;
        for (i, name) in NAMES.iter().enumerate() {
            let dest = dir.join(name);
            let original = read_installed(&dest)?;
            let original_alias = original == Some(Installed::Alias);
            let regular = match &original {
                Some(Installed::Regular(data, mode)) => Some((data, *mode)),
                _ => None,
            };
            let original_path = if let Some((data, mode)) = regular {
                Some(backup.write(&format!("{index}-{name}.old"), data, mode)?)
            } else {
                None
            };
            let mut entry = serde_json::json!({"destination":dest,"backup":original_path,"original_mode":regular.map(|(_,mode)|mode),"original_sha256":regular.map(|(data,_)|format!("{:x}",Sha256::digest(data)))});
            if original_alias {
                entry["original_alias"] = true.into();
            }
            manifest.push(entry);
            let staged = if unified && i != 0 {
                stage.alias(name)?
            } else {
                stage.write(name, &payloads[i], 0o755)?
            };
            stage.names.push(
                staged
                    .with_extension("restore")
                    .file_name()
                    .unwrap()
                    .to_owned(),
            );
            let mut change = Change::new(dest, staged, original_path)?;
            change.original_alias = original_alias;
            changes.push(change);
        }
        sync_dir(dir)?;
        stages.push(stage);
    }
    backup.write(
        "manifest.json",
        &serde_json::to_vec_pretty(&manifest).map_err(|_| "Cannot encode rollback manifest")?,
        0o600,
    )?;
    let mut detected = None;
    for change in changes.iter().take(NAMES.len()) {
        let mut command = Command::new(&change.staged);
        command.env_clear().arg("--version");
        let (status, output) =
            crate::linux_command::capture(&mut command, 128, Duration::from_secs(5))
                .map_err(|_| "Staged binary version check failed")?;
        let output = std::str::from_utf8(&output).map_err(|_| "Invalid staged version")?;
        let mut words = output.split_whitespace();
        let binary = words.next().ok_or("Missing staged binary name")?;
        let version = words.next().ok_or("Missing staged version")?;
        let key = version_key(version).ok_or("Invalid staged version")?;
        if !status.success()
            || change.dest.file_name().and_then(|n| n.to_str()) != Some(binary)
            || words.next().is_some()
            || expected_version.is_some_and(|v| v != version)
            || detected.as_ref().is_some_and(|v| v != version)
            || key < version_key(env!("CARGO_PKG_VERSION")).unwrap()
        {
            return Err("Staged binary identity, version mismatch or downgrade refused".into());
        }
        detected = Some(version.to_owned());
    }
    let version = detected.ok_or("Empty update bundle")?;
    let policy = config
        .as_ref()
        .map(|p| crate::http::operator::PolicyFile::lock(p, true))
        .transpose()?;
    if let Some(policy) = &policy {
        require_idle(policy)?;
    }
    let persistent_oauth = has_persistent_oauth_connections(policy.as_ref())?;
    let managed_tailnet = has_managed_tailnet(policy.as_ref())?;
    let staged_modern = supports_current_state(&changes[0].staged);
    let floor = read_floor(&rollback_root)?;
    let orchestration = orchestration_floor(floor, policy.as_ref())?;
    let staged_orchestration =
        supports_format(&changes[0].staged, "--persistent-format", PERSISTENT_FORMAT);
    // All three invocation names may be independent legacy binaries.
    // Do not certify a mixed bundle based solely on its primary ELF.
    let staged_compatible = staged_modern
        && changes
            .iter()
            .take(NAMES.len())
            .filter(|change| !unified || change.dest.file_name().is_some_and(|name| name == "veyl"))
            .all(|change| {
                supports_compatible_state(
                    &change.staged,
                    persistent_oauth,
                    managed_tailnet,
                    orchestration || staged_orchestration,
                    floor,
                )
            });
    if (state_floor(home, floor, policy.as_ref())?
        || persistent_oauth
        || managed_tailnet
        || orchestration
        || staged_orchestration)
        && !staged_compatible
    {
        return Err("Staged executable cannot read the current persistent state".into());
    }
    // Recheck staged data and the original files after draining admitted calls.
    // Never overwrite an installation that changed while the update was prepared.
    for (i, change) in changes.iter().enumerate() {
        let position = i % NAMES.len();
        let valid = match read_installed(&change.staged)? {
            Some(Installed::Alias) => unified && position != 0,
            Some(Installed::Regular(data, mode)) => {
                (!unified || position == 0) && mode == 0o755 && data == payloads[position]
            }
            None => false,
        };
        if !valid {
            return Err("Staged binary changed during update".into());
        }
        let original = if change.original_alias {
            Some(Installed::Alias)
        } else {
            change
                .backup
                .as_ref()
                .map(|p| read_owned(p, LOCAL_LIMIT))
                .transpose()?
                .flatten()
                .map(|(data, mode)| Installed::Regular(data, mode))
        };
        if read_installed(&change.dest)? != original {
            return Err("Installed binary changed during staging".into());
        }
    }
    // No new admitted jobs can start while the exclusive policy lock is held.
    let service_now = crate::service_cli::update_target(home, config.as_deref(), &executables)?;
    if service_now != service
        || crate::service_cli::update_unit(home, config.as_deref()) != service_kind
    {
        return Err("Service state changed during staging; retry when idle".into());
    }
    let restart = service
        .as_ref()
        .filter(|(_, active)| *active)
        .map(|(path, _)| path);
    if let Some(policy) = &policy {
        journal.legacy_audit = capture_legacy_audit(policy)?;
        backup.write("policy.sha256", policy_digest(policy)?.as_bytes(), 0o600)?;
        sync_dir(&journal.backup_dir)?;
    }
    if restart.is_some() {
        backup.write("service.unit", service_kind.as_bytes(), 0o600)?;
        sync_dir(&journal.backup_dir)?;
    }
    journal.phase = "replacing".into();
    journal.service_active = restart.is_some();
    journal.service_executable = restart.cloned();
    write_journal(&root_fd, &journal)?;
    update_boundary("replacing");
    staging_guard.clear_on_drop = false;
    backup.retain = true;
    if let Some(exe) = restart {
        crate::service_cli::update_stop(home, config.as_deref(), exe)?;
    }
    backup.retain = true;
    println!("Update rollback bundle: {}", backup.path.display());
    let result = (|| {
        for change in &mut changes {
            change.replace()?;
            if let Some(name) = change.dest.file_name().and_then(|name| name.to_str()) {
                update_boundary(name);
            }
            if injected_replace_failure() {
                return Err("Injected replacement failure".into());
            }
        }
        Ok::<_, String>(())
    })();
    drop(policy); // New service startup needs the shared admission lock.
    let result = result.and_then(|()| {
        if let Some(exe) = restart {
            crate::service_cli::update_start(home, config.as_deref(), exe)
        } else {
            Ok(())
        }
    });
    if let Err(error) = result {
        journal.phase = "rolling_back".into();
        write_journal(&root_fd, &journal)?;
        update_boundary("automatic_rolling_back");
        let rollback_policy = config
            .as_ref()
            .map(|p| crate::http::operator::PolicyFile::lock(p, true))
            .transpose()?;
        if let Some(policy) = &rollback_policy {
            require_idle(policy).map_err(|e| {
                format!("{error}; automatic rollback refused: {e}; backups retained")
            })?;
        }
        verify_update_service_kind(home, config.as_deref(), &journal)?;
        check_rollback(
            home,
            &rollback_root,
            rollback_policy.as_ref(),
            &journal,
            changes.iter().filter_map(|change| change.backup.clone()),
        )
        .map_err(|reason| format!("{error}; {reason}"))?;
        if let Some(exe) = restart {
            crate::service_cli::update_stop(home, config.as_deref(), exe)
                .map_err(|e| format!("{error}; cannot stop service for rollback: {e}"))?;
        }
        restore_legacy_audit(rollback_policy.as_ref(), &journal)
            .map_err(|e| format!("{error}; automatic rollback stopped: {e}; backups retained"))?;
        let mut restore_errors = Vec::new();
        for change in changes.iter_mut().rev() {
            if let Err(e) = change.restore() {
                restore_errors.push(format!("{}: {e}", change.dest.display()));
            }
        }
        if !restore_errors.is_empty() {
            return Err(format!(
                "{error}; rollback incomplete: {}; restore from printed backup paths",
                restore_errors.join("; ")
            ));
        }
        drop(rollback_policy);
        if let Some(exe) = restart {
            crate::service_cli::update_start(home, config.as_deref(), exe)
                .map_err(|e| format!("{error}; restored binaries but restart failed: {e}"))?;
        }
        update_boundary("automatic_before_clear");
        clear_journal(&root_fd)?;
        return Err(format!("{error}; previous binaries restored"));
    }
    if staged_modern {
        let floor = if staged_orchestration {
            PersistentFloor::Orchestration
        } else {
            PersistentFloor::Legacy
        };
        persist_floor(&rollback_root, floor)?;
    }
    update_boundary("installed_before_clear");
    clear_journal(&root_fd)?;
    println!(
        "Veyl {version} installed. Reopen existing TUI instances. Permissions and configuration unchanged."
    );
    Ok(())
}

fn update_home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| "HOME must be absolute".into())
}

pub(crate) fn run(args: &[OsString]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    if !cfg!(target_arch = "x86_64") || rustix::process::geteuid().is_root() {
        return Err("Updater requires an unprivileged Linux x86_64 user".into());
    }
    let local = match args {
        [a, b] if a == "--from-dir" || a == "--recover-forward" => Some(PathBuf::from(b)),
        [] => None,
        [a] if a == "--check" || a == "--reinstall" || a == "--recover" => None,
        _ => return Err(HELP.into()),
    };
    let home = update_home()?;
    if args == ["--recover"] {
        return recover(&home);
    }
    if let Some(dir) = local {
        let dir = if dir.is_absolute() {
            dir
        } else {
            std::env::current_dir()
                .map_err(|_| "Cannot resolve current directory")?
                .join(dir)
        };
        checked_dir(&dir)?;
        let payloads = bundle(Some(&dir), "")?;
        return if args[0] == "--recover-forward" {
            recover_forward(&home, &payloads)
        } else {
            install(&home, &payloads, None)
        };
    }
    let version = latest()?;
    let current = env!("CARGO_PKG_VERSION");
    println!("Installed: {current} | Latest: {version}");
    if args == ["--check"] {
        return Ok(());
    }
    let wanted = version_key(&version).unwrap();
    let installed = version_key(current).unwrap();
    if wanted < installed {
        return Err("Refusing to downgrade to an older release".into());
    }
    if wanted == installed && args != ["--reinstall"] {
        println!("Already current. Use --reinstall to restore the published binaries.");
        return Ok(());
    }
    install(&home, &bundle(None, &version)?, Some(&version))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::DirBuilderExt};
    fn fixture() -> (PathBuf, PathBuf, OwnedFd, Journal) {
        let home = std::env::temp_dir().join(format!(
            "veyl-recovery-test-{}",
            crate::http::operator::revision().unwrap()
        ));
        fs::DirBuilder::new().mode(0o700).create(&home).unwrap();
        fs::create_dir_all(home.join(".local/bin")).unwrap();
        let dir = home.join(".local/bin");
        let (root, fd) = rollback_root(&home, true).unwrap().unwrap();
        let j = Journal {
            nonce: "abcdef".into(),
            phase: "staging".into(),
            dirs: vec![dir],
            backup_dir: root.join("abcdef"),
            service_executable: None,
            service_active: false,
            legacy_audit: None,
        };
        (home, root, fd, j)
    }
    fn replacing_fixture() -> (PathBuf, PathBuf, OwnedFd, Journal) {
        let (home, root, fd, mut j) = fixture();
        let mut backup = PrivateStage::create(j.backup_dir.clone()).unwrap();
        let old = backup.write("old", b"original", 0o750).unwrap();
        let entries = serde_json::json!([
            {"destination": j.dirs[0].join("veyl"), "backup": old, "original_mode": 0o750, "original_sha256": format!("{:x}", Sha256::digest(b"original"))},
            {"destination": j.dirs[0].join("veyl-monitor"), "backup": null, "original_mode": null, "original_sha256": null},
            {"destination": j.dirs[0].join("mcp-gateway"), "backup": null, "original_mode": null, "original_sha256": null}
        ]);
        backup
            .write(
                "manifest.json",
                &serde_json::to_vec(&entries).unwrap(),
                0o600,
            )
            .unwrap();
        backup.retain = true;
        write_new(&j.dirs[0].join("veyl"), b"updated", 0o755).unwrap();
        write_new(&j.dirs[0].join("veyl-monitor"), b"new", 0o755).unwrap();
        let mut stage = PrivateStage::create(j.dirs[0].join(".veyl-update-abcdef")).unwrap();
        stage.write("mcp-gateway", b"staged", 0o755).unwrap();
        stage.retain = true;
        j.phase = "replacing".into();
        write_journal(&fd, &j).unwrap();
        (home, root, fd, j)
    }
    #[test]
    fn interrupted_staging_is_cleaned_before_next_transaction() {
        let (home, root, fd, j) = fixture();
        let mut backup = PrivateStage::create(j.backup_dir.clone()).unwrap();
        backup.write("partial", b"old", 0o600).unwrap();
        backup.retain = true;
        let mut stage = PrivateStage::create(j.dirs[0].join(".veyl-update-abcdef")).unwrap();
        stage.write("partial", b"new", 0o600).unwrap();
        stage.retain = true;
        write_journal(&fd, &j).unwrap();
        let old = read_journal(&home, &root).unwrap().unwrap();
        clean_staging(&old, &root, true).unwrap();
        clear_journal(&fd).unwrap();
        assert!(!j.backup_dir.exists());
        assert!(!j.dirs[0].join(".veyl-update-abcdef").exists());
        assert!(!root.join("active.json").exists());
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn recover_restores_and_removes_new_files() {
        let (home, root, _fd, j) = replacing_fixture();
        recover(&home).unwrap();
        assert_eq!(
            read_owned(&j.dirs[0].join("veyl"), LOCAL_LIMIT)
                .unwrap()
                .unwrap(),
            (b"original".to_vec(), 0o750)
        );
        assert!(!j.dirs[0].join("veyl-monitor").exists());
        assert!(!j.dirs[0].join(".veyl-update-abcdef").exists());
        assert!(!root.join("active.json").exists());
        assert!(j.backup_dir.exists());
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn recover_rejects_tampered_manifest_and_backup() {
        let (home, root, _fd, j) = replacing_fixture();
        let path = j.backup_dir.join("manifest.json");
        let bytes = fs::read(&path).unwrap();
        let mut manifest: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        manifest[0]["destination"] = serde_json::json!(home.join("outside"));
        fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(recover(&home).is_err());
        fs::write(&path, bytes).unwrap();
        fs::write(j.backup_dir.join("old"), b"tampered").unwrap();
        assert!(recover(&home).is_err());
        assert_eq!(fs::read(j.dirs[0].join("veyl")).unwrap(), b"updated");
        assert!(root.join("active.json").exists());
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn version_order() {
        assert!(version_key("0.2.5-beta") < version_key("0.2.5"));
        assert!(version_key("0.2.9") < version_key("0.2.10-beta"));
        assert!(version_key("../../evil").is_none());
        assert!(version_key("1.2.3-beta.2") < version_key("1.2.3-beta.10"));
    }
    #[test]
    fn selects_channel_and_skips_drafts() {
        let releases = serde_json::json!([
            {"draft":false,"prerelease":false,"tag_name":"v1.0.0"},
            {"draft":false,"prerelease":true,"tag_name":"v1.1.0-alpha"},
            {"draft":false,"prerelease":true,"tag_name":"v1.1.0-beta.2"},
            {"draft":false,"prerelease":true,"tag_name":"v1.1.0-rc.1"},
            {"draft":true,"prerelease":false,"tag_name":"v9.0.0"},
            {"draft":false,"prerelease":true,"tag_name":"v9.0.0-unsupported"}
        ]);
        assert_eq!(choose_release(&releases, false).unwrap(), "1.0.0");
        assert_eq!(choose_release(&releases, true).unwrap(), "1.1.0-rc.1");
    }
    #[test]
    fn checksum_rejects_duplicate_and_missing() {
        let h = "a".repeat(64);
        let line = format!("{h}  veyl\n");
        assert_eq!(checksum(line.as_bytes(), "veyl").unwrap(), h);
        assert!(checksum(format!("{line}{line}").as_bytes(), "veyl").is_err());
        assert!(checksum(line.as_bytes(), "mcp-gateway").is_err());
    }
    #[test]
    fn atomic_replacement_and_rollback_preserve_original() {
        let dir = std::env::temp_dir().join(format!(
            "veyl-update-test-{}",
            crate::http::operator::revision().unwrap()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let dest = dir.join("veyl");
        let staged = dir.join("veyl.new");
        let backup = dir.join("veyl.old");
        write_new(&dest, b"old", 0o750).unwrap();
        write_new(&backup, b"old", 0o750).unwrap();
        write_new(&staged, b"new", 0o755).unwrap();
        let mut change = Change::new(dest.clone(), staged, Some(backup)).unwrap();
        change.replace().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"new");
        change.restore().unwrap();
        assert_eq!(
            read_owned(&dest, LOCAL_LIMIT).unwrap().unwrap(),
            (b"old".to_vec(), 0o750)
        );
        std::os::unix::fs::symlink(&dest, dir.join("link")).unwrap();
        assert!(read_owned(&dir.join("link"), LOCAL_LIMIT).is_err());
        fs::hard_link(&dest, dir.join("alias")).unwrap();
        assert!(read_owned(&dest, LOCAL_LIMIT).is_err());
        assert_eq!(
            read_input(&dest, LOCAL_LIMIT, true).unwrap().unwrap().0,
            b"old"
        );
        assert!(read_input(&dir.join("link"), LOCAL_LIMIT, true).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn private_stage_removes_preflight_artifacts_and_preserves_backup() {
        let root = std::env::temp_dir().join(format!(
            "veyl-stage-test-{}",
            crate::http::operator::revision().unwrap()
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let stage_path = root.join("stage");
        {
            let mut stage = PrivateStage::create(stage_path.clone()).unwrap();
            stage.write("veyl", b"test", 0o755).unwrap();
            assert!(stage_path.join("veyl").is_file());
        }
        assert!(!stage_path.exists());
        let backup_path = root.join("backup");
        {
            let mut backup = PrivateStage::create(backup_path.clone()).unwrap();
            backup.write("veyl.old", b"old", 0o700).unwrap();
            backup.retain = true;
        }
        assert_eq!(fs::read(backup_path.join("veyl.old")).unwrap(), b"old");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn local_binary_limit_exceeds_remote_limit() {
        let mut elf = vec![0u8; REMOTE_LIMIT + 1];
        elf[..6].copy_from_slice(b"\x7fELF\x02\x01");
        elf[18] = 62;
        let hash = format!("{:x}", Sha256::digest(&elf));
        assert!(verify(&elf, &hash, LOCAL_LIMIT).is_ok());
        assert!(verify(&elf, &hash, REMOTE_LIMIT).is_err());
    }

    #[test]
    fn binary_rejects_tamper() {
        let mut elf = vec![0u8; 64];
        elf[..6].copy_from_slice(b"\x7fELF\x02\x01");
        elf[18] = 62;
        let h = format!("{:x}", Sha256::digest(&elf));
        assert!(verify(&elf, &h, LOCAL_LIMIT).is_ok());
        elf[63] = 1;
        assert!(verify(&elf, &h, LOCAL_LIMIT).is_err());
    }
}
