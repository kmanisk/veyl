//! Descriptor-relative atomic reconstruction of proven-absent subtrees.
//! Stages inside the pinned anchor under a reserved name with HMAC-authenticated
//! per-object identity receipts, publishes via `RENAME_NOREPLACE`, and never
//! blindly removes or overwrites unrecognized entries.
use super::super::{Envelope, child_dir, read_private};
use super::{
    CHANGED, FileState, INVALID, Identity, MutationError, MutationRoot, Project, Rejected, Store,
    TREE_FILES, TREE_META_LIMIT, Uncertain,
    batch::{BatchAudit, check_private_file, open_dir},
    batch_dirs, denied, id, path_valid, plain_attributes, same_snapshot,
    storage::{Loaded, Range, stream_verified},
    timestamp,
};
use crate::jobs::store::hmac;
use mcp_gateway::{core::timeshift::valid_id, security::linux_fs::publish_new};
use rustix::{
    fd::{AsFd, OwnedFd},
    fs::{
        self, AtFlags, Dir, FileType, Gid, Mode, OFlags, RenameFlags, ResolveFlags, Timespec,
        Timestamps, Uid,
    },
    io::Errno,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    ffi::OsStr,
    fs::File,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(10);
const RECEIPT_LIMIT: usize = 4096;
const RECON_LIMIT: usize = 64;
const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);
const RESOLVE: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_XDEV)
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS);

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct DirSpec {
    pub(super) rel: String,
    pub(super) path: String,
    pub(super) uid: u32,
    pub(super) gid: u32,
    pub(super) mode: u32,
    pub(super) modified: [i64; 2],
    pub(super) child_count: usize,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct FileSpec {
    pub(super) rel: String,
    pub(super) path: String,
    pub(super) uid: u32,
    pub(super) gid: u32,
    pub(super) mode: u32,
    pub(super) modified: [i64; 2],
    pub(super) accessed: [i64; 2],
    pub(super) size: usize,
    pub(super) digest: [u8; 32],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub(super) id: String,
    pub(super) source: String,
    pub(super) path: String,
    pub(super) revision: String,
    pub(super) root: PathBuf,
    pub(super) workspace_identity: Identity,
    pub(super) anchor: Identity,
    pub(super) stage_name: String,
    pub(super) quarantine_name: String,
    pub(super) dirs: Vec<DirSpec>,
    pub(super) files: Vec<FileSpec>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PhaseReceipt {
    id: String,
    phase: String,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct StageReceipt {
    pub(super) id: String,
    pub(super) stage_identity: Identity,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct ItemIdentity {
    pub(super) id: String,
    pub(super) rel: String,
    pub(super) dir: bool,
    pub(super) identity: Identity,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct StagedReceipt {
    id: String,
    dirs: usize,
    files: usize,
}

fn receipt_key(store: &Store) -> [u8; 32] {
    hmac(&store.key, b"veyl-project-reconstruct-receipt-v1")
}

fn save<T: Serialize>(
    store: &Store,
    dir: &OwnedFd,
    name: &str,
    value: &T,
    limit: usize,
) -> Result<(), MutationError> {
    let payload = serde_json::to_string(value).map_err(|_| INVALID)?;
    let mac = hmac(&receipt_key(store), payload.as_bytes());
    let bytes = serde_json::to_vec(&Envelope { payload, mac }).map_err(|_| INVALID)?;
    if bytes.len() > limit {
        return Err(INVALID);
    }
    publish_new(dir, OsStr::new(name), &bytes).map_err(|_| Uncertain)
}

fn read<T: DeserializeOwned>(
    store: &Store,
    dir: &OwnedFd,
    name: &str,
    limit: usize,
) -> Result<Option<T>, MutationError> {
    let bytes = match read_private(dir, name, limit) {
        Ok(bytes) => bytes,
        Err(e) if e.raw_os_error() == Some(Errno::NOENT.raw_os_error()) => return Ok(None),
        Err(_) => return Err(INVALID),
    };
    let env: Envelope = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    let actual = hmac(&receipt_key(store), env.payload.as_bytes());
    if actual
        .iter()
        .zip(env.mac)
        .fold(0u8, |a, (x, y)| a | (x ^ y))
        != 0
    {
        return Err(INVALID);
    }
    Ok(Some(
        serde_json::from_str(&env.payload).map_err(|_| INVALID)?,
    ))
}

#[cfg(feature = "test-hooks")]
fn crash_at(point: &str) {
    if std::env::var_os("VEYL_TEST_RECONSTRUCT_CRASH").as_deref() == Some(OsStr::new(point)) {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

fn open_rel_dir(parent: impl AsFd, rel: &str) -> Result<OwnedFd, MutationError> {
    let target = if rel.is_empty() { "." } else { rel };
    let fd = fs::openat2(parent, target, DIR_FLAGS, Mode::empty(), RESOLVE).map_err(|_| CHANGED)?;
    let st = fs::fstat(&fd).map_err(|_| CHANGED)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::Directory
        || st.st_uid != rustix::process::geteuid().as_raw()
        || st.st_mode & 0o7000 != 0
    {
        return Err(CHANGED);
    }
    Ok(fd)
}

fn open_rel_file(parent: impl AsFd, name: &OsStr, flags: OFlags) -> Result<File, MutationError> {
    let handle = fs::openat2(
        parent,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        RESOLVE,
    )
    .map_err(|_| CHANGED)?;
    let file =
        mcp_gateway::security::linux_fs::reopen_regular(handle, flags).map_err(|_| CHANGED)?;
    Ok(File::from(file))
}

const MAX_UNDO_SEQ: usize = 16;

// Older reconstruction readers do not understand undo/recovery/clear receipts.
// Keep the native update lock across every new durable format mutation.
fn undo_floor() -> Result<crate::update_cli::PersistentStateFence, MutationError> {
    let floor = crate::update_cli::PersistentStateFence::lock()
        .map_err(|_| Rejected("Checkpoint format update fence unavailable"))?;
    floor
        .publish_checkpoint_undo()
        .map_err(|_| Rejected("Checkpoint undo format floor unavailable"))?;
    Ok(floor)
}

fn save_undo_phase(
    store: &Store,
    dir: &OwnedFd,
    recon_id: &str,
    seq: usize,
    kind: &str,
    phase: &str,
) -> Result<(), MutationError> {
    save(
        store,
        dir,
        &format!("undo-{seq}-{kind}"),
        &PhaseReceipt {
            id: recon_id.to_owned(),
            phase: phase.to_owned(),
        },
        RECEIPT_LIMIT,
    )
}

fn read_undo_phase(
    store: &Store,
    dir: &OwnedFd,
    recon_id: &str,
    seq: usize,
    kind: &str,
) -> Result<Option<String>, MutationError> {
    let rec: Option<PhaseReceipt> = read(store, dir, &format!("undo-{seq}-{kind}"), RECEIPT_LIMIT)?;
    rec.map(|r| {
        if r.id != recon_id {
            return Err(INVALID);
        }
        let valid = match kind {
            "intent" => r.phase == "started",
            "outcome" => matches!(r.phase.as_str(), "quarantined" | "aborted" | "recovered"),
            "recovery" => matches!(r.phase.as_str(), "aborted" | "recovered"),
            _ => false,
        };
        if valid { Ok(r.phase) } else { Err(INVALID) }
    })
    .transpose()
}

struct UndoPhaseState {
    intent: Option<String>,
    outcome: Option<String>,
    recovery: Option<String>,
}

impl UndoPhaseState {
    fn effective(&self) -> Option<&str> {
        self.recovery.as_deref().or(self.outcome.as_deref())
    }
}

fn read_undo_state(
    store: &Store,
    dir: &OwnedFd,
    recon_id: &str,
    seq: usize,
) -> Result<UndoPhaseState, MutationError> {
    let intent = read_undo_phase(store, dir, recon_id, seq, "intent")?;
    let outcome = read_undo_phase(store, dir, recon_id, seq, "outcome")?;
    let recovery = read_undo_phase(store, dir, recon_id, seq, "recovery")?;
    if intent.is_none() && (outcome.is_some() || recovery.is_some()) {
        return Err(INVALID);
    }
    Ok(UndoPhaseState {
        intent,
        outcome,
        recovery,
    })
}

fn latest_undo_seq(_store: &Store, dir: &OwnedFd) -> Result<Option<usize>, MutationError> {
    let mut latest = None;
    for seq in 0..MAX_UNDO_SEQ {
        let has_plan = !batch_dirs::absent(dir, OsStr::new(&format!("undo-{seq}-plan")))?;
        let has_intent = !batch_dirs::absent(dir, OsStr::new(&format!("undo-{seq}-intent")))?;
        if has_plan || has_intent {
            latest = Some(seq);
        }
    }
    Ok(latest)
}

fn save_phase(
    store: &Store,
    dir: &OwnedFd,
    recon_id: &str,
    slot: &str,
    phase: &str,
) -> Result<(), MutationError> {
    save(
        store,
        dir,
        slot,
        &PhaseReceipt {
            id: recon_id.to_owned(),
            phase: phase.to_owned(),
        },
        RECEIPT_LIMIT,
    )
}

fn read_phase(
    store: &Store,
    dir: &OwnedFd,
    recon_id: &str,
    slot: &str,
) -> Result<Option<String>, MutationError> {
    let rec: Option<PhaseReceipt> = read(store, dir, slot, RECEIPT_LIMIT)?;
    rec.map(|r| {
        if r.id != recon_id {
            return Err(INVALID);
        }
        let valid = match slot {
            "phase-intent" => r.phase == "started",
            "phase-outcome" => matches!(r.phase.as_str(), "published" | "aborted" | "uncertain"),
            "phase-recovery" => matches!(r.phase.as_str(), "published" | "aborted"),
            _ => false,
        };
        if valid { Ok(r.phase) } else { Err(INVALID) }
    })
    .transpose()
}

fn plan_valid(plan: &Plan, allowed: &dyn Fn(&str) -> bool) -> bool {
    valid_id(&plan.id)
        && valid_id(&plan.source)
        && plan.revision.len() == 64
        && plan.revision.bytes().all(|b| b.is_ascii_hexdigit())
        && path_valid(&plan.path)
        && plan.stage_name == format!(".mcp-reconstruct-{}", plan.id)
        && plan.quarantine_name == format!(".mcp-reconstruct-undo-{}", plan.id)
        && !plan.dirs.is_empty()
        && plan.dirs.len() + plan.files.len() <= TREE_FILES
        && plan.dirs[0].path == plan.path
        && plan.dirs[0].rel.is_empty()
        && plan
            .dirs
            .iter()
            .all(|d| path_valid(&d.path) && allowed(&d.path) && d.mode & !0o777 == 0)
        && plan.files.iter().all(|f| {
            path_valid(&f.path) && allowed(&f.path) && !f.rel.is_empty() && f.mode & !0o777 == 0
        })
}

fn clear_marker_name(recon_id: &str) -> String {
    format!("{recon_id}-clear")
}

fn is_clear_marker_name(name: &str) -> Option<&str> {
    name.strip_suffix("-clear").filter(|id| valid_id(id))
}

fn recon_ids(store: &Store) -> Result<Vec<String>, MutationError> {
    let Some(base) = open_dir(&store.directory, "reconstructions")? else {
        return Ok(Vec::new());
    };
    let mut ids = Vec::new();
    for item in Dir::read_from(&base).map_err(|_| CHANGED)? {
        let item = item.map_err(|_| CHANGED)?;
        let name = item.file_name().to_str().map_err(|_| INVALID)?;
        if matches!(name, "." | "..") || is_clear_marker_name(name).is_some() {
            continue;
        }
        if !valid_id(name) {
            return Err(INVALID);
        }
        ids.push(name.to_owned());
    }
    ids.sort_unstable();
    Ok(ids)
}

fn load_plan(
    store: &Store,
    recon_id: &str,
    root: &MutationRoot,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<Option<(OwnedFd, Plan)>, MutationError> {
    if !valid_id(recon_id) {
        return Err(INVALID);
    }
    let Some(base) = open_dir(&store.directory, "reconstructions")? else {
        return Ok(None);
    };
    let Some(dir) = open_dir(&base, recon_id)? else {
        return Ok(None);
    };
    let Some(plan): Option<Plan> = read(store, &dir, "plan", TREE_META_LIMIT * 2)? else {
        return Err(INVALID);
    };
    if plan.id != recon_id
        || plan.root != root.path()
        || plan.workspace_identity != Identity::dir(root.directory())?
        || !plan_valid(&plan, allowed)
    {
        return Err(CHANGED);
    }
    Ok(Some((dir, plan)))
}

fn has_clear_marker(store: &Store, recon_id: &str) -> Result<bool, MutationError> {
    if !valid_id(recon_id) {
        return Err(INVALID);
    }
    let Some(base) = open_dir(&store.directory, "reconstructions")? else {
        return Ok(false);
    };
    Ok(!batch_dirs::absent(
        &base,
        OsStr::new(&clear_marker_name(recon_id)),
    )?)
}

fn is_settled(store: &Store, dir: &OwnedFd, recon_id: &str) -> Result<bool, MutationError> {
    if has_clear_marker(store, recon_id)? {
        return Ok(false);
    }
    let intent = read_phase(store, dir, recon_id, "phase-intent")?;
    let outcome = read_phase(store, dir, recon_id, "phase-outcome")?;
    if intent.is_none() && outcome.is_some() {
        return Err(INVALID);
    }
    if !matches!(outcome.as_deref(), Some("published" | "aborted")) {
        return Ok(false);
    }
    if let Some(seq) = latest_undo_seq(store, dir)? {
        let undo = read_undo_state(store, dir, recon_id, seq)?;
        if undo.intent.is_some()
            && !matches!(
                undo.effective(),
                Some("quarantined" | "aborted" | "recovered")
            )
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn require_settled(
    store: &Store,
    root: &MutationRoot,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<(), MutationError> {
    if let Some(base) = open_dir(&store.directory, "reconstructions")? {
        for item in Dir::read_from(&base).map_err(|_| CHANGED)? {
            let item = item.map_err(|_| CHANGED)?;
            let name = item.file_name().to_str().map_err(|_| INVALID)?;
            if is_clear_marker_name(name).is_some() {
                return Err(Rejected(
                    "Interrupted reconstruction clear; confirm clear again",
                ));
            }
        }
    }
    for recon_id in recon_ids(store)? {
        let Some((dir, plan)) = load_plan(store, &recon_id, root, allowed)? else {
            continue;
        };
        if !is_settled(store, &dir, &plan.id)? {
            return Err(Rejected(
                "Interrupted subtree reconstruction requires explicit recovery first",
            ));
        }
    }
    Ok(())
}

pub(super) fn reject_active_source_clear(
    store: &Store,
    source_id: &str,
) -> Result<(), MutationError> {
    let Some(base) = open_dir(&store.directory, "reconstructions")? else {
        return Ok(());
    };
    for item in Dir::read_from(&base).map_err(|_| CHANGED)? {
        let item = item.map_err(|_| CHANGED)?;
        let name = item.file_name().to_str().map_err(|_| INVALID)?;
        if matches!(name, "." | "..") {
            continue;
        }
        if let Some(id_part) = is_clear_marker_name(name) {
            let _: Option<ClearPlan> = read(store, &base, name, TREE_META_LIMIT * 2)?;
            if let Some(dir) = open_dir(&base, id_part)?
                && let Some(plan) = read::<Plan>(store, &dir, "plan", TREE_META_LIMIT * 2)?
                && plan.source == source_id
            {
                return Err(Rejected(
                    "Finish reconstruction clear before clearing source checkpoint",
                ));
            }
            continue;
        }
        if !valid_id(name) {
            return Err(INVALID);
        }
        let Some(dir) = open_dir(&base, name)? else {
            continue;
        };
        let Some(plan): Option<Plan> = read(store, &dir, "plan", TREE_META_LIMIT * 2)? else {
            return Err(INVALID);
        };
        if plan.source == source_id {
            let settled = is_settled(store, &dir, &plan.id)?;
            let undo_outcome = if let Some(seq) = latest_undo_seq(store, &dir)? {
                read_undo_phase(store, &dir, &plan.id, seq, "outcome")?
            } else {
                None
            };
            if !settled || undo_outcome.as_deref() == Some("quarantined") {
                return Err(Rejected(
                    "Resolve pending subtree reconstruction before clearing source checkpoint",
                ));
            }
        }
    }
    Ok(())
}

fn split_rel(rel: &str) -> (&str, &str) {
    match rel.rsplit_once('/') {
        Some((parent, name)) => (parent, name),
        None => ("", rel),
    }
}

fn dir_timestamps(modified: [i64; 2]) -> Timestamps {
    let ts = Timespec {
        tv_sec: modified[0],
        tv_nsec: modified[1] as _,
    };
    Timestamps {
        last_access: ts,
        last_modification: ts,
    }
}

fn file_timestamps(accessed: [i64; 2], modified: [i64; 2]) -> Timestamps {
    Timestamps {
        last_access: Timespec {
            tv_sec: accessed[0],
            tv_nsec: accessed[1] as _,
        },
        last_modification: Timespec {
            tv_sec: modified[0],
            tv_nsec: modified[1] as _,
        },
    }
}

fn create_stage_dirs(
    store: &Store,
    receipt_dir: &OwnedFd,
    stage_fd: &OwnedFd,
    stage_identity: &Identity,
    plan: &Plan,
) -> Result<Vec<Identity>, MutationError> {
    let mut identities = Vec::with_capacity(plan.dirs.len());
    identities.push(stage_identity.clone());
    save(
        store,
        receipt_dir,
        "dir-0",
        &ItemIdentity {
            id: plan.id.clone(),
            rel: String::new(),
            dir: true,
            identity: stage_identity.clone(),
        },
        RECEIPT_LIMIT,
    )?;
    for (idx, d) in plan.dirs.iter().enumerate().skip(1) {
        let (parent_rel, leaf) = split_rel(&d.rel);
        let parent_idx = plan
            .dirs
            .iter()
            .position(|p| p.rel == parent_rel)
            .ok_or(INVALID)?;
        let parent_fd = open_rel_dir(stage_fd, parent_rel)?;
        if Identity::dir(&parent_fd)? != identities[parent_idx] {
            return Err(CHANGED);
        }
        fs::mkdirat(&parent_fd, leaf, Mode::from_raw_mode(0o700)).map_err(|_| CHANGED)?;
        let child_fd = open_rel_dir(&parent_fd, leaf)?;
        let st = fs::fstat(&child_fd).map_err(|_| CHANGED)?;
        let named = fs::statat(&parent_fd, leaf, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| CHANGED)?;
        if !same_snapshot(&st, &named) || st.st_uid != d.uid {
            return Err(CHANGED);
        }
        let child_id = Identity::of(&child_fd, &st)?;
        save(
            store,
            receipt_dir,
            &format!("dir-{idx}"),
            &ItemIdentity {
                id: plan.id.clone(),
                rel: d.rel.clone(),
                dir: true,
                identity: child_id.clone(),
            },
            RECEIPT_LIMIT,
        )?;
        identities.push(child_id);
    }
    Ok(identities)
}

#[allow(clippy::too_many_arguments)]
fn populate_stage_files(
    store: &Store,
    receipt_dir: &OwnedFd,
    stage_fd: &OwnedFd,
    dir_identities: &[Identity],
    plan: &Plan,
    source: &Loaded,
    scratch: &mut [u8],
) -> Result<Vec<Identity>, MutationError> {
    let mut identities = Vec::with_capacity(plan.files.len());
    let euid = rustix::process::geteuid().as_raw();
    for (idx, f) in plan.files.iter().enumerate() {
        if f.uid != euid {
            return Err(Rejected("Reconstruction file ownership differs"));
        }
        let saved = source
            .record
            .files
            .iter()
            .find(|e| e.path == f.path)
            .and_then(|e| e.file.as_deref())
            .ok_or(INVALID)?;
        let (parent_rel, leaf) = split_rel(&f.rel);
        let parent_idx = plan
            .dirs
            .iter()
            .position(|p| p.rel == parent_rel)
            .ok_or(INVALID)?;
        let parent_fd = open_rel_dir(stage_fd, parent_rel)?;
        if Identity::dir(&parent_fd)? != dir_identities[parent_idx] {
            return Err(CHANGED);
        }
        let raw_fd = fs::openat(
            &parent_fd,
            leaf,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(|_| CHANGED)?;
        let mut out_file = File::from(raw_fd);
        source.copy_binary(&saved.content, scratch, &mut out_file)?;
        if f.gid != fs::fstat(&out_file).map_err(|_| CHANGED)?.st_gid {
            fs::fchown(
                &out_file,
                Some(Uid::from_raw(f.uid)),
                Some(Gid::from_raw(f.gid)),
            )
            .map_err(|_| CHANGED)?;
        }
        match fs::fremovexattr(&out_file, "system.posix_acl_access") {
            Ok(()) | Err(Errno::NODATA | Errno::NOTSUP) => {}
            Err(_) => return Err(CHANGED),
        }
        fs::fchmod(&out_file, Mode::from_raw_mode(f.mode)).map_err(|_| CHANGED)?;
        let times = file_timestamps(f.accessed, f.modified);
        fs::futimens(&out_file, &times).map_err(|_| CHANGED)?;
        out_file.sync_all().map_err(|_| CHANGED)?;
        let st = fs::fstat(&out_file).map_err(|_| CHANGED)?;
        let named = fs::statat(&parent_fd, leaf, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| CHANGED)?;
        if !same_snapshot(&st, &named)
            || st.st_nlink != 1
            || (st.st_uid, st.st_gid, st.st_mode & 0o777) != (f.uid, f.gid, f.mode)
            || usize::try_from(st.st_size).ok() != Some(f.size)
            || timestamp(st.st_atime, st.st_atime_nsec)? != f.accessed
            || timestamp(st.st_mtime, st.st_mtime_nsec)? != f.modified
        {
            return Err(CHANGED);
        }
        let file_id = Identity::of(&out_file, &st)?;
        save(
            store,
            receipt_dir,
            &format!("file-{idx}"),
            &ItemIdentity {
                id: plan.id.clone(),
                rel: f.rel.clone(),
                dir: false,
                identity: file_id.clone(),
            },
            RECEIPT_LIMIT,
        )?;
        identities.push(file_id);
    }
    Ok(identities)
}

fn finalize_stage_dir_metadata(
    stage_fd: &OwnedFd,
    dir_identities: &[Identity],
    plan: &Plan,
) -> Result<(), MutationError> {
    let euid = rustix::process::geteuid().as_raw();
    for (idx, d) in plan.dirs.iter().enumerate().rev() {
        if d.uid != euid {
            return Err(Rejected("Reconstruction directory ownership differs"));
        }
        let dir_fd = open_rel_dir(stage_fd, &d.rel)?;
        let st = fs::fstat(&dir_fd).map_err(|_| CHANGED)?;
        if Identity::of(&dir_fd, &st)? != dir_identities[idx] {
            return Err(CHANGED);
        }
        if st.st_gid != d.gid {
            fs::fchown(
                &dir_fd,
                Some(Uid::from_raw(d.uid)),
                Some(Gid::from_raw(d.gid)),
            )
            .map_err(|_| CHANGED)?;
        }
        match fs::fremovexattr(&dir_fd, "system.posix_acl_access") {
            Ok(()) | Err(Errno::NODATA | Errno::NOTSUP) => {}
            Err(_) => return Err(CHANGED),
        }
        let times = dir_timestamps(d.modified);
        fs::futimens(&dir_fd, &times).map_err(|_| CHANGED)?;
        fs::fchmod(&dir_fd, Mode::from_raw_mode(d.mode)).map_err(|_| CHANGED)?;
        fs::fsync(&dir_fd).map_err(|_| CHANGED)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum AccessTimeCheck {
    Exact,
    Published,
}

fn verify_tree_fd(
    tree_fd: &OwnedFd,
    plan: &Plan,
    dir_identities: &[Identity],
    file_identities: &[Identity],
    scratch: &mut [u8],
    access_time: AccessTimeCheck,
) -> Result<(), MutationError> {
    for (idx, d) in plan.dirs.iter().enumerate() {
        let dir_fd = open_rel_dir(tree_fd, &d.rel)?;
        let st = fs::fstat(&dir_fd).map_err(|_| CHANGED)?;
        if Identity::of(&dir_fd, &st)? != dir_identities[idx]
            || (st.st_uid, st.st_gid, st.st_mode & 0o777) != (d.uid, d.gid, d.mode)
            || timestamp(st.st_mtime, st.st_mtime_nsec)? != d.modified
        {
            return Err(CHANGED);
        }
        match fs::flistxattr_query(&dir_fd) {
            Ok(0) | Err(Errno::NOTSUP) => {}
            _ => return Err(CHANGED),
        }
        let mut count = 0usize;
        for entry in Dir::read_from(&dir_fd).map_err(|_| CHANGED)? {
            let entry = entry.map_err(|_| CHANGED)?;
            let name = entry.file_name();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            let name_str = name.to_str().map_err(|_| CHANGED)?;
            let child_rel = if d.rel.is_empty() {
                name_str.to_owned()
            } else {
                format!("{}/{name_str}", d.rel)
            };
            let child_st =
                fs::statat(&dir_fd, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| CHANGED)?;
            let kind = FileType::from_raw_mode(child_st.st_mode);
            if kind == FileType::Directory {
                if !plan.dirs.iter().any(|pd| pd.rel == child_rel) {
                    return Err(CHANGED);
                }
            } else if kind == FileType::RegularFile {
                if !plan.files.iter().any(|pf| pf.rel == child_rel) {
                    return Err(CHANGED);
                }
            } else {
                return Err(CHANGED);
            }
            count += 1;
        }
        if count != d.child_count {
            return Err(CHANGED);
        }
    }
    for (idx, f) in plan.files.iter().enumerate() {
        let (parent_rel, leaf) = split_rel(&f.rel);
        let parent_fd = open_rel_dir(tree_fd, parent_rel)?;
        let file = open_rel_file(
            &parent_fd,
            OsStr::new(leaf),
            OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOATIME,
        )?;
        let st = fs::fstat(&file).map_err(|_| CHANGED)?;
        if Identity::of(&file, &st)? != file_identities[idx]
            || st.st_nlink != 1
            || (st.st_uid, st.st_gid, st.st_mode & 0o777) != (f.uid, f.gid, f.mode)
            || usize::try_from(st.st_size).ok() != Some(f.size)
            // Ordinary reads can advance atime on published files. Exact
            // atime remains required for the private, unpublished stage.
            || (matches!(access_time, AccessTimeCheck::Exact)
                && timestamp(st.st_atime, st.st_atime_nsec)? != f.accessed)
            || timestamp(st.st_mtime, st.st_mtime_nsec)? != f.modified
        {
            return Err(CHANGED);
        }
        plain_attributes(&file)?;
        stream_verified(
            &file,
            Range {
                offset: 0,
                size: f.size,
                digest: f.digest,
            },
            scratch,
            None,
        )?;
        let actual = fs::fstat(&file).map_err(|_| CHANGED)?;
        if !same_snapshot(&st, &actual) || actual.st_nlink != 1 {
            return Err(CHANGED);
        }
    }
    Ok(())
}

// Identity-bound cleanup for stage or quarantine trees: refuses on ANY
// unrecognized entry or identity mismatch without removing unrecognized paths.
pub(super) fn remove_owned_tree(
    anchor_fd: &OwnedFd,
    tree_name: &str,
    tree_identity: &Identity,
    plan: &Plan,
    dir_identities: &[Option<Identity>],
    file_identities: &[Option<Identity>],
) -> Result<(), MutationError> {
    let root_fd = match fs::openat2(anchor_fd, tree_name, DIR_FLAGS, Mode::empty(), RESOLVE) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(()),
        Err(_) => return Err(Uncertain),
    };
    let root_st = fs::fstat(&root_fd).map_err(|_| Uncertain)?;
    if Identity::of(&root_fd, &root_st).map_err(|_| Uncertain)? != *tree_identity {
        return Err(Uncertain);
    }
    let euid = rustix::process::geteuid().as_raw();
    if root_st.st_uid != euid {
        return Err(Uncertain);
    }
    // Check every directory before modifying anything so unexpected entries abort early.
    for (idx, d) in plan.dirs.iter().enumerate() {
        let Some(expected_id) = &dir_identities[idx] else {
            continue;
        };
        let dir_fd = open_rel_dir(&root_fd, &d.rel).map_err(|_| Uncertain)?;
        let st = fs::fstat(&dir_fd).map_err(|_| Uncertain)?;
        if st.st_uid != euid || Identity::of(&dir_fd, &st).map_err(|_| Uncertain)? != *expected_id {
            return Err(Uncertain);
        }
        for entry in Dir::read_from(&dir_fd).map_err(|_| Uncertain)? {
            let entry = entry.map_err(|_| Uncertain)?;
            let name = entry.file_name();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            let name_str = name.to_str().map_err(|_| Uncertain)?;
            let child_rel = if d.rel.is_empty() {
                name_str.to_owned()
            } else {
                format!("{}/{name_str}", d.rel)
            };
            let child_st =
                fs::statat(&dir_fd, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| Uncertain)?;
            let kind = FileType::from_raw_mode(child_st.st_mode);
            if kind == FileType::Directory {
                let d_idx = plan
                    .dirs
                    .iter()
                    .position(|pd| pd.rel == child_rel)
                    .ok_or(Uncertain)?;
                let child_fd = open_rel_dir(&dir_fd, name_str).map_err(|_| Uncertain)?;
                let exp = dir_identities[d_idx].as_ref().ok_or(Uncertain)?;
                if Identity::dir(&child_fd).map_err(|_| Uncertain)? != *exp {
                    return Err(Uncertain);
                }
            } else if kind == FileType::RegularFile && child_st.st_nlink == 1 {
                let f_idx = plan
                    .files
                    .iter()
                    .position(|pf| pf.rel == child_rel)
                    .ok_or(Uncertain)?;
                let child_file = fs::openat2(
                    &dir_fd,
                    name_str,
                    OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                    RESOLVE,
                )
                .map_err(|_| Uncertain)?;
                let exp = file_identities[f_idx].as_ref().ok_or(Uncertain)?;
                let f_st = fs::fstat(&child_file).map_err(|_| Uncertain)?;
                if f_st.st_nlink != 1
                    || Identity::of(&child_file, &f_st).map_err(|_| Uncertain)? != *exp
                {
                    return Err(Uncertain);
                }
            } else {
                return Err(Uncertain);
            }
        }
    }
    // Temporarily ensure owner write/exec on verified directories so read-only dirs can unlink children.
    for d in &plan.dirs {
        if let Ok(dir_fd) = open_rel_dir(&root_fd, &d.rel) {
            let st = fs::fstat(&dir_fd).map_err(|_| Uncertain)?;
            if st.st_mode & 0o700 != 0o700 {
                fs::fchmod(&dir_fd, Mode::from_raw_mode((st.st_mode & 0o777) | 0o700))
                    .map_err(|_| Uncertain)?;
            }
        }
    }
    for (idx, f) in plan.files.iter().enumerate() {
        let Some(exp) = &file_identities[idx] else {
            continue;
        };
        let (parent_rel, leaf) = split_rel(&f.rel);
        let Ok(parent_fd) = open_rel_dir(&root_fd, parent_rel) else {
            continue;
        };
        let handle = match fs::openat2(
            &parent_fd,
            leaf,
            OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
            RESOLVE,
        ) {
            Ok(h) => h,
            Err(Errno::NOENT) => continue,
            Err(_) => return Err(Uncertain),
        };
        let st = fs::fstat(&handle).map_err(|_| Uncertain)?;
        if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
            || st.st_nlink != 1
            || Identity::of(&handle, &st).map_err(|_| Uncertain)? != *exp
        {
            return Err(Uncertain);
        }
        fs::unlinkat(&parent_fd, leaf, AtFlags::empty()).map_err(|_| Uncertain)?;
    }
    for (idx, d) in plan.dirs.iter().enumerate().skip(1).rev() {
        let Some(exp) = &dir_identities[idx] else {
            continue;
        };
        let (parent_rel, leaf) = split_rel(&d.rel);
        let Ok(parent_fd) = open_rel_dir(&root_fd, parent_rel) else {
            continue;
        };
        let child_fd = match open_rel_dir(&parent_fd, leaf) {
            Ok(fd) => fd,
            Err(CHANGED) if batch_dirs::absent(&parent_fd, OsStr::new(leaf)).unwrap_or(false) => {
                continue;
            }
            Err(_) => return Err(Uncertain),
        };
        if Identity::dir(&child_fd).map_err(|_| Uncertain)? != *exp {
            return Err(Uncertain);
        }
        fs::unlinkat(&parent_fd, leaf, AtFlags::REMOVEDIR).map_err(|_| Uncertain)?;
    }
    drop(root_fd);
    fs::unlinkat(anchor_fd, tree_name, AtFlags::REMOVEDIR).map_err(|_| Uncertain)?;
    fs::fsync(anchor_fd).map_err(|_| Uncertain)?;
    if !batch_dirs::absent(anchor_fd, OsStr::new(tree_name)).map_err(|_| Uncertain)? {
        return Err(Uncertain);
    }
    Ok(())
}

fn build_file_specs(record: &Project, root_path: &str) -> Result<Vec<FileSpec>, MutationError> {
    let prefix = Path::new(root_path);
    let mut files = Vec::new();
    for entry in &record.files {
        let Some(state): Option<&FileState<'static>> = entry.file.as_deref() else {
            continue;
        };
        let path = Path::new(&entry.path);
        if !path.starts_with(prefix) {
            continue;
        }
        let rel = path
            .strip_prefix(prefix)
            .ok()
            .and_then(Path::to_str)
            .filter(|s| !s.is_empty())
            .ok_or(INVALID)?;
        let range = Range::decode(&state.content)?;
        let accessed = *state.accessed.as_deref().ok_or(INVALID)?;
        files.push(FileSpec {
            rel: rel.to_owned(),
            path: entry.path.clone(),
            uid: state.uid,
            gid: state.gid,
            mode: state.mode & 0o777,
            modified: state.modified,
            accessed,
            size: range.size,
            digest: range.digest,
        });
    }
    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn reconstruct(
    store: &Store,
    root: &MutationRoot,
    source: &Loaded,
    path: &str,
    expect: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
    audit: &mut dyn BatchAudit,
) -> Result<Value, MutationError> {
    let deadline = Instant::now() + BUDGET;
    super::check_path(path, allowed)?;
    require_settled(store, root, allowed)?;
    if recon_ids(store)?.len() >= RECON_LIMIT {
        return Err(Rejected(
            "Subtree reconstruction receipt retention full; clear an existing receipt",
        ));
    }
    let validated = batch_dirs::validate_reconstruction_plan(
        root,
        &source.record,
        allowed,
        path,
        expect,
        deadline,
    )?;
    let files = build_file_specs(&source.record, path)?;
    let mut dirs = Vec::with_capacity(validated.dirs.len());
    for d in validated.dirs {
        let rel = if d.path == path {
            String::new()
        } else {
            Path::new(&d.path)
                .strip_prefix(Path::new(path))
                .ok()
                .and_then(Path::to_str)
                .filter(|s| !s.is_empty())
                .ok_or(INVALID)?
                .to_owned()
        };
        dirs.push(DirSpec {
            rel,
            path: d.path,
            uid: d.uid,
            gid: d.gid,
            mode: d.mode,
            modified: d.modified,
            child_count: d.child_count,
        });
    }
    let prefix = Path::new(path);
    if !dirs
        .iter()
        .all(|d| d.path == path || Path::new(&d.path).starts_with(prefix))
        || dirs.len() + files.len() > TREE_FILES
    {
        return Err(INVALID);
    }

    let floor = crate::update_cli::PersistentStateFence::lock()
        .map_err(|_| Rejected("Checkpoint format update fence unavailable"))?;
    floor
        .publish_checkpoint_reconstruction()
        .map_err(|_| Rejected("Checkpoint reconstruction format floor unavailable"))?;

    let target = root.target(path)?;
    if Identity::dir(&target.directory)? != validated.anchor
        || !batch_dirs::absent(&target.directory, target.name)?
    {
        return Err(CHANGED);
    }
    let recon_id = id()?;
    let stage_name = format!(".mcp-reconstruct-{recon_id}");
    let quarantine_name = format!(".mcp-reconstruct-undo-{recon_id}");
    if !batch_dirs::absent(&target.directory, OsStr::new(&stage_name))?
        || !batch_dirs::absent(&target.directory, OsStr::new(&quarantine_name))?
    {
        return Err(CHANGED);
    }

    let base = child_dir(&store.directory, "reconstructions").map_err(denied)?;
    let receipt_dir = child_dir(&base, &recon_id).map_err(denied)?;
    let plan = Plan {
        id: recon_id.clone(),
        source: source.record.id.clone(),
        path: path.to_owned(),
        revision: validated.revision.clone(),
        root: root.path().to_owned(),
        workspace_identity: source.record.identity.clone(),
        anchor: validated.anchor,
        stage_name: stage_name.clone(),
        quarantine_name,
        dirs,
        files,
    };
    save(store, &receipt_dir, "plan", &plan, TREE_META_LIMIT * 2)?;
    audit.prepare_path(None)?;
    save_phase(store, &receipt_dir, &recon_id, "phase-intent", "started")?;
    #[cfg(feature = "test-hooks")]
    crash_at("after_intent");

    let mut stage_identity_opt: Option<Identity> = None;
    let mut dir_ids_opt: Vec<Option<Identity>> = vec![None; plan.dirs.len()];
    let mut file_ids_opt: Vec<Option<Identity>> = vec![None; plan.files.len()];

    let staged_result = (|| -> Result<(Identity, Vec<Identity>, Vec<Identity>), MutationError> {
        fs::mkdirat(
            &target.directory,
            stage_name.as_str(),
            Mode::from_raw_mode(0o700),
        )
        .map_err(|_| CHANGED)?;
        let stage_fd = open_rel_dir(&target.directory, &stage_name)?;
        let st = fs::fstat(&stage_fd).map_err(|_| CHANGED)?;
        let named = fs::statat(
            &target.directory,
            stage_name.as_str(),
            AtFlags::SYMLINK_NOFOLLOW,
        )
        .map_err(|_| CHANGED)?;
        if !same_snapshot(&st, &named) || st.st_uid != rustix::process::geteuid().as_raw() {
            return Err(CHANGED);
        }
        let stage_id = Identity::of(&stage_fd, &st)?;
        stage_identity_opt = Some(stage_id.clone());
        save(
            store,
            &receipt_dir,
            "stage",
            &StageReceipt {
                id: recon_id.clone(),
                stage_identity: stage_id.clone(),
            },
            RECEIPT_LIMIT,
        )?;
        fs::fsync(&target.directory).map_err(|_| CHANGED)?;
        #[cfg(feature = "test-hooks")]
        crash_at("after_stage_create");

        let dir_ids = create_stage_dirs(store, &receipt_dir, &stage_fd, &stage_id, &plan)?;
        for (slot, val) in dir_ids_opt.iter_mut().zip(&dir_ids) {
            *slot = Some(val.clone());
        }
        let file_ids = populate_stage_files(
            store,
            &receipt_dir,
            &stage_fd,
            &dir_ids,
            &plan,
            source,
            scratch,
        )?;
        for (slot, val) in file_ids_opt.iter_mut().zip(&file_ids) {
            *slot = Some(val.clone());
        }
        #[cfg(feature = "test-hooks")]
        crash_at("after_stage_populate");

        finalize_stage_dir_metadata(&stage_fd, &dir_ids, &plan)?;
        verify_tree_fd(
            &stage_fd,
            &plan,
            &dir_ids,
            &file_ids,
            scratch,
            AccessTimeCheck::Exact,
        )?;
        fs::fsync(&stage_fd).map_err(|_| CHANGED)?;
        save(
            store,
            &receipt_dir,
            "staged",
            &StagedReceipt {
                id: recon_id.clone(),
                dirs: plan.dirs.len(),
                files: plan.files.len(),
            },
            RECEIPT_LIMIT,
        )?;
        Ok((stage_id, dir_ids, file_ids))
    })();

    let (stage_identity, dir_ids, file_ids) = match staged_result {
        Ok(ok) => ok,
        Err(err) => {
            return abort_before_rename(
                store,
                &receipt_dir,
                &recon_id,
                &target.directory,
                &stage_name,
                stage_identity_opt.as_ref(),
                &plan,
                &dir_ids_opt,
                &file_ids_opt,
                err,
                audit,
            );
        }
    };

    #[cfg(feature = "test-hooks")]
    crash_at("before_rename");

    // Final revalidation before atomic non-replacing publication.
    let pre_rename = (|| -> Result<(), MutationError> {
        if Instant::now() >= deadline {
            return Err(CHANGED);
        }
        target.check_directory()?;
        if Identity::dir(&target.directory)? != plan.anchor
            || !batch_dirs::absent(&target.directory, target.name)?
        {
            return Err(CHANGED);
        }
        let stage_fd = open_rel_dir(&target.directory, &stage_name)?;
        if Identity::dir(&stage_fd)? != stage_identity {
            return Err(CHANGED);
        }
        batch_dirs::validate_reconstruction_plan(
            root,
            &source.record,
            allowed,
            path,
            expect,
            deadline,
        )?;
        fs::fsync(&target.directory).map_err(|_| CHANGED)?;
        Ok(())
    })();
    if let Err(err) = pre_rename {
        return abort_before_rename(
            store,
            &receipt_dir,
            &recon_id,
            &target.directory,
            &stage_name,
            Some(&stage_identity),
            &plan,
            &dir_ids_opt,
            &file_ids_opt,
            err,
            audit,
        );
    }

    fs::renameat_with(
        &target.directory,
        stage_name.as_str(),
        &target.directory,
        target.name,
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| CHANGED)?;
    #[cfg(feature = "test-hooks")]
    crash_at("after_rename");

    let post_rename = (|| -> Result<(), MutationError> {
        fs::fsync(&target.directory).map_err(|_| Uncertain)?;
        if !batch_dirs::absent(&target.directory, OsStr::new(&stage_name)).map_err(|_| Uncertain)? {
            return Err(Uncertain);
        }
        let dest_fd = open_rel_dir(&target.directory, path_leaf(path)?).map_err(|_| Uncertain)?;
        if Identity::dir(&dest_fd).map_err(|_| Uncertain)? != stage_identity {
            return Err(Uncertain);
        }
        verify_tree_fd(
            &dest_fd,
            &plan,
            &dir_ids,
            &file_ids,
            scratch,
            AccessTimeCheck::Published,
        )
        .map_err(|_| Uncertain)?;
        target.check_directory().map_err(|_| Uncertain)?;
        #[cfg(feature = "test-hooks")]
        crash_at("before_outcome");
        save_phase(store, &receipt_dir, &recon_id, "phase-outcome", "published")?;
        Ok(())
    })();

    audit.finish_path(post_rename)?;
    Ok(json!({
        "checkpoint": source.record.id,
        "reconstruction": recon_id,
        "path": plan.path,
        "plan_revision": plan.revision,
        "state": "complete",
        "confirmed": true,
        "directories": plan.dirs.len(),
        "files": plan.files.len(),
    }))
}

#[allow(clippy::too_many_arguments)]
fn abort_before_rename(
    store: &Store,
    receipt_dir: &OwnedFd,
    recon_id: &str,
    anchor_fd: &OwnedFd,
    stage_name: &str,
    stage_identity: Option<&Identity>,
    plan: &Plan,
    dir_ids: &[Option<Identity>],
    file_ids: &[Option<Identity>],
    err: MutationError,
    audit: &mut dyn BatchAudit,
) -> Result<Value, MutationError> {
    let cleanup = if let Some(sid) = stage_identity {
        remove_owned_tree(anchor_fd, stage_name, sid, plan, dir_ids, file_ids)
    } else if batch_dirs::absent(anchor_fd, OsStr::new(stage_name)).unwrap_or(false) {
        Ok(())
    } else {
        Err(Uncertain)
    };
    let final_err = match cleanup {
        Ok(()) => {
            let _ = save_phase(store, receipt_dir, recon_id, "phase-outcome", "aborted");
            err
        }
        Err(u) => u,
    };
    audit.finish_path(Err(final_err)).map(|()| Value::Null)
}

fn path_leaf(path: &str) -> Result<&str, MutationError> {
    Path::new(path)
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or(INVALID)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UndoPlan {
    id: String,
    revision: String,
    quarantine_name: String,
    stage_identity: Identity,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearPlan {
    id: String,
    path: String,
    root: PathBuf,
    quarantine_name: String,
    stage_identity: Option<Identity>,
    finalize_quarantine: bool,
    names: Vec<String>,
}

type PartialIdentities = (Vec<Option<Identity>>, Vec<Option<Identity>>);

struct VerifiedUndo {
    revision: String,
    stage_identity: Identity,
    dir_ids: Vec<Identity>,
    file_ids: Vec<Identity>,
}

fn load_partial_identities(
    store: &Store,
    dir: &OwnedFd,
    plan: &Plan,
) -> Result<PartialIdentities, MutationError> {
    let mut dirs = Vec::with_capacity(plan.dirs.len());
    for (idx, d) in plan.dirs.iter().enumerate() {
        let item: Option<ItemIdentity> = read(store, dir, &format!("dir-{idx}"), RECEIPT_LIMIT)?;
        if let Some(item) = &item
            && (item.id != plan.id || !item.dir || item.rel != d.rel)
        {
            return Err(INVALID);
        }
        dirs.push(item.map(|i| i.identity));
    }
    let mut files = Vec::with_capacity(plan.files.len());
    for (idx, f) in plan.files.iter().enumerate() {
        let item: Option<ItemIdentity> = read(store, dir, &format!("file-{idx}"), RECEIPT_LIMIT)?;
        if let Some(item) = &item
            && (item.id != plan.id || item.dir || item.rel != f.rel)
        {
            return Err(INVALID);
        }
        files.push(item.map(|i| i.identity));
    }
    Ok((dirs, files))
}

fn load_complete_identities(
    store: &Store,
    dir: &OwnedFd,
    plan: &Plan,
) -> Result<(Identity, Vec<Identity>, Vec<Identity>), MutationError> {
    let Some(stage): Option<StageReceipt> = read(store, dir, "stage", RECEIPT_LIMIT)? else {
        return Err(INVALID);
    };
    let Some(staged): Option<StagedReceipt> = read(store, dir, "staged", RECEIPT_LIMIT)? else {
        return Err(INVALID);
    };
    if stage.id != plan.id
        || staged.id != plan.id
        || staged.dirs != plan.dirs.len()
        || staged.files != plan.files.len()
    {
        return Err(INVALID);
    }
    let (partial_dirs, partial_files) = load_partial_identities(store, dir, plan)?;
    let dirs = partial_dirs
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or(INVALID)?;
    let files = partial_files
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or(INVALID)?;
    if dirs.first() != Some(&stage.stage_identity) {
        return Err(INVALID);
    }
    Ok((stage.stage_identity, dirs, files))
}

fn verified_undo_revision(
    store: &Store,
    dir: &OwnedFd,
    anchor_fd: &OwnedFd,
    plan: &Plan,
    undo_outcome: Option<&str>,
    scratch: &mut [u8],
) -> Result<VerifiedUndo, &'static str> {
    if Identity::dir(anchor_fd).map_err(|_| "anchor_changed")? != plan.anchor {
        return Err("anchor_changed");
    }
    if !batch_dirs::absent(anchor_fd, OsStr::new(&plan.stage_name)).unwrap_or(false)
        || !batch_dirs::absent(anchor_fd, OsStr::new(&plan.quarantine_name)).unwrap_or(false)
    {
        return Err("pending_stage_or_quarantine");
    }
    let (stage_identity, dir_ids, file_ids) =
        load_complete_identities(store, dir, plan).map_err(|_| "missing_stage_receipt")?;
    let leaf = path_leaf(&plan.path).map_err(|_| "invalid_path")?;
    let dest_fd = open_rel_dir(anchor_fd, leaf).map_err(|_| "destination_missing")?;
    if Identity::dir(&dest_fd).map_err(|_| "destination_changed")? != stage_identity {
        return Err("destination_identity_mismatch");
    }
    verify_tree_fd(
        &dest_fd,
        plan,
        &dir_ids,
        &file_ids,
        scratch,
        AccessTimeCheck::Published,
    )
    .map_err(|_| "reconstructed_subtree_modified_or_unexpected_entries")?;
    let revision = super::fingerprint(&(
        "veyl-subtree-undo-v1",
        &plan.id,
        &plan.path,
        &stage_identity,
        &dir_ids,
        &file_ids,
        undo_outcome,
    ))
    .map_err(|_| "revision_error")?;
    Ok(VerifiedUndo {
        revision,
        stage_identity,
        dir_ids,
        file_ids,
    })
}

#[cold]
#[inline(never)]
pub(super) fn status(
    store: &Store,
    root: &MutationRoot,
    recon_id: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
) -> Result<Value, MutationError> {
    if has_clear_marker(store, recon_id)? {
        return Ok(json!({
            "reconstruction": recon_id,
            "state": "clearing",
            "undoable": false,
        }));
    }
    let Some((dir, plan)) = load_plan(store, recon_id, root, allowed)? else {
        return Err(INVALID);
    };
    let intent = read_phase(store, &dir, recon_id, "phase-intent")?;
    let outcome = read_phase(store, &dir, recon_id, "phase-outcome")?;
    if intent.is_none() && outcome.is_some() {
        return Err(INVALID);
    }
    let undo = if let Some(seq) = latest_undo_seq(store, &dir)? {
        Some(read_undo_state(store, &dir, recon_id, seq)?)
    } else {
        None
    };
    let undo_intent = undo.as_ref().and_then(|u| u.intent.as_deref());
    let undo_outcome = undo.as_ref().and_then(|u| u.effective());
    let stage: Option<StageReceipt> = read(store, &dir, "stage", RECEIPT_LIMIT)?;
    let target = root.snapshot_target(&plan.path)?;
    let stage_present = !batch_dirs::absent(&target.directory, OsStr::new(&plan.stage_name))?;
    let quarantine_present =
        !batch_dirs::absent(&target.directory, OsStr::new(&plan.quarantine_name))?;
    let dest_matches = match open_rel_dir(&target.directory, path_leaf(&plan.path)?) {
        Ok(fd) => stage
            .as_ref()
            .is_some_and(|s| Identity::dir(&fd).ok().as_ref() == Some(&s.stage_identity)),
        Err(_) => false,
    };
    let state = if undo_intent.is_some() {
        match undo_outcome {
            Some("quarantined") => "quarantined",
            Some("recovered") => "recovered_undo",
            Some("aborted") => "complete",
            _ => "interrupted_or_uncertain",
        }
    } else {
        match outcome.as_deref() {
            Some("published") => "complete",
            Some("aborted") => "aborted",
            _ if intent.is_some() => "interrupted_or_uncertain",
            _ => "not_started",
        }
    };
    let mut result = json!({
        "reconstruction": recon_id,
        "checkpoint": plan.source,
        "path": plan.path,
        "plan_revision": plan.revision,
        "state": state,
        "stage_present": stage_present,
        "quarantine_present": quarantine_present,
        "destination_matches_stage": dest_matches,
        "directories": plan.dirs.len(),
        "files": plan.files.len(),
    });
    if outcome.as_deref() == Some("published")
        && (undo_intent.is_none() || matches!(undo_outcome, Some("aborted" | "recovered")))
    {
        match verified_undo_revision(store, &dir, &target.directory, &plan, undo_outcome, scratch) {
            Ok(verified) => {
                result["undoable"] = Value::Bool(true);
                result["undo_revision"] = Value::String(verified.revision);
            }
            Err(reason) => {
                result["undoable"] = Value::Bool(false);
                result["reason"] = Value::String(reason.to_owned());
            }
        }
    } else {
        result["undoable"] = Value::Bool(false);
    }
    Ok(result)
}

#[cold]
#[inline(never)]
pub(super) fn undo(
    store: &Store,
    root: &MutationRoot,
    recon_id: &str,
    expect: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
    audit: &mut dyn BatchAudit,
) -> Result<Value, MutationError> {
    if has_clear_marker(store, recon_id)? {
        return Err(Rejected(
            "Interrupted reconstruction clear; confirm clear again",
        ));
    }
    let Some((dir, plan)) = load_plan(store, recon_id, root, allowed)? else {
        return Err(INVALID);
    };
    if !is_settled(store, &dir, recon_id)? {
        return Err(Rejected(
            "Interrupted subtree reconstruction requires explicit recovery first",
        ));
    }
    if read_phase(store, &dir, recon_id, "phase-outcome")?.as_deref() != Some("published") {
        return Err(CHANGED);
    }
    let undo_seq = latest_undo_seq(store, &dir)?;
    let undo_state = if let Some(seq) = undo_seq {
        Some(read_undo_state(store, &dir, recon_id, seq)?)
    } else {
        None
    };
    let undo_intent = undo_state.as_ref().and_then(|u| u.intent.as_deref());
    let undo_outcome = undo_state.as_ref().and_then(|u| u.effective());
    if undo_intent.is_some() && undo_outcome == Some("quarantined") {
        return Err(CHANGED);
    }
    let next_seq = undo_seq.map_or(0, |s| s + 1);
    if next_seq >= MAX_UNDO_SEQ {
        return Err(Rejected(
            "Subtree undo history full; clear receipt and recapture",
        ));
    }

    let _floor = undo_floor()?;

    let target = root.target(&plan.path)?;
    let VerifiedUndo {
        revision: actual_rev,
        stage_identity,
        dir_ids,
        file_ids,
    } = verified_undo_revision(store, &dir, &target.directory, &plan, undo_outcome, scratch)
        .map_err(|_| CHANGED)?;
    if actual_rev != expect {
        return Err(CHANGED);
    }

    save(
        store,
        &dir,
        &format!("undo-{next_seq}-plan"),
        &UndoPlan {
            id: plan.id.clone(),
            revision: actual_rev.clone(),
            quarantine_name: plan.quarantine_name.clone(),
            stage_identity: stage_identity.clone(),
        },
        RECEIPT_LIMIT,
    )?;
    audit.prepare_path(None)?;
    save_undo_phase(store, &dir, recon_id, next_seq, "intent", "started")?;
    #[cfg(feature = "test-hooks")]
    crash_at("undo_after_intent");

    let pre = (|| -> Result<(), MutationError> {
        target.check_directory()?;
        if Identity::dir(&target.directory)? != plan.anchor
            || !batch_dirs::absent(&target.directory, OsStr::new(&plan.quarantine_name))?
        {
            return Err(CHANGED);
        }
        let dest_fd = open_rel_dir(&target.directory, path_leaf(&plan.path)?)?;
        if Identity::dir(&dest_fd)? != stage_identity {
            return Err(CHANGED);
        }
        verify_tree_fd(
            &dest_fd,
            &plan,
            &dir_ids,
            &file_ids,
            scratch,
            AccessTimeCheck::Published,
        )?;
        fs::fsync(&target.directory).map_err(|_| CHANGED)?;
        Ok(())
    })();
    if let Err(err) = pre {
        let _ = save_undo_phase(store, &dir, recon_id, next_seq, "outcome", "aborted");
        return audit.finish_path(Err(err)).map(|()| Value::Null);
    }

    if let Err(err) = fs::renameat_with(
        &target.directory,
        target.name,
        &target.directory,
        plan.quarantine_name.as_str(),
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| CHANGED)
    {
        let _ = save_undo_phase(store, &dir, recon_id, next_seq, "outcome", "aborted");
        return audit.finish_path(Err(err)).map(|()| Value::Null);
    }
    #[cfg(feature = "test-hooks")]
    crash_at("undo_after_rename");

    let post = (|| -> Result<(), MutationError> {
        fs::fsync(&target.directory).map_err(|_| Uncertain)?;
        if !batch_dirs::absent(&target.directory, target.name).map_err(|_| Uncertain)? {
            return Err(Uncertain);
        }
        let q_fd = open_rel_dir(&target.directory, &plan.quarantine_name).map_err(|_| Uncertain)?;
        if Identity::dir(&q_fd).map_err(|_| Uncertain)? != stage_identity {
            return Err(Uncertain);
        }
        verify_tree_fd(
            &q_fd,
            &plan,
            &dir_ids,
            &file_ids,
            scratch,
            AccessTimeCheck::Published,
        )
        .map_err(|_| Uncertain)?;
        target.check_directory().map_err(|_| Uncertain)?;
        #[cfg(feature = "test-hooks")]
        crash_at("undo_before_outcome");
        save_undo_phase(store, &dir, recon_id, next_seq, "outcome", "quarantined")?;
        Ok(())
    })();
    audit.finish_path(post)?;
    Ok(json!({
        "reconstruction": recon_id,
        "checkpoint": plan.source,
        "path": plan.path,
        "state": "quarantined",
        "quarantined": true,
        "undo_revision": actual_rev,
        "confirmed": true,
    }))
}

#[cold]
#[inline(never)]
pub(super) fn recover(
    store: &Store,
    root: &MutationRoot,
    recon_id: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
    audit: &mut dyn BatchAudit,
) -> Result<Value, MutationError> {
    if has_clear_marker(store, recon_id)? {
        return Err(Rejected(
            "Interrupted reconstruction clear; confirm clear again",
        ));
    }
    let Some((dir, plan)) = load_plan(store, recon_id, root, allowed)? else {
        return Err(INVALID);
    };
    let intent = read_phase(store, &dir, recon_id, "phase-intent")?;
    let outcome = read_phase(store, &dir, recon_id, "phase-outcome")?;
    let recovery = read_phase(store, &dir, recon_id, "phase-recovery")?;
    if intent.is_none() && (outcome.is_some() || recovery.is_some()) {
        return Err(INVALID);
    }
    let undo_seq = latest_undo_seq(store, &dir)?;
    let undo_state = if let Some(seq) = undo_seq {
        Some(read_undo_state(store, &dir, recon_id, seq)?)
    } else {
        None
    };

    let _floor = undo_floor()?;
    let target = root.target(&plan.path)?;
    if Identity::dir(&target.directory)? != plan.anchor {
        return Err(CHANGED);
    }

    if let Some(seq) = undo_seq
        && let Some(ref undo) = undo_state
        && undo.intent.is_some()
    {
        let effective = undo.effective();
        let q_present = !batch_dirs::absent(&target.directory, OsStr::new(&plan.quarantine_name))?;
        let dest_absent = batch_dirs::absent(&target.directory, target.name)?;
        if effective == Some("aborted") && !q_present {
            return Ok(json!({
                "reconstruction": recon_id,
                "checkpoint": plan.source,
                "path": plan.path,
                "state": "complete",
                "recovered": false,
                "already_settled": true,
                "confirmed": true,
            }));
        }
        if effective == Some("recovered") && !q_present && !dest_absent {
            let (stage_identity, _, _) = load_complete_identities(store, &dir, &plan)?;
            let dest_fd = open_rel_dir(&target.directory, path_leaf(&plan.path)?)?;
            if Identity::dir(&dest_fd)? != stage_identity {
                return Err(CHANGED);
            }
            return Ok(json!({
                "reconstruction": recon_id,
                "checkpoint": plan.source,
                "path": plan.path,
                "state": "recovered_undo",
                "recovered": false,
                "already_settled": true,
                "confirmed": true,
            }));
        }
        let (stage_identity, dir_ids, file_ids) = load_complete_identities(store, &dir, &plan)?;
        let Some(undo_plan): Option<UndoPlan> =
            read(store, &dir, &format!("undo-{seq}-plan"), RECEIPT_LIMIT)?
        else {
            return Err(INVALID);
        };
        if undo_plan.id != plan.id
            || undo_plan.quarantine_name != plan.quarantine_name
            || undo_plan.stage_identity != stage_identity
        {
            return Err(INVALID);
        }
        if !q_present && undo.outcome.is_none() {
            let dest_fd = open_rel_dir(&target.directory, path_leaf(&plan.path)?)?;
            if Identity::dir(&dest_fd)? != stage_identity {
                return Err(Uncertain);
            }
            audit.prepare_path(None)?;
            let res = (|| -> Result<(), MutationError> {
                save_undo_phase(store, &dir, recon_id, seq, "outcome", "aborted")?;
                save_undo_phase(store, &dir, recon_id, seq, "recovery", "aborted")?;
                Ok(())
            })();
            audit.finish_path(res)?;
            return Ok(json!({
                "reconstruction": recon_id,
                "checkpoint": plan.source,
                "path": plan.path,
                "state": "complete",
                "recovered": true,
                "already_settled": false,
                "confirmed": true,
            }));
        }
        if !q_present || !dest_absent {
            return Err(CHANGED);
        }
        let q_fd = open_rel_dir(&target.directory, &plan.quarantine_name)?;
        if Identity::dir(&q_fd)? != stage_identity {
            return Err(CHANGED);
        }
        verify_tree_fd(
            &q_fd,
            &plan,
            &dir_ids,
            &file_ids,
            scratch,
            AccessTimeCheck::Published,
        )?;
        drop(q_fd);
        audit.prepare_path(None)?;
        let write_outcome = undo.outcome.is_none();
        let recover_op = (|| -> Result<(), MutationError> {
            target.check_directory()?;
            fs::fsync(&target.directory).map_err(|_| CHANGED)?;
            fs::renameat_with(
                &target.directory,
                plan.quarantine_name.as_str(),
                &target.directory,
                target.name,
                RenameFlags::NOREPLACE,
            )
            .map_err(|_| CHANGED)?;
            fs::fsync(&target.directory).map_err(|_| Uncertain)?;
            if !batch_dirs::absent(&target.directory, OsStr::new(&plan.quarantine_name))
                .map_err(|_| Uncertain)?
            {
                return Err(Uncertain);
            }
            let dest_fd =
                open_rel_dir(&target.directory, path_leaf(&plan.path)?).map_err(|_| Uncertain)?;
            if Identity::dir(&dest_fd).map_err(|_| Uncertain)? != stage_identity {
                return Err(Uncertain);
            }
            verify_tree_fd(
                &dest_fd,
                &plan,
                &dir_ids,
                &file_ids,
                scratch,
                AccessTimeCheck::Published,
            )
            .map_err(|_| Uncertain)?;
            target.check_directory().map_err(|_| Uncertain)?;
            if write_outcome {
                save_undo_phase(store, &dir, recon_id, seq, "outcome", "recovered")?;
            }
            save_undo_phase(store, &dir, recon_id, seq, "recovery", "recovered")?;
            Ok(())
        })();
        audit.finish_path(recover_op)?;
        return Ok(json!({
            "reconstruction": recon_id,
            "checkpoint": plan.source,
            "path": plan.path,
            "state": "recovered_undo",
            "recovered": true,
            "already_settled": false,
            "confirmed": true,
        }));
    }

    let stage_present = !batch_dirs::absent(&target.directory, OsStr::new(&plan.stage_name))?;
    if matches!(outcome.as_deref(), Some("published" | "aborted")) {
        if stage_present {
            return Err(Uncertain);
        }
        let state = if outcome.as_deref() == Some("published") {
            "complete"
        } else {
            "aborted"
        };
        return Ok(json!({
            "reconstruction": recon_id,
            "checkpoint": plan.source,
            "path": plan.path,
            "state": state,
            "recovered": false,
            "already_settled": true,
            "confirmed": true,
        }));
    }
    if intent.is_none() {
        return Err(INVALID);
    }
    let stage: Option<StageReceipt> = read(store, &dir, "stage", RECEIPT_LIMIT)?;
    if let Some(ref sr) = stage
        && sr.id != plan.id
    {
        return Err(INVALID);
    }

    let Some(stage_receipt) = stage else {
        if stage_present {
            return Err(Uncertain);
        }
        audit.prepare_path(None)?;
        let res = (|| -> Result<(), MutationError> {
            save_phase(store, &dir, recon_id, "phase-outcome", "aborted")?;
            save_phase(store, &dir, recon_id, "phase-recovery", "aborted")?;
            Ok(())
        })();
        audit.finish_path(res)?;
        return Ok(json!({
            "reconstruction": recon_id,
            "checkpoint": plan.source,
            "path": plan.path,
            "state": "aborted",
            "recovered": true,
            "already_settled": false,
            "confirmed": true,
        }));
    };

    if stage_present {
        let (dir_ids_opt, file_ids_opt) = load_partial_identities(store, &dir, &plan)?;
        audit.prepare_path(None)?;
        let abort_op = (|| -> Result<(), MutationError> {
            remove_owned_tree(
                &target.directory,
                &plan.stage_name,
                &stage_receipt.stage_identity,
                &plan,
                &dir_ids_opt,
                &file_ids_opt,
            )?;
            save_phase(store, &dir, recon_id, "phase-outcome", "aborted")?;
            save_phase(store, &dir, recon_id, "phase-recovery", "aborted")?;
            Ok(())
        })();
        audit.finish_path(abort_op)?;
        return Ok(json!({
            "reconstruction": recon_id,
            "checkpoint": plan.source,
            "path": plan.path,
            "state": "aborted",
            "recovered": true,
            "already_settled": false,
            "confirmed": true,
        }));
    }

    // Stage directory is absent; only finish if destination is the exact stage inode.
    let (stage_identity, dir_ids, file_ids) = load_complete_identities(store, &dir, &plan)?;
    let dest_fd = open_rel_dir(&target.directory, path_leaf(&plan.path)?).map_err(|_| Uncertain)?;
    if Identity::dir(&dest_fd).map_err(|_| Uncertain)? != stage_identity {
        return Err(Uncertain);
    }
    audit.prepare_path(None)?;
    let finish_op = (|| -> Result<(), MutationError> {
        fs::fsync(&target.directory).map_err(|_| Uncertain)?;
        verify_tree_fd(
            &dest_fd,
            &plan,
            &dir_ids,
            &file_ids,
            scratch,
            AccessTimeCheck::Published,
        )
        .map_err(|_| Uncertain)?;
        target.check_directory().map_err(|_| Uncertain)?;
        save_phase(store, &dir, recon_id, "phase-outcome", "published")?;
        save_phase(store, &dir, recon_id, "phase-recovery", "published")?;
        Ok(())
    })();
    audit.finish_path(finish_op)?;
    Ok(json!({
        "reconstruction": recon_id,
        "checkpoint": plan.source,
        "path": plan.path,
        "state": "complete",
        "recovered": true,
        "already_settled": false,
        "confirmed": true,
    }))
}

fn known_undo_receipt_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("undo-") else {
        return false;
    };
    let Some((seq_s, kind)) = rest.split_once('-') else {
        return false;
    };
    seq_s
        .parse::<usize>()
        .ok()
        .is_some_and(|s| s < MAX_UNDO_SEQ && seq_s.len() <= 2)
        && matches!(kind, "plan" | "intent" | "outcome" | "recovery")
}

fn known_receipt_name(name: &str, plan: &Plan) -> bool {
    matches!(
        name,
        "plan" | "phase-intent" | "phase-outcome" | "phase-recovery" | "stage" | "staged"
    ) || known_undo_receipt_name(name)
        || name
            .strip_prefix("dir-")
            .and_then(|s| s.parse::<usize>().ok())
            .is_some_and(|i| i < plan.dirs.len())
        || name
            .strip_prefix("file-")
            .and_then(|s| s.parse::<usize>().ok())
            .is_some_and(|i| i < plan.files.len())
        || name.strip_prefix(".mcp-publish-").is_some_and(valid_id)
}

fn collect_receipt_names(dir: &OwnedFd, plan: &Plan) -> Result<Vec<String>, MutationError> {
    let mut names = Vec::new();
    for item in Dir::read_from(dir).map_err(|_| CHANGED)? {
        let item = item.map_err(|_| CHANGED)?;
        let name = item.file_name().to_str().map_err(|_| INVALID)?;
        if matches!(name, "." | "..") {
            continue;
        }
        if names.len() >= TREE_FILES * 2 + MAX_UNDO_SEQ * 4 + 16 || !known_receipt_name(name, plan)
        {
            return Err(INVALID);
        }
        check_private_file(dir, name)?;
        names.push(name.to_owned());
    }
    names.sort_unstable();
    Ok(names)
}

#[cold]
#[inline(never)]
pub(super) fn clear(
    store: &Store,
    root: &MutationRoot,
    recon_id: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
) -> Result<Option<Value>, MutationError> {
    let Some((dir, plan)) = load_plan(store, recon_id, root, allowed)? else {
        return Ok(None);
    };
    if !is_settled(store, &dir, recon_id)? {
        return Err(Rejected(
            "Interrupted subtree reconstruction requires explicit recovery first",
        ));
    }
    let target = root.target(&plan.path)?;
    if Identity::dir(&target.directory)? != plan.anchor {
        return Err(CHANGED);
    }
    if !batch_dirs::absent(&target.directory, OsStr::new(&plan.stage_name))? {
        return Err(Rejected(
            "Interrupted subtree reconstruction stage must be recovered before clear",
        ));
    }
    let finalize_quarantine = if let Some(seq) = latest_undo_seq(store, &dir)? {
        read_undo_state(store, &dir, recon_id, seq)?.effective() == Some("quarantined")
    } else {
        false
    };
    let q_present = !batch_dirs::absent(&target.directory, OsStr::new(&plan.quarantine_name))?;
    let mut stage_id_opt = None;
    if q_present {
        if !finalize_quarantine {
            return Err(Rejected(
                "Quarantined subtree requires recovery before clear",
            ));
        }
        let (stage_identity, dir_ids, file_ids) = load_complete_identities(store, &dir, &plan)?;
        let q_fd = open_rel_dir(&target.directory, &plan.quarantine_name)?;
        if Identity::dir(&q_fd)? != stage_identity {
            return Err(CHANGED);
        }
        verify_tree_fd(
            &q_fd,
            &plan,
            &dir_ids,
            &file_ids,
            scratch,
            AccessTimeCheck::Published,
        )
        .map_err(|_| {
            Rejected(
                "Quarantined subtree contains unexpected or modified entries; refusing deletion",
            )
        })?;
        stage_id_opt = Some(stage_identity);
    }
    let _floor = undo_floor()?;
    let names = collect_receipt_names(&dir, &plan)?;
    let base = child_dir(&store.directory, "reconstructions").map_err(denied)?;
    let clear_plan = ClearPlan {
        id: plan.id.clone(),
        path: plan.path.clone(),
        root: plan.root.clone(),
        quarantine_name: plan.quarantine_name.clone(),
        stage_identity: stage_id_opt,
        finalize_quarantine,
        names,
    };
    save(
        store,
        &base,
        &clear_marker_name(recon_id),
        &clear_plan,
        TREE_META_LIMIT * 2,
    )?;
    #[cfg(feature = "test-hooks")]
    crash_at("clear_after_marker");
    resume_clear_locked(
        store,
        root,
        recon_id,
        allowed,
        scratch,
        Some(&target.directory),
    )?
    .map(Some)
    .ok_or(Uncertain)
}

#[cold]
#[inline(never)]
pub(super) fn resume_clear(
    store: &Store,
    root: &MutationRoot,
    recon_id: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
) -> Result<Option<Value>, MutationError> {
    if !has_clear_marker(store, recon_id)? {
        return Ok(None);
    }
    let _floor = undo_floor()?;
    resume_clear_locked(store, root, recon_id, allowed, scratch, None)
}

fn resume_clear_locked(
    store: &Store,
    root: &MutationRoot,
    recon_id: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
    locked_anchor: Option<&OwnedFd>,
) -> Result<Option<Value>, MutationError> {
    if !valid_id(recon_id) {
        return Err(INVALID);
    }
    let Some(base) = open_dir(&store.directory, "reconstructions")? else {
        return Ok(None);
    };
    let marker = clear_marker_name(recon_id);
    let Some(clear_plan): Option<ClearPlan> = read(store, &base, &marker, TREE_META_LIMIT * 2)?
    else {
        return Ok(None);
    };
    if clear_plan.id != recon_id
        || clear_plan.root != root.path()
        || !path_valid(&clear_plan.path)
        || !allowed(&clear_plan.path)
    {
        return Err(CHANGED);
    }
    if let Some(dir) = open_dir(&base, recon_id)? {
        let Some(plan): Option<Plan> = read(store, &dir, "plan", TREE_META_LIMIT * 2)? else {
            return Err(INVALID);
        };
        if plan.id != recon_id || plan.root != root.path() || !plan_valid(&plan, allowed) {
            return Err(CHANGED);
        }
        if clear_plan.finalize_quarantine {
            let owned_target;
            let anchor_fd = match locked_anchor {
                Some(fd) => fd,
                None => {
                    owned_target = root.target(&plan.path)?;
                    &owned_target.directory
                }
            };
            if !batch_dirs::absent(anchor_fd, OsStr::new(&plan.quarantine_name))? {
                let stage_identity = clear_plan.stage_identity.as_ref().ok_or(INVALID)?;
                let (loaded_sid, dir_ids, file_ids) = load_complete_identities(store, &dir, &plan)?;
                if loaded_sid != *stage_identity {
                    return Err(CHANGED);
                }
                let q_fd = open_rel_dir(anchor_fd, &plan.quarantine_name)?;
                if Identity::dir(&q_fd)? != loaded_sid {
                    return Err(CHANGED);
                }
                verify_tree_fd(&q_fd, &plan, &dir_ids, &file_ids, scratch, AccessTimeCheck::Published).map_err(|_| {
                    Rejected(
                        "Quarantined subtree contains unexpected or modified entries; refusing deletion",
                    )
                })?;
                drop(q_fd);
                let (d_opt, f_opt) = load_partial_identities(store, &dir, &plan)?;
                remove_owned_tree(
                    anchor_fd,
                    &plan.quarantine_name,
                    &loaded_sid,
                    &plan,
                    &d_opt,
                    &f_opt,
                )?;
            }
        }
        #[cfg(feature = "test-hooks")]
        crash_at("clear_after_finalize");

        let existing = collect_receipt_names(&dir, &plan)?;
        for name in existing {
            check_private_file(&dir, &name)?;
            fs::unlinkat(&dir, name.as_str(), AtFlags::empty()).map_err(|_| Uncertain)?;
        }
        fs::fsync(&dir).map_err(|_| Uncertain)?;
        let pinned = fs::fstat(&dir).map_err(|_| Uncertain)?;
        let named =
            fs::statat(&base, recon_id, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| Uncertain)?;
        if (pinned.st_dev, pinned.st_ino) != (named.st_dev, named.st_ino) {
            return Err(Uncertain);
        }
        fs::unlinkat(&base, recon_id, AtFlags::REMOVEDIR).map_err(|_| Uncertain)?;
    }
    fs::fsync(&base).map_err(|_| Uncertain)?;
    check_private_file(&base, &marker)?;
    fs::unlinkat(&base, marker.as_str(), AtFlags::empty()).map_err(|_| Uncertain)?;
    fs::fsync(&base).map_err(|_| Uncertain)?;
    Ok(Some(json!({
        "cleared": recon_id,
        "reconstruction": recon_id,
        "finalized_quarantine": clear_plan.finalize_quarantine,
    })))
}
