//! Raw-byte signed range snapshots and atomic selective restoration.
//! Content stays in a single caller-owned scratch buffer.
use super::{
    BINARY_BYTES, CHANGED, Entry, FileState, INVALID, Identity, MutationError, MutationRoot,
    Project, RecordStage, Rejected, Store, Target, deletion_backup, fingerprint, id, object,
    optional_string, plain_attributes, quarantine_exists, remove_created, same_snapshot, sha,
    storage::{Loaded, MAGIC, Range, hex_digest, stream_digest, stream_verified},
    string, timestamp, write,
};
use rustix::fs::{self, Stat, Timespec, Timestamps};
use serde_json::Value;
use std::{borrow::Cow, fs::File};

pub(super) type Observed = (Entry<'static>, Option<(File, Stat)>);

fn observe(
    target: &Target<'_>,
    path: &str,
    scratch: &mut [u8],
    output: Option<&mut File>,
    offset: &mut u64,
) -> Result<Observed, MutationError> {
    target.check_directory()?;
    let parent = Identity::dir(&target.directory)?;
    let stat = target.metadata()?;
    let Some(stat) = stat else {
        target.check_target(None)?;
        target.check_directory()?;
        return Ok((
            Entry {
                path: path.to_owned(),
                parent,
                file: None,
            },
            None,
        ));
    };
    if stat.st_uid != rustix::process::geteuid().as_raw()
        || stat.st_nlink != 1
        || stat.st_mode & 0o7000 != 0
    {
        return Err(Rejected(
            "Checkpoint requires owned singly-linked regular files",
        ));
    }
    let size = usize::try_from(stat.st_size)
        .ok()
        .filter(|size| *size <= BINARY_BYTES)
        .ok_or(Rejected("Checkpoint file exceeds 64 MiB limit"))?;
    let next = offset.checked_add(size as u64).ok_or(INVALID)?;
    if next > (MAGIC.len() + BINARY_BYTES) as u64 {
        return Err(Rejected("Checkpoint exceeds combined 64 MiB limit"));
    }
    let file = target.open_existing_noatime(&stat)?;
    plain_attributes(&file)?;
    let digest = stream_digest(&file, 0, size, scratch, output)?;
    let actual = fs::fstat(&file).map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &actual) || actual.st_nlink != 1 {
        return Err(CHANGED);
    }
    let state = FileState {
        identity: Identity::of(&file, &stat)?,
        uid: stat.st_uid,
        gid: stat.st_gid,
        mode: stat.st_mode & 0o777,
        modified: timestamp(stat.st_mtime, stat.st_mtime_nsec)?,
        changed: timestamp(stat.st_ctime, stat.st_ctime_nsec)?,
        accessed: Some(Box::new(timestamp(stat.st_atime, stat.st_atime_nsec)?)),
        content: Cow::Owned(
            Range {
                offset: *offset,
                size,
                digest,
            }
            .encode()?,
        ),
    };
    target.check_target(Some(&stat))?;
    target.check_directory()?;
    *offset = next;
    Ok((
        Entry {
            path: path.to_owned(),
            parent,
            file: Some(Box::new(state)),
        },
        Some((file, stat)),
    ))
}

pub(super) fn capture_entry(
    target: &Target<'_>,
    path: &str,
    output: &mut File,
    offset: &mut u64,
    scratch: &mut [u8],
) -> Result<Entry<'static>, MutationError> {
    observe(target, path, scratch, Some(output), offset).map(|(entry, _)| entry)
}

pub(super) fn current(
    target: &Target<'_>,
    path: &str,
    scratch: &mut [u8],
) -> Result<Observed, MutationError> {
    observe(target, path, scratch, None, &mut 0)
}

pub(super) fn same_content(
    current: &FileState<'_>,
    desired: &FileState<'_>,
) -> Result<bool, MutationError> {
    let a = Range::decode(&current.content)?;
    let b = Range::decode(&desired.content)?;
    Ok(a.size == b.size
        && a.digest == b.digest
        && (current.uid, current.gid, current.mode) == (desired.uid, desired.gid, desired.mode)
        && current.modified == desired.modified
        && current.accessed == desired.accessed)
}

pub(super) fn permitted(current: &Entry<'_>, desired: &Entry<'_>) -> bool {
    current
        .file
        .as_ref()
        .zip(desired.file.as_ref())
        .is_none_or(|(c, d)| (c.uid, c.gid) == (d.uid, d.gid))
}

pub(super) fn preview(
    root: &MutationRoot,
    record: &Project,
    scratch: &mut [u8],
) -> Result<Value, MutationError> {
    let mut files = Vec::with_capacity(record.files.len());
    let mut pending_deletion = false;
    for saved in &record.files {
        let target = root.target(&saved.path)?;
        let (now, _) = current(&target, &saved.path, scratch)?;
        if now.parent != saved.parent {
            return Err(CHANGED);
        }
        if deletion_backup(record) {
            pending_deletion = quarantine_exists(&target, &record.id)?;
        }
        let state = match (&now.file, &saved.file) {
            (None, None) => "absent",
            (Some(_), None) => "created",
            (None, Some(_)) => "deleted",
            (Some(c), Some(d)) if same_content(c, d)? => "unchanged",
            _ => "modified",
        };
        let before = sha(saved, true)?;
        let digest = now
            .file
            .as_ref()
            .map(|f| Range::decode(&f.content).map(|r| hex_digest(&r.digest)))
            .transpose()?;
        files.push(object(&mut [
            ("path", string(&saved.path)),
            ("state", string(state)),
            ("before_sha256", optional_string(before)),
            ("current_sha256", optional_string(digest)),
            ("expect", Value::String(fingerprint(&now)?)),
            (
                "restorable",
                Value::Bool(!pending_deletion && permitted(&now, saved)),
            ),
        ]));
    }
    Ok(object(&mut [
        ("checkpoint", string(&record.id)),
        ("files", Value::Array(files)),
        ("pending_deletion", Value::Bool(pending_deletion)),
        ("binary", Value::Bool(true)),
    ]))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn restore(
    store: &Store,
    root: &MutationRoot,
    mut loaded: Loaded,
    path: &str,
    expect: &str,
    at: u64,
    scratch: &mut [u8],
    stage: &mut RecordStage<'_>,
) -> Result<Value, MutationError> {
    let target = root.target(path)?;
    if deletion_backup(&loaded.record) && quarantine_exists(&target, &loaded.record.id)? {
        return Err(Rejected(
            "Interrupted deletion requires recover_delete first",
        ));
    }
    let index = loaded
        .record
        .files
        .iter()
        .position(|e| e.path == path)
        .ok_or(INVALID)?;
    let saved = loaded.record.files.swap_remove(index);
    drop(std::mem::take(&mut loaded.record.files));
    let (mut now, opened) = current(&target, path, scratch)?;
    if now.parent != saved.parent || fingerprint(&now)? != expect || !permitted(&now, &saved) {
        return Err(CHANGED);
    }
    let unchanged = match (&now.file, &saved.file) {
        (None, None) => true,
        (Some(c), Some(d)) => same_content(c, d)?,
        _ => false,
    };
    if unchanged {
        return Ok(object(&mut [
            ("checkpoint", string(&loaded.record.id)),
            ("path", string(path)),
            ("sha256", optional_string(sha(&saved, true)?)),
            ("unchanged", Value::Bool(true)),
        ]));
    }

    let original = opened.as_ref().map(|(f, st)| (f, st));
    let redo_id = id()?;
    let redo = store.publish_v3(&redo_id, |output| {
        if let Some(current) = &mut now.file {
            let (file, stat) = original.ok_or(CHANGED)?;
            let mut range = Range::decode(&current.content)?;
            stream_verified(file, range, scratch, Some(output))?;
            let actual = fs::fstat(file).map_err(|_| CHANGED)?;
            if !same_snapshot(stat, &actual) || actual.st_nlink != 1 {
                return Err(CHANGED);
            }
            target.check_target(Some(stat))?;
            range.offset = MAGIC.len() as u64;
            current.content = Cow::Owned(range.encode()?);
        } else {
            target.check_target(None)?;
        }
        target.check_directory()?;
        Ok(Project {
            id: redo_id.clone(),
            owner: loaded.record.owner.clone(),
            root: root.path().to_owned(),
            identity: loaded.record.identity.clone(),
            request_id: format!(
                "{}:{redo_id}",
                if saved.file.is_some() {
                    "restore"
                } else {
                    "delete"
                }
            ),
            at,
            files: vec![now],
            whole_project: false,
            binary: true,
            directories: Vec::new(),
            tree_inventory: None,
        })
    })?;
    let Some(desired) = saved.file.as_ref() else {
        let (file, stat) = original.ok_or(CHANGED)?;
        remove_created(&target, file, stat, &redo, scratch)?;
        return Ok(object(&mut [
            ("checkpoint", string(&loaded.record.id)),
            ("path", string(path)),
            ("sha256", Value::Null),
            ("removed", Value::Bool(true)),
            ("undo_checkpoint", Value::String(redo_id)),
        ]));
    };
    drop(redo);
    publish_desired(&target, original, desired, &loaded, scratch, stage)?;
    Ok(object(&mut [
        ("checkpoint", string(&loaded.record.id)),
        ("path", string(path)),
        ("sha256", optional_string(sha(&saved, true)?)),
        ("undo_checkpoint", Value::String(redo_id)),
    ]))
}

pub(super) fn publish_desired(
    target: &Target<'_>,
    original: Option<(&File, &Stat)>,
    desired: &FileState<'_>,
    loaded: &Loaded,
    scratch: &mut [u8],
    stage: &mut RecordStage<'_>,
) -> Result<(), MutationError> {
    let accessed = desired.accessed.as_deref().ok_or(INVALID)?;
    let times = Timestamps {
        last_access: Timespec {
            tv_sec: accessed[0],
            tv_nsec: accessed[1] as _,
        },
        last_modification: Timespec {
            tv_sec: desired.modified[0],
            tv_nsec: desired.modified[1] as _,
        },
    };
    write::publish_streamed(
        target,
        original,
        (desired.uid, desired.gid, desired.mode),
        &times,
        &mut |output| loaded.copy_binary(&desired.content, scratch, output),
        stage,
    )
}
