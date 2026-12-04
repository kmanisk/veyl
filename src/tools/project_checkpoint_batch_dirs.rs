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
    #[serde(default, skip_serializing_if = "super::is_false")]
    file_coverage: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    metadata: Vec<DirectoryEvidence>,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DirectoryEvidence {
    path: String,
    state: Option<State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    child_count: Option<usize>,
}
#[derive(PartialEq, Eq)]
pub(super) struct Scan {
    paths: Vec<String>,
    opaque: Vec<String>,
    metadata: Vec<DirectoryEvidence>,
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
            file_coverage: true,
            metadata: scan.metadata,
        })
    }
    pub(super) fn valid(&self) -> bool {
        (self.metadata.is_empty() || self.metadata.iter().map(|m| &m.path).eq(self.paths.iter()))
            && self
                .metadata
                .iter()
                .all(|m| m.child_count.is_none_or(|n| n <= MAX_ENTRIES))
            && self.paths.len() + self.opaque.len() <= TREE_FILES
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

    // Opaque roots were not traversed at capture. Neither an absent entry
    // nor a later ignore-rule change establishes absence within them.
    pub(super) fn is_opaque(&self, path: &str) -> bool {
        self.opaque
            .iter()
            .any(|root| Path::new(path).starts_with(root))
    }

    pub(super) fn proves_absence(&self, path: &str) -> bool {
        self.file_coverage
            && self
                .paths
                .binary_search_by(|p| p.as_str().cmp(path))
                .is_err()
            && !self.is_opaque(path)
    }
}

/// Observation only: old inventories have directory names, not enough
/// metadata to recreate lost directory identities. Never follow a replaced
/// ancestor or mistake inaccessible directories for proven absent ones.
#[derive(Serialize)]
pub(super) struct UnavailableDirectory<'a> {
    pub(super) path: &'a str,
    pub(super) state: &'static str,
}

pub(super) struct DirPlan {
    pub(super) path: String,
    pub(super) uid: u32,
    pub(super) gid: u32,
    pub(super) mode: u32,
    pub(super) modified: [i64; 2],
    pub(super) child_count: usize,
}

pub(super) struct SubtreePlan {
    pub(super) revision: String,
    pub(super) anchor: Identity,
    pub(super) total_bytes: usize,
    pub(super) dirs: Vec<DirPlan>,
}

fn evaluate_candidate(
    root: &MutationRoot,
    record: &Project,
    before: &Inventory,
    allowed: &dyn Fn(&str) -> bool,
    target_path: &str,
    deadline: Instant,
) -> Result<Result<SubtreePlan, &'static str>, MutationError> {
    if Instant::now() >= deadline {
        return Err(CHANGED);
    }
    let path = Path::new(target_path);
    if before
        .opaque
        .iter()
        .any(|p| Path::new(p).starts_with(path) || path.starts_with(p))
    {
        return Ok(Err("opaque_content"));
    }
    let Some(state) = before
        .metadata
        .iter()
        .find(|m| m.path == target_path)
        .and_then(|m| m.state.as_ref())
    else {
        return Ok(Err("unsupported_directory_metadata"));
    };
    let dirs = before
        .metadata
        .iter()
        .filter(|m| Path::new(&m.path).starts_with(path));
    let dir_count = dirs.clone().count();
    if dirs.clone().any(|m| m.state.is_none()) {
        return Ok(Err("unsupported_directory_metadata"));
    }
    let anchor_matches = root
        .snapshot_target(target_path)
        .and_then(|target| {
            let matching = Identity::dir(&target.directory)? == state.parent
                && absent(&target.directory, target.name)?;
            target.check_directory()?;
            Ok(matching)
        })
        .unwrap_or(false);
    if !anchor_matches {
        return Ok(Err("anchor_changed"));
    }
    let files = record
        .files
        .iter()
        .filter(|f| f.file.is_some() && Path::new(&f.path).starts_with(path));
    let file_count = files.clone().count();
    if dir_count + file_count > TREE_FILES {
        return Ok(Err("subtree_limit"));
    }
    let scoped = |p: &str| allowed(p) && p.match_indices('/').all(|(i, _)| allowed(&p[..i]));
    if dirs.clone().any(|d| !scoped(&d.path)) || files.clone().any(|f| !scoped(&f.path)) {
        return Ok(Err("scope_changed"));
    }
    let mut children = std::collections::BTreeMap::<&str, (&State, usize, usize)>::new();
    let mut complete = true;
    for dir in dirs.clone() {
        let (Some(s), Some(count)) = (&dir.state, dir.child_count) else {
            complete = false;
            break;
        };
        if children.insert(&dir.path, (s, count, 0)).is_some() {
            complete = false;
            break;
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut bytes = 0usize;
    if complete {
        for dir in dirs.clone().filter(|d| d.path != target_path) {
            let Some(s) = &dir.state else {
                complete = false;
                break;
            };
            let Some(parent) = Path::new(&dir.path)
                .parent()
                .and_then(Path::to_str)
                .and_then(|p| children.get_mut(p))
            else {
                complete = false;
                break;
            };
            if s.parent != parent.0.identity {
                complete = false;
                break;
            }
            parent.2 += 1;
        }
        for file in files.clone() {
            let Some(s) = &file.file else {
                complete = false;
                break;
            };
            let Some(parent) = Path::new(&file.path)
                .parent()
                .and_then(Path::to_str)
                .and_then(|p| children.get_mut(p))
            else {
                complete = false;
                break;
            };
            if file.parent != parent.0.identity
                || !seen.insert(file.path.as_str())
                || before.paths.binary_search(&file.path).is_ok()
            {
                complete = false;
                break;
            }
            parent.2 += 1;
            bytes = bytes
                .checked_add(super::storage::Range::decode(&s.content)?.size)
                .ok_or(INVALID)?;
        }
    }
    if !complete
        || children
            .values()
            .any(|(_, expected, actual)| expected != actual)
    {
        return Ok(Err("incomplete_directory_coverage"));
    }
    if bytes > super::BINARY_BYTES || Instant::now() >= deadline {
        return Err(CHANGED);
    }
    // Hash the authenticated immutable record, including owner, root,
    // checkpoint ID, metadata, and all signed binary range digests.
    // This is a plan identity only, not a mutation authorization.
    let revision = super::fingerprint(&("veyl-subtree-plan-v1", record, target_path))?;
    let mut planned_dirs = Vec::with_capacity(dir_count);
    for (dir_path, (s, expected, _)) in &children {
        planned_dirs.push(DirPlan {
            path: (*dir_path).to_owned(),
            uid: s.uid,
            gid: s.gid,
            mode: s.mode & 0o777,
            modified: s.modified,
            child_count: *expected,
        });
    }
    planned_dirs.sort_unstable_by(|a, b| {
        depth(&a.path)
            .cmp(&depth(&b.path))
            .then(a.path.cmp(&b.path))
    });
    Ok(Ok(SubtreePlan {
        revision,
        anchor: state.parent.clone(),
        total_bytes: bytes,
        dirs: planned_dirs,
    }))
}

pub(super) fn unavailable<'a>(
    root: &MutationRoot,
    record: &'a Project,
    deadline: Instant,
) -> Result<Vec<UnavailableDirectory<'a>>, MutationError> {
    let Some(before) = &record.tree_inventory else {
        return Ok(Vec::new());
    };
    let mut result: Vec<UnavailableDirectory<'a>> = Vec::new();
    // The authenticated inventory is sorted; ancestors precede descendants.
    for path in &before.paths {
        if Instant::now() >= deadline {
            return Err(CHANGED);
        }
        let state = if let Some(parent) = result
            .iter()
            .find(|parent| Path::new(path).starts_with(parent.path))
        {
            if parent.state == "missing" {
                "missing"
            } else {
                "unavailable"
            }
        } else if let Ok(target) = root.snapshot_target(path) {
            let stat = fs::statat(&target.directory, target.name, AtFlags::SYMLINK_NOFOLLOW);
            target.check_directory()?;
            match stat {
                Err(Errno::NOENT) => "missing",
                Ok(stat) if FileType::from_raw_mode(stat.st_mode) != FileType::Directory => {
                    "type_conflict"
                }
                Ok(_) => {
                    // Existing directory must also pass protected-identity
                    // and no-symlink/mount traversal checks.
                    let probe = format!("{path}/.mcp-proof");
                    if root.snapshot_target(&probe).is_ok() {
                        continue;
                    }
                    "unavailable"
                }
                Err(_) => "unavailable",
            }
        } else {
            "unavailable"
        };
        result.push(UnavailableDirectory { path, state });
    }
    Ok(result)
}

/// Read-only planning, not authorization or a publication revision.
pub(super) fn reconstruction_candidates(
    root: &MutationRoot,
    record: &Project,
    allowed: &dyn Fn(&str) -> bool,
    unavailable: &[UnavailableDirectory<'_>],
    deadline: Instant,
) -> Result<Vec<serde_json::Value>, MutationError> {
    use serde_json::json;
    let Some(before) = &record.tree_inventory else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for entry in unavailable.iter().filter(|e| e.state == "missing") {
        if Instant::now() >= deadline {
            return Err(CHANGED);
        }
        let path = Path::new(entry.path);
        if unavailable
            .iter()
            .any(|parent| parent.path != entry.path && path.starts_with(parent.path))
        {
            continue;
        }
        match evaluate_candidate(root, record, before, allowed, entry.path, deadline)? {
            Ok(plan) => {
                let root_dir = plan.dirs.first().ok_or(INVALID)?;
                let file_count = record
                    .files
                    .iter()
                    .filter(|f| f.file.is_some() && Path::new(&f.path).starts_with(path))
                    .count();
                result.push(json!({"path":entry.path,"state":"ready_for_planning",
                    "directories":plan.dirs.len(),"files":file_count,"mode":root_dir.mode,
                    "uid":root_dir.uid,"gid":root_dir.gid,"total_bytes":plan.total_bytes,"plan_revision":plan.revision}));
            }
            Err(reason) => {
                result.push(json!({"path":entry.path,"state":"blocked","reason":reason}))
            }
        }
    }
    Ok(result)
}

pub(super) fn validate_reconstruction_plan(
    root: &MutationRoot,
    record: &Project,
    allowed: &dyn Fn(&str) -> bool,
    path: &str,
    expect_revision: &str,
    deadline: Instant,
) -> Result<SubtreePlan, MutationError> {
    if !record.whole_project || !record.binary || super::batch::is_undo(record) {
        return Err(CHANGED);
    }
    let Some(before) = &record.tree_inventory else {
        return Err(CHANGED);
    };
    let unavailable = unavailable(root, record, deadline)?;
    let target = Path::new(path);
    let missing_top = unavailable
        .iter()
        .any(|e| e.path == path && e.state == "missing")
        && !unavailable
            .iter()
            .any(|parent| parent.path != path && target.starts_with(parent.path));
    if !missing_top {
        return Err(CHANGED);
    }
    match evaluate_candidate(root, record, before, allowed, path, deadline)? {
        Ok(plan) if plan.revision == expect_revision => Ok(plan),
        _ => Err(CHANGED),
    }
}

fn open(parent: impl AsFd, path: &OsStr) -> Result<OwnedFd, MutationError> {
    fs::openat2(parent, path, FLAGS, Mode::empty(), RESOLVE).map_err(|_| CHANGED)
}

pub(super) fn inventory(
    root: &MutationRoot,
    allowed: &dyn Fn(&str) -> bool,
    deadline: Instant,
    captured: Option<&[String]>,
) -> Result<Scan, MutationError> {
    let mut paths = Vec::new();
    let mut opaque = Vec::new();
    let mut metadata = Vec::new();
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
        let mut child_count = 0usize;
        for entry in Dir::read_from(&fd).map_err(|_| CHANGED)? {
            let entry = entry.map_err(|_| CHANGED)?;
            let name = entry.file_name();
            let bytes = name.to_bytes();
            if matches!(bytes, b"." | b"..") {
                continue;
            }
            entries += 1;
            child_count += 1;
            if entries > MAX_ENTRIES || Instant::now() >= deadline {
                return Err(CHANGED);
            }
            if bytes == b".git" || bytes.starts_with(b".mcp-") {
                continue;
            }
            let stat = fs::statat(&fd, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| CHANGED)?;
            let directory = FileType::from_raw_mode(stat.st_mode) == FileType::Directory;
            if !directory {
                let Some(captured) = captured else {
                    continue;
                };
                let name = name.to_str().map_err(|_| INVALID)?;
                // Avoid allocating paths for ordinary captured files.
                let known = captured
                    .binary_search_by(|p| {
                        if current.is_empty() {
                            p.as_str().cmp(name)
                        } else {
                            p.bytes()
                                .cmp(current.bytes().chain(*b"/").chain(name.bytes()))
                        }
                    })
                    .is_ok();
                if known {
                    continue;
                }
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
            // Omitted non-directory entries are unknown, not absent. Record
            // names only; never open or read their contents.
            if !directory {
                opaque.push(path);
                continue;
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
            if captured.is_some() {
                // Unsupported attributes or identity evidence are retained as
                // explicitly non-reconstructable rather than guessed.
                let state = inspect(root, &path).ok();
                metadata.push(DirectoryEvidence {
                    path: path.clone(),
                    state,
                    child_count: None,
                });
            }
            children.push(path);
        }
        if captured.is_some() && !current.is_empty() {
            // Metadata is inserted in the same order as the traversal queue.
            let evidence = metadata.get_mut(next - 1).ok_or(INVALID)?;
            if evidence.path != current {
                return Err(CHANGED);
            }
            evidence.child_count = Some(child_count);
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
    metadata.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    Ok(Scan {
        paths,
        opaque,
        metadata,
    })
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

pub(super) fn depth(path: &str) -> usize {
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
    for path in inventory(root, allowed, deadline, None)?.paths {
        if before.paths.binary_search(&path).is_ok() || before.is_opaque(&path) {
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

pub(super) fn absent(parent: impl AsFd, name: &OsStr) -> Result<bool, MutationError> {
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
