//! A private, byte- and entry-bounded checkout for the existing offline Git worker.
use super::{Entry, Walk, open_beneath_dir, reopen_regular};
use rustix::fd::OwnedFd;
use rustix::fs::{self, AtFlags, Dir, FileType, Mode, OFlags, ResolveFlags};
use rustix::io::Errno;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::{self as host_fs, File};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

const MAX_COPY: u64 = 64 * 1024 * 1024;
const MAX_OUTPUT: usize = 65_536;
const MAX_INVENTORY: usize = 1024 * 1024;
const WORKER_TIME: Duration = Duration::from_secs(2);
const COPY_LIMIT: &str = "Git snapshot exceeded its time, entry, or byte budget";

struct Snapshot {
    root: PathBuf,
    copied: u64,
    deadline: Instant,
}
impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = host_fs::remove_dir_all(&self.root);
    }
}

impl Snapshot {
    fn worker(&self, operation: &str, input: &[u8], limit: usize) -> Result<(ExitStatus, Vec<u8>), String> {
        let mut command = Command::new(std::env::current_exe().map_err(|_| "Gateway executable unavailable")?);
        command.env_clear().args(["--git-inspect-worker", operation]).arg(&self.root);
        let timeout = WORKER_TIME.min(self.deadline.saturating_duration_since(Instant::now()));
        if timeout.is_zero() {
            return Err("Git inspection exceeded its deadline".into());
        }
        if input.is_empty() {
            crate::linux_command::capture(&mut command, limit, timeout)
        } else {
            crate::linux_command::capture_with_input(&mut command, input, limit, timeout)
                .map(|(status, output, _)| (status, output))
        }
        .map_err(|_| "Git inspection exceeded its deadline or output limit".into())
    }

    fn unborn_head(&self) -> Result<bool, String> {
        let (status, output) = self.worker("head-ref", &[], MAX_OUTPUT)?;
        if !status.success() { return Ok(false); }
        let name = std::str::from_utf8(&output).map_err(|_| "Invalid Git HEAD reference")?.trim_end();
        if !name.starts_with("refs/heads/") || !relative_file(name) {
            return Err("Invalid Git HEAD reference".into());
        }
        if self.root.join(".git").join(name).try_exists().map_err(|_| "Git HEAD reference unavailable")? {
            return Ok(false);
        }
        let refs = self.root.join(".git/packed-refs");
        match File::open(refs) {
            Ok(file) => {
                use std::io::BufRead;
                let mut reader = io::BufReader::new(file);
                let mut line = Vec::new();
                loop {
                    if Instant::now() >= self.deadline { return Err(COPY_LIMIT.into()); }
                    line.clear();
                    let len = (&mut reader).take(4097).read_until(b'\n', &mut line)
                        .map_err(|_| "Invalid packed Git references")?;
                    if len == 0 { return Ok(true); }
                    if len > 4096 { return Err("Oversized packed Git reference".into()); }
                    let row = std::str::from_utf8(&line).map_err(|_| "Invalid packed Git reference")?;
                    if row.trim_end().split_once(' ').is_some_and(|(_, reference)| reference == name) {
                        return Ok(false);
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
            Err(_) => Err("Packed Git references unavailable".into()),
        }
    }

    fn copy(&mut self, path: &Path, entry: Entry, contents: bool, deadline: Instant) -> io::Result<bool> {
        let dest = self.root.join(path);
        match entry {
            Entry::Directory => {
                // Some tracked directories are already present when status materializes untracked names.
                match host_fs::create_dir(&dest) {
                    Ok(()) => (),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists && dest.is_dir() => (),
                    Err(e) => return Err(e),
                }
            }
            Entry::File(file, len) => {
                if contents {
                    self.copied = self.copied.saturating_add(len);
                    if self.copied > MAX_COPY { return Ok(false); }
                }
                let mode = fs::fstat(&file)?.st_mode;
                let mut output = File::options().write(true).create_new(true).open(&dest)?;
                if contents {
                    let mut source = (&file).take(len + 1);
                    let mut copied = 0_u64;
                    // Check the deadline during large copies as well as between files.
                    while source.limit() > 0 {
                        if Instant::now() >= deadline { return Ok(false); }
                        let count = io::copy(&mut (&mut source).take(1024 * 1024), &mut output)?;
                        if count == 0 { break; }
                        copied += count;
                    }
                    if copied != len || fs::fstat(&file)?.st_nlink != 1 {
                        return Err(io::Error::other("Git snapshot source changed"));
                    }
                }
                output.set_permissions(host_fs::Permissions::from_mode(if mode & 0o100 != 0 { 0o700 } else { 0o600 }))?;
            }
            Entry::Other => (),
        }
        Ok(true)
    }
}

fn names(output: &[u8]) -> Result<impl Iterator<Item = &str>, String> {
    if !output.is_empty() && !output.ends_with(&[0]) {
        return Err("Incomplete Git inventory".into());
    }
    let text = std::str::from_utf8(output).map_err(|_| "Git inventory requires UTF-8 paths")?;
    Ok(text.split_terminator('\0'))
}

fn relative_file(path: &str) -> bool {
    !path.is_empty() && path.len() <= 1024 && !path.chars().any(char::is_control)
        && path.split('/').all(|p| !matches!(p, "" | "." | ".." | ".git"))
}

fn open_regular(dir: &OwnedFd, path: &Path) -> io::Result<Option<Entry>> {
    let handle = match fs::openat2(dir, path, OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(), ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_MAGICLINKS | ResolveFlags::NO_SYMLINKS)
    {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let stat = fs::fstat(&handle)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || stat.st_nlink != 1 || stat.st_size < 0 {
        return Err(io::Error::other("Git snapshot requires singly linked regular files"));
    }
    let file = reopen_regular(&handle, OFlags::RDONLY | OFlags::NONBLOCK)?;
    if fs::fstat(&file)?.st_nlink != 1 {
        return Err(io::Error::other("Git snapshot source changed"));
    }
    Ok(Some(Entry::File(file.into(), stat.st_size as u64)))
}

fn diff_attributes(
    snapshot: &mut Snapshot,
    directory: &OwnedFd,
    parent: &Path,
    tracked: &BTreeSet<&str>,
    base: &Path,
    walk: &Walk<'_>,
) -> Result<(), String> {
    let path = parent.join(".gitattributes");
    if path.to_str().is_some_and(|name| tracked.contains(name))
        || (walk.reserved)(&base.join(&path))
    {
        return Ok(());
    }
    if let Some(entry) = open_regular(directory, &path).map_err(|_| "Git attributes unavailable")?
        && !snapshot.copy(&path, entry, true, walk.deadline).map_err(|_| COPY_LIMIT)?
    {
        return Err(COPY_LIMIT.into());
    }
    Ok(())
}

fn ignored_roots(snapshot: &Snapshot, directory: &OwnedFd, tracked: &BTreeSet<&str>, deadline: Instant)
    -> Result<BTreeSet<String>, String>
{
    let mut input = Vec::new();
    for (index, entry) in Dir::read_from(directory).map_err(|_| COPY_LIMIT)?.enumerate() {
        if index > super::MAX_ENTRIES || Instant::now() >= deadline { return Err(COPY_LIMIT.into()); }
        let entry = entry.map_err(|_| COPY_LIMIT)?;
        let Some(name) = entry.file_name().to_str().ok().filter(|s| relative_file(s)) else { continue };
        let metadata = fs::statat(directory, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| COPY_LIMIT)?;
        if FileType::from_raw_mode(metadata.st_mode) != FileType::Directory { continue; }
        let prefix = format!("{name}/");
        if tracked.range(prefix.as_str()..).next().is_some_and(|path| path.starts_with(&prefix)) {
            continue;
        }
        if input.len() + prefix.len() + 1 > MAX_INVENTORY { return Err(COPY_LIMIT.into()); }
        input.extend_from_slice(prefix.as_bytes());
        input.push(0);
    }
    if input.is_empty() { return Ok(BTreeSet::new()); }
    let (status, output) = snapshot.worker("ignored", &input, MAX_INVENTORY)?;
    if !matches!(status.code(), Some(0 | 1)) { return Err("Git ignore classification failed".into()); }
    names(&output)?.map(|name| {
        let name = name.strip_suffix('/').ok_or("Invalid Git ignore entry")?;
        if !relative_file(name) || name.contains('/') { return Err("Invalid Git ignore entry".into()); }
        Ok(name.to_owned())
    }).collect()
}

pub(super) fn git_snapshot(directory: OwnedFd, base: &Path, operation: &str, walk: &mut Walk<'_>) -> Result<Value, String> {
    let git = open_beneath_dir(&directory, Path::new(".git"))
        .map_err(|_| "Expected a workspace checkout with an in-tree .git directory")?;
    let path = Path::new("/tmp").join(format!("veyl-git-{}", crate::http::operator::revision().map_err(|_| "Cannot allocate private Git snapshot")?));
    host_fs::DirBuilder::new().mode(0o700).create(&path).map_err(|_| "Cannot create private Git snapshot")?;
    let mut snapshot = Snapshot { root: path, copied: 0, deadline: walk.deadline + WORKER_TIME };
    host_fs::create_dir(snapshot.root.join(".git")).map_err(|_| COPY_LIMIT)?;
    // Git recognizes an otherwise empty object database. Info only needs HEAD
    // plus refs, so the worker never reads the history object store for it.
    if operation == "info" {
        host_fs::create_dir(snapshot.root.join(".git/objects")).map_err(|_| COPY_LIMIT)?;
    }
    let git_base = base.join(".git");
    let blocked = |path: &Path| {
        if (walk.reserved)(path) { return true; }
        let Ok(relative) = path.strip_prefix(&git_base) else { return true };
        let name = relative.to_str().unwrap_or_default();
        let top = name.split('/').next().unwrap_or_default();
        let allowed = match top {
            "HEAD" | "refs" | "packed-refs" => true,
            "objects" | "shallow" => operation != "info"
                && !matches!(name, "objects/info/alternates" | "objects/info/http-alternates"),
            "index" => matches!(operation, "status" | "diff"),
            "info" => matches!(operation, "status" | "diff")
                && (matches!(name, "info" | "info/attributes") || operation == "status" && name == "info/exclude"),
            _ => matches!(operation, "status" | "diff") && name.starts_with("sharedindex.") && !name.contains('/'),
        };
        !allowed
    };
    let deadline = walk.deadline;
    let mut meta_walk = Walk {reserved: &blocked, seen: 0, truncated: false, deadline};
    let complete = meta_walk.visit(&git, &git_base, true, 0, &mut |path, entry| {
        let relative = path.strip_prefix(base).map_err(io::Error::other)?;
        if relative == Path::new(".git/HEAD") && !matches!(&entry, Entry::File(_, len) if *len <= 1024) {
            return Err(io::Error::other("Invalid Git HEAD file"));
        }
        snapshot.copy(relative, entry, true, deadline)
    }).map_err(|_| "Git metadata snapshot could not be built safely")?;
    if !complete || meta_walk.truncated { return Err(COPY_LIMIT.into()); }
    host_fs::create_dir_all(snapshot.root.join(".git/refs")).map_err(|_| COPY_LIMIT)?;
    host_fs::write(snapshot.root.join(".git/config"), "[core]\nrepositoryformatversion=0\nbare=false\n")
        .map_err(|_| "Cannot initialize isolated Git configuration")?;
    let mut omitted = 0;
    if matches!(operation, "status" | "diff") {
        let (status, output) = snapshot.worker("tracked", &[], MAX_INVENTORY)?;
        if !status.success() { return Err("Git tracked inventory failed".into()); }
        let tracked: BTreeSet<_> = names(&output)?.collect();
        if tracked.len() > super::MAX_ENTRIES || tracked.iter().any(|path| !relative_file(path)) {
            return Err("Invalid or oversized Git tracked inventory".into());
        }
        if operation == "status" {
            let ignore = Path::new(".gitignore");
            if !(walk.reserved)(&base.join(ignore))
                && let Some(entry) = open_regular(&directory, ignore).map_err(|_| COPY_LIMIT)?
                && !snapshot.copy(ignore, entry, true, deadline).map_err(|_| COPY_LIMIT)?
            {
                return Err(COPY_LIMIT.into());
            }
            let ignored = ignored_roots(&snapshot, &directory, &tracked, deadline)?;
            let reserved = |path: &Path| {
                let Ok(rel) = path.strip_prefix(base) else { return true };
                (walk.reserved)(path) || rel == ignore
                    || rel.components().next().and_then(|p| p.as_os_str().to_str())
                        .is_some_and(|p| ignored.contains(p))
            };
            let mut work_walk = Walk {reserved: &reserved, seen: meta_walk.seen, truncated: false, deadline};
            let complete = work_walk.visit(&directory, base, false, 0, &mut |path, entry| {
                let rel = path.strip_prefix(base).map_err(io::Error::other)?;
                let contents = rel.to_str().is_some_and(|p| tracked.contains(p))
                    || rel.file_name().is_some_and(|n| n == ".gitignore" || n == ".gitattributes");
                omitted += usize::from(matches!(entry, Entry::Other));
                snapshot.copy(rel, entry, contents, deadline)
            }).map_err(|_| "Git working tree snapshot could not be built safely")?;
            if !complete || work_walk.truncated { return Err(COPY_LIMIT.into()); }
        } else {
            diff_attributes(&mut snapshot, &directory, Path::new(""), &tracked, base, walk)?;
            for &name in &tracked {
                let relative = Path::new(name);
                if Instant::now() >= deadline || meta_walk.seen >= super::MAX_ENTRIES {
                    return Err(COPY_LIMIT.into());
                }
                meta_walk.seen += 1;
                if relative.ancestors().any(|p| (walk.reserved)(&base.join(p))) {
                    return Err("Tracked file is outside the inspection scope".into());
                }
                if let Some(parent) = relative.parent() {
                    let missing: Vec<_> = parent.ancestors()
                        .take_while(|path| !snapshot.root.join(path).is_dir()).collect();
                    for directory_path in missing.into_iter().rev() {
                        host_fs::create_dir(snapshot.root.join(directory_path)).map_err(|_| COPY_LIMIT)?;
                        diff_attributes(&mut snapshot, &directory, directory_path, &tracked, base, walk)?;
                    }
                }
                if let Some(entry) = open_regular(&directory, relative).map_err(|_| "Git tracked file unavailable")?
                    && !snapshot.copy(relative, entry, true, deadline).map_err(|_| COPY_LIMIT)?
                {
                    return Err(COPY_LIMIT.into());
                }
            }
        }
    }
    let (status, output) = snapshot.worker(operation, &[], MAX_OUTPUT)?;
    let output = if operation == "info" && status.success() {
        format!("true\n{}", String::from_utf8_lossy(&output))
    } else if operation == "info" && status.code() == Some(1) {
        let head = host_fs::read_to_string(snapshot.root.join(".git/HEAD")).map_err(|_| "Git HEAD unavailable")?;
        let hash = head.trim_end();
        if hash.len() != 40 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Invalid detached Git HEAD".into());
        }
        let (status, inside) = snapshot.worker("root", &[], MAX_OUTPUT)?;
        if !status.success() || inside != b"true\n" { return Err("Git inspection failed in the required sandbox".into()); }
        "true\nHEAD\n".to_owned()
    } else if status.success() {
        String::from_utf8_lossy(&output).into_owned()
    } else if matches!(operation, "diff" | "history") && snapshot.unborn_head()? {
        if operation == "history" {
            String::new()
        } else {
            let (status, staged) = snapshot.worker("diff-unborn", &[], MAX_OUTPUT)?;
            if !status.success() { return Err("Git inspection failed in the required sandbox".into()); }
            String::from_utf8_lossy(&staged).into_owned()
        }
    } else {
        return Err("Git inspection failed in the required sandbox".into());
    };
    Ok(json!({"operation":operation,"output":output,"omitted_special_entries":omitted}))
}
