//! Linux descriptor-anchored, read-only local discovery.
//! No package execution, network, installation, grants or config access.

use super::metadata::{MAX_MANIFEST, Metadata, parse};
use mcp_gateway::security::linux_fs::{open_absolute_dir, open_beneath_dir, reopen_regular};
use rustix::fd::OwnedFd;
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, ResolveFlags, Stat};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MAX_DEPTH: usize = 12;
const MAX_ENTRIES: usize = 8_192;
const MAX_MANIFESTS: usize = 128;
const MAX_RELATIVE_PATH: usize = 1_024;
const MANIFEST: &str = "SKILL.md";

#[derive(serde::Serialize)]
struct Candidate {
    path: String,
    sha256: String,
    bytes: usize,
    metadata: Metadata,
    duplicate_name: bool,
    legacy_import_compatible: bool,
}

#[derive(serde::Serialize)]
struct Rejection {
    path: String,
    reason: &'static str,
}

#[derive(Default)]
struct Scan {
    visited: usize,
    skipped_links: usize,
    skipped_directories: usize,
    skipped_nonportable: usize,
    candidates: Vec<Candidate>,
    rejected: Vec<Rejection>,
}

pub(super) fn trusted(st: &Stat) -> bool {
    st.st_uid == rustix::process::geteuid().as_raw() && st.st_mode & 0o7022 == 0
}

pub(super) fn stable(a: &Stat, b: &Stat) -> bool {
    (
        a.st_dev, a.st_ino, a.st_mode, a.st_uid, a.st_gid, a.st_nlink, a.st_size,
    ) == (
        b.st_dev, b.st_ino, b.st_mode, b.st_uid, b.st_gid, b.st_nlink, b.st_size,
    ) && (a.st_mtime, a.st_mtime_nsec, a.st_ctime, a.st_ctime_nsec)
        == (b.st_mtime, b.st_mtime_nsec, b.st_ctime, b.st_ctime_nsec)
}

pub(super) fn portable(name: &str) -> bool {
    // Conservative portable subset for future Windows adapters. Refuse
    // ambiguous Windows device names and trailing dots/spaces.
    if name.is_empty()
        || name.len() > 255
        || name.ends_with(['.', ' '])
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b' '))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit())
}

fn read_manifest(dir: &OwnedFd) -> Result<Vec<u8>, &'static str> {
    let handle = fs::openat2(
        dir,
        MANIFEST,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH
            | ResolveFlags::NO_XDEV
            | ResolveFlags::NO_SYMLINKS
            | ResolveFlags::NO_MAGICLINKS,
    )
    .map_err(|_| "Manifest unavailable")?;
    let before = fs::fstat(&handle).map_err(|_| "Manifest unavailable")?;
    if FileType::from_raw_mode(before.st_mode) != FileType::RegularFile
        || !trusted(&before)
        || before.st_nlink != 1
    {
        return Err("Expected an owned, singly linked regular manifest");
    }
    if before.st_size < 0 || before.st_size as u64 > MAX_MANIFEST as u64 {
        return Err("Manifest exceeds 64 KiB");
    }
    let file = File::from(
        reopen_regular(&handle, OFlags::RDONLY | OFlags::NONBLOCK)
            .map_err(|_| "Cannot reopen manifest")?,
    );
    let mut bytes = Vec::new();
    (&file)
        .take(MAX_MANIFEST as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read manifest")?;
    let after = fs::fstat(&file).map_err(|_| "Cannot inspect manifest")?;
    let named = fs::statat(dir, MANIFEST, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| "Manifest changed during inspection")?;
    if bytes.len() > MAX_MANIFEST
        || bytes.len() as i64 != before.st_size
        || !stable(&before, &after)
        || !stable(&after, &named)
    {
        return Err("Manifest changed during inspection");
    }
    Ok(bytes)
}

impl Scan {
    fn inspect_manifest(&mut self, dir: &OwnedFd, prefix: &Path) -> Result<(), String> {
        if self.candidates.len() + self.rejected.len() >= MAX_MANIFESTS {
            return Err("Manifest discovery limit exceeded; select a smaller root".into());
        }
        let path = prefix.join(MANIFEST).to_string_lossy().into_owned();
        let result = (|| {
            let bytes = read_manifest(dir)?;
            let doc = std::str::from_utf8(&bytes).map_err(|_| "Manifest is not UTF-8")?;
            let metadata = parse(doc)?;
            let matches_folder =
                prefix.file_name().and_then(|s| s.to_str()) == Some(&metadata.name);
            let legacy_import_compatible = matches_folder
                && crate::skills::Skill::parse(&metadata.name, doc.to_owned()).is_ok();
            Ok::<_, &'static str>(Candidate {
                path: path.clone(),
                sha256: format!("{:x}", Sha256::digest(&bytes)),
                bytes: bytes.len(),
                metadata,
                duplicate_name: false,
                legacy_import_compatible,
            })
        })();
        match result {
            Ok(candidate) => self.candidates.push(candidate),
            Err(reason) => self.rejected.push(Rejection { path, reason }),
        }
        Ok(())
    }

    fn walk(&mut self, dir: &OwnedFd, prefix: &Path, depth: usize) -> Result<(), String> {
        let before = fs::fstat(dir).map_err(|_| "Directory unavailable")?;
        if !trusted(&before) {
            return Err("Source contains an untrusted directory".into());
        }
        if depth > MAX_DEPTH || prefix.as_os_str().len() > MAX_RELATIVE_PATH {
            return Err("Source depth/path limit exceeded; select a smaller root".into());
        }
        let mut names = BTreeMap::<String, String>::new();
        for entry in fs::Dir::read_from(dir).map_err(|_| "Directory unavailable")? {
            let entry = entry.map_err(|_| "Cannot enumerate source")?;
            let raw = entry.file_name().to_bytes();
            if raw == b"." || raw == b".." {
                continue;
            }
            self.visited += 1;
            if self.visited > MAX_ENTRIES {
                return Err("Source entry limit exceeded; select a smaller root".into());
            }
            let Ok(name) = std::str::from_utf8(raw) else {
                self.skipped_nonportable += 1;
                continue;
            };
            if !portable(name) {
                self.skipped_nonportable += 1;
                continue;
            }
            if names
                .insert(name.to_ascii_lowercase(), name.to_owned())
                .is_some()
            {
                return Err("Case-insensitive source path collision".into());
            }
        }
        for name in names.values() {
            if name == MANIFEST {
                self.inspect_manifest(dir, prefix)?;
                continue;
            }
            let st = fs::statat(dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW)
                .map_err(|_| "Source changed during enumeration")?;
            match FileType::from_raw_mode(st.st_mode) {
                FileType::Symlink => self.skipped_links += 1,
                FileType::Directory
                    if matches!(name.as_str(), ".git" | "node_modules" | "target" | ".venv") =>
                {
                    self.skipped_directories += 1;
                }
                FileType::Directory => {
                    let child = open_beneath_dir(dir, Path::new(name))
                        .map_err(|_| "Unsafe or mounted source directory")?;
                    if !stable(
                        &st,
                        &fs::fstat(&child).map_err(|_| "Directory unavailable")?,
                    ) {
                        return Err("Source directory changed during inspection".into());
                    }
                    self.walk(&child, &prefix.join(name), depth + 1)?;
                }
                _ => {}
            }
        }
        if !stable(
            &before,
            &fs::fstat(dir).map_err(|_| "Directory unavailable")?,
        ) {
            return Err("Source directory changed during inspection".into());
        }
        Ok(())
    }
}

pub(super) fn inspect(path: &Path) -> Result<serde_json::Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the local unprivileged operator identity".into());
    }
    if !path.is_absolute()
        || path == Path::new("/")
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(
            "Expected an absolute skill file or collection directory without parent traversal"
                .into(),
        );
    }
    // A direct SKILL.md selects only that manifest, not its siblings.
    let single = path.file_name().is_some_and(|n| n == MANIFEST);
    let root = if single {
        path.parent().ok_or("Invalid manifest path")?
    } else {
        path
    };
    if root == Path::new("/") {
        return Err("Select a specific skill source".into());
    }
    let dir = open_absolute_dir(root).map_err(|_| "Unsafe or unavailable skill source")?;
    if !trusted(&fs::fstat(&dir).map_err(|_| "Source unavailable")?) {
        return Err("Source directory must be operator-owned and not group/world writable".into());
    }
    let mut scan = Scan::default();
    if single {
        scan.inspect_manifest(&dir, Path::new(""))?;
    } else {
        scan.walk(&dir, Path::new(""), 0)?;
    }
    // Root-level manifests use the actual source folder for legacy import.
    for item in &mut scan.candidates {
        if item.path == MANIFEST
            && root.file_name().and_then(|s| s.to_str()) == Some(&item.metadata.name)
        {
            if let Ok(bytes) = read_manifest(&dir) {
                if format!("{:x}", Sha256::digest(&bytes)) != item.sha256 {
                    return Err("Root manifest changed during inspection".into());
                }
                item.legacy_import_compatible = std::str::from_utf8(&bytes).is_ok_and(|doc| {
                    crate::skills::Skill::parse(&item.metadata.name, doc.to_owned()).is_ok()
                });
            } else {
                return Err("Root manifest changed during inspection".into());
            }
        }
    }
    let mut counts = BTreeMap::new();
    for item in &scan.candidates {
        *counts.entry(item.metadata.name.clone()).or_insert(0usize) += 1;
    }
    let duplicates: BTreeSet<_> = counts
        .into_iter()
        .filter_map(|(name, count)| (count > 1).then_some(name))
        .collect();
    for item in &mut scan.candidates {
        item.duplicate_name = duplicates.contains(&item.metadata.name);
    }
    scan.candidates.sort_by(|a, b| a.path.cmp(&b.path));
    scan.rejected.sort_by(|a, b| a.path.cmp(&b.path));
    // This is deliberately only a manifest preview, not a tree digest,
    // publisher attestation, approval credential or activation request.
    let identity = fs::fstat(&dir).map_err(|_| "Source unavailable")?;
    let named = open_absolute_dir(root).map_err(|_| "Source path changed")?;
    if !stable(
        &identity,
        &fs::fstat(&named).map_err(|_| "Source unavailable")?,
    ) {
        return Err("Source path changed during inspection".into());
    }
    Ok(serde_json::json!({
        "format": 1,
        "kind": "local_skill_preview",
        "source": PathBuf::from(path),
        "read_only": true,
        "installable": false,
        "source_identity": {"device": identity.st_dev, "inode": identity.st_ino},
        "visited_entries": scan.visited,
        "skipped_links": scan.skipped_links,
        "skipped_directories": scan.skipped_directories,
        "skipped_nonportable_names": scan.skipped_nonportable,
        "duplicate_names": duplicates,
        "skills": scan.candidates,
        "rejected": scan.rejected,
        "note": "Manifest preview only; no resources, scripts or grants imported. Reinspect and bind exact staged bytes before future approval."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_windows_ambiguous_names() {
        for name in [
            "CON.md",
            "lpt1.txt",
            "a.",
            "a ",
            "a:b",
            "foo\\bar",
            "a\u{202e}b",
        ] {
            assert!(!portable(name), "{name}");
        }
        assert!(portable("skill-name"));
    }
}
