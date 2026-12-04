//! Explicit, bounded project checkpoints using the existing private `TimeShift` store.
use super::super::{
    filesystem::{MAX_TEXT_BYTES, MutationError, MutationRoot, Target, birth_time, same_snapshot},
    write::{self, RecordStage},
};
use super::{Store, denied};
#[path = "project_checkpoint_storage.rs"]
mod storage;
use storage::{Range, append_entry, hex_digest, range_of, read_verified};
#[path = "project_checkpoint_batch.rs"]
mod batch;
#[path = "project_checkpoint_batch_dirs.rs"]
mod batch_dirs;
#[path = "project_checkpoint_binary.rs"]
mod binary;
#[path = "project_checkpoint_dirs.rs"]
mod dirs;
#[path = "project_checkpoint_reconstruct.rs"]
mod reconstruct;
#[path = "project_checkpoint_tree.rs"]
mod tree;
use MutationError::{Rejected, Uncertain};
pub(in crate::tools) use batch::BatchAudit;
use mcp_gateway::security::{durable_id::DurableObjectId, linux_fs::reopen_regular};
use rustix::{
    fd::AsFd,
    fs::{self, AtFlags, FileType, Mode, OFlags, RenameFlags, ResolveFlags, Stat},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    fs::File,
    io::{self, Write},
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const LIMIT: usize = 20;
const FILES: usize = 16;
const BYTES: usize = 256 * 1024;
const RECORD: usize = 4 * 1024 * 1024;
const TREE_FILES: usize = 256;
const TREE_BYTES: usize = TREE_FILES * MAX_TEXT_BYTES;
const TREE_META_LIMIT: usize = 512 * 1024;
const BINARY_BYTES: usize = 64 * 1024 * 1024;
const TREE_RECORD: usize = BINARY_BYTES + TREE_META_LIMIT + 44;
const INVALID: MutationError = Rejected("Invalid project checkpoint arguments");
const CHANGED: MutationError = Rejected("Project checkpoint conflict: path or identity changed");

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Identity {
    object: DurableObjectId,
    birth: [i64; 2],
}

impl Identity {
    fn of(fd: impl AsFd, stat: &Stat) -> Result<Self, MutationError> {
        Ok(Self {
            object: DurableObjectId::probe(&fd, stat).map_err(denied)?,
            birth: birth_time(fd, "", AtFlags::EMPTY_PATH).map_err(denied)?,
        })
    }

    fn dir(fd: impl AsFd) -> Result<Self, MutationError> {
        let stat = fs::fstat(&fd).map_err(|e| denied(e.into()))?;
        Self::of(fd, &stat)
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct FileState<'a> {
    identity: Identity,
    uid: u32,
    gid: u32,
    mode: u32,
    modified: [i64; 2],
    changed: [i64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    accessed: Option<Box<[i64; 2]>>,
    content: Cow<'a, str>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Entry<'a> {
    path: String,
    parent: Identity,
    file: Option<Box<FileState<'a>>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    id: String,
    owner: String,
    root: PathBuf,
    identity: Identity,
    request_id: String,
    at: u64,
    files: Vec<Entry<'static>>,
    #[serde(default, skip_serializing_if = "is_false")]
    whole_project: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    binary: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    directories: Vec<dirs::Proof>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tree_inventory: Option<batch_dirs::Inventory>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn path_valid(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && !path.contains('\0')
        && path
            .split('/')
            .all(|p| !p.is_empty() && !matches!(p, "." | ".." | ".git") && !p.starts_with(".mcp-"))
}

fn id() -> Result<String, MutationError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| Rejected("Cannot allocate project checkpoint ID"))?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}

fn timestamp(seconds: i64, nanos: impl TryInto<i64>) -> Result<[i64; 2], MutationError> {
    let nanos = nanos.try_into().map_err(|_| CHANGED)?;
    if !(0..1_000_000_000).contains(&nanos) {
        return Err(CHANGED);
    }
    Ok([seconds, nanos])
}

fn entry<'a>(
    target: &Target<'_>,
    path: &str,
    scratch: &'a mut [u8],
) -> Result<Entry<'a>, MutationError> {
    entry_open(target, path, scratch).map(|(entry, _)| entry)
}

type OpenedEntry<'a> = (Entry<'a>, Option<(File, Stat)>);

fn entry_open<'a>(
    target: &Target<'_>,
    path: &str,
    scratch: &'a mut [u8],
) -> Result<OpenedEntry<'a>, MutationError> {
    target.check_directory()?;
    let parent = Identity::dir(&target.directory)?;
    let stat = target.metadata()?;
    let opened = match stat.as_ref() {
        Some(st) => {
            if st.st_nlink != 1
                || st.st_uid != rustix::process::geteuid().as_raw()
                || st.st_mode & 0o7000 != 0
            {
                return Err(Rejected(
                    "Checkpoint requires owned singly-linked regular text files",
                ));
            }
            let file = target.open_existing(st)?;
            plain_attributes(&file)?;
            let size = usize::try_from(st.st_size)
                .ok()
                .filter(|n| *n <= MAX_TEXT_BYTES)
                .ok_or(Rejected("Checkpoint file exceeds text limit"))?;
            let bytes = scratch.get_mut(..size).ok_or(INVALID)?;
            file.read_exact_at(bytes, 0).map_err(|_| CHANGED)?;
            let content =
                std::str::from_utf8(bytes).map_err(|_| Rejected("Target is not valid UTF-8"))?;
            let actual = fs::fstat(&file).map_err(|_| CHANGED)?;
            if !same_snapshot(st, &actual) || actual.st_nlink != 1 {
                return Err(CHANGED);
            }
            let state = FileState {
                identity: Identity::of(&file, st)?,
                uid: st.st_uid,
                gid: st.st_gid,
                mode: st.st_mode & 0o777,
                modified: timestamp(st.st_mtime, st.st_mtime_nsec)?,
                changed: timestamp(st.st_ctime, st.st_ctime_nsec)?,
                accessed: None,
                content: Cow::Borrowed(content),
            };
            Some((state, file))
        }
        None => None,
    };
    target.check_target(stat.as_ref())?;
    target.check_directory()?;
    let (file, descriptor) = match (opened, stat) {
        (Some((state, file)), Some(stat)) => (Some(Box::new(state)), Some((file, stat))),
        (None, None) => (None, None),
        _ => return Err(CHANGED),
    };
    Ok((
        Entry {
            path: path.to_owned(),
            parent,
            file,
        },
        descriptor,
    ))
}

// Erase writer type at the serializer boundary. Owned and borrowed entry
// values share a single lifetime-parametric Serde implementation.
fn write_json(output: &mut dyn Write, value: &impl Serialize) -> Result<(), MutationError> {
    serde_json::to_writer(output, value).map_err(|_| INVALID)
}

fn fingerprint(entry: &impl Serialize) -> Result<String, MutationError> {
    struct HashWriter(Sha256);
    impl Write for HashWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.update(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut writer = HashWriter(Sha256::new());
    write_json(&mut writer, entry)?;
    Ok(format!("{:x}", writer.0.finalize()))
}

fn snapshot<'a>(
    root: &MutationRoot,
    path: &str,
    scratch: &'a mut [u8],
) -> Result<Entry<'a>, MutationError> {
    entry(&root.target(path)?, path, scratch)
}

fn plain_attributes(file: &File) -> Result<(), MutationError> {
    // The text record cannot recreate arbitrary xattrs or ACLs. Never
    // silently discard them on deletion or replacement.
    match fs::flistxattr_query(file) {
        Ok(0) | Err(rustix::io::Errno::NOTSUP) => Ok(()),
        _ => Err(Rejected(
            "Checkpoint cannot preserve extended file attributes",
        )),
    }
}

fn verify_entry(
    root: &MutationRoot,
    expected: &Entry<'static>,
    scratch: &mut [u8],
) -> Result<(), MutationError> {
    let target = root.target(&expected.path)?;
    verify_target(&target, expected, scratch)
}

fn verify_target(
    target: &Target<'_>,
    expected: &Entry<'static>,
    scratch: &mut [u8],
) -> Result<(), MutationError> {
    if Identity::dir(&target.directory)? != expected.parent {
        return Err(CHANGED);
    }
    match (target.metadata()?, expected.file.as_ref()) {
        (None, None) => target.check_target(None)?,
        (Some(stat), Some(saved)) => {
            if timestamp(stat.st_ctime, stat.st_ctime_nsec)? != saved.changed {
                return Err(CHANGED);
            }
            let file = if saved.accessed.is_some() {
                target.open_existing_noatime(&stat)?
            } else {
                target.open_existing(&stat)?
            };
            let verified = verify_file(&file, saved, true, scratch)?;
            if !same_snapshot(&stat, &verified) {
                return Err(CHANGED);
            }
            target.check_target(Some(&verified))?;
        }
        _ => return Err(CHANGED),
    }
    target.check_directory()
}

fn sha(entry: &Entry<'static>, ranged: bool) -> Result<Option<String>, MutationError> {
    entry
        .file
        .as_ref()
        .map(|f| range_of(&f.content, ranged).map(|r| hex_digest(&r.digest)))
        .transpose()
}

fn check_path(path: &str, allowed: &dyn Fn(&str) -> bool) -> Result<(), MutationError> {
    if path_valid(path) && allowed(path) {
        Ok(())
    } else {
        Err(INVALID)
    }
}

fn quarantine_name(id: &str) -> String {
    format!(".mcp-delete-{id}")
}

fn deletion_backup(record: &Project) -> bool {
    record.files.len() == 1
        && record.request_id.strip_prefix("delete:") == Some(record.id.as_str())
        && record.files.first().is_some_and(|e| e.file.is_some())
}

fn quarantine_exists(target: &Target<'_>, id: &str) -> Result<bool, MutationError> {
    match fs::statat(
        &target.directory,
        quarantine_name(id),
        AtFlags::SYMLINK_NOFOLLOW,
    ) {
        Ok(_) => Ok(true),
        Err(rustix::io::Errno::NOENT) => Ok(false),
        Err(_) => Err(CHANGED),
    }
}

// Rename changes ctime. Verify the retained inode, original birth time,
// ownership, permissions, mtime and actual bytes instead. Never follow a
// substituted link or remove an unrecognized quarantine file.
#[cold]
#[inline(never)]
fn open_quarantine(target: &Target<'_>, name: &str) -> Result<File, MutationError> {
    let handle = fs::openat2(
        &target.directory,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_SYMLINKS,
    )
    .map_err(|_| CHANGED)?;
    Ok(File::from(
        reopen_regular(handle, OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOATIME)
            .map_err(|_| CHANGED)?,
    ))
}

// No full-file allocation or second text decoding. Check cheap descriptor
// metadata first, then hash the exact bounded byte count in fixed chunks.
fn verify_file(
    file: &File,
    expected: &FileState<'static>,
    ranged: bool,
    scratch: &mut [u8],
) -> Result<Stat, MutationError> {
    let mut range = range_of(&expected.content, ranged)?;
    range.offset = 0;
    let stat = fs::fstat(file).map_err(|_| CHANGED)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_nlink != 1
        || stat.st_uid != expected.uid
        || stat.st_gid != expected.gid
        || stat.st_mode & 0o7777 != expected.mode
        || usize::try_from(stat.st_size).ok() != Some(range.size)
        || timestamp(stat.st_mtime, stat.st_mtime_nsec)? != expected.modified
        || expected.accessed.is_some()
            && Some(&timestamp(stat.st_atime, stat.st_atime_nsec)?) != expected.accessed.as_deref()
        || Identity::of(file, &stat)? != expected.identity
    {
        return Err(CHANGED);
    }
    plain_attributes(file)?;
    if expected.accessed.is_some() {
        storage::stream_verified(file, range, scratch, None)?;
    } else {
        read_verified(file, range, scratch)?;
    }
    let actual = fs::fstat(file).map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &actual)
        || actual.st_nlink != 1
        || expected.accessed.is_some()
            && Some(&timestamp(actual.st_atime, actual.st_atime_nsec)?)
                != expected.accessed.as_deref()
    {
        return Err(CHANGED);
    }
    Ok(actual)
}

fn check_named(
    target: &Target<'_>,
    name: &str,
    file: &File,
    stat: &Stat,
) -> Result<(), MutationError> {
    let actual = fs::fstat(file).map_err(|_| CHANGED)?;
    let named =
        fs::statat(&target.directory, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| CHANGED)?;
    if actual.st_nlink != 1
        || named.st_nlink != 1
        || !same_snapshot(stat, &actual)
        || !same_snapshot(&actual, &named)
    {
        return Err(CHANGED);
    }
    Ok(())
}

#[cfg(feature = "test-hooks")]
fn crash_delete_at(point: &str) {
    if std::env::var_os("VEYL_TEST_PROJECT_DELETE_CRASH").as_deref()
        == Some(std::ffi::OsStr::new(point))
    {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

fn remove_created(
    target: &Target<'_>,
    file: &File,
    original: &Stat,
    backup: &Project,
    scratch: &mut [u8],
) -> Result<(), MutationError> {
    let expected = backup
        .files
        .first()
        .and_then(|e| e.file.as_ref())
        .ok_or(INVALID)?;
    remove_created_at(target, file, original, expected, &backup.id, scratch)
}

fn remove_created_at(
    target: &Target<'_>,
    file: &File,
    original: &Stat,
    expected: &FileState<'static>,
    key: &str,
    scratch: &mut [u8],
) -> Result<(), MutationError> {
    let name = quarantine_name(key);
    // Sync the original inode before making the rename durable, including
    // data written immediately before rollback. Linux allows fsync on a
    // readable regular file descriptor even for mode 0444.
    file.sync_all().map_err(|_| CHANGED)?;
    fs::fsync(&target.directory).map_err(|_| CHANGED)?;
    target.check_directory()?;
    target.check_target(Some(original))?;
    let actual = fs::fstat(file).map_err(|_| CHANGED)?;
    if !same_snapshot(original, &actual) || actual.st_nlink != 1 {
        return Err(CHANGED);
    }
    fs::renameat_with(
        &target.directory,
        target.name,
        &target.directory,
        name.as_str(),
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| CHANGED)?;
    #[cfg(feature = "test-hooks")]
    crash_delete_at("after_quarantine_rename");
    // The signed pre-restore backup was made durable before this rename.
    // On any interruption retain the named inode for explicit recovery;
    // startup staging cleanup must never automatically delete this file.
    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    #[cfg(feature = "test-hooks")]
    crash_delete_at("1");
    let stat = verify_file(file, expected, true, scratch).map_err(|_| Uncertain)?;
    file.sync_all().map_err(|_| Uncertain)?;
    target.check_directory().map_err(|_| Uncertain)?;
    target.check_target(None).map_err(|_| Uncertain)?;
    check_named(target, &name, file, &stat).map_err(|_| Uncertain)?;
    fs::unlinkat(&target.directory, name.as_str(), AtFlags::empty()).map_err(|_| Uncertain)?;
    #[cfg(feature = "test-hooks")]
    crash_delete_at("after_quarantine_unlink");
    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    if fs::fstat(file).map_err(|_| Uncertain)?.st_nlink != 0 {
        return Err(Uncertain);
    }
    target.check_directory().map_err(|_| Uncertain)?;
    target.check_target(None).map_err(|_| Uncertain)
}

#[cold]
#[inline(never)]
fn recover_delete(
    target: &Target<'_>,
    backup: &Project,
    ranged: bool,
    scratch: &mut [u8],
) -> Result<(), MutationError> {
    let expected = backup
        .files
        .first()
        .and_then(|e| e.file.as_ref())
        .ok_or(INVALID)?;
    recover_delete_at(target, expected, &backup.id, ranged, scratch)
}

#[cold]
#[inline(never)]
fn recover_delete_at(
    target: &Target<'_>,
    expected: &FileState<'static>,
    key: &str,
    ranged: bool,
    scratch: &mut [u8],
) -> Result<(), MutationError> {
    let name = quarantine_name(key);
    target.check_directory()?;
    target.check_target(None)?;
    let file = open_quarantine(target, &name)?;
    let stat = verify_file(&file, expected, ranged, scratch)?;
    file.sync_all().map_err(|_| CHANGED)?;
    fs::fsync(&target.directory).map_err(|_| CHANGED)?;
    target.check_directory()?;
    target.check_target(None)?;
    check_named(target, &name, &file, &stat)?;
    fs::renameat_with(
        &target.directory,
        name.as_str(),
        &target.directory,
        target.name,
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| CHANGED)?;
    #[cfg(feature = "test-hooks")]
    crash_delete_at("after_recovery_rename");
    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    target.check_directory().map_err(|_| Uncertain)?;
    let restored = target.metadata().map_err(|_| Uncertain)?.ok_or(Uncertain)?;
    let actual = verify_file(&file, expected, ranged, scratch).map_err(|_| Uncertain)?;
    if !same_snapshot(&restored, &actual)
        || restored.st_nlink != 1
        || (restored.st_dev, restored.st_ino) != (stat.st_dev, stat.st_ino)
    {
        return Err(Uncertain);
    }
    Ok(())
}

fn scoped(
    record: &Project,
    root: &MutationRoot,
    identity: &Identity,
    allowed: &dyn Fn(&str) -> bool,
) -> bool {
    record.root == root.path()
        && &record.identity == identity
        && record
            .files
            .iter()
            .all(|e| path_valid(&e.path) && allowed(&e.path))
        && record.directories.iter().all(|e| e.scoped(allowed))
        && record
            .tree_inventory
            .as_ref()
            .is_none_or(|i| i.scoped(allowed))
}

// The fixed, bounded response shapes need no generic JSON serialization.
#[inline(never)]
fn object(fields: &mut [(&str, Value)]) -> Value {
    let mut result = serde_json::Map::new();
    for (key, value) in fields {
        result.insert((*key).to_owned(), std::mem::take(value));
    }
    Value::Object(result)
}

fn string(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn number(value: u64) -> Value {
    Value::Number(value.into())
}

fn optional_string(value: Option<String>) -> Value {
    value.map_or(Value::Null, Value::String)
}

// Collections are bounded at 16 paths or 20 records. Stable insertion
// avoids linking separate general-purpose sort implementations.
fn sort_paths(paths: &mut [&str]) {
    for i in 1..paths.len() {
        let mut j = i;
        while j > 0 && paths[j - 1] > paths[j] {
            paths.swap(j - 1, j);
            j -= 1;
        }
    }
}

#[inline(never)]
fn sort_records(records: &mut [Value]) {
    for i in 1..records.len() {
        let mut j = i;
        while j > 0 && records[j - 1]["unix_seconds"].as_u64() < records[j]["unix_seconds"].as_u64()
        {
            records.swap(j - 1, j);
            j -= 1;
        }
    }
}

#[inline(never)]
fn summary(record: &Project) -> Value {
    let mut fields = [
        ("checkpoint", string(&record.id)),
        ("request_id", string(&record.request_id)),
        ("unix_seconds", number(record.at)),
        ("files", number(record.files.len() as u64)),
        ("directories", number(record.directories.len() as u64)),
    ];
    let count = if record.directories.is_empty() { 4 } else { 5 };
    let mut result = object(&mut fields[..count]);
    if record.whole_project {
        result["whole_project"] = Value::Bool(true);
    }
    if record.binary {
        result["binary"] = Value::Bool(true);
    }
    result
}

// Called only after authenticated provider admission, under the same audit
// lock as the eventual mutation. The request ID is derived from VerifiedTurn,
// never a caller-supplied string. Existing durable records are revalidated.
pub(in crate::tools) fn capture_verified(
    config: &Path,
    root: &MutationRoot,
    owner: &str,
    at: u64,
    request: &str,
    path: Option<(&str, bool)>,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<(), MutationError> {
    if !request.starts_with("auto:") || request.len() != 69 {
        return Err(INVALID);
    }
    if let Some((path, directory)) = path {
        check_path(path, allowed)?;
        // Changing ignore rules mid-turn could hide a path from the baseline.
        if path.split('/').any(|part| part == ".gitignore") {
            return Err(INVALID);
        }
        let checked = if directory {
            format!("{path}/")
        } else {
            path.to_owned()
        };
        let result = tree::git(
            root,
            vec!["check-ignore".into(), "-q".into(), "--".into(), checked],
            Instant::now() + Duration::from_secs(10),
        )?;
        if result["exit_code"].as_i64() != Some(1) {
            return Err(Rejected(
                "Provider mutation path is ignored or inventory unavailable",
            ));
        }
    }
    let store = Store::open_kind(config, owner, LIMIT, true)?;
    let mut scratch = [0u8; MAX_TEXT_BYTES];
    tree::capture(
        &store,
        root,
        owner,
        at,
        request,
        None,
        allowed,
        &mut scratch,
    )?;
    #[cfg(feature = "test-hooks")]
    crash_auto_at("after_capture");
    Ok(())
}

/// Verify every patch path before the single whole-project capture.
pub(in crate::tools) fn validate_patch_path(
    root: &MutationRoot,
    path: &str,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<(), MutationError> {
    check_path(path, allowed)?;
    if path.split('/').any(|part| part == ".gitignore") {
        return Err(INVALID);
    }
    let result = tree::git(
        root,
        vec![
            "check-ignore".into(),
            "-q".into(),
            "--".into(),
            path.to_owned(),
        ],
        Instant::now() + Duration::from_secs(10),
    )?;
    if result["exit_code"].as_i64() != Some(1) {
        return Err(Rejected(
            "Provider mutation path is ignored or inventory unavailable",
        ));
    }
    Ok(())
}

pub(in crate::tools) fn reject_active_clear(
    config: &Path,
    owner: &str,
    id: &str,
    request: &str,
) -> Result<(), MutationError> {
    let store = Store::open_kind(config, owner, LIMIT, true)?;
    let mut scratch = [0u8; MAX_TEXT_BYTES];
    if store.ids().map_err(denied)?.iter().any(|saved| saved == id)
        && store.load_project(id, &mut scratch)?.record.request_id == request
    {
        return Err(Rejected("Cannot clear the active provider-turn checkpoint"));
    }
    Ok(())
}

#[cfg(feature = "test-hooks")]
fn crash_auto_at(point: &str) {
    if std::env::var("VEYL_TEST_AUTO_CAPTURE_CRASH").as_deref() == Ok(point) {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

// Keep the action-specific argument cardinality checks together at the
// admission boundary; extracting branches solely for a line-count lint
// would duplicate the scoped record/permission context.
#[allow(clippy::too_many_lines)]
pub(in crate::tools) fn call(
    config: &Path,
    root: &MutationRoot,
    owner: &str,
    at: u64,
    args: &serde_json::Map<String, Value>,
    allowed: impl Fn(&str) -> bool,
    stage: &mut RecordStage<'_>,
) -> Result<Value, MutationError> {
    call_inner(config, root, owner, at, args, &allowed, stage)
}

#[allow(clippy::too_many_lines)]
#[inline(never)]
fn call_inner(
    config: &Path,
    root: &MutationRoot,
    owner: &str,
    at: u64,
    args: &serde_json::Map<String, Value>,
    allowed: &dyn Fn(&str) -> bool,
    stage: &mut RecordStage<'_>,
) -> Result<Value, MutationError> {
    let store = Store::open_kind(config, owner, LIMIT, true)?;
    let mut scratch = [0u8; MAX_TEXT_BYTES];
    let identity = Identity::dir(root.directory())?;
    let field = |name: &str| args.get(name).and_then(Value::as_str).ok_or(INVALID);
    let confirmed = args.get("confirm") == Some(&Value::Bool(true));
    match field("action")? {
        "capture_tree" if args.len() == 2 => {
            let request = field("request_id")?;
            if request.is_empty()
                || request.len() > 128
                || request.chars().any(char::is_control)
                || ["auto:", "restore:", "delete:", "batch:"]
                    .iter()
                    .any(|p| request.starts_with(p))
            {
                return Err(INVALID);
            }
            tree::capture(
                &store,
                root,
                owner,
                at,
                request,
                None,
                allowed,
                &mut scratch,
            )
            .map(|record| summary(&record))
        }
        "capture" | "capture_dirs" | "capture_binary" if args.len() == 3 => {
            let binary_capture = field("action")? == "capture_binary";
            let directory_capture = field("action")? == "capture_dirs";
            let request = field("request_id")?;
            if request.is_empty()
                || request.len() > 128
                || request.starts_with("restore:")
                || request.starts_with("delete:")
                || request.starts_with("auto:")
                || request.starts_with("batch:")
                || request.chars().any(char::is_control)
            {
                return Err(INVALID);
            }
            let paths = args
                .get("paths")
                .and_then(Value::as_array)
                .filter(|v| !v.is_empty() && v.len() <= FILES)
                .ok_or(INVALID)?;
            let mut selected_storage = [""; FILES];
            let selected = &mut selected_storage[..paths.len()];
            for (slot, path) in selected.iter_mut().zip(paths) {
                let path = path.as_str().ok_or(INVALID)?;
                check_path(path, allowed)?;
                *slot = path;
            }
            sort_paths(selected);
            if selected.windows(2).any(|pair| matches!(pair,[a,b] if a==b)) {
                return Err(INVALID);
            }
            for id in store.ids().map_err(denied)? {
                let loaded = store.load_project(&id, &mut scratch)?;
                let record = &loaded.record;
                if record.request_id == request {
                    if record.whole_project
                        || record.binary != binary_capture
                        || !scoped(record, root, &identity, allowed)
                        || if directory_capture {
                            !record
                                .directories
                                .iter()
                                .map(|e| e.path.as_str())
                                .eq(selected.iter().copied())
                        } else {
                            !record
                                .files
                                .iter()
                                .map(|e| e.path.as_str())
                                .eq(selected.iter().copied())
                        }
                    {
                        return Err(CHANGED);
                    }
                    return Ok(summary(record));
                }
            }
            let deadline =
                Instant::now() + Duration::from_secs(if binary_capture { 10 } else { 3 });
            if directory_capture {
                let directories = dirs::capture(root, selected, allowed, deadline)?;
                let record = Project {
                    id: id()?,
                    owner: owner.to_owned(),
                    root: root.path().to_owned(),
                    identity,
                    request_id: request.to_owned(),
                    at,
                    files: Vec::new(),
                    whole_project: false,
                    binary: false,
                    directories,
                    tree_inventory: None,
                };
                store.publish_project(&record)?;
                return Ok(summary(&record));
            }
            let checkpoint_id = id()?;
            let record = store.publish_v3_deadline(
                &checkpoint_id,
                binary_capture.then_some(deadline),
                |output| {
                    let mut files: Vec<Entry<'static>> = Vec::with_capacity(selected.len());
                    let mut offset = storage::MAGIC.len() as u64;
                    for &path in selected.iter() {
                        if Instant::now() >= deadline {
                            return Err(Rejected("Checkpoint capture budget exceeded"));
                        }
                        if binary_capture {
                            files.push(binary::capture_entry(
                                &root.target(path)?,
                                path,
                                output,
                                &mut offset,
                                &mut scratch,
                            )?);
                        } else {
                            let entry = snapshot(root, path, &mut scratch)?;
                            files.push(append_entry(output, entry, &mut offset)?);
                        }
                    }
                    // Revalidate the captured set before publishing its signed metadata.
                    for entry in &files {
                        if Instant::now() >= deadline {
                            return Err(CHANGED);
                        }
                        verify_entry(root, entry, &mut scratch)?;
                    }
                    Ok(Project {
                        id: checkpoint_id.clone(),
                        owner: owner.to_owned(),
                        root: root.path().to_owned(),
                        identity,
                        request_id: request.to_owned(),
                        at,
                        files,
                        whole_project: false,
                        binary: binary_capture,
                        directories: Vec::new(),
                        tree_inventory: None,
                    })
                },
            )?;
            Ok(summary(&record))
        }
        "list" if args.len() == 1 => {
            let ids = store.ids().map_err(denied)?;
            let mut records = Vec::with_capacity(ids.len());
            for id in ids {
                let loaded = store.load_project(&id, &mut scratch)?;
                if scoped(&loaded.record, root, &identity, allowed) {
                    records.push(summary(&loaded.record));
                }
            }
            sort_records(&mut records);
            Ok(object(&mut [
                ("checkpoints", Value::Array(records)),
                ("limit", number(LIMIT as u64)),
            ]))
        }
        "preview" if args.len() == 2 => {
            let loaded = store.load_project(field("checkpoint")?, &mut scratch)?;
            let record = &loaded.record;
            if !scoped(record, root, &identity, allowed) {
                return Err(CHANGED);
            }
            if !record.directories.is_empty() {
                return dirs::preview(root, record);
            }
            if record.binary {
                return binary::preview(root, record, &mut scratch);
            }
            let mut files = Vec::with_capacity(record.files.len());
            let mut pending_deletion = false;
            for saved in &record.files {
                let target = root.target(&saved.path)?;
                let now = entry(&target, &saved.path, &mut scratch)?;
                if saved.parent != now.parent {
                    return Err(CHANGED);
                }
                if deletion_backup(record) {
                    pending_deletion = quarantine_exists(&target, &record.id)?;
                }
                let before = sha(saved, loaded.ranged())?;
                let current = now
                    .file
                    .as_ref()
                    .map(|f| hex_digest(&Range::text(&f.content).digest));
                let change_kind = match (&before, &current) {
                    (None, None) => "absent",
                    (None, Some(_)) => "created",
                    (Some(_), None) => "deleted",
                    (Some(a), Some(b))
                        if a == b
                            && saved.file.as_ref().zip(now.file.as_ref()).is_some_and(
                                |(s, n)| (s.uid, s.gid, s.mode) == (n.uid, n.gid, n.mode),
                            ) =>
                    {
                        "unchanged"
                    }
                    _ => "modified",
                };
                let restorable = !pending_deletion
                    && saved.file.as_ref().is_none_or(|f| {
                        now.file
                            .as_ref()
                            .is_none_or(|n| (n.uid, n.gid, n.mode) == (f.uid, f.gid, f.mode))
                    });
                files.push(object(&mut [
                    ("path", string(&saved.path)),
                    ("state", string(change_kind)),
                    ("before_sha256", optional_string(before)),
                    ("current_sha256", optional_string(current)),
                    ("expect", Value::String(fingerprint(&now)?)),
                    ("restorable", Value::Bool(restorable)),
                ]));
            }
            Ok(object(&mut [
                ("checkpoint", string(&record.id)),
                ("files", Value::Array(files)),
                ("pending_deletion", Value::Bool(pending_deletion)),
            ]))
        }
        "restore" if args.len() == 5 && confirmed => {
            let mut loaded = store.load_project(field("checkpoint")?, &mut scratch)?;
            if !scoped(&loaded.record, root, &identity, allowed) {
                return Err(CHANGED);
            }
            let path = field("path")?;
            check_path(path, allowed)?;
            if batch::is_undo(&loaded.record) {
                batch::check_not_clearing(&store, &loaded.record)?;
                batch::check_quarantine(root, &loaded.record, path)?;
            }
            if loaded.record.binary {
                return binary::restore(
                    &store,
                    root,
                    loaded,
                    path,
                    field("expect")?,
                    at,
                    &mut scratch,
                    stage,
                );
            }
            let target = root.target(path)?;
            if deletion_backup(&loaded.record) && quarantine_exists(&target, &loaded.record.id)? {
                return Err(Rejected(
                    "Interrupted deletion requires recover_delete first",
                ));
            }
            // All signed ranges and the complete path scope have already been
            // verified. A single-file restore needs only its selected metadata.
            let index = loaded
                .record
                .files
                .iter()
                .position(|e| e.path == path)
                .ok_or(INVALID)?;
            let saved = loaded.record.files.swap_remove(index);
            drop(std::mem::take(&mut loaded.record.files));
            let desired = saved.file.as_ref();
            let record = &loaded.record;
            let (current, opened) = entry_open(&target, path, &mut scratch)?;
            if current.parent != saved.parent || fingerprint(&current)? != field("expect")? {
                return Err(CHANGED);
            }
            if current
                .file
                .as_ref()
                .zip(desired)
                .is_some_and(|(f, desired)| {
                    (f.uid, f.gid, f.mode) != (desired.uid, desired.gid, desired.mode)
                })
            {
                return Err(CHANGED);
            }
            if match (current.file.as_ref(), desired) {
                (None, None) => true,
                (Some(f), Some(d)) => {
                    let range = range_of(&d.content, loaded.ranged())?;
                    let current = Range::text(&f.content);
                    current.size == range.size && current.digest == range.digest
                }
                _ => false,
            } {
                return Ok(object(&mut [
                    ("checkpoint", string(&record.id)),
                    ("path", string(path)),
                    ("sha256", optional_string(sha(&saved, loaded.ranged())?)),
                    ("unchanged", Value::Bool(true)),
                ]));
            }
            let original = opened.as_ref().map(|(_, stat)| stat);
            let file = opened.as_ref().map(|(file, _)| file);
            // Retain the same checked descriptor instead of reading the
            // original contents twice. Publication revalidates its snapshot.
            target.check_directory()?;
            target.check_target(original)?;
            let redo_id = id()?;
            let redo = store.publish_v3(&redo_id, |output| {
                let mut offset = storage::MAGIC.len() as u64;
                Ok(Project {
                    id: redo_id.clone(),
                    owner: owner.to_owned(),
                    root: root.path().to_owned(),
                    identity,
                    request_id: format!(
                        "{}:{redo_id}",
                        if desired.is_none() {
                            "delete"
                        } else {
                            "restore"
                        }
                    ),
                    at,
                    files: vec![append_entry(output, current, &mut offset)?],
                    whole_project: false,
                    binary: false,
                    directories: Vec::new(),
                    tree_inventory: None,
                })
            })?;
            let Some(desired) = saved.file else {
                let (file, original) = file.zip(original).ok_or(CHANGED)?;
                remove_created(&target, file, original, &redo, &mut scratch)?;
                return Ok(object(&mut [
                    ("checkpoint", string(&record.id)),
                    ("path", string(path)),
                    ("sha256", Value::Null),
                    ("removed", Value::Bool(true)),
                    ("undo_checkpoint", Value::String(redo_id)),
                ]));
            };
            // The durable undo record remains on disk. Its owned metadata
            // is not required by the staged write or receipt callback.
            drop(redo);
            let permissions =
                original
                    .is_none()
                    .then_some((desired.uid, desired.gid, desired.mode));
            let range = range_of(&desired.content, loaded.ranged())?;
            let legacy;
            let content = if loaded.ranged() {
                let text = loaded.read_range(range, &mut scratch)?;
                drop(desired);
                text
            } else {
                legacy = desired.content;
                legacy.as_ref()
            };
            // The verified content now lives in scratch (or the owned legacy
            // string). Retain only the response ID during audited publication.
            drop(saved.path);
            let checkpoint_id = std::mem::take(&mut loaded.record.id);
            drop(loaded);
            write::publish_with_permissions(
                &target,
                file.zip(original),
                content,
                permissions,
                stage,
            )?;
            Ok(object(&mut [
                ("checkpoint", Value::String(checkpoint_id)),
                ("path", string(path)),
                ("sha256", Value::String(hex_digest(&range.digest))),
                ("undo_checkpoint", Value::String(redo_id)),
            ]))
        }
        "clear" if args.len() == 3 && confirmed => {
            if let Some(result) =
                batch::resume_clear(&store, root, field("checkpoint")?, allowed, &mut scratch)?
            {
                return Ok(result);
            }
            if let Some(result) = reconstruct::resume_clear(
                &store,
                root,
                field("checkpoint")?,
                allowed,
                &mut scratch,
            )? {
                return Ok(result);
            }
            if let Some(result) =
                reconstruct::clear(&store, root, field("checkpoint")?, allowed, &mut scratch)?
            {
                return Ok(result);
            }
            let loaded = store.load_project(field("checkpoint")?, &mut scratch)?;
            let record = &loaded.record;
            if !scoped(record, root, &identity, allowed) {
                return Err(CHANGED);
            }
            if batch::is_undo(record) {
                return batch::clear(&store, root, record, allowed, &mut scratch);
            }
            reconstruct::reject_active_source_clear(&store, &record.id)?;
            if deletion_backup(record) {
                let saved = record.files.first().ok_or(INVALID)?;
                let target = root.target(&saved.path)?;
                if Identity::dir(&target.directory)? != saved.parent
                    || quarantine_exists(&target, &record.id)?
                {
                    return Err(Rejected(
                        "Deletion recovery must be resolved before clearing its backup",
                    ));
                }
                // A preceding unlink/rename may have succeeded but its
                // directory fsync may have failed or been interrupted.
                // Persist the observed absence before discarding the only
                // signed recovery record. A failed sync must retain it.
                fs::fsync(&target.directory).map_err(|_| CHANGED)?;
                target.check_directory()?;
                if quarantine_exists(&target, &record.id)? {
                    return Err(CHANGED);
                }
                #[cfg(feature = "test-hooks")]
                crash_delete_at("before_backup_clear");
            }
            fs::unlinkat(
                &store.directory,
                format!("{}.json", record.id),
                AtFlags::empty(),
            )
            .map_err(|e| denied(e.into()))?;
            fs::fsync(&store.directory).map_err(|_| Uncertain)?;
            Ok(object(&mut [("cleared", string(&record.id))]))
        }
        "recover_delete" if args.len() == 3 && confirmed => {
            let loaded = store.load_project(field("checkpoint")?, &mut scratch)?;
            let record = &loaded.record;
            if !deletion_backup(record) || !scoped(record, root, &identity, allowed) {
                return Err(CHANGED);
            }
            let saved = record.files.first().ok_or(INVALID)?;
            let target = root.target(&saved.path)?;
            if Identity::dir(&target.directory)? != saved.parent {
                return Err(CHANGED);
            }
            recover_delete(&target, record, loaded.ranged(), &mut scratch)?;
            Ok(object(&mut [
                ("checkpoint", string(&record.id)),
                ("path", string(&saved.path)),
                ("recovered", Value::Bool(true)),
            ]))
        }
        "prune_dirs" if args.len() == 4 && confirmed => {
            let loaded = store.load_project(field("checkpoint")?, &mut scratch)?;
            let record = &loaded.record;
            if record.directories.is_empty() || !scoped(record, root, &identity, allowed) {
                return Err(CHANGED);
            }
            dirs::prune(root, record, field("expect")?)
        }
        _ => Err(INVALID),
    }
}

pub(in crate::tools) fn call_batch(
    config: &Path,
    root: &MutationRoot,
    owner: &str,
    at: u64,
    args: &serde_json::Map<String, Value>,
    allowed: impl Fn(&str) -> bool,
    audit: &mut dyn BatchAudit,
) -> Result<Value, MutationError> {
    batch::call(config, root, owner, at, args, &allowed, audit)
}
