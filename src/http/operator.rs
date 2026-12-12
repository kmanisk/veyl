//! Trusted local policy storage and explicitly approved filesystem scopes.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use mcp_gateway::security::audit::{AuditPhase, AuditSink};
use mcp_gateway::security::linux_fs::{open_operator_dir, reopen_regular};
use mcp_gateway::security::policy::ExecutionMode;
use rustix::fd::OwnedFd;
use rustix::fs::{self, AtFlags, FileType, FlockOperation, Mode as FileMode, OFlags};
use serde::Deserialize;
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use super::admission::{
    ConfigStamp, Configuration, parse_clients, read_config, read_config_version,
};

const PRIVATE: FileMode = FileMode::RUSR.union(FileMode::WUSR);
const CREATE: OFlags = OFlags::WRONLY
    .union(OFlags::CREATE)
    .union(OFlags::EXCL)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

// Test-only interruption points. Never compiled into shipped release builds.
#[cfg(feature = "test-hooks")]
pub(crate) fn pause_upstream_policy_edit(marker: &str, phase: &str) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;

    if !(marker.starts_with("upstream:") || marker.starts_with("marketplace:") || marker.starts_with("managed-skill:"))
        || std::env::var("VEYL_TEST_UPSTREAM_POLICY_PHASE")
            .ok()
            .as_deref()
            != Some(phase)
    {
        return Ok(());
    }
    let path = std::env::var_os("VEYL_TEST_UPSTREAM_POLICY_MARKER")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing crash marker"))?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(phase.as_bytes())?;
    file.sync_all()?;
    std::thread::sleep(std::time::Duration::from_secs(30));
    Ok(())
}

#[derive(Copy, Clone, Eq, PartialEq)]
pub(crate) enum Mode {
    Standard,
    ScopedYolo,
    BroadYolo,
    Full,
    NativeYolo,
    Disabled,
}

impl Mode {
    pub(crate) fn from_entry(entry: &Value, version: Option<u64>) -> Result<Self, String> {
        match entry.get("mode") {
            None => Ok(Self::Standard),
            Some(value) => match value.as_str() {
                Some("standard") => Ok(Self::Standard),
                Some("yolo") if version == Some(4) => Ok(Self::NativeYolo),
                Some("yolo") if entry.get("disabled").is_some() => Ok(Self::BroadYolo),
                Some("yolo") => Ok(Self::ScopedYolo),
                Some("broad_yolo") => Ok(Self::BroadYolo),
                Some("full") => Ok(Self::Full),
                Some("disabled") => Ok(Self::Disabled),
                _ => Err("Invalid client authorization mode".into()),
            },
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::ScopedYolo => "yolo",
            Self::BroadYolo => "broad_yolo",
            Self::Full => "full",
            Self::NativeYolo => "native_yolo",
            Self::Disabled => "disabled",
        }
    }
}

impl From<Mode> for ExecutionMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Standard | Mode::ScopedYolo | Mode::BroadYolo => Self::Standard,
            Mode::Full | Mode::NativeYolo => Self::Yolo,
            Mode::Disabled => Self::Disabled,
        }
    }
}

pub(super) struct PolicyCache {
    path: PathBuf,
    parent: PathBuf,
    file_name: OsString,
    lock_name: OsString,
    pending_name: OsString,
    snapshot: Mutex<CachedPolicy>,
}

pub(crate) fn require_completed_legacy_jobs(settings: &Configuration) -> Result<(), String> {
    if let Some((state, _)) = &settings.jobs
        && crate::jobs::has_unconfined_jobs(state)
            .map_err(|_| "Cannot verify legacy job state before enabling managed policy")?
    {
        return Err("Wait for legacy jobs to finish before enabling managed policy".into());
    }
    Ok(())
}

pub(crate) fn verify_approvals(settings: &Configuration) -> Result<(), String> {
    verify_approvals_except(settings, None)
}

pub(crate) fn verify_approvals_except(
    settings: &Configuration,
    skip: Option<&str>,
) -> Result<(), String> {
    let expected: Vec<_> = settings
        .clients
        .iter()
        .filter(|client| Some(client.id.as_str()) != skip)
        .filter_map(|client| {
            client.yolo_revision.as_deref().map(|revision| {
                (
                    client.id.as_str(),
                    revision,
                    client.approval_mode.unwrap_or("disabled"),
                )
            })
        })
        .collect();
    let Some(audit) = settings.audit_log.as_deref() else {
        return if expected.is_empty() {
            Ok(())
        } else {
            Err("Managed YOLO requires a private audit ledger".into())
        };
    };
    let mut head = audit.as_os_str().to_os_string();
    head.push(".head");
    if expected.is_empty()
        && !Path::new(&head)
            .try_exists()
            .map_err(|_| "Cannot inspect audit checkpoint")?
    {
        return Ok(());
    }
    let schema_four = settings.policy_version == Some(4);
    let activation: Vec<_> = if schema_four {
        settings
            .clients
            .iter()
            .filter(|client| Some(client.id.as_str()) != skip)
            .map(|client| (client.id.as_str(), client.is_disabled()))
            .collect()
    } else {
        Vec::new()
    };
    AuditSink::verify_client_policy(audit, &expected, &activation, schema_four)
        .map_err(|error| format!("Cannot verify durable client authorization: {error}"))
}

pub(crate) fn revision() -> io::Result<String> {
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|_| io::Error::other("secure randomness unavailable"))?;
    Ok(format!("{:032x}", u128::from_ne_bytes(nonce)))
}

struct CachedPolicy {
    bytes: Vec<u8>,
    stamp: ConfigStamp,
    settings: Arc<Configuration>,
}

impl PolicyCache {
    pub(super) fn open(path: &Path) -> Result<(Self, Arc<Configuration>), String> {
        let policy = PolicyFile::lock(path, false)?;
        let (bytes, stamp) = policy.admitted_snapshot()?;
        let settings = Arc::new(parse_clients(path, &bytes)?);
        let parent = path
            .parent()
            .ok_or("Private authorization storage unavailable")?
            .to_owned();
        let file_name = path
            .file_name()
            .ok_or("Private authorization storage unavailable")?
            .to_owned();
        let lock_name = companion(&file_name, ".policy-lock");
        let pending_name = companion(&file_name, ".policy-pending");
        Ok((
            Self {
                path: path.to_owned(),
                parent,
                file_name,
                lock_name,
                pending_name,
                snapshot: Mutex::new(CachedPolicy {
                    bytes,
                    stamp,
                    settings: settings.clone(),
                }),
            },
            settings,
        ))
    }

    /// Non-blocking cache check for uncontended read-only fast paths.
    /// Returns `None` when the policy lock is contended, policy changed, or
    /// recovery is needed so callers fall back to blocking `read()`.
    pub(super) fn try_read_fast(&self) -> Option<Arc<Configuration>> {
        let (directory, _lock) =
            PolicyFile::acquire_lock(&self.parent, &self.lock_name, false, true).ok()?;
        let stamp =
            PolicyFile::check_admitted_stamp(&directory, &self.file_name, &self.pending_name)
                .ok()?;
        let snapshot = self.snapshot.lock().ok()?;
        (snapshot.stamp == stamp).then(|| Arc::clone(&snapshot.settings))
    }

    pub(super) fn read(&self) -> Result<(PolicyFile, Arc<Configuration>), String> {
        let policy = PolicyFile::lock(&self.path, false)?;
        let stamp = policy.admitted_stamp()?;
        {
            let snapshot = self
                .snapshot
                .lock()
                .map_err(|_| "Policy cache unavailable")?;
            if snapshot.stamp == stamp {
                return Ok((policy, snapshot.settings.clone()));
            }
        }
        let (bytes, stamp) = policy.admitted_snapshot()?;
        let mut snapshot = self
            .snapshot
            .lock()
            .map_err(|_| "Policy cache unavailable")?;
        if snapshot.stamp != stamp || snapshot.bytes != bytes {
            let settings = parse_clients(&self.path, &bytes)?;
            if settings.runtime_settings != snapshot.settings.runtime_settings
                || snapshot.settings.managed && !settings.managed
            {
                return Err("Security-sensitive runtime settings changed; restart required".into());
            }
            if settings.managed && !snapshot.settings.managed {
                require_completed_legacy_jobs(&settings)?;
            }
            verify_approvals(&settings)?;
            *snapshot = CachedPolicy {
                bytes,
                stamp,
                settings: Arc::new(settings),
            };
        }
        Ok((policy, snapshot.settings.clone()))
    }

    pub(super) fn accept_reauthorized_oauth_scopes(
        &self,
        policy: &PolicyFile,
    ) -> Result<(), String> {
        let (bytes, stamp) = policy.admitted_snapshot()?;
        let settings = parse_clients(&self.path, &bytes)?;
        let mut snapshot = self
            .snapshot
            .lock()
            .map_err(|_| "Policy cache unavailable")?;
        if settings.managed != snapshot.settings.managed {
            return Err("Security-sensitive runtime settings changed; restart required".into());
        }
        verify_approvals(&settings)?;
        *snapshot = CachedPolicy {
            bytes,
            stamp,
            settings: Arc::new(settings),
        };
        Ok(())
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

/// Serializes local writers and snapshots used for request admission. The
/// marker survives a crash, so an incompletely audited grant stays unusable.
pub(crate) struct PolicyFile {
    path: PathBuf,
    directory: OwnedFd,
    _lock: OwnedFd,
    pending: OsString,
}

impl PolicyFile {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn lock(path: &Path, exclusive: bool) -> Result<Self, String> {
        Self::open(path, exclusive, false)
            .map_err(|_| "Private authorization storage unavailable".into())
    }

    pub(crate) fn try_read(path: &Path) -> io::Result<Self> {
        Self::open(path, false, true)
    }

    pub(crate) fn try_admit(path: &Path) -> io::Result<Self> {
        let guard = Self::try_read(path)?;
        if guard.pending_client().map_err(|_| invalid())?.is_some() {
            return Err(invalid());
        }
        Ok(guard)
    }

    /// Wait briefly on transient exclusive locks held by local operator CLI
    /// commands while still failing closed immediately on pending mutations.
    pub(crate) fn admit_bounded(path: &Path, wait: std::time::Duration) -> io::Result<Self> {
        let deadline = std::time::Instant::now() + wait;
        loop {
            match Self::try_admit(path) {
                Err(err)
                    if err.kind() == io::ErrorKind::WouldBlock
                        && std::time::Instant::now() < deadline =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                other => return other,
            }
        }
    }

    pub(crate) fn input_snapshot(path: &Path, digest: &[u8; 32]) -> io::Result<Self> {
        use sha2::{Digest, Sha256};
        use subtle::ConstantTimeEq;

        let guard = Self::open(path, false, true)?;
        let (bytes, _) = guard.admitted_snapshot().map_err(|_| invalid())?;
        if !bool::from(Sha256::digest(bytes).as_slice().ct_eq(digest)) {
            return Err(invalid());
        }
        Ok(guard)
    }

    fn acquire_lock(
        parent: &Path,
        lock_name: &OsStr,
        exclusive: bool,
        nonblocking: bool,
    ) -> io::Result<(OwnedFd, OwnedFd)> {
        let directory = open_operator_dir(parent)?;
        let meta = fs::fstat(&directory)?;
        if meta.st_uid != rustix::process::geteuid().as_raw() || meta.st_mode & 0o7022 != 0 {
            return Err(invalid());
        }
        let lock = match open_private(&directory, lock_name) {
            Ok(lock) => lock,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::openat(&directory, lock_name, CREATE, PRIVATE) {
                    Ok(lock) => {
                        fs::fsync(&lock)?;
                        fs::fsync(&directory)?;
                        lock
                    }
                    Err(rustix::io::Errno::EXIST) => open_private(&directory, lock_name)?,
                    Err(error) => return Err(error.into()),
                }
            }
            Err(error) => return Err(error),
        };
        fs::flock(
            &lock,
            if exclusive {
                FlockOperation::LockExclusive
            } else if nonblocking {
                FlockOperation::NonBlockingLockShared
            } else {
                FlockOperation::LockShared
            },
        )?;
        let name_now = fs::statat(&directory, lock_name, AtFlags::SYMLINK_NOFOLLOW)?;
        let lock_meta = fs::fstat(&lock)?;
        let current = fs::fstat(open_operator_dir(parent)?)?;
        if (name_now.st_dev, name_now.st_ino) != (lock_meta.st_dev, lock_meta.st_ino)
            || (current.st_dev, current.st_ino) != (meta.st_dev, meta.st_ino)
        {
            return Err(invalid());
        }
        Ok((directory, lock))
    }

    fn check_admitted_stamp(
        directory: &OwnedFd,
        file_name: &OsStr,
        pending: &OsStr,
    ) -> Result<ConfigStamp, String> {
        match fs::statat(directory, pending, AtFlags::SYMLINK_NOFOLLOW) {
            Err(rustix::io::Errno::NOENT) => {}
            _ => return Err("Interrupted policy update requires local operator recovery".into()),
        }
        let meta = fs::statat(directory, file_name, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|_| "credential config unavailable")?;
        if FileType::from_raw_mode(meta.st_mode) != FileType::RegularFile
            || meta.st_mode & 0o7177 != 0
            || meta.st_uid != rustix::process::geteuid().as_raw()
            || meta.st_nlink != 1
        {
            return Err("credential config must be private and owned by the gateway user".into());
        }
        Ok(ConfigStamp::from_stat(&meta))
    }

    fn open(path: &Path, exclusive: bool, nonblocking: bool) -> io::Result<Self> {
        if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
            return Err(invalid());
        }
        let parent = path.parent().ok_or_else(invalid)?;
        let name = path.file_name().ok_or_else(invalid)?;
        let lock_name = companion(name, ".policy-lock");
        let (directory, lock) = Self::acquire_lock(parent, &lock_name, exclusive, nonblocking)?;

        Ok(Self {
            path: path.to_owned(),
            directory,
            _lock: lock,
            pending: companion(name, ".policy-pending"),
        })
    }

    /// Read-only snapshot for dry runs. Atomic policy publication is still
    /// checked, and the caller must reacquire the transaction lock to mutate.
    pub(crate) fn preview(path: &Path) -> Result<Configuration, String> {
        let directory = open_operator_dir(path.parent().ok_or("Invalid configuration path")?)
            .map_err(|_| "Cannot open private configuration directory")?;
        let pending = companion(
            path.file_name().ok_or("Invalid configuration path")?,
            ".policy-pending",
        );
        let check = || match fs::statat(&directory, &pending, AtFlags::SYMLINK_NOFOLLOW) {
            Err(rustix::io::Errno::NOENT) => Ok(()),
            _ => Err("Interrupted or active policy update requires local operator review"),
        };
        check()?;
        let settings = parse_clients(path, &read_config(path)?)?;
        check()?;
        Ok(settings)
    }

    pub(crate) fn snapshot(&self) -> Result<Configuration, String> {
        let (bytes, _) = self.admitted_snapshot()?;
        parse_clients(&self.path, &bytes)
    }

    fn admitted_stamp(&self) -> Result<ConfigStamp, String> {
        let name = self.path.file_name().ok_or("invalid credential path")?;
        Self::check_admitted_stamp(&self.directory, name, &self.pending)
    }

    fn admitted_snapshot(&self) -> Result<(Vec<u8>, ConfigStamp), String> {
        if self.pending_client()?.is_some() {
            return Err("Interrupted policy update requires local operator recovery".into());
        }
        read_config_version(&self.path)
    }

    pub(crate) fn bytes(&self) -> Result<Vec<u8>, String> {
        read_config(&self.path)
    }

    pub(crate) fn pending_client(&self) -> Result<Option<String>, String> {
        match open_private(&self.directory, &self.pending) {
            Ok(file) => {
                let mut value = String::new();
                File::from(file)
                    .take(129)
                    .read_to_string(&mut value)
                    .map_err(|_| "Invalid authorization transaction marker")?;
                if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
                    return Err("Invalid authorization transaction marker".into());
                }
                Ok(Some(value))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("Invalid authorization transaction marker".into()),
        }
    }

    fn generation_name(&self) -> OsString {
        companion(
            self.path.file_name().unwrap_or_default(),
            ".policy-generation",
        )
    }

    pub(crate) fn authorization_generation(&self) -> Result<Option<String>, String> {
        match open_private(&self.directory, &self.generation_name()) {
            Ok(file) => {
                let mut value = String::new();
                File::from(file)
                    .take(33)
                    .read_to_string(&mut value)
                    .map_err(|_| "Invalid policy generation")?;
                if value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err("Invalid policy generation".into());
                }
                Ok(Some(value))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("Invalid policy generation".into()),
        }
    }

    pub(crate) fn publish_authorization_generation(&self, generation: &str) -> io::Result<()> {
        self.write_named(&self.generation_name(), generation.as_bytes())
    }

    pub(crate) fn begin(&self, client: &str) -> io::Result<()> {
        self.write_named(&self.pending, client.as_bytes())
    }

    pub(crate) fn replace(&self, bytes: &[u8]) -> io::Result<()> {
        self.write_named(self.path.file_name().ok_or_else(invalid)?, bytes)
    }

    /// Outbound OAuth secrets remain separate from policy and its generation.
    /// Caller holds the exclusive policy lock and has verified the old value.
    pub(crate) fn replace_upstream_oauth(&self, name: &OsStr, bytes: &[u8]) -> io::Result<()> {
        let raw = name.as_encoded_bytes();
        if !raw.starts_with(b".mcp-upstream-")
            || raw.contains(&b'/')
            || raw.len() > 160
            || bytes.len() > 65_536
        {
            return Err(invalid());
        }
        self.write_named(name, bytes)
    }

    /// Serialize explicit local outbound OAuth operations without holding the
    /// policy lease while the operator or remote peer is responding.
    pub(crate) fn lock_upstream_oauth(&self) -> Result<OwnedFd, String> {
        use sha2::{Digest, Sha256};
        let name = self.path.file_name().ok_or("Invalid configuration path")?;
        let lock_name = format!(
            ".mcp-upstream-rotation-{:x}.lock",
            Sha256::digest(name.as_encoded_bytes())
        );
        let open = || -> io::Result<OwnedFd> {
            let lock = match fs::openat(&self.directory, &lock_name, CREATE, PRIVATE) {
                Ok(lock) => {
                    fs::fsync(&lock)?;
                    fs::fsync(&self.directory)?;
                    lock
                }
                Err(rustix::io::Errno::EXIST) => {
                    open_private(&self.directory, OsStr::new(&lock_name))?
                }
                Err(error) => return Err(error.into()),
            };
            fs::flock(&lock, FlockOperation::NonBlockingLockExclusive)?;
            let meta = fs::fstat(&lock)?;
            let named = fs::statat(&self.directory, &lock_name, AtFlags::SYMLINK_NOFOLLOW)?;
            if (meta.st_dev, meta.st_ino) != (named.st_dev, named.st_ino)
                || FileType::from_raw_mode(meta.st_mode) != FileType::RegularFile
                || meta.st_uid != rustix::process::geteuid().as_raw()
                || meta.st_mode & 0o7777 != 0o600
                || meta.st_nlink != 1
            {
                return Err(invalid());
            }
            Ok(lock)
        };
        open().map_err(|_| "Outbound OAuth operation already active or unsafe lock storage".into())
    }

    fn write_named(&self, name: &OsStr, bytes: &[u8]) -> io::Result<()> {
        let temporary = format!(".mcp-policy-{}", revision()?);
        let mut file = File::from(fs::openat(&self.directory, &temporary, CREATE, PRIVATE)?);
        let result = (|| {
            file.write_all(bytes)?;
            file.sync_all()?;
            fs::renameat(&self.directory, &temporary, &self.directory, name)?;
            Ok(fs::fsync(&self.directory)?)
        })();
        if result.is_err() {
            let _ = fs::unlinkat(&self.directory, &temporary, AtFlags::empty());
        }
        result
    }

    /// Publish an audited configuration edit with admission closed until both writes succeed.
    pub(crate) fn commit_edit(
        &self,
        document: &Value,
        marker: &str,
        record: impl Fn(AuditPhase) -> io::Result<()>,
    ) -> Result<(), String> {
        let pending = self.pending_client()?;
        if pending.as_deref().is_some_and(|prior| prior != marker) {
            return Err("Repeat the original local command to recover interrupted policy".into());
        }
        let mut candidate =
            serde_json::to_vec_pretty(document).map_err(|_| "Cannot encode policy")?;
        candidate.push(b'\n');
        if candidate.len() > 65_536 {
            return Err("Credential configuration exceeds size limit".into());
        }
        parse_clients(&self.path, &candidate)?;
        record(AuditPhase::Intent).map_err(|_| "Cannot persist authorization intent")?;
        if pending.is_none() {
            self.begin(marker)
                .map_err(|_| "Cannot persist policy transaction marker")?;
        }
        #[cfg(feature = "test-hooks")]
        pause_upstream_policy_edit(marker, "before_publish")
            .map_err(|_| "Cannot publish policy crash-test marker")?;
        if self.replace(&candidate).is_err() {
            let _ = record(AuditPhase::Uncertain);
            return Err("Policy update requires local command recovery".into());
        }
        #[cfg(feature = "test-hooks")]
        pause_upstream_policy_edit(marker, "after_publish")
            .map_err(|_| "Cannot publish policy crash-test marker")?;
        record(AuditPhase::Success).map_err(|_| "Policy update requires local command recovery")?;
        #[cfg(feature = "test-hooks")]
        pause_upstream_policy_edit(marker, "after_audit")
            .map_err(|_| "Cannot publish policy crash-test marker")?;
        self.finish()
            .map_err(|_| "Policy update requires local command recovery")?;
        Ok(())
    }

    pub(crate) fn read_serve_receipt(path: &Path) -> Result<Option<Vec<u8>>, String> {
        let directory = open_operator_dir(path.parent().ok_or("Invalid configuration path")?)
            .map_err(|_| "Cannot open private configuration directory")?;
        let name = companion(
            path.file_name().ok_or("Invalid configuration path")?,
            ".serve-receipt",
        );
        match open_private(&directory, &name) {
            Ok(file) => {
                let mut bytes = Vec::new();
                File::from(file)
                    .take(2049)
                    .read_to_end(&mut bytes)
                    .map_err(|_| "Cannot read Serve receipt")?;
                if bytes.len() > 2048 {
                    return Err("Invalid Serve receipt size".into());
                }
                Ok(Some(bytes))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("Unsafe Serve receipt".into()),
        }
    }

    pub(crate) fn write_serve_receipt(&self, bytes: &[u8]) -> Result<(), String> {
        let name = companion(self.path.file_name().unwrap_or_default(), ".serve-receipt");
        self.write_named(&name, bytes)
            .map_err(|_| "Cannot persist Serve receipt".into())
    }

    pub(crate) fn remove_serve_receipt(&self) -> Result<(), String> {
        let name = companion(self.path.file_name().unwrap_or_default(), ".serve-receipt");
        fs::unlinkat(&self.directory, name, AtFlags::empty())
            .and_then(|()| fs::fsync(&self.directory))
            .map_err(|_| "Cannot remove Serve receipt".into())
    }

    fn workspace_request_name(&self) -> OsString {
        companion(self.path.file_name().unwrap_or_default(), ".workspace-request")
    }

    pub(crate) fn read_workspace_request(&self) -> Result<Option<Vec<u8>>, String> {
        match open_private(&self.directory, &self.workspace_request_name()) {
            Ok(file) => {
                let mut bytes = Vec::new();
                File::from(file).take(8193).read_to_end(&mut bytes)
                    .map_err(|_| "Cannot read workspace request")?;
                if bytes.len() > 8192 {
                    return Err("Workspace request too large".into());
                }
                Ok(Some(bytes))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("Unsafe workspace request storage".into()),
        }
    }

    pub(crate) fn write_workspace_request(&self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() > 8192 {
            return Err("Workspace request too large".into());
        }
        self.write_named(&self.workspace_request_name(), bytes)
            .map_err(|_| "Cannot persist workspace request".into())
    }

    pub(crate) fn remove_workspace_request(&self) -> Result<(), String> {
        fs::unlinkat(&self.directory, self.workspace_request_name(), AtFlags::empty())
            .and_then(|()| fs::fsync(&self.directory))
            .map_err(|_| "Cannot remove workspace request".into())
    }

    pub(super) fn write_pairing(&self, bytes: &[u8]) -> io::Result<()> {
        self.write_named(&self.pairing_name(), bytes)
    }

    pub(super) fn read_pairing(&self) -> io::Result<String> {
        let mut value = String::new();
        File::from(open_private(&self.directory, &self.pairing_name())?)
            .take(128)
            .read_to_string(&mut value)?;
        Ok(value)
    }

    pub(super) fn consume_pairing(&self) -> io::Result<()> {
        fs::unlinkat(&self.directory, self.pairing_name(), AtFlags::empty())?;
        fs::fsync(&self.directory)?;
        Ok(())
    }

    fn pairing_name(&self) -> OsString {
        companion(self.path.file_name().unwrap_or_default(), ".dashboard-pair")
    }

    pub(crate) fn finish(&self) -> io::Result<()> {
        fs::unlinkat(&self.directory, &self.pending, AtFlags::empty())?;
        fs::fsync(&self.directory)?;
        Ok(())
    }
}

fn companion(name: &OsStr, suffix: &str) -> OsString {
    let mut path = OsString::from(".");
    path.push(name);
    path.push(suffix);
    path
}

fn open_private(directory: &OwnedFd, name: &OsStr) -> io::Result<OwnedFd> {
    let file = fs::openat(
        directory,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        FileMode::empty(),
    )?;
    let meta = fs::fstat(&file)?;
    if FileType::from_raw_mode(meta.st_mode) != FileType::RegularFile
        || meta.st_uid != rustix::process::geteuid().as_raw()
        || meta.st_mode & 0o7777 != 0o600
        || meta.st_nlink != 1
    {
        return Err(invalid());
    }
    reopen_regular(file, OFlags::RDONLY)
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "invalid operator policy storage",
    )
}

pub(crate) fn policy_path(config: &Path, path: &Path) -> bool {
    config == path
        || config.parent().is_some_and(|parent| {
            path.starts_with(parent.join("timeshift"))
                || path.starts_with(parent.join(crate::ssh_project::catalog::CREDENTIAL_DIRECTORY))
                || [".goals", ".notifications"].iter().any(|suffix| {
                    path.starts_with(parent.join(companion(config.file_name().unwrap_or_default(), suffix)))
                })
        })
        || config.parent() == path.parent()
            && path.file_name().is_some_and(|name| {
                let config_name = config.file_name().unwrap_or_default();
                name == companion(config_name, ".policy-lock")
                    || name == companion(config_name, ".dashboard-pair")
                    || name == companion(config_name, ".serve-receipt")
                    || name == companion(config_name, ".policy-pending")
                    || name == companion(config_name, ".policy-generation")
                    || name == companion(config_name, ".goals")
                    || name.as_encoded_bytes().starts_with(b".mcp-policy-")
                    || name.as_encoded_bytes().starts_with(b".mcp-upstream-")
            })
}

// Reject duplicate fields before using JSON values for an atomic edit.
pub(crate) fn parse_document(bytes: &[u8]) -> Result<Value, String> {
    let StrictJson(document) = serde_json::from_slice(bytes)
        .map_err(|_| "Invalid or ambiguous credential configuration")?;
    const TOP: &[&str] = &[
        "clients",
        "audit_log",
        "job_state_dir",
        "job_profiles",
        "max_audit_file_bytes",
        "max_audit_dir_bytes",
        "audit_retain_history",
        "policy_version",
        "protected_paths",
        "skills_dir",
        "skills_disabled",
        "skills_managed",
        "admin_listen",
        "tailscale_serve",
        "cloudflare_tunnel",
        "mcp_servers",
        "ssh_projects",
        "default_mode",
        "workspace",
        "oauth",
        "migrated_from",
    ];
    const CLIENT: &[&str] = &[
        "id",
        "root",
        "token_sha256",
        "expires_at_unix_seconds",
        "tools",
        "deny_tools",
        "native_tool_preset",
        "mode",
        "yolo_roots",
        "yolo_shared_roots",
        "yolo_revision",
        "extra_roots",
        "disabled",
        "skills",
        "allowed_servers",
        "allowed_server_tools",
        "upstream_workspace_roots",
        "job_runtime_limit_seconds",
        "job_cpu_percent_limit",
        "job_memory_bytes_limit",
        "job_output_limit_bytes",
        "job_retention_count",
        "timeshift_retention_count",
        "automatic_project_checkpoints",
        "provider_turn_keys",
        "max_workers",
    ];
    let allowed = |value: &Value, fields: &[&str]| {
        value
            .as_object()
            .is_some_and(|object| object.keys().all(|key| fields.contains(&key.as_str())))
    };
    if !allowed(&document, TOP)
        || !document["clients"]
            .as_array()
            .is_some_and(|clients| clients.iter().all(|client| allowed(client, CLIENT)))
    {
        return Err("Unknown field in credential configuration".into());
    }
    if document
        .get("policy_version")
        .is_some_and(|version| !matches!(version.as_u64(), Some(1..=4)))
    {
        return Err("Unsupported authorization policy schema".into());
    }
    let version = document["policy_version"].as_u64();
    if let Some(default_mode) = document.get("default_mode")
        && (version != Some(4) || !matches!(default_mode.as_str(), Some("standard" | "yolo")))
    {
        return Err(
            "default_mode requires policy_version 4 and must be 'standard' or 'yolo'".into(),
        );
    }
    if document
        .get("workspace")
        .is_some_and(|v| version != Some(4) || !v.is_string())
    {
        return Err("workspace requires policy_version 4 and an absolute path".into());
    }
    if document
        .get("oauth")
        .is_some_and(|v| version != Some(4) || !v.is_object())
    {
        return Err("oauth requires policy_version 4 and a settings object".into());
    }
    if document
        .get("cloudflare_tunnel")
        .is_some_and(|v| version != Some(4) || !v.is_object())
    {
        return Err("cloudflare_tunnel requires policy_version 4 and a settings object".into());
    }
    let entries = document["clients"].as_array().ok_or("Invalid clients")?;
    for entry in entries {
        if entry.get("provider_turn_keys").is_some() {
            if version != Some(4) || entry["automatic_project_checkpoints"] != true {
                return Err(
                    "provider_turn_keys requires schema 4 automatic project checkpoints".into(),
                );
            }
            super::provider_turn::parse_keys(entry.get("provider_turn_keys"))?;
        }
        if entry
            .get("automatic_project_checkpoints")
            .is_some_and(|v| version != Some(4) || !v.is_boolean())
        {
            return Err(
                "automatic_project_checkpoints requires policy_version 4 and a boolean".into(),
            );
        }
        for (key, min, max) in [
            ("job_cpu_percent_limit", 10, 1600),
            (
                "job_memory_bytes_limit",
                16 * 1024 * 1024,
                16_u64 * 1024 * 1024 * 1024,
            ),
            ("job_output_limit_bytes", 1, 16 * 1024 * 1024),
            ("job_retention_count", 1, 1024),
            ("timeshift_retention_count", 1, 256),
            ("max_workers", 1, 8),
        ] {
            if entry
                .get(key)
                .is_some_and(|v| !v.as_u64().is_some_and(|n| (min..=max).contains(&n)))
            {
                return Err(format!("Invalid {key}"));
            }
        }
        if let Some(limit) = entry.get("job_runtime_limit_seconds")
            && (!matches!(version, Some(3 | 4))
                || document.get("job_profiles").is_none()
                || !limit.as_u64().is_some_and(|n| {
                    (crate::jobs::SHORT_RUNTIME_MAX..=crate::jobs::EXTENDED_RUNTIME_MAX)
                        .contains(&n)
                }))
        {
            return Err("Extended runtime requires a managed version 3 job policy and a limit from 300 to 86400 seconds".into());
        }
        if entry.get("native_tool_preset").is_some()
            && (!matches!(version, Some(3 | 4))
                || entry["mode"] != "yolo"
                || entry["native_tool_preset"] != true)
        {
            return Err("Native tool preset requires an explicitly approved YOLO policy".into());
        }
        if matches!(version, Some(3 | 4)) {
            if !(matches!(entry["mode"].as_str(), Some("standard" | "yolo"))
                || (version == Some(3) && entry["mode"] == "full"))
                || entry["disabled"].as_bool().is_none()
                || entry.get("yolo_roots").is_some()
                || entry.get("yolo_shared_roots").is_some()
            {
                return Err("Invalid client policy".into());
            }
        } else if entry.get("disabled").is_some() || entry.get("extra_roots").is_some() {
            return Err("Independent client state and extra_roots require policy version 3".into());
        }
    }
    if !matches!(version, Some(2..=4))
        && document["clients"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| matches!(entry["mode"].as_str(), Some("full" | "broad_yolo")))
    {
        return Err("FULL and broad YOLO require authorization policy version 2".into());
    }
    if document.get("policy_version").is_none()
        && document["clients"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| {
                entry["mode"].as_str() == Some("yolo") || entry.get("yolo_shared_roots").is_some()
            })
    {
        return Err("Persistent YOLO requires a managed authorization policy".into());
    }
    Ok(document)
}

struct StrictJson(Value);

pub(crate) fn parse_unique_json(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice::<StrictJson>(bytes)
        .map(|v| v.0)
        .map_err(|_| "Invalid or ambiguous JSON".into())
}

impl<'de> Deserialize<'de> for StrictJson {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Unique;
        impl<'de> Visitor<'de> for Unique {
            type Value = StrictJson;

            fn expecting(&self, format: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                format.write_str("JSON with unique fields")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut input: M) -> Result<StrictJson, M::Error> {
                let mut object = Map::new();
                while let Some((key, StrictJson(value))) = input.next_entry()? {
                    if object.insert(key, value).is_some() {
                        return Err(de::Error::custom("duplicate configuration field"));
                    }
                }
                Ok(StrictJson(Value::Object(object)))
            }

            fn visit_seq<S: SeqAccess<'de>>(self, mut input: S) -> Result<StrictJson, S::Error> {
                let mut values = Vec::new();
                while let Some(StrictJson(value)) = input.next_element()? {
                    values.push(value);
                }
                Ok(StrictJson(Value::Array(values)))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<StrictJson, E> {
                Ok(StrictJson(value.into()))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<StrictJson, E> {
                Ok(StrictJson(value.into()))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<StrictJson, E> {
                Ok(StrictJson(value.into()))
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> Result<StrictJson, E> {
                Ok(StrictJson(value.into()))
            }

            fn visit_unit<E: de::Error>(self) -> Result<StrictJson, E> {
                Ok(StrictJson(Value::Null))
            }
        }
        input.deserialize_any(Unique)
    }
}

pub(crate) fn policy_sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
