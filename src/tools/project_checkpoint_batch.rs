//! Revision-confirmed, crash-recoverable batch restoration.
//! Each file publication is atomic; the batch is intentionally not a global
//! filesystem transaction. Immutable signed receipts never authorize replay.
use super::super::{Envelope, child_dir, open_private_record, private_dir};
use super::{
    CHANGED, Entry, INVALID, Identity, MAX_TEXT_BYTES, MutationError, MutationRoot, Project,
    Rejected, Store, TREE_FILES, TREE_META_LIMIT, Uncertain, batch_dirs, binary, denied,
    fingerprint, id, quarantine_exists, recover_delete_at, remove_created_at, scoped,
    storage::{Loaded, MAGIC, Metadata, Range, hex_digest},
    tree, verify_target,
};
use crate::jobs::store::hmac;
use mcp_gateway::{
    core::timeshift::valid_id,
    security::{audit::StageProof, linux_fs::publish_new},
};
use rustix::{
    fd::OwnedFd,
    fs::{self, AtFlags, Dir, FileType, Mode, OFlags, ResolveFlags},
    io::Errno,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(10);
const RECEIPT_LIMIT: usize = 4096;

pub(in crate::tools) trait BatchAudit {
    fn prepare_path(&mut self, proof: Option<&StageProof>) -> Result<(), MutationError>;
    fn finish_path(&mut self, result: Result<(), MutationError>) -> Result<(), MutationError>;
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Item {
    path: String,
    state: String,
    guard: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    undo: String,
    source: String,
    revision: String,
    items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    directories: Vec<batch_dirs::Item>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Receipt {
    undo: String,
    index: usize,
    phase: String,
}

pub(super) fn is_undo(record: &Project) -> bool {
    record
        .request_id
        .strip_prefix("batch:")
        .is_some_and(valid_id)
}

fn key(record: &Project, path: &str) -> String {
    format!(
        "{}-{}",
        record.id,
        hex_digest(&Sha256::digest(path.as_bytes()).into())
    )
}

pub(super) fn check_quarantine(
    root: &MutationRoot,
    record: &Project,
    path: &str,
) -> Result<(), MutationError> {
    if quarantine_exists(&root.target(path)?, &key(record, path))? {
        return Err(Rejected(
            "Interrupted batch deletion requires recover_batch_delete first",
        ));
    }
    Ok(())
}

fn guard(entry: &Entry<'static>) -> Result<String, MutationError> {
    // Range offsets are storage layout, not filesystem state.
    let file = entry
        .file
        .as_ref()
        .map(|f| {
            let r = Range::decode(&f.content)?;
            Ok::<_, MutationError>((
                &f.identity,
                f.uid,
                f.gid,
                f.mode,
                f.modified,
                f.changed,
                &f.accessed,
                r.size,
                r.digest,
            ))
        })
        .transpose()?;
    fingerprint(&(&entry.path, &entry.parent, file))
}

fn compare(
    root: &MutationRoot,
    source: &Project,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
    deadline: Instant,
) -> Result<Vec<Item>, MutationError> {
    if !source.whole_project || !source.binary {
        return Err(INVALID);
    }
    // An undo record contains only affected paths. Never infer that other
    // paths were absent from a partial undo snapshot.
    let mut paths = if is_undo(source) {
        Vec::new()
    } else {
        tree::inventory(root, allowed, deadline)?
    };
    paths.extend(source.files.iter().map(|e| e.path.clone()));
    paths.sort_unstable();
    paths.dedup();
    if paths.len() > TREE_FILES {
        return Err(Rejected("Batch exceeds path limit"));
    }
    let mut items = Vec::new();
    for path in paths {
        if Instant::now() >= deadline {
            return Err(Rejected("Batch comparison budget exceeded"));
        }
        let saved = source.files.iter().find(|e| e.path == path);
        let observed = (|| {
            if is_undo(source) {
                check_quarantine(root, source, &path)?;
            }
            // Refuse unknown/excluded paths before opening their contents.
            // Legacy inventories provide no complete absence proof.
            if saved.is_none()
                && !source
                    .tree_inventory
                    .as_ref()
                    .is_some_and(|before| before.proves_absence(&path))
            {
                return Err(Rejected(
                    "Path absence was not established at checkpoint capture",
                ));
            }
            let target = root.target(&path)?;
            let (now, _) = binary::current(&target, &path, scratch)?;
            if saved.is_some_and(|e| e.parent != now.parent || !binary::permitted(&now, e)) {
                return Err(CHANGED);
            }
            let desired = saved.and_then(|e| e.file.as_deref());
            let state = match (now.file.as_deref(), desired) {
                (None, None) => return Ok(None),
                (Some(c), Some(d)) if binary::same_content(c, d)? => return Ok(None),
                (Some(_), None) => "created",
                (None, Some(_)) => "deleted",
                _ => "modified",
            };
            Ok(Some((state, guard(&now)?)))
        })();
        match observed {
            Ok(Some((state, guard))) => items.push(Item {
                path,
                state: state.into(),
                guard: Some(guard),
            }),
            Ok(None) => (),
            Err(Rejected(_)) => items.push(Item {
                path,
                state: "unsupported_or_changed".into(),
                guard: None,
            }),
            Err(Uncertain) => return Err(Uncertain),
        }
    }
    Ok(items)
}

fn revision(
    source: &Project,
    items: &[Item],
    directories: &[batch_dirs::Item],
) -> Result<String, MutationError> {
    if directories.is_empty() {
        fingerprint(&(source.id.as_str(), items))
    } else {
        fingerprint(&(source.id.as_str(), items, directories))
    }
}

fn receipt_key(store: &Store) -> [u8; 32] {
    hmac(&store.key, b"veyl-project-batch-receipt-v1")
}

fn save<T: Serialize>(
    store: &Store,
    dir: &OwnedFd,
    name: &str,
    value: &T,
    limit: usize,
) -> Result<(), MutationError> {
    // Small receipt/plan metadata uses the existing bounded inline
    // serializer. Keep the exact legacy envelope and MAC bytes.
    #[derive(Serialize)]
    struct BorrowedEnvelope<'a> {
        payload: &'a str,
        mac: [u8; 32],
    }
    let mut payload_inline = [0u8; 2048];
    let mut payload = Metadata::new(&mut payload_inline, limit);
    serde_json::to_writer(&mut payload, value).map_err(|_| INVALID)?;
    let payload = std::str::from_utf8(payload.bytes()).map_err(|_| INVALID)?;
    let mac = hmac(&receipt_key(store), payload.as_bytes());
    let mut envelope_inline = [0u8; 2048];
    let mut envelope = Metadata::new(&mut envelope_inline, limit);
    serde_json::to_writer(&mut envelope, &BorrowedEnvelope { payload, mac })
        .map_err(|_| INVALID)?;
    publish_new(dir, OsStr::new(name), envelope.bytes()).map_err(|_| Uncertain)
}

fn read<T: DeserializeOwned>(
    store: &Store,
    dir: &OwnedFd,
    name: &str,
    limit: usize,
) -> Result<Option<T>, MutationError> {
    let (mut file, size) = match open_private_record(dir, name, limit) {
        Ok(record) => record,
        Err(e) if e.raw_os_error() == Some(Errno::NOENT.raw_os_error()) => return Ok(None),
        Err(_) => return Err(INVALID),
    };
    let env: Envelope = {
        let mut inline = [0u8; 2048];
        let mut spill = Vec::new();
        let bytes = if size <= inline.len() {
            &mut inline[..size]
        } else {
            spill.resize(size, 0);
            spill.as_mut_slice()
        };
        file.read_exact(bytes).map_err(|_| INVALID)?;
        // Retain the original exact-length check, including growth.
        if file.read(&mut [0u8; 1]).map_err(|_| INVALID)? != 0 {
            return Err(INVALID);
        }
        serde_json::from_slice(bytes).map_err(|_| INVALID)?
    };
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

pub(super) fn open_dir(parent: &OwnedFd, name: &str) -> Result<Option<OwnedFd>, MutationError> {
    match fs::openat2(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_SYMLINKS,
    ) {
        Ok(fd) => {
            private_dir(&fd).map_err(denied)?;
            Ok(Some(fd))
        }
        Err(Errno::NOENT) => Ok(None),
        Err(_) => Err(INVALID),
    }
}

fn receipt_dir(store: &Store, undo: &str) -> Result<Option<OwnedFd>, MutationError> {
    if !valid_id(undo) {
        return Err(INVALID);
    }
    match open_dir(&store.directory, "batches")? {
        Some(parent) => open_dir(&parent, undo),
        None => Ok(None),
    }
}

fn save_phase(
    store: &Store,
    dir: &OwnedFd,
    undo: &str,
    index: usize,
    name: &str,
    phase: &str,
) -> Result<(), MutationError> {
    save(
        store,
        dir,
        &format!("{index}-{name}"),
        &Receipt {
            undo: undo.into(),
            index,
            phase: phase.into(),
        },
        RECEIPT_LIMIT,
    )
}

fn read_phase(
    store: &Store,
    dir: &OwnedFd,
    undo: &str,
    index: usize,
    name: &str,
) -> Result<Option<String>, MutationError> {
    let receipt: Option<Receipt> = read(store, dir, &format!("{index}-{name}"), RECEIPT_LIMIT)?;
    receipt
        .map(|r| {
            if r.undo != undo || r.index != index {
                return Err(INVALID);
            }
            let valid = match name {
                "intent" => r.phase == "started",
                "outcome" => matches!(
                    r.phase.as_str(),
                    "restored" | "pruned" | "skipped" | "failed" | "uncertain"
                ),
                "recovery" => r.phase == "recovered",
                _ => false,
            };
            if !valid {
                return Err(INVALID);
            }
            Ok(r.phase)
        })
        .transpose()
}

// Clearing is an explicit, restartable private-store transaction. A signed
// marker in the parent survives receipt-directory removal and record unlink.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearPlan {
    undo: String,
    root: PathBuf,
    identity: Identity,
    paths: Vec<String>,
    names: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    retained: Vec<(usize, batch_dirs::Item)>,
}

fn clear_name(id: &str) -> String {
    format!("{id}-clear")
}

fn clearing(store: &Store, id: &str) -> Result<Option<(OwnedFd, ClearPlan)>, MutationError> {
    if !valid_id(id) {
        return Err(INVALID);
    }
    let Some(base) = open_dir(&store.directory, "batches")? else {
        return Ok(None);
    };
    let Some(plan): Option<ClearPlan> = read(store, &base, &clear_name(id), TREE_META_LIMIT * 2)?
    else {
        return Ok(None);
    };
    if plan.undo != id
        || plan.paths.len() > TREE_FILES
        || plan.names.len() > TREE_FILES * 3 + 16
        || plan.retained.len() > TREE_FILES
        || !plan.retained.iter().all(|(index, item)| {
            *index < TREE_FILES && item.state.is_some() && super::path_valid(&item.path)
        })
        || !plan.retained.windows(2).all(|w| w[0].0 < w[1].0)
        || !plan.paths.iter().all(|p| super::path_valid(p))
        || !plan.names.windows(2).all(|w| w[0] < w[1])
        || !plan
            .names
            .iter()
            .all(|n| receipt_name(n).is_some() || temp_name(n) || n == "plan")
    {
        return Err(INVALID);
    }
    Ok(Some((base, plan)))
}

pub(super) fn check_not_clearing(store: &Store, record: &Project) -> Result<(), MutationError> {
    if is_undo(record) && clearing(store, &record.id)?.is_some() {
        return Err(Rejected(
            "Batch undo clear interrupted; confirm clear again",
        ));
    }
    Ok(())
}

fn clear_scope(
    plan: &ClearPlan,
    root: &MutationRoot,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<(), MutationError> {
    if plan.root != root.path()
        || plan.identity != Identity::dir(root.directory())?
        || !plan.paths.iter().all(|p| allowed(p))
        || !plan
            .retained
            .iter()
            .all(|(_, item)| batch_dirs::valid(std::slice::from_ref(item), allowed))
    {
        return Err(CHANGED);
    }
    Ok(())
}

fn check_clear_quarantines(
    root: &MutationRoot,
    undo: &Project,
    retained: &[(usize, batch_dirs::Item)],
    allow_finalized: bool,
) -> Result<(), MutationError> {
    for entry in &undo.files {
        let target = match root.target(&entry.path) {
            Ok(target) => target,
            Err(error) => {
                let parent = Path::new(&entry.path).parent().ok_or(INVALID)?;
                let Some((index, item)) =
                    retained.iter().find(|(_, i)| Path::new(&i.path) == parent)
                else {
                    return Err(error);
                };
                if !batch_dirs::parent_retained(
                    root,
                    &undo.id,
                    *index,
                    item,
                    &entry.parent,
                    allow_finalized,
                )? {
                    return Err(error);
                }
                continue;
            }
        };
        if Identity::dir(&target.directory)? != entry.parent
            || quarantine_exists(&target, &key(undo, &entry.path))?
        {
            return Err(Rejected(
                "Resolve batch quarantine or parent conflict before clear",
            ));
        }
        fs::fsync(&target.directory).map_err(|_| CHANGED)?;
        target.check_directory()?;
        if quarantine_exists(&target, &key(undo, &entry.path))? {
            return Err(CHANGED);
        }
    }
    Ok(())
}

fn temp_name(name: &str) -> bool {
    name.strip_prefix(".mcp-publish-").is_some_and(valid_id)
}

fn receipt_name(name: &str) -> Option<(usize, &str)> {
    let (index, phase) = name.split_once('-')?;
    let n = index.parse::<usize>().ok()?;
    if n >= TREE_FILES
        || n.to_string() != index
        || !matches!(phase, "intent" | "outcome" | "recovery")
    {
        return None;
    }
    Some((n, phase))
}

pub(super) fn check_private_file(dir: &OwnedFd, name: &str) -> Result<(), MutationError> {
    let st = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| CHANGED)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || st.st_nlink != 1
        || st.st_uid != rustix::process::geteuid().as_raw()
        || st.st_mode & 0o7777 != 0o600
    {
        return Err(CHANGED);
    }
    Ok(())
}

fn names(dir: &OwnedFd) -> Result<Vec<String>, MutationError> {
    let mut names = Vec::new();
    for item in Dir::read_from(dir).map_err(|_| CHANGED)? {
        let item = item.map_err(|_| CHANGED)?;
        let name = item.file_name().to_str().map_err(|_| INVALID)?;
        if matches!(name, "." | "..") {
            continue;
        }
        if names.len() >= TREE_FILES * 3 + 16 {
            return Err(INVALID);
        }
        check_private_file(dir, name)?;
        names.push(name.to_owned());
    }
    names.sort_unstable();
    Ok(names)
}

pub(super) fn clear(
    store: &Store,
    root: &MutationRoot,
    undo: &Project,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
) -> Result<Value, MutationError> {
    if !is_undo(undo) {
        return Err(INVALID);
    }
    // Authenticate every durable receipt before authorizing its disposal.
    status(store, root, undo, allowed)?;
    let mut paths: Vec<String> = undo.files.iter().map(|e| e.path.clone()).collect();
    let mut authorized = Vec::new();
    let mut retained = Vec::new();
    if let Some(dir) = receipt_dir(store, &undo.id)? {
        let plan: Option<Plan> = read(store, &dir, "plan", TREE_META_LIMIT * 2)?;
        if let Some(plan) = &plan {
            paths = plan.items.iter().map(|i| i.path.clone()).collect();
            for (i, item) in plan.directories.iter().enumerate() {
                let index = plan.items.len() + i;
                if batch_dirs::held(root, &undo.id, index, item, true)?.is_some() {
                    if read_phase(store, &dir, &undo.id, index, "intent")?.is_none() {
                        return Err(INVALID);
                    }
                    retained.push((index, item.clone()));
                }
            }
        }
        for name in names(&dir)? {
            if name == "plan" && plan.is_some() || temp_name(&name) {
                authorized.push(name);
            } else if let Some((index, phase)) = receipt_name(&name) {
                if plan
                    .as_ref()
                    .is_none_or(|p| index >= p.items.len() + p.directories.len())
                    || read_phase(store, &dir, &undo.id, index, phase)?.is_none()
                {
                    return Err(INVALID);
                }
                authorized.push(name);
            } else {
                return Err(INVALID);
            }
        }
    }
    check_clear_quarantines(root, undo, &retained, false)?;
    let base = child_dir(&store.directory, "batches").map_err(denied)?;
    super::super::recover_stages(&base).map_err(denied)?;
    let plan = ClearPlan {
        undo: undo.id.clone(),
        root: undo.root.clone(),
        identity: undo.identity.clone(),
        paths,
        names: authorized,
        retained,
    };
    save(
        store,
        &base,
        &clear_name(&undo.id),
        &plan,
        TREE_META_LIMIT * 2,
    )?;
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_BATCH_CLEAR_CRASH").as_deref() == Ok("after_marker") {
        std::process::exit(95);
    }
    resume_clear(store, root, &undo.id, allowed, scratch)?.ok_or(Uncertain)
}

pub(super) fn resume_clear(
    store: &Store,
    root: &MutationRoot,
    id: &str,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
) -> Result<Option<Value>, MutationError> {
    let Some((base, plan)) = clearing(store, id)? else {
        return Ok(None);
    };
    clear_scope(&plan, root, allowed)?;
    let record_name = format!("{id}.json");
    let record_exists = match fs::statat(&store.directory, &record_name, AtFlags::SYMLINK_NOFOLLOW)
    {
        Ok(_) => {
            let undo = store.load_project(id, scratch)?.record;
            if !is_undo(&undo) || !scoped(&undo, root, &plan.identity, allowed) {
                return Err(CHANGED);
            }
            check_clear_quarantines(root, &undo, &plan.retained, true)?;
            true
        }
        Err(Errno::NOENT) => false,
        Err(_) => return Err(CHANGED),
    };
    for (index, item) in &plan.retained {
        batch_dirs::finalize(root, id, *index, item)?;
    }
    if let Some(dir) = open_dir(&base, id)? {
        let existing = names(&dir)?;
        if existing
            .iter()
            .any(|n| plan.names.binary_search(n).is_err())
        {
            return Err(CHANGED);
        }
        for name in existing {
            check_private_file(&dir, &name)?;
            fs::unlinkat(&dir, name.as_str(), AtFlags::empty()).map_err(|_| Uncertain)?;
        }
        fs::fsync(&dir).map_err(|_| Uncertain)?;
        let pinned = fs::fstat(&dir).map_err(|_| Uncertain)?;
        let named = fs::statat(&base, id, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| Uncertain)?;
        if (pinned.st_dev, pinned.st_ino) != (named.st_dev, named.st_ino) {
            return Err(Uncertain);
        }
        fs::unlinkat(&base, id, AtFlags::REMOVEDIR).map_err(|_| Uncertain)?;
    }
    fs::fsync(&base).map_err(|_| Uncertain)?;
    if record_exists {
        fs::unlinkat(&store.directory, record_name.as_str(), AtFlags::empty())
            .map_err(|_| Uncertain)?;
    }
    fs::fsync(&store.directory).map_err(|_| Uncertain)?;
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_BATCH_CLEAR_CRASH").as_deref() == Ok("after_record") {
        std::process::exit(96);
    }
    let name = clear_name(id);
    check_private_file(&base, &name)?;
    fs::unlinkat(&base, name.as_str(), AtFlags::empty()).map_err(|_| Uncertain)?;
    fs::fsync(&base).map_err(|_| Uncertain)?;
    Ok(Some(json!({"cleared":id})))
}

fn status(
    store: &Store,
    root: &MutationRoot,
    undo: &Project,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<Value, MutationError> {
    let source = undo
        .request_id
        .strip_prefix("batch:")
        .filter(|s| valid_id(s))
        .ok_or(INVALID)?;
    if let Some((_, plan)) = clearing(store, &undo.id)? {
        clear_scope(&plan, root, allowed)?;
        return Ok(
            json!({"undo_checkpoint":undo.id,"source":source,"state":"clearing","paths":[]}),
        );
    }
    let Some(dir) = receipt_dir(store, &undo.id)? else {
        return Ok(
            json!({"undo_checkpoint":undo.id,"source":source,"state":"no_durable_plan","paths":[]}),
        );
    };
    let Some(plan): Option<Plan> = read(store, &dir, "plan", TREE_META_LIMIT * 2)? else {
        return Ok(
            json!({"undo_checkpoint":undo.id,"source":source,"state":"no_durable_plan","paths":[]}),
        );
    };
    if plan.undo != undo.id
        || plan.source != source
        || plan.items.len() + plan.directories.len() > TREE_FILES
        || !batch_dirs::valid(&plan.directories, allowed)
        || !plan.items.windows(2).all(|p| p[0].path < p[1].path)
        || !plan
            .items
            .iter()
            .all(|i| super::path_valid(&i.path) && allowed(&i.path))
        || !plan
            .items
            .iter()
            .filter(|i| i.guard.is_some())
            .map(|i| i.path.as_str())
            .eq(undo.files.iter().map(|e| e.path.as_str()))
    {
        return Err(INVALID);
    }
    let mut paths = Vec::with_capacity(plan.items.len() + plan.directories.len());
    let mut complete = true;
    for (i, item) in plan.items.iter().enumerate() {
        let intent = read_phase(store, &dir, &undo.id, i, "intent")?;
        let outcome = read_phase(store, &dir, &undo.id, i, "outcome")?;
        let recovery = read_phase(store, &dir, &undo.id, i, "recovery")?;
        if outcome.is_some() && intent.is_none() || recovery.is_some() && intent.is_none() {
            return Err(INVALID);
        }
        let phase = outcome.as_deref().unwrap_or(if intent.is_some() {
            "uncertain"
        } else {
            "not_started"
        });
        let quarantine = if item.guard.is_some() {
            match root.target(&item.path) {
                Ok(target) => quarantine_exists(&target, &key(undo, &item.path)).ok(),
                Err(_) => {
                    let parent = Path::new(&item.path).parent();
                    let expected = undo
                        .files
                        .iter()
                        .find(|e| e.path == item.path)
                        .map(|e| &e.parent);
                    plan.directories
                        .iter()
                        .enumerate()
                        .find(|(_, d)| Some(Path::new(&d.path)) == parent)
                        .and_then(|(i, d)| {
                            batch_dirs::parent_retained(
                                root,
                                &undo.id,
                                plan.items.len() + i,
                                d,
                                expected?,
                                false,
                            )
                            .ok()
                            .filter(|held| *held)
                        })
                        .map(|_| false)
                }
            }
        } else {
            Some(false)
        };
        complete &= !matches!(phase, "uncertain" | "not_started") && quarantine == Some(false);
        paths.push(
            json!({"path":item.path,"status":phase,"comparison":item.state,
            "quarantine_pending":quarantine,"recovered":recovery.is_some()}),
        );
    }
    for (i, item) in plan.directories.iter().enumerate() {
        let index = plan.items.len() + i;
        let intent = read_phase(store, &dir, &undo.id, index, "intent")?;
        let outcome = read_phase(store, &dir, &undo.id, index, "outcome")?;
        let recovery = read_phase(store, &dir, &undo.id, index, "recovery")?;
        if outcome.is_some() && intent.is_none() || recovery.is_some() && intent.is_none() {
            return Err(INVALID);
        }
        let phase = outcome.as_deref().unwrap_or(if intent.is_some() {
            "uncertain"
        } else {
            "not_started"
        });
        let retained = batch_dirs::held(root, &undo.id, index, item, false)
            .ok()
            .map(|h| h.is_some());
        if retained == Some(true) && intent.is_none() {
            return Err(INVALID);
        }
        let settled = match phase {
            "pruned" => {
                if recovery.is_some() {
                    retained == Some(false)
                } else {
                    retained == Some(true)
                }
            }
            "uncertain" => recovery.is_some() && retained == Some(false),
            "skipped" | "failed" => retained == Some(false),
            _ => false,
        };
        complete &= settled;
        paths.push(json!({"path":item.path,"kind":"directory","status":phase,
            "retained_for_undo":retained,"recovered":recovery.is_some()}));
    }
    // The rows are already JSON values. Move them into the response
    // rather than reserializing and duplicating the entire result array.
    let revision = plan.revision.clone();
    drop(plan);
    let mut result = json!({"undo_checkpoint":undo.id,"source":source,"revision":revision,
        "state":if complete {"complete"} else {"interrupted_or_uncertain"}});
    result["paths"] = Value::Array(paths);
    Ok(result)
}

// A pruned directory retains its original inode at a reserved name. Explicit
// top-down recovery is required before comparing file contents for an undo.
fn require_directories_recovered(
    store: &Store,
    root: &MutationRoot,
    undo: &Project,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<(), MutationError> {
    super::reconstruct::require_settled(store, root, allowed)?;
    if !is_undo(undo) {
        return Ok(());
    }
    let Some(dir) = receipt_dir(store, &undo.id)? else {
        return Ok(());
    };
    let Some(plan): Option<Plan> = read(store, &dir, "plan", TREE_META_LIMIT * 2)? else {
        return Ok(());
    };
    if plan.undo != undo.id
        || undo.request_id.strip_prefix("batch:") != Some(plan.source.as_str())
        || plan.items.len() + plan.directories.len() > TREE_FILES
        || !batch_dirs::valid(&plan.directories, allowed)
    {
        return Err(INVALID);
    }
    for (i, item) in plan.directories.iter().enumerate() {
        let index = plan.items.len() + i;
        let intent = read_phase(store, &dir, &undo.id, index, "intent")?;
        let outcome = read_phase(store, &dir, &undo.id, index, "outcome")?;
        let recovery = read_phase(store, &dir, &undo.id, index, "recovery")?;
        if batch_dirs::held(root, &undo.id, index, item, false)?.is_some()
            || intent.is_some()
                && recovery.is_none()
                && !matches!(outcome.as_deref(), Some("skipped" | "failed"))
        {
            return Err(Rejected(
                "Recover retained batch directories top-down before file undo",
            ));
        }
    }
    Ok(())
}

fn apply(
    root: &MutationRoot,
    source: &Loaded,
    undo: &Project,
    item: &Item,
    scratch: &mut [u8],
    audit: &mut dyn BatchAudit,
) -> Result<(), MutationError> {
    let before = undo
        .files
        .iter()
        .find(|e| e.path == item.path)
        .ok_or(INVALID)?;
    let target = root.target(&item.path)?;
    let (now, opened) = binary::current(&target, &item.path, scratch)?;
    if now.parent != before.parent || Some(guard(&now)?).as_ref() != item.guard.as_ref() {
        return Err(CHANGED);
    }
    verify_target(&target, before, scratch)?;
    let saved = source.record.files.iter().find(|e| e.path == item.path);
    let original = opened.as_ref().map(|(f, st)| (f, st));
    if let Some(desired) = saved.and_then(|e| e.file.as_deref()) {
        if saved.is_none_or(|e| e.parent != now.parent || !binary::permitted(&now, e)) {
            return Err(CHANGED);
        }
        binary::publish_desired(
            &target,
            original,
            desired,
            source,
            scratch,
            &mut |proof, _, _| audit.prepare_path(Some(proof)),
        )
    } else {
        let (file, stat) = original.ok_or(CHANGED)?;
        let expected = before.file.as_deref().ok_or(INVALID)?;
        audit.prepare_path(None)?;
        remove_created_at(
            &target,
            file,
            stat,
            expected,
            &key(undo, &item.path),
            scratch,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn restore(
    store: &Store,
    root: &MutationRoot,
    source: &Loaded,
    expect: &str,
    at: u64,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
    audit: &mut dyn BatchAudit,
) -> Result<Value, MutationError> {
    let deadline = Instant::now() + BUDGET;
    require_directories_recovered(store, root, &source.record, allowed)?;
    let directories = batch_dirs::compare(root, &source.record, allowed, deadline)?;
    let items = compare(root, &source.record, allowed, scratch, deadline)?;
    if items.len() + directories.len() > TREE_FILES {
        return Err(INVALID);
    }
    let unavailable = batch_dirs::unavailable(root, &source.record, deadline)?;
    let rev = revision(&source.record, &items, &directories)?;
    if rev != expect {
        return Err(CHANGED);
    }
    if items.is_empty() && directories.is_empty() {
        let mut result = json!({"confirmed":false,"paths":items,"undo_checkpoint":null});
        if !unavailable.is_empty() {
            result["unavailable_directories"] = json!(unavailable);
        }
        return Ok(result);
    }
    // A comparison with only unsupported paths still needs a signed plan and
    // durable skipped outcomes. Its undo checkpoint contains no file bytes.
    let undo_id = id()?;
    let undo = store.publish_v3_deadline(&undo_id, Some(deadline), |output| {
        let mut offset = MAGIC.len() as u64;
        let mut files = Vec::new();
        for item in items.iter().filter(|i| i.guard.is_some()) {
            if Instant::now() >= deadline {
                return Err(CHANGED);
            }
            let target = root.target(&item.path)?;
            let entry = binary::capture_entry(&target, &item.path, output, &mut offset, scratch)?;
            if Some(guard(&entry)?).as_ref() != item.guard.as_ref() {
                return Err(CHANGED);
            }
            files.push(entry);
        }
        for entry in &files {
            if Instant::now() >= deadline {
                return Err(CHANGED);
            }
            verify_target(&root.target(&entry.path)?, entry, scratch)?;
        }
        Ok(Project {
            id: undo_id.clone(),
            owner: source.record.owner.clone(),
            root: source.record.root.clone(),
            identity: source.record.identity.clone(),
            request_id: format!("batch:{}", source.record.id),
            at,
            files,
            whole_project: true,
            binary: true,
            directories: Vec::new(),
            tree_inventory: None,
        })
    })?;
    if compare(root, &source.record, allowed, scratch, deadline)? != items
        || batch_dirs::compare(root, &source.record, allowed, deadline)? != directories
    {
        return Err(CHANGED);
    }
    let base = child_dir(&store.directory, "batches").map_err(denied)?;
    let dir = child_dir(&base, &undo.id).map_err(denied)?;
    let plan = Plan {
        undo: undo.id.clone(),
        source: source.record.id.clone(),
        revision: rev,
        items,
        directories,
    };
    save(store, &dir, "plan", &plan, TREE_META_LIMIT * 2)?;
    let mut can_prune = true;
    for (i, item) in plan.items.iter().enumerate() {
        if Instant::now() >= deadline {
            can_prune = false;
            break;
        }
        save_phase(store, &dir, &undo.id, i, "intent", "started")?;
        #[cfg(feature = "test-hooks")]
        if std::env::var("VEYL_TEST_BATCH_CRASH_INTENT")
            .ok()
            .as_deref()
            == Some(i.to_string().as_str())
        {
            std::process::exit(93);
        }
        let result = if item.guard.is_some() {
            apply(root, source, &undo, item, scratch, audit)
        } else {
            Err(Rejected("Unsupported or changed batch path"))
        };
        let outcome = audit.finish_path(result);
        let phase = match outcome {
            Ok(()) => "restored",
            Err(Rejected(_)) if item.guard.is_none() || outcome == Err(CHANGED) => "skipped",
            Err(Rejected(_)) => "failed",
            Err(Uncertain) => "uncertain",
        };
        save_phase(store, &dir, &undo.id, i, "outcome", phase)?;
        #[cfg(feature = "test-hooks")]
        if std::env::var("VEYL_TEST_BATCH_CRASH_AFTER").ok().as_deref()
            == Some(i.to_string().as_str())
        {
            std::process::exit(94);
        }
        if outcome == Err(Uncertain) {
            can_prune = false;
            break;
        }
    }
    if can_prune {
        for (i, item) in plan.directories.iter().enumerate() {
            if Instant::now() >= deadline {
                break;
            }
            let index = plan.items.len() + i;
            save_phase(store, &dir, &undo.id, index, "intent", "started")?;
            let result = if item.state.is_some() {
                audit.prepare_path(None)?;
                batch_dirs::prune(root, &undo.id, index, item)
            } else {
                Err(CHANGED)
            };
            let outcome = audit.finish_path(result);
            let phase = match outcome {
                Ok(()) => "pruned",
                Err(Rejected(_)) => "skipped",
                Err(Uncertain) => "uncertain",
            };
            save_phase(store, &dir, &undo.id, index, "outcome", phase)?;
            if outcome == Err(Uncertain) {
                break;
            }
        }
    }
    // Re-read and authenticate the durable plan as before, but don't
    // retain the identical in-memory plan during result assembly.
    drop(plan);
    let mut result = status(store, root, &undo, allowed)?;
    result["confirmed"] = Value::Bool(true);
    if !unavailable.is_empty() {
        result["unavailable_directories"] = json!(unavailable);
    }
    Ok(result)
}

pub(super) fn call(
    config: &Path,
    root: &MutationRoot,
    owner: &str,
    at: u64,
    args: &Map<String, Value>,
    allowed: &dyn Fn(&str) -> bool,
    audit: &mut dyn BatchAudit,
) -> Result<Value, MutationError> {
    let store = Store::open_kind(config, owner, super::LIMIT, true)?;
    let field = |name: &str| args.get(name).and_then(Value::as_str).ok_or(INVALID);
    let mut scratch = [0u8; MAX_TEXT_BYTES];
    let confirmed = args.get("confirm") == Some(&Value::Bool(true));
    match field("action")? {
        "reconstruct_status" if args.len() == 2 => {
            return super::reconstruct::status(
                &store,
                root,
                field("checkpoint")?,
                allowed,
                &mut scratch,
            );
        }
        "recover_reconstruction" if args.len() == 3 && confirmed => {
            return super::reconstruct::recover(
                &store,
                root,
                field("checkpoint")?,
                allowed,
                &mut scratch,
                audit,
            );
        }
        "undo_reconstruction" if args.len() == 4 && confirmed => {
            return super::reconstruct::undo(
                &store,
                root,
                field("checkpoint")?,
                field("expect")?,
                allowed,
                &mut scratch,
                audit,
            );
        }
        _ => {}
    }
    let loaded = store.load_project(field("checkpoint")?, &mut scratch)?;
    if !scoped(
        &loaded.record,
        root,
        &Identity::dir(root.directory())?,
        allowed,
    ) {
        return Err(CHANGED);
    }
    if field("action")? == "reconstruct_subtree" && args.len() == 5 && confirmed {
        return super::reconstruct::reconstruct(
            &store,
            root,
            &loaded,
            field("path")?,
            field("expect")?,
            allowed,
            &mut scratch,
            audit,
        );
    }
    if field("action")? != "batch_status" {
        check_not_clearing(&store, &loaded.record)?;
    }
    match field("action")? {
        "preview_tree" if args.len() == 2 => {
            require_directories_recovered(&store, root, &loaded.record, allowed)?;
            let deadline = Instant::now() + BUDGET;
            let directories = batch_dirs::compare(root, &loaded.record, allowed, deadline)?;
            let items = compare(root, &loaded.record, allowed, &mut scratch, deadline)?;
            if items.len() + directories.len() > TREE_FILES {
                return Err(INVALID);
            }
            let rev = revision(&loaded.record, &items, &directories)?;
            let unavailable = batch_dirs::unavailable(root, &loaded.record, deadline)?;
            let mut result = json!({"checkpoint":loaded.record.id,"revision":rev,"changes":items});
            if !directories.is_empty() {
                result["directories"] = json!(
                    directories
                        .iter()
                        .map(|i| json!({"path":i.path,"restorable":i.state.is_some()}))
                        .collect::<Vec<_>>()
                );
            }
            if !unavailable.is_empty() {
                let candidates = batch_dirs::reconstruction_candidates(
                    root,
                    &loaded.record,
                    allowed,
                    &unavailable,
                    deadline,
                )?;
                if !candidates.is_empty() {
                    result["reconstruction_candidates"] = json!(candidates);
                }
                result["unavailable_directories"] = json!(unavailable);
            }
            Ok(result)
        }
        "restore_tree" if args.len() == 4 && confirmed => restore(
            &store,
            root,
            &loaded,
            field("expect")?,
            at,
            allowed,
            &mut scratch,
            audit,
        ),
        "batch_status" if args.len() == 2 && is_undo(&loaded.record) => {
            status(&store, root, &loaded.record, allowed)
        }
        "recover_batch_delete" if args.len() == 4 && confirmed && is_undo(&loaded.record) => {
            let path = field("path")?;
            let dir = receipt_dir(&store, &loaded.record.id)?.ok_or(INVALID)?;
            let plan: Plan = read(&store, &dir, "plan", TREE_META_LIMIT * 2)?.ok_or(INVALID)?;
            if plan.undo != loaded.record.id
                || loaded.record.request_id.strip_prefix("batch:") != Some(plan.source.as_str())
                || plan.items.len() + plan.directories.len() > TREE_FILES
                || !batch_dirs::valid(&plan.directories, allowed)
            {
                return Err(INVALID);
            }
            if let Some((i, item)) = plan
                .directories
                .iter()
                .enumerate()
                .find(|(_, d)| d.path == path)
            {
                let index = plan.items.len() + i;
                if read_phase(&store, &dir, &loaded.record.id, index, "intent")?.is_none() {
                    return Err(INVALID);
                }
                let outcome = read_phase(&store, &dir, &loaded.record.id, index, "outcome")?;
                if matches!(outcome.as_deref(), Some("skipped" | "failed")) {
                    return Err(INVALID);
                }
                let recovered =
                    read_phase(&store, &dir, &loaded.record.id, index, "recovery")?.is_some();
                if recovered
                    && batch_dirs::held(root, &loaded.record.id, index, item, false)?.is_some()
                {
                    return Err(CHANGED);
                }
                audit.prepare_path(None)?;
                audit.finish_path(batch_dirs::recover(root, &loaded.record.id, index, item))?;
                if !recovered {
                    save_phase(
                        &store,
                        &dir,
                        &loaded.record.id,
                        index,
                        "recovery",
                        "recovered",
                    )?;
                }
                return Ok(
                    json!({"checkpoint":loaded.record.id,"path":path,"recovered":true,"directory":true}),
                );
            }
            let saved = loaded
                .record
                .files
                .iter()
                .find(|e| e.path == path)
                .ok_or(INVALID)?;
            let expected = saved.file.as_deref().ok_or(INVALID)?;
            let target = root.target(path)?;
            if Identity::dir(&target.directory)? != saved.parent {
                return Err(CHANGED);
            }
            let index = plan
                .items
                .iter()
                .position(|i| i.path == path && i.guard.is_some())
                .ok_or(INVALID)?;
            if read_phase(&store, &dir, &loaded.record.id, index, "intent")?.is_none() {
                return Err(INVALID);
            }
            audit.prepare_path(None)?;
            let outcome = recover_delete_at(
                &target,
                expected,
                &key(&loaded.record, path),
                true,
                &mut scratch,
            );
            audit.finish_path(outcome)?;
            save_phase(
                &store,
                &dir,
                &loaded.record.id,
                index,
                "recovery",
                "recovered",
            )?;
            Ok(json!({"checkpoint":loaded.record.id,"path":path,"recovered":true}))
        }
        _ => Err(INVALID),
    }
}
