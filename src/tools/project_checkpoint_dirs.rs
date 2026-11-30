//! Explicit absence proofs for bounded, non-recursive directory rollback.
//! Existing file checkpoints never imply authority to remove directories.
use super::{
    CHANGED, FILES, INVALID, Identity, MutationError, MutationRoot, Project, Rejected, Uncertain,
    check_path, fingerprint, object, path_valid, same_snapshot, string, timestamp,
};
use rustix::{
    fd::AsFd,
    fs::{self, AtFlags, Dir, Mode, OFlags, ResolveFlags, Stat},
    io::Errno,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    ffi::OsStr,
    os::unix::ffi::OsStrExt,
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);
const RESOLVE: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_XDEV)
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Proof {
    pub(super) path: String,
    first_missing: String,
    parent: Identity,
    after: [i64; 2],
}

fn prefixes(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/')
        .map(|(end, _)| &path[..end])
        .chain(std::iter::once(path))
}

impl Proof {
    pub(super) fn scoped(&self, allowed: &dyn Fn(&str) -> bool) -> bool {
        path_valid(&self.path)
            && path_valid(&self.first_missing)
            && Path::new(&self.path).starts_with(&self.first_missing)
            && prefixes(&self.path).all(allowed)
    }
}

fn now() -> Result<[i64; 2], MutationError> {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| CHANGED)?;
    timestamp(
        i64::try_from(t.as_secs()).map_err(|_| CHANGED)?,
        t.subsec_nanos(),
    )
}

fn capture_one(
    root: &MutationRoot,
    path: &str,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<Proof, MutationError> {
    for prefix in prefixes(path) {
        check_path(prefix, allowed)?;
        match fs::openat2(root.directory(), prefix, FLAGS, Mode::empty(), RESOLVE) {
            Ok(_) => {}
            Err(Errno::NOENT) => {
                let target = root.target(prefix)?;
                target.check_target(None)?;
                let parent = Identity::dir(&target.directory)?;
                let after = now()?;
                target.check_target(None)?;
                target.check_directory()?;
                return Ok(Proof {
                    path: path.to_owned(),
                    first_missing: prefix.to_owned(),
                    parent,
                    after,
                });
            }
            Err(_) => return Err(CHANGED),
        }
    }
    Err(Rejected("Directory already existed at checkpoint capture"))
}

#[cold]
#[inline(never)]
pub(super) fn capture(
    root: &MutationRoot,
    paths: &[&str],
    allowed: &dyn Fn(&str) -> bool,
    deadline: Instant,
) -> Result<Vec<Proof>, MutationError> {
    let mut proofs = Vec::with_capacity(paths.len());
    for path in paths {
        if Instant::now() >= deadline {
            return Err(CHANGED);
        }
        proofs.push(capture_one(root, path, allowed)?);
    }
    for proof in &proofs {
        if Instant::now() >= deadline {
            return Err(CHANGED);
        }
        let target = root.target(&proof.first_missing)?;
        if Identity::dir(&target.directory)? != proof.parent {
            return Err(CHANGED);
        }
        target.check_target(None)?;
        target.check_directory()?;
    }
    Ok(proofs)
}

// No separate flock is acquired while the caller holds the leaf parent lock.
fn check_anchor(root: &MutationRoot, proof: &Proof) -> Result<(), MutationError> {
    let parent = Path::new(&proof.first_missing).parent().ok_or(INVALID)?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let fd = fs::openat2(root.directory(), parent, FLAGS, Mode::empty(), RESOLVE)
        .map_err(|_| CHANGED)?;
    if Identity::dir(&fd)? != proof.parent {
        return Err(CHANGED);
    }
    Ok(())
}

#[derive(Serialize, PartialEq, Eq)]
struct Observed {
    identity: Identity,
    uid: u32,
    gid: u32,
    mode: u32,
    size: i64,
    links: u64,
    modified: [i64; 2],
    changed: [i64; 2],
    empty: bool,
    only_tracked: bool,
}

fn immediate_child(parent: &str, child: &str) -> bool {
    Path::new(child).parent() == Some(Path::new(parent))
}

fn read_observed(
    fd: impl AsFd,
    proof: &Proof,
    all: &[Proof],
) -> Result<(Observed, Stat), MutationError> {
    let stat = fs::fstat(&fd).map_err(|_| CHANGED)?;
    let identity = Identity::of(&fd, &stat)?;
    // A path that was absent can later contain a moved pre-existing directory.
    // Require birth strictly after capture; unavailable/coarse timestamps deny.
    if identity.birth <= proof.after
        || stat.st_uid != rustix::process::geteuid().as_raw()
        || stat.st_mode & 0o7000 != 0
    {
        return Err(CHANGED);
    }
    match fs::flistxattr_query(&fd) {
        Ok(0) | Err(Errno::NOTSUP) => {}
        _ => return Err(Rejected("Cannot prune directory with extended attributes")),
    }
    let mut empty = true;
    let mut only_tracked = true;
    let mut count = 0;
    for item in Dir::read_from(&fd).map_err(|_| CHANGED)? {
        let item = item.map_err(|_| CHANGED)?;
        let name = item.file_name().to_bytes();
        if matches!(name, b"." | b"..") {
            continue;
        }
        empty = false;
        count += 1;
        if count > FILES
            || !all.iter().any(|p| {
                immediate_child(&proof.path, &p.path)
                    && Path::new(&p.path).file_name() == Some(OsStr::from_bytes(name))
            })
        {
            only_tracked = false;
            break;
        }
    }
    let actual = fs::fstat(&fd).map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &actual) || stat.st_nlink != actual.st_nlink {
        return Err(CHANGED);
    }
    Ok((
        Observed {
            identity,
            uid: stat.st_uid,
            gid: stat.st_gid,
            mode: stat.st_mode,
            size: stat.st_size,
            links: stat.st_nlink,
            modified: timestamp(stat.st_mtime, stat.st_mtime_nsec)?,
            changed: timestamp(stat.st_ctime, stat.st_ctime_nsec)?,
            empty,
            only_tracked,
        },
        actual,
    ))
}

fn inspect(
    root: &MutationRoot,
    proof: &Proof,
    all: &[Proof],
) -> Result<Option<Observed>, MutationError> {
    // Revalidate the live root and original anchor even when the leaf is absent.
    {
        let target = root.target(&proof.first_missing)?;
        if Identity::dir(&target.directory)? != proof.parent {
            return Err(CHANGED);
        }
        target.check_directory()?;
    }
    let fd = match fs::openat2(
        root.directory(),
        proof.path.as_str(),
        FLAGS,
        Mode::empty(),
        RESOLVE,
    ) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(None),
        Err(_) => return Err(CHANGED),
    };
    let target = root.target(&proof.path)?;
    let (observed, stat) = read_observed(&fd, proof, all)?;
    check_anchor(root, proof)?;
    target.check_directory()?;
    let named = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &named) || stat.st_nlink != named.st_nlink {
        return Err(CHANGED);
    }
    Ok(Some(observed))
}

#[derive(Serialize)]
struct Planned<'a> {
    path: &'a str,
    observed: Option<Observed>,
}

fn plan<'a>(
    root: &MutationRoot,
    record: &'a Project,
    deadline: Instant,
) -> Result<Vec<Planned<'a>>, MutationError> {
    let mut plan = Vec::with_capacity(record.directories.len());
    for proof in &record.directories {
        if Instant::now() >= deadline {
            return Err(CHANGED);
        }
        plan.push(Planned {
            path: &proof.path,
            observed: inspect(root, proof, &record.directories)?,
        });
    }
    for i in 1..plan.len() {
        let mut j = i;
        while j > 0 {
            let a = plan[j - 1].path;
            let b = plan[j].path;
            let depth_a = a.bytes().filter(|&c| c == b'/').count();
            let depth_b = b.bytes().filter(|&c| c == b'/').count();
            if depth_a > depth_b || (depth_a == depth_b && a <= b) {
                break;
            }
            plan.swap(j - 1, j);
            j -= 1;
        }
    }
    Ok(plan)
}

#[cold]
#[inline(never)]
pub(super) fn preview(root: &MutationRoot, record: &Project) -> Result<Value, MutationError> {
    let plan = plan(root, record, Instant::now() + Duration::from_secs(3))?;
    let expect = fingerprint(&(record.id.as_str(), &plan))?;
    let mut directories = Vec::with_capacity(plan.len());
    for item in &plan {
        directories.push(object(&mut [
            ("path", string(item.path)),
            (
                "state",
                string(if item.observed.is_some() {
                    "created"
                } else {
                    "absent"
                }),
            ),
            (
                "empty",
                Value::Bool(item.observed.as_ref().is_some_and(|s| s.empty)),
            ),
            (
                "only_tracked_children",
                Value::Bool(item.observed.as_ref().is_some_and(|s| s.only_tracked)),
            ),
        ]));
    }
    Ok(object(&mut [
        ("checkpoint", string(&record.id)),
        ("files", Value::Array(Vec::new())),
        ("directories", Value::Array(directories)),
        ("expect", Value::String(expect)),
    ]))
}

fn prune_one(
    root: &MutationRoot,
    proof: &Proof,
    expected: &Observed,
    all: &[Proof],
) -> Result<(), MutationError> {
    let target = root.target(&proof.path)?;
    check_anchor(root, proof)?;
    let fd = fs::openat2(
        &target.directory,
        target.name,
        FLAGS,
        Mode::empty(),
        RESOLVE,
    )
    .map_err(|_| CHANGED)?;
    let (actual, stat) = read_observed(&fd, proof, all)?;
    if actual.identity != expected.identity
        || (actual.uid, actual.gid, actual.mode) != (expected.uid, expected.gid, expected.mode)
        || !actual.empty
        || expected.empty && &actual != expected
    {
        return Err(CHANGED);
    }
    fs::fsync(&target.directory).map_err(|_| CHANGED)?;
    check_anchor(root, proof)?;
    target.check_directory()?;
    let named = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| CHANGED)?;
    let pinned = fs::fstat(&fd).map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &pinned)
        || !same_snapshot(&pinned, &named)
        || stat.st_nlink != named.st_nlink
    {
        return Err(CHANGED);
    }
    // REMOVEDIR is atomic and fails if a concurrent writer inserts a child.
    // No recursive deletion, symlink traversal, or untracked directory walk.
    fs::unlinkat(&target.directory, target.name, AtFlags::REMOVEDIR).map_err(|_| CHANGED)?;
    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    if fs::fstat(&fd).map_err(|_| Uncertain)?.st_nlink != 0 {
        return Err(Uncertain);
    }
    target.check_directory().map_err(|_| Uncertain)?;
    match fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW) {
        Err(Errno::NOENT) => Ok(()),
        _ => Err(Uncertain),
    }
}

#[cold]
#[inline(never)]
pub(super) fn prune(
    root: &MutationRoot,
    record: &Project,
    expect: &str,
) -> Result<Value, MutationError> {
    let deadline = Instant::now() + Duration::from_secs(3);
    let plan = plan(root, record, deadline)?;
    if fingerprint(&(record.id.as_str(), &plan))? != expect {
        return Err(CHANGED);
    }
    let mut removed = Vec::with_capacity(plan.len());
    let mut skipped = Vec::with_capacity(plan.len());
    for item in &plan {
        let Some(expected) = &item.observed else {
            skipped.push(object(&mut [
                ("path", string(item.path)),
                ("reason", string("absent")),
            ]));
            continue;
        };
        if Instant::now() >= deadline {
            skipped.push(object(&mut [
                ("path", string(item.path)),
                ("reason", string("budget")),
            ]));
            continue;
        }
        // Parents may have changed only because their tracked children were
        // removed by this operation. Never use that exception for untracked
        // contents or a child we did not successfully remove.
        if !expected.only_tracked
            || plan.iter().any(|p| {
                immediate_child(item.path, p.path)
                    && p.observed.is_some()
                    && !removed.contains(&p.path)
            })
        {
            skipped.push(object(&mut [
                ("path", string(item.path)),
                ("reason", string("nonempty_or_untracked")),
            ]));
            continue;
        }
        let proof = record
            .directories
            .iter()
            .find(|p| p.path == item.path)
            .ok_or(INVALID)?;
        match prune_one(root, proof, expected, &record.directories) {
            Ok(()) => removed.push(item.path),
            Err(Rejected(_)) => {
                skipped.push(object(&mut [
                    ("path", string(item.path)),
                    ("reason", string("changed_or_unavailable")),
                ]));
            }
            Err(Uncertain) => return Err(Uncertain),
        }
    }
    Ok(object(&mut [
        ("checkpoint", string(&record.id)),
        (
            "removed",
            Value::Array(removed.into_iter().map(string).collect()),
        ),
        ("skipped", Value::Array(skipped)),
    ]))
}
