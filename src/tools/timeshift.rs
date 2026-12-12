//! Opt-in, durable per-principal checkpoints for audited text mutations.
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use mcp_gateway::core::timeshift::{changed_region, valid_id};
use mcp_gateway::security::audit::{AuditPhase, AuditSink, StageProof};
use mcp_gateway::security::durable_id::DurableFs;
use mcp_gateway::security::linux_fs::{open_absolute_dir, publish_new, reopen_regular};
use rustix::fd::OwnedFd;
use rustix::fs::{self, AtFlags, Dir, FileType, FlockOperation, Mode, OFlags, ResolveFlags, Stat};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::filesystem::{
    MAX_TEXT_BYTES, MutationError, MutationRoot, Target, birth_time, read_text,
};
use super::patch::checksum;
use super::write::{self, RecordStage};
use MutationError::Rejected;

#[path = "project_checkpoint.rs"]
pub(super) mod project;
#[path = "provider_sessions.rs"]
pub(crate) mod provider_sessions;

// Active records remain a small hot window. Archived file history uses a
// separate bound; project checkpoint limits are unchanged.
const MAX_LIMIT: usize = 256;
const MAX_FILE_ARCHIVE: usize = 16_384;
// Expire only finalized archived file history, never active recovery records.
const ARCHIVE_TTL_SECONDS: u64 = 30 * 24 * 60 * 60;
const EXPIRY_BATCH: usize = 32;
const EXPIRY_INTERVAL: u64 = 3600;
// Small process-local optimization, not a retention authority. A restart
// simply allows another sweep. Capacity pressure always bypasses it.
static EXPIRY_SWEEPS: std::sync::Mutex<Vec<((u64, u64), u64)>> = std::sync::Mutex::new(Vec::new());
const FREE_RESERVE: u64 = 2 * 1024 * 1024 * 1024;
const WRITE_HEADROOM: u64 = 1024 * 1024;
const HISTORY_PAGE: usize = 256;
const MAX_RECORD: usize = 512 * 1024;

fn fail() -> io::Error {
    io::Error::other("TimeShift storage unavailable or corrupt")
}
fn denied(_: io::Error) -> MutationError {
    Rejected("TimeShift storage unavailable or corrupt")
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    id: String,
    owner: String,
    path: PathBuf,
    at: u64,
    before: Option<String>,
    after_sha256: String,
    stage: StageProof,
    mode: Option<u32>,
    gid: Option<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    payload: String,
    mac: [u8; 32],
}

pub(super) struct Store {
    directory: OwnedFd,
    namespace: OwnedFd,
    owner: String,
    key: [u8; 32],
    limit: usize,
    project: bool,
}

fn private_dir(fd: &OwnedFd) -> io::Result<()> {
    let st = fs::fstat(fd)?;
    if st.st_uid != rustix::process::geteuid().as_raw() || st.st_mode & 0o7777 != 0o700 {
        return Err(fail());
    }
    Ok(())
}

fn child_dir(parent: &OwnedFd, name: &str) -> io::Result<OwnedFd> {
    match fs::mkdirat(parent, name, Mode::from_raw_mode(0o700)) {
        Ok(()) => fs::fsync(parent)?,
        Err(Errno::EXIST) => {}
        Err(e) => return Err(e.into()),
    }
    let fd = fs::openat2(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_SYMLINKS,
    )?;
    private_dir(&fd)?;
    if fs::fstat(parent)?.st_dev != fs::fstat(&fd)?.st_dev {
        return Err(fail());
    }
    Ok(fd)
}

fn open_private_record(dir: &OwnedFd, name: &str, limit: usize) -> io::Result<(File, usize)> {
    let fd = fs::openat2(
        dir,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_SYMLINKS,
    )?;
    let st = fs::fstat(&fd)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || st.st_nlink != 1
        || st.st_uid != rustix::process::geteuid().as_raw()
        || st.st_mode & 0o7777 != 0o600
        || st.st_size < 0
        || st.st_size as usize > limit
    {
        return Err(fail());
    }
    Ok((File::from(reopen_regular(fd, OFlags::RDONLY)?), st.st_size as usize))
}

fn read_private(dir: &OwnedFd, name: &str, limit: usize) -> io::Result<Vec<u8>> {
    let (file, size) = open_private_record(dir, name, limit)?;
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() != size {
        return Err(fail());
    }
    Ok(bytes)
}

// Interrupted private publication is never an approved checkpoint. Clean only
// recognized, private temporary inodes under the exclusively locked store.
fn recover_stages(directory: &OwnedFd) -> io::Result<()> {
    let mut staged = Vec::new();
    for (i, entry) in Dir::read_from(directory)?.enumerate() {
        if i > MAX_LIMIT + 8 {
            return Err(fail());
        }
        let entry = entry?;
        let name = entry.file_name().to_str().map_err(|_| fail())?;
        if name.strip_prefix(".mcp-publish-").is_some_and(valid_id) {
            let st = fs::statat(directory, name, AtFlags::SYMLINK_NOFOLLOW)?;
            if st.st_nlink != 1
                || st.st_uid != rustix::process::geteuid().as_raw()
                || st.st_mode & 0o7777 != 0o600
                || FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
            {
                return Err(fail());
            }
            staged.push(name.to_owned());
        }
    }
    if !staged.is_empty() {
        for name in staged {
            fs::unlinkat(directory, name, AtFlags::empty())?;
        }
        fs::fsync(directory)?;
    }
    Ok(())
}

impl Store {
    pub(super) fn open(config: &Path, owner: &str, limit: usize) -> Result<Self, MutationError> {
        Self::open_kind(config, owner, limit, false)
    }

    fn open_kind(
        config: &Path,
        owner: &str,
        limit: usize,
        project: bool,
    ) -> Result<Self, MutationError> {
        (|| {
            if !(1..=MAX_LIMIT).contains(&limit) {
                return Err(fail());
            }
            let parent = open_absolute_dir(config.parent().ok_or_else(fail)?)?;
            private_dir(&parent)?;
            let base = child_dir(&parent, "timeshift")?;
            let config_name = config.to_str().ok_or_else(fail)?;
            let namespace = child_dir(&base, &checksum(config_name))?;
            let owner_hash = checksum(owner);
            let name = if project {
                format!("project-{owner_hash}")
            } else {
                owner_hash
            };
            let directory = child_dir(&namespace, &name)?;
            fs::flock(&directory, FlockOperation::NonBlockingLockExclusive)?;
            recover_stages(&directory)?;
            let key = match read_private(&directory, "key", 32) {
                Ok(bytes) => bytes.try_into().map_err(|_| fail())?,
                Err(e) if e.raw_os_error() == Some(Errno::NOENT.raw_os_error()) => {
                    // Never silently replace a missing signing key.
                    if Dir::read_from(&directory)?.any(|entry| {
                        entry.map_or(true, |e| !matches!(e.file_name().to_bytes(), b"." | b".."))
                    }) {
                        return Err(fail());
                    }
                    if !project {
                        let archive_name = format!("archive-{name}");
                        match fs::statat(
                            &namespace,
                            archive_name.as_str(),
                            AtFlags::SYMLINK_NOFOLLOW,
                        ) {
                            Err(Errno::NOENT) => {}
                            _ => return Err(fail()),
                        }
                    }
                    let mut key = [0u8; 32];
                    getrandom::fill(&mut key).map_err(|_| fail())?;
                    publish_new(&directory, OsStr::new("key"), &key)?;
                    key
                }
                Err(e) => return Err(e),
            };
            Ok(Self {
                directory,
                namespace,
                owner: owner.to_owned(),
                key,
                limit,
                project,
            })
        })()
        .map_err(denied)
    }

    fn ids(&self) -> io::Result<Vec<String>> {
        Self::ids_in(&self.directory, self.project, MAX_LIMIT)
    }

    fn ids_in(directory: &OwnedFd, project: bool, max: usize) -> io::Result<Vec<String>> {
        let mut ids = Vec::new();
        for item in Dir::read_from(directory)? {
            let item = item?;
            let name = item.file_name().to_str().map_err(|_| fail())?;
            if matches!(name, "." | ".." | "key") {
                continue;
            }
            if project && matches!(name, "batches" | "reconstructions") {
                let fd = fs::openat2(
                    directory,
                    name,
                    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                    ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_SYMLINKS,
                )?;
                private_dir(&fd)?;
                continue;
            }
            let id = name
                .strip_suffix(".json")
                .filter(|s| valid_id(s))
                .ok_or_else(fail)?;
            ids.push(id.to_owned());
            if ids.len() > max {
                return Err(fail());
            }
        }
        Ok(ids)
    }

    // Keep archives beside the active directory. A previous reader can
    // continue using active history without treating this directory as a record.
    fn archive_directory(&self, create: bool) -> io::Result<Option<OwnedFd>> {
        let name = format!("archive-{}", checksum(&self.owner));
        if create {
            return child_dir(&self.namespace, &name).map(Some);
        }
        match fs::openat2(
            &self.namespace,
            name.as_str(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_SYMLINKS,
        ) {
            Ok(fd) => {
                private_dir(&fd)?;
                Ok(Some(fd))
            }
            Err(Errno::NOENT) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn load(&self, id: &str) -> io::Result<Checkpoint> {
        match self.load_in(&self.directory, id) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let archive = self.archive_directory(false)?.ok_or(error)?;
                self.load_in(&archive, id)
            }
            result => result,
        }
    }

    fn load_in(&self, directory: &OwnedFd, id: &str) -> io::Result<Checkpoint> {
        if !valid_id(id) {
            return Err(fail());
        }
        let bytes = read_private(directory, &format!("{id}.json"), MAX_RECORD)?;
        let envelope: Envelope = serde_json::from_slice(&bytes).map_err(|_| fail())?;
        let mac = crate::jobs::store::hmac(&self.key, envelope.payload.as_bytes());
        if mac
            .iter()
            .zip(envelope.mac)
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            != 0
        {
            return Err(fail());
        }
        let record: Checkpoint = serde_json::from_str(&envelope.payload).map_err(|_| fail())?;
        if record.owner != self.owner || record.id != id {
            return Err(fail());
        }
        Ok(record)
    }

    /// Make room without discarding history, while holding the existing
    /// per-owner lock. Only authenticated, non-pending records may move.
    /// No source pathname is opened: an absent old project is not a reason
    /// to hold its signed history in the hot window forever.
    pub(super) fn reserve_capacity(
        &self,
        sink: &AuditSink,
        mode: &str,
        at: u64,
    ) -> Result<(), MutationError> {
        let stats = fs::fstatvfs(&self.directory).map_err(|error| denied(error.into()))?;
        if !storage_available(
            stats.f_bavail,
            stats.f_frsize,
            stats.f_files,
            stats.f_favail,
        ) {
            return Err(Rejected(
                "TimeShift filesystem reserve reached; free storage without deleting history automatically",
            ));
        }
        let ids = self.ids().map_err(denied)?;
        if ids.len() < self.limit {
            return Ok(());
        }
        let needed = ids.len() - self.limit + 1;
        let pending = sink.pending_stages().map_err(denied)?;
        let mut eligible = Vec::with_capacity(ids.len());
        for id in ids {
            let record = self.load_in(&self.directory, &id).map_err(denied)?;
            if !pending
                .iter()
                .any(|(owner, proof)| owner == &self.owner && proof.name == record.stage.name)
            {
                eligible.push((record.at, id));
            }
        }
        if eligible.len() < needed {
            return Err(Rejected(
                "TimeShift has unresolved mutations; reconcile before archiving",
            ));
        }
        eligible.sort_unstable();
        let archive = self
            .archive_directory(true)
            .map_err(denied)?
            .ok_or(Rejected("TimeShift archive unavailable"))?;
        let archive_ids = Self::ids_in(&archive, false, MAX_FILE_ARCHIVE).map_err(denied)?;
        let stat = fs::fstat(&archive).map_err(|e| denied(e.into()))?;
        let identity = (stat.st_dev, stat.st_ino);
        let pressure = archive_ids.len().saturating_add(needed) > MAX_FILE_ARCHIVE;
        let due = pressure
            || EXPIRY_SWEEPS.lock().map_or(true, |sweeps| {
                !sweeps.iter().any(|(key, last)| {
                    *key == identity
                        && at
                            .checked_sub(*last)
                            .is_some_and(|age| age < EXPIRY_INTERVAL)
                })
            });
        let expired = if due {
            let expired =
                self.expire_archived(&archive, &archive_ids, &pending, sink, mode, at, needed)?;
            if let Ok(mut sweeps) = EXPIRY_SWEEPS.lock() {
                sweeps.retain(|(key, _)| *key != identity);
                if sweeps.len() >= 128 {
                    sweeps.remove(0);
                }
                sweeps.push((identity, at));
            }
            expired
        } else {
            0
        };
        let archived = archive_ids.len() - expired;
        if archived.saturating_add(needed) > MAX_FILE_ARCHIVE {
            return Err(Rejected(
                "TimeShift archive capacity reached; export and review retained history",
            ));
        }
        for (_, id) in eligible.into_iter().take(needed) {
            let tool = format!("rewind_auto_archive/{id}");
            sink.record_runtime_mode(&self.owner, &tool, mode, AuditPhase::Intent, at)
                .map_err(denied)?;
            let name = format!("{id}.json");
            fs::renameat_with(
                &self.directory,
                name.as_str(),
                &archive,
                name.as_str(),
                fs::RenameFlags::NOREPLACE,
            )
            .map_err(|error| denied(error.into()))?;
            #[cfg(feature = "test-hooks")]
            if std::env::var_os("VEYL_TEST_TIMESHIFT_ARCHIVE").as_deref()
                == Some(OsStr::new("after_rename"))
            {
                let _ = rustix::process::kill_process(
                    rustix::process::getpid(),
                    rustix::process::Signal::KILL,
                );
            }
            fs::fsync(&archive)
                .and_then(|()| fs::fsync(&self.directory))
                .map_err(|_| MutationError::Uncertain)?;
            sink.record_runtime_mode(&self.owner, &tool, mode, AuditPhase::Success, at)
                .map_err(|_| MutationError::Uncertain)?;
        }
        Ok(())
    }

    /// Lazy bounded expiry. Signed capture time is authoritative; mtime
    /// is only a conservative prefilter to avoid reading recent payloads.
    /// No path resolution, source mutation, or cross-owner deletion.
    #[allow(clippy::too_many_arguments)]
    fn expire_archived(
        &self,
        archive: &OwnedFd,
        ids: &[String],
        pending: &[(String, StageProof)],
        sink: &AuditSink,
        mode: &str,
        now: u64,
        needed: usize,
    ) -> Result<usize, MutationError> {
        let Some(cutoff) = now.checked_sub(ARCHIVE_TTL_SECONDS) else {
            return Ok(0);
        };
        let mut expired = 0;
        for id in ids {
            if expired >= EXPIRY_BATCH.max(needed) {
                break;
            }
            let name = format!("{id}.json");
            let stat = fs::statat(archive, name.as_str(), AtFlags::SYMLINK_NOFOLLOW)
                .map_err(|e| denied(e.into()))?;
            if u64::try_from(stat.st_mtime).map_or(true, |t| t > cutoff) {
                continue;
            }
            let record = self.load_in(archive, id).map_err(denied)?;
            if record.at > cutoff
                || pending
                    .iter()
                    .any(|(owner, proof)| owner == &self.owner && proof.name == record.stage.name)
            {
                continue;
            }
            let tool = format!("rewind_auto_expire/{id}");
            sink.record_runtime_mode(&self.owner, &tool, mode, AuditPhase::Intent, now)
                .map_err(denied)?;
            fs::unlinkat(archive, name.as_str(), AtFlags::empty()).map_err(|e| denied(e.into()))?;
            fs::fsync(archive).map_err(|_| MutationError::Uncertain)?;
            sink.record_runtime_mode(&self.owner, &tool, mode, AuditPhase::Success, now)
                .map_err(|_| MutationError::Uncertain)?;
            expired += 1;
        }
        Ok(expired)
    }

    pub(super) fn capture(
        &self,
        root: &MutationRoot,
        path: &str,
        at: u64,
        proof: &StageProof,
        original: Option<(&File, &Stat)>,
        updated: &str,
    ) -> Result<(), MutationError> {
        if self.ids().map_err(denied)?.len() >= self.limit {
            return Err(Rejected(
                "TimeShift active retention full; use rewind inventory and archive or clear an owned checkpoint",
            ));
        }
        let before = original
            .map(|(file, st)| {
                if st.st_nlink != 1
                    || st.st_uid != rustix::process::geteuid().as_raw()
                    || st.st_size < 0
                    || st.st_size as usize > MAX_TEXT_BYTES
                {
                    return Err(Rejected(
                        "TimeShift requires an owned singly-linked text file",
                    ));
                }
                let mut data = vec![0; st.st_size as usize];
                file.read_exact_at(&mut data, 0)
                    .map_err(|_| Rejected("Cannot capture original file"))?;
                String::from_utf8(data).map_err(|_| Rejected("Cannot capture non-UTF-8 file"))
            })
            .transpose()?;
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|_| Rejected("Cannot generate checkpoint ID"))?;
        let id = format!("{:032x}", u128::from_le_bytes(nonce));
        let record = Checkpoint {
            id: id.clone(),
            owner: self.owner.clone(),
            path: root.path().join(path),
            at,
            before,
            after_sha256: checksum(updated),
            stage: proof.clone(),
            mode: original.map(|(_, st)| st.st_mode),
            gid: original.map(|(_, st)| st.st_gid),
        };
        let payload =
            serde_json::to_string(&record).map_err(|_| Rejected("Cannot encode checkpoint"))?;
        let mac = crate::jobs::store::hmac(&self.key, payload.as_bytes());
        let bytes = serde_json::to_vec(&Envelope { payload, mac })
            .map_err(|_| Rejected("Cannot encode checkpoint"))?;
        if bytes.len() > MAX_RECORD {
            return Err(Rejected("Checkpoint exceeds storage limit"));
        }
        publish_new(&self.directory, OsStr::new(&format!("{id}.json")), &bytes).map_err(denied)
    }

    fn parent_matches(record: &Checkpoint, target: &Target<'_>) -> bool {
        let Ok(parent) = fs::fstat(&target.directory) else {
            return false;
        };
        match &record.stage.fs {
            Some(expected_fs @ DurableFs::Persistent { .. }) => {
                DurableFs::probe(&target.directory, &parent).is_ok_and(|fs| &fs == expected_fs)
                    && parent.st_ino == record.stage.directory[1]
            }
            _ => [parent.st_dev, parent.st_ino] == record.stage.directory,
        }
    }

    fn matches(record: &Checkpoint, target: &Target<'_>, stat: &Stat, current: &str) -> bool {
        let Ok(parent) = fs::fstat(&target.directory) else {
            return false;
        };
        let file_matches = match &record.stage.fs {
            Some(DurableFs::Persistent { .. }) => {
                stat.st_dev == parent.st_dev && stat.st_ino == record.stage.file[1]
            }
            _ => [stat.st_dev, stat.st_ino] == record.stage.file,
        };
        Self::parent_matches(record, target)
            && file_matches
            && stat.st_nlink == 1
            && stat.st_uid == record.stage.uid
            && record.mode.is_none_or(|mode| mode == stat.st_mode)
            && record.gid.is_none_or(|gid| gid == stat.st_gid)
            && birth_time(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
                .is_ok_and(|t| t == record.stage.created)
            && checksum(current) == record.after_sha256
    }

    pub(super) fn history(
        &self,
        root: &MutationRoot,
        path: &str,
        args: &serde_json::Map<String, Value>,
    ) -> Result<Value, MutationError> {
        let action = args.get("action").and_then(Value::as_str);
        let inventory = action == Some("inventory");
        let scope = if inventory {
            if args.keys().any(|key| key != "action" && key != "path") {
                return Err(Rejected("Unexpected inventory argument"));
            }
            Some(root.inventory_scope(path)?)
        } else {
            None
        };
        let absolute = root.path().join(path);
        match action {
            Some("list" | "status" | "inventory")
                if inventory
                    || args.keys().all(|key| {
                        matches!(key.as_str(), "action" | "path" | "limit" | "cursor")
                    }) =>
            {
                let limit = match args.get("limit") {
                    None => HISTORY_PAGE,
                    Some(value) => value
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .filter(|n| (1..=HISTORY_PAGE).contains(n))
                        .ok_or(Rejected("History page limit must be 1..=256"))?,
                };
                let cursor = match args.get("cursor") {
                    None => None,
                    Some(value) => Some(
                        value
                            .as_str()
                            .filter(|id| valid_id(id))
                            .ok_or(Rejected("Invalid history cursor"))?,
                    ),
                };
                let file = if inventory {
                    None
                } else {
                    Some(root.target(path)?)
                };
                if let Some(target) = &file {
                    target.metadata()?;
                }
                let filter = scope
                    .as_ref()
                    .map(|scope| root.path().join(scope.relative()));
                let ids = self.ids().map_err(denied)?;
                let archive = self.archive_directory(false).map_err(denied)?;
                let archived = archive
                    .as_ref()
                    .map(|dir| Self::ids_in(dir, false, MAX_FILE_ARCHIVE))
                    .transpose()
                    .map_err(denied)?
                    .unwrap_or_default();
                let mut records = Vec::new();
                for (directory, ids, is_archived) in [
                    (Some(&self.directory), ids.as_slice(), false),
                    (archive.as_ref(), archived.as_slice(), true),
                ] {
                    if inventory && is_archived {
                        continue;
                    }
                    let Some(directory) = directory else { continue };
                    for id in ids {
                        let r = self.load_in(directory, id).map_err(denied)?;
                        if filter
                            .as_ref()
                            .map_or_else(|| r.path == absolute, |prefix| r.path.starts_with(prefix))
                        {
                            let mut value = json!({"checkpoint":r.id,"unix_seconds":r.at,
                                "before_sha256":r.before.as_deref().map(checksum),"after_sha256":r.after_sha256,
                                "created_file":r.before.is_none(),"archived":is_archived});
                            if inventory {
                                value["path"] = json!(r.path);
                            }
                            records.push(value);
                        }
                    }
                }
                if let Some(scope) = scope {
                    scope.check(root)?;
                }
                if let Some(target) = &file {
                    target.check_directory()?;
                }
                records.sort_by(|a, b| {
                    b["unix_seconds"]
                        .as_u64()
                        .cmp(&a["unix_seconds"].as_u64())
                        .then_with(|| b["checkpoint"].as_str().cmp(&a["checkpoint"].as_str()))
                });
                if let Some(cursor) = cursor {
                    let index = records
                        .iter()
                        .position(|r| r["checkpoint"].as_str() == Some(cursor))
                        .ok_or(Rejected("History cursor unavailable; restart listing"))?;
                    records.drain(..=index);
                }
                let more = records.len() > limit;
                records.truncate(limit);
                let next = more
                    .then(|| {
                        records
                            .last()
                            .and_then(|r| r["checkpoint"].as_str())
                            .map(str::to_owned)
                    })
                    .flatten();
                let mut result = json!({"checkpoints":records,"retained":ids.len(),"limit":self.limit,
                    "archived":archived.len(),"archive_limit":MAX_FILE_ARCHIVE,"archive_ttl_seconds":ARCHIVE_TTL_SECONDS,"coverage":"native UTF-8 file mutations"});
                if let Some(next) = next {
                    result["next_cursor"] = json!(next);
                }
                Ok(result)
            }
            Some("preview") if args.len() == 3 => {
                let target = root.target(path)?;
                let id = args
                    .get("checkpoint")
                    .and_then(Value::as_str)
                    .ok_or(Rejected("Checkpoint ID required"))?;
                let r = self.load(id).map_err(denied)?;
                if r.path != absolute {
                    return Err(Rejected("Checkpoint outside requested path"));
                }
                let stat = target
                    .metadata()?
                    .ok_or(Rejected("Current target missing"))?;
                if stat.st_nlink != 1
                    || stat.st_uid != rustix::process::geteuid().as_raw()
                    || !Self::parent_matches(&r, &target)
                {
                    return Err(Rejected("Checkpoint target identity or access changed"));
                }
                let file = target.open_existing(&stat)?;
                let current = read_text(&file, &stat)?;
                let mut guard = None;
                if r.before.is_some() {
                    for id in self.ids().map_err(denied)? {
                        let candidate = self.load(&id).map_err(denied)?;
                        if candidate.path == absolute
                            && Self::matches(&candidate, &target, &stat, &current)
                        {
                            guard = Some(candidate.id);
                            break;
                        }
                    }
                }
                if guard.is_none()
                    && r.before.is_some()
                    && let Some(archive) = self.archive_directory(false).map_err(denied)?
                {
                    for id in Self::ids_in(&archive, false, MAX_FILE_ARCHIVE).map_err(denied)? {
                        let candidate = self.load_in(&archive, &id).map_err(denied)?;
                        if candidate.path == absolute
                            && Self::matches(&candidate, &target, &stat, &current)
                        {
                            guard = Some(candidate.id);
                            break;
                        }
                    }
                }
                let diff = r
                    .before
                    .as_deref()
                    .map(|prior| changed_region(&current, prior).to_json());
                Ok(
                    json!({"checkpoint":r.id,"before":r.before,"current":current,
                    "diff":diff,"current_checkpoint":guard,"after_sha256":r.after_sha256,
                    "restorable":guard.is_some(),"created_file":r.before.is_none()}),
                )
            }
            _ => Err(Rejected("Invalid TimeShift history arguments")),
        }
    }

    pub(super) fn clear(
        &self,
        root: &MutationRoot,
        path: &str,
        id: &str,
        archive: bool,
        sink: &mcp_gateway::security::audit::AuditSink,
    ) -> Result<Value, MutationError> {
        let _target = root.target(path)?;
        let (record, archived) = match self.load_in(&self.directory, id) {
            Ok(record) => (record, None),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let directory = self
                    .archive_directory(false)
                    .map_err(denied)?
                    .ok_or_else(|| denied(error))?;
                let record = self.load_in(&directory, id).map_err(denied)?;
                (record, Some(directory))
            }
            Err(error) => return Err(denied(error)),
        };
        if record.path != root.path().join(path) {
            return Err(Rejected("Checkpoint outside requested path"));
        }
        let name = format!("{id}.json");
        if archive {
            let directory = match archived {
                Some(directory) => directory,
                None => {
                    let pending = sink.pending_stages().map_err(denied)?;
                    if pending.iter().any(|(owner, proof)| {
                        owner == &self.owner && proof.name == record.stage.name
                    }) {
                        return Err(Rejected(
                            "Resolve the interrupted mutation before archiving its checkpoint",
                        ));
                    }
                    let directory = self
                        .archive_directory(true)
                        .map_err(denied)?
                        .ok_or(Rejected("TimeShift archive unavailable"))?;
                    if Self::ids_in(&directory, false, MAX_FILE_ARCHIVE)
                        .map_err(denied)?
                        .len()
                        >= MAX_FILE_ARCHIVE
                    {
                        return Err(Rejected(
                            "TimeShift archive full; inspect or explicitly clear an archived checkpoint",
                        ));
                    }
                    fs::renameat_with(
                        &self.directory,
                        name.as_str(),
                        &directory,
                        name.as_str(),
                        fs::RenameFlags::NOREPLACE,
                    )
                    .map_err(|error| denied(error.into()))?;
                    #[cfg(feature = "test-hooks")]
                    if std::env::var_os("VEYL_TEST_TIMESHIFT_ARCHIVE").as_deref()
                        == Some(OsStr::new("after_rename"))
                    {
                        let _ = rustix::process::kill_process(
                            rustix::process::getpid(),
                            rustix::process::Signal::KILL,
                        );
                    }
                    directory
                }
            };
            fs::fsync(&directory)
                .and_then(|()| fs::fsync(&self.directory))
                .map_err(|_| MutationError::Uncertain)?;
            return Ok(json!({"archived":id}));
        }
        let directory = archived.as_ref().unwrap_or(&self.directory);
        fs::unlinkat(directory, name.as_str(), AtFlags::empty()).map_err(|e| denied(e.into()))?;
        fs::fsync(directory).map_err(|_| MutationError::Uncertain)?;
        Ok(json!({"cleared":id}))
    }

    pub(super) fn restore(
        &self,
        root: &MutationRoot,
        path: &str,
        id: &str,
        current_checkpoint: Option<&str>,
        stage: &mut RecordStage<'_>,
    ) -> Result<String, MutationError> {
        let r = self.load(id).map_err(denied)?;
        if r.path != root.path().join(path) {
            return Err(Rejected("Checkpoint outside requested path"));
        }
        let before = r.before.as_deref().ok_or(Rejected(
            "Creation checkpoints are inspection-only; deletion is not supported",
        ))?;
        let target = root.target(path)?;
        let stat = target
            .metadata()?
            .ok_or(Rejected("Current target missing"))?;
        let file = target.open_existing(&stat)?;
        let current = read_text(&file, &stat)?;
        let guard = self
            .load(current_checkpoint.unwrap_or(id))
            .map_err(denied)?;
        if guard.path != r.path
            || !Self::parent_matches(&r, &target)
            || !Self::matches(&guard, &target, &stat, &current)
        {
            return Err(Rejected(
                "TimeShift conflict: current file no longer matches checkpoint",
            ));
        }
        write::publish(&target, Some((&file, &stat)), before, stage)?;
        Ok(checksum(before))
    }
}

fn storage_available(blocks: u64, fragment: u64, files: u64, free_files: u64) -> bool {
    blocks
        .checked_mul(fragment)
        .is_some_and(|available| available >= FREE_RESERVE + WRITE_HEADROOM + MAX_RECORD as u64)
        && (files == 0 || free_files >= 16)
}

#[cfg(test)]
mod rollover_tests {
    use super::*;
    #[test]
    fn storage_reserve_rejects_overflow_and_low_inodes() {
        let min = FREE_RESERVE + WRITE_HEADROOM + MAX_RECORD as u64;
        assert!(storage_available(min, 1, 0, 0));
        assert!(!storage_available(min - 1, 1, 0, 0));
        assert!(!storage_available(u64::MAX, 2, 0, 0));
        assert!(!storage_available(min, 1, 100, 15));
        assert!(storage_available(min, 1, 100, 16));
    }
}
