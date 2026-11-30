//! Bounded directory inventory and inode-preserving batch rollback.
//! Empty directory names are removed with a same-filesystem NOREPLACE rename,
//! never recursively deleted. A signed batch plan owns each retained inode.
use super::{
    CHANGED, INVALID, Identity, MutationError, MutationRoot, Project, Rejected, TREE_FILES,
    Uncertain, path_valid, same_snapshot, timestamp, tree,
};
use rustix::{
    fd::{AsFd, OwnedFd},
    fs::{self, AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, ResolveFlags, Stat},
    io::Errno,
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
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
const MAX_ENTRIES: usize = 8192;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Inventory {
    cutoff: [i64; 2],
    paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    opaque: Vec<String>,
}
#[derive(PartialEq, Eq)]
pub(super) struct Scan {
    paths: Vec<String>,
    opaque: Vec<String>,
}
impl Inventory {
    pub(super) fn capture(scan: Scan) -> Result<Self, MutationError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| CHANGED)?;
        Ok(Self {
            cutoff: timestamp(
                i64::try_from(now.as_secs()).map_err(|_| CHANGED)?,
                now.subsec_nanos(),
            )?,
            paths: scan.paths,
            opaque: scan.opaque,
        })
    }
    pub(super) fn valid(&self) -> bool {
        self.paths.len() + self.opaque.len() <= TREE_FILES
            && self.cutoff[0] >= 0
            && (0..1_000_000_000).contains(&self.cutoff[1])
            && self.paths.iter().all(|p| path_valid(p))
            && self.paths.windows(2).all(|w| w[0] < w[1])
            && self
                .opaque
                .iter()
                .all(|p| path_valid(p) && self.paths.binary_search(p).is_err())
            && self.opaque.windows(2).all(|w| w[0] < w[1])
    }
    pub(super) fn scoped(&self, allowed: &dyn Fn(&str) -> bool) -> bool {
        self.paths.iter().chain(&self.opaque).all(|p| allowed(p))
    }
}

fn open(parent: impl AsFd, path: &OsStr) -> Result<OwnedFd, MutationError> {
    fs::openat2(parent, path, FLAGS, Mode::empty(), RESOLVE).map_err(|_| CHANGED)
}

pub(super) fn inventory(
    root: &MutationRoot,
    allowed: &dyn Fn(&str) -> bool,
    deadline: Instant,
) -> Result<Scan, MutationError> {
    let mut paths = Vec::new();
    let mut opaque = Vec::new();
    let mut next = 0;
    let mut entries = 0;
    loop {
        // Scan one directory at a time: no recursive descriptor/buffer stack.
        let current = if next == 0 {
            ""
        } else {
            paths.get(next - 1).map(String::as_str).ok_or(INVALID)?
        };
        let fd = if current.is_empty() {
            open(root.directory(), OsStr::new("."))?
        } else {
            open(root.directory(), OsStr::new(current))?
        };
        let mut children = Vec::new();
        for entry in Dir::read_from(&fd).map_err(|_| CHANGED)? {
            let entry = entry.map_err(|_| CHANGED)?;
            let name = entry.file_name();
            let bytes = name.to_bytes();
            if matches!(bytes, b"." | b".." | b".git") || bytes.starts_with(b".mcp-") {
                continue;
            }
            entries += 1;
            if entries > MAX_ENTRIES || Instant::now() >= deadline {
                return Err(CHANGED);
            }
            let stat = fs::statat(&fd, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| CHANGED)?;
            if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
                continue;
            }
            let name = name.to_str().map_err(|_| INVALID)?;
            let path = if current.is_empty() {
                name.to_owned()
            } else {
                format!("{current}/{name}")
            };
            if !path_valid(&path)
                || !allowed(&path)
                || paths.len() + opaque.len() + children.len() >= TREE_FILES
            {
                return Err(Rejected("Directory inventory exceeds scope or limit"));
            }
            // Record the ignored root as opaque; never enumerate its descendants.
            // If ignores change later, absence under this root is not proven.
            if ignored(root, &path, deadline)? {
                opaque.push(path);
                continue;
            }
            let child = open(&fd, OsStr::new(name))?;
            let actual = fs::fstat(&child).map_err(|_| CHANGED)?;
            if !same_snapshot(&stat, &actual) {
                return Err(CHANGED);
            }
            // Check protected directory identities, not just the path name.
            let probe = format!("{path}/.mcp-proof");
            root.snapshot_target(&probe)?;
            children.push(path);
        }
        paths.extend(children);
        if next == paths.len() {
            break;
        }
        next += 1;
    }
    paths.sort_unstable();
    opaque.sort_unstable();
    if !paths.windows(2).all(|w| w[0] < w[1]) || !opaque.windows(2).all(|w| w[0] < w[1]) {
        return Err(CHANGED);
    }
    root.snapshot_target(".mcp-proof")?;
    Ok(Scan { paths, opaque })
}

fn ignored(root: &MutationRoot, path: &str, deadline: Instant) -> Result<bool, MutationError> {
    let reply = tree::git(
        root,
        vec![
            "check-ignore".into(),
            "-q".into(),
            "--".into(),
            format!("{path}/"),
        ],
        deadline,
    )?;
    match reply["exit_code"].as_i64() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(CHANGED),
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    identity: Identity,
    parent: Identity,
    uid: u32,
    gid: u32,
    mode: u32,
    modified: [i64; 2],
    changed: [i64; 2],
    empty: bool,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Item {
    pub(super) path: String,
    pub(super) state: Option<State>,
}

fn empty(fd: &OwnedFd) -> Result<bool, MutationError> {
    for entry in Dir::read_from(fd).map_err(|_| CHANGED)? {
        let entry = entry.map_err(|_| CHANGED)?;
        if !matches!(entry.file_name().to_bytes(), b"." | b"..") {
            return Ok(false);
        }
    }
    Ok(true)
}

fn attributes(fd: &OwnedFd, stat: &Stat) -> Result<(), MutationError> {
    if stat.st_uid != rustix::process::geteuid().as_raw() || stat.st_mode & 0o7000 != 0 {
        return Err(CHANGED);
    }
    match fs::flistxattr_query(fd) {
        Ok(0) | Err(Errno::NOTSUP) => Ok(()),
        _ => Err(Rejected("Directory extended attributes prevent pruning")),
    }
}

fn inspect(root: &MutationRoot, path: &str) -> Result<State, MutationError> {
    let target = root.snapshot_target(path)?;
    let fd = open(&target.directory, target.name)?;
    let stat = fs::fstat(&fd).map_err(|_| CHANGED)?;
    attributes(&fd, &stat)?;
    let state = State {
        identity: Identity::of(&fd, &stat)?,
        parent: Identity::dir(&target.directory)?,
        uid: stat.st_uid,
        gid: stat.st_gid,
        mode: stat.st_mode,
        modified: timestamp(stat.st_mtime, stat.st_mtime_nsec)?,
        changed: timestamp(stat.st_ctime, stat.st_ctime_nsec)?,
        empty: empty(&fd)?,
    };
    let named = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| CHANGED)?;
    let actual = fs::fstat(&fd).map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &actual)
        || !same_snapshot(&actual, &named)
        || actual.st_nlink != named.st_nlink
    {
        return Err(CHANGED);
    }
    target.check_directory()?;
    Ok(state)
}

fn depth(path: &str) -> usize {
    path.bytes().filter(|&b| b == b'/').count()
}

pub(super) fn valid(items: &[Item], allowed: &dyn Fn(&str) -> bool) -> bool {
    items.len() <= TREE_FILES
        && items.iter().all(|i| {
            path_valid(&i.path)
                && i.path
                    .match_indices('/')
                    .all(|(n, _)| allowed(&i.path[..n]))
                && allowed(&i.path)
        })
        && items.windows(2).all(|w| {
            depth(&w[0].path) > depth(&w[1].path)
                || depth(&w[0].path) == depth(&w[1].path) && w[0].path < w[1].path
        })
}

pub(super) fn compare(
    root: &MutationRoot,
    record: &Project,
    allowed: &dyn Fn(&str) -> bool,
    deadline: Instant,
) -> Result<Vec<Item>, MutationError> {
    let Some(before) = &record.tree_inventory else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for path in inventory(root, allowed, deadline)?.paths {
        if before.paths.binary_search(&path).is_ok()
            || before
                .opaque
                .iter()
                .any(|p| Path::new(&path).starts_with(p))
        {
            continue;
        }
        let state = inspect(root, &path)
            .ok()
            .filter(|s| s.identity.birth > before.cutoff);
        result.push(Item { path, state });
    }
    result.sort_unstable_by(|a, b| {
        depth(&b.path)
            .cmp(&depth(&a.path))
            .then(a.path.cmp(&b.path))
    });
    if !valid(&result, allowed) {
        return Err(INVALID);
    }
    Ok(result)
}

fn name(undo: &str, index: usize) -> String {
    format!(".mcp-batch-dir-{undo}-{index}")
}

fn matches(fd: &OwnedFd, expected: &State, require_empty: bool) -> Result<Stat, MutationError> {
    let stat = fs::fstat(fd).map_err(|_| CHANGED)?;
    attributes(fd, &stat)?;
    if Identity::of(fd, &stat)? != expected.identity
        || (stat.st_uid, stat.st_gid, stat.st_mode) != (expected.uid, expected.gid, expected.mode)
        || require_empty && !empty(fd)?
    {
        return Err(CHANGED);
    }
    Ok(stat)
}

fn absent(parent: impl AsFd, name: &OsStr) -> Result<bool, MutationError> {
    match fs::statat(parent, name, AtFlags::SYMLINK_NOFOLLOW) {
        Err(Errno::NOENT) => Ok(true),
        Ok(_) => Ok(false),
        Err(_) => Err(CHANGED),
    }
}

pub(super) fn held(
    root: &MutationRoot,
    undo: &str,
    index: usize,
    item: &Item,
    require_empty: bool,
) -> Result<Option<OwnedFd>, MutationError> {
    let name = name(undo, index);
    let target = root.snapshot_target(&name)?;
    if absent(&target.directory, target.name)? {
        return Ok(None);
    }
    let expected = item.state.as_ref().ok_or(INVALID)?;
    let fd = open(&target.directory, target.name)?;
    let stat = matches(&fd, expected, require_empty)?;
    let named = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &named) {
        return Err(CHANGED);
    }
    target.check_directory()?;
    Ok(Some(fd))
}

pub(super) fn prune(
    root: &MutationRoot,
    undo: &str,
    index: usize,
    item: &Item,
) -> Result<(), MutationError> {
    let expected = item.state.as_ref().ok_or(CHANGED)?;
    let target = root.target(&item.path)?;
    if Identity::dir(&target.directory)? != expected.parent {
        return Err(CHANGED);
    }
    let probe = format!("{}/.mcp-proof", item.path);
    root.snapshot_target(&probe)?;
    let fd = open(&target.directory, target.name)?;
    let stat = matches(&fd, expected, true)?;
    if expected.empty
        && (timestamp(stat.st_mtime, stat.st_mtime_nsec)? != expected.modified
            || timestamp(stat.st_ctime, stat.st_ctime_nsec)? != expected.changed)
    {
        return Err(CHANGED);
    }
    let name = name(undo, index);
    let hold = root.snapshot_target(&name)?;
    if !absent(&hold.directory, hold.name)? {
        return Err(CHANGED);
    }
    fs::fsync(&target.directory).map_err(|_| CHANGED)?;
    fs::fsync(&hold.directory).map_err(|_| CHANGED)?;
    target.check_directory()?;
    hold.check_directory()?;
    let named = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &named) {
        return Err(CHANGED);
    }
    fs::renameat_with(
        &target.directory,
        target.name,
        &hold.directory,
        hold.name,
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| CHANGED)?;
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_BATCH_DIR_CRASH").as_deref() == Ok("after_prune_rename") {
        std::process::exit(97);
    }
    // Linux cannot atomically test emptiness and rename. If a concurrent
    // writer inserted a child, preserve that inode and report uncertainty.
    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    fs::fsync(&hold.directory).map_err(|_| Uncertain)?;
    held(root, undo, index, item, true)
        .map_err(|_| Uncertain)?
        .ok_or(Uncertain)?;
    if !absent(&target.directory, target.name).map_err(|_| Uncertain)? {
        return Err(Uncertain);
    }
    target.check_directory().map_err(|_| Uncertain)?;
    Ok(())
}

pub(super) fn recover(
    root: &MutationRoot,
    undo: &str,
    index: usize,
    item: &Item,
) -> Result<(), MutationError> {
    let expected = item.state.as_ref().ok_or(INVALID)?;
    let target = root.target(&item.path)?;
    if Identity::dir(&target.directory)? != expected.parent {
        return Err(CHANGED);
    }
    let name = name(undo, index);
    let hold = root.snapshot_target(&name)?;
    if let Some(pinned) = held(root, undo, index, item, false)? {
        if !absent(&target.directory, target.name)? {
            return Err(CHANGED);
        }
        target.check_directory()?;
        hold.check_directory()?;
        let actual = matches(&pinned, expected, false)?;
        let named = fs::statat(&hold.directory, hold.name, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|_| CHANGED)?;
        if !same_snapshot(&actual, &named) {
            return Err(CHANGED);
        }
        fs::renameat_with(
            &hold.directory,
            hold.name,
            &target.directory,
            target.name,
            RenameFlags::NOREPLACE,
        )
        .map_err(|_| CHANGED)?;
        #[cfg(feature = "test-hooks")]
        if std::env::var("VEYL_TEST_BATCH_DIR_CRASH").as_deref() == Ok("after_recover_rename") {
            std::process::exit(98);
        }
    }
    // Also reconcile a crash after the recovery rename but before its receipt.
    let fd = open(&target.directory, target.name).map_err(|_| Uncertain)?;
    let actual = matches(&fd, expected, false).map_err(|_| Uncertain)?;
    let named = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| Uncertain)?;
    if !same_snapshot(&actual, &named) {
        return Err(Uncertain);
    }
    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    fs::fsync(&hold.directory).map_err(|_| Uncertain)?;
    if !absent(&hold.directory, hold.name).map_err(|_| Uncertain)? {
        return Err(Uncertain);
    }
    target.check_directory().map_err(|_| Uncertain)?;
    hold.check_directory().map_err(|_| Uncertain)?;
    Ok(())
}

pub(super) fn parent_retained(
    root: &MutationRoot,
    undo: &str,
    index: usize,
    item: &Item,
    expected: &Identity,
    allow_finalized: bool,
) -> Result<bool, MutationError> {
    let Some(state) = &item.state else {
        return Ok(false);
    };
    if &state.identity != expected {
        return Ok(false);
    }
    match held(root, undo, index, item, true)? {
        Some(fd) => {
            fs::fsync(&fd).map_err(|_| CHANGED)?;
            Ok(true)
        }
        None => Ok(allow_finalized),
    }
}

pub(super) fn finalize(
    root: &MutationRoot,
    undo: &str,
    index: usize,
    item: &Item,
) -> Result<(), MutationError> {
    let name = name(undo, index);
    let target = root.snapshot_target(&name)?;
    let Some(fd) = held(root, undo, index, item, true)? else {
        fs::fsync(&target.directory).map_err(|_| Uncertain)?;
        target.check_directory().map_err(|_| Uncertain)?;
        if !absent(&target.directory, target.name).map_err(|_| Uncertain)? {
            return Err(Uncertain);
        }
        return Ok(());
    };
    let stat = fs::fstat(&fd).map_err(|_| CHANGED)?;
    let named = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| CHANGED)?;
    if !same_snapshot(&stat, &named) {
        return Err(CHANGED);
    }
    target.check_directory()?;
    // REMOVEDIR refuses a concurrent insertion; never remove directory contents.
    fs::unlinkat(&target.directory, target.name, AtFlags::REMOVEDIR).map_err(|_| CHANGED)?;
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_BATCH_DIR_CRASH").as_deref() == Ok("after_finalize_rmdir") {
        std::process::exit(99);
    }
    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    if fs::fstat(&fd).map_err(|_| Uncertain)?.st_nlink != 0 {
        return Err(Uncertain);
    }
    target.check_directory().map_err(|_| Uncertain)
}
