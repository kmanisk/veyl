//! Exact inert skill snapshots; portable path/size contract, Linux fd adapter.
use super::{
    linux_inspect::{portable, stable, trusted},
    metadata,
};
use mcp_gateway::security::linux_fs::{
    open_absolute_dir, open_beneath_dir, publish_new, reopen_regular,
};
use rustix::fd::OwnedFd;
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, ResolveFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs::File,
    io::Read,
    path::Path,
};

pub(super) const POINTER: &str = ".veyl-extension.json";
const MAX_FILE: usize = 65_536;
const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_FILES: usize = 128;
const MAX_ENTRIES: usize = 512;
const MAX_DEPTH: usize = 12;

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(crate) fn valid_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub(super) fn resource_path(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && s.split('/').count() <= MAX_DEPTH + 1
        && s.split('/').all(|n| portable(n) && !n.starts_with('.'))
}
fn origin_valid(s: &str) -> bool {
    s.len() <= 1024
        && s.starts_with('/')
        && s.len() > 1
        && !s.chars().any(char::is_control)
        && s[1..]
            .split('/')
            .all(|n| !n.is_empty() && !matches!(n, "." | ".."))
}
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub path: String,
    pub bytes: usize,
    pub sha256: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Receipt {
    pub format: u8,
    pub name: String,
    pub source: String,
    pub sha256: String,
    pub(super) files: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) provenance: Option<super::repository::Provenance>,
}
impl Receipt {
    fn calculated(&self) -> Result<String, &'static str> {
        let bytes = if self.format == 1 {
            serde_json::to_vec(&(self.format, &self.name, &self.source, &self.files))
        } else {
            serde_json::to_vec(&(
                self.format,
                &self.name,
                &self.source,
                &self.files,
                &self.provenance,
            ))
        }
        .map_err(|_| "Cannot encode skill identity")?;
        Ok(digest(&bytes))
    }
    pub(super) fn validate(&self) -> Result<(), &'static str> {
        let origin_ok = match (&self.provenance, self.format) {
            (None, 1) => origin_valid(&self.source),
            (Some(p), 2) => p.validate() && p.origin() == self.source,
            _ => false,
        };
        if !origin_ok
            || self.source.len() > 2048
            || !crate::skills::valid_name(&self.name)
            || !valid_digest(&self.sha256)
            || self.sha256 != self.calculated()?
            || self.files.is_empty()
            || self.files.len() > MAX_FILES
        {
            return Err("Invalid managed skill receipt");
        }
        let mut prior = "";
        let mut folded = BTreeSet::new();
        let mut total = 0;
        for entry in &self.files {
            if !resource_path(&entry.path)
                || entry.path.as_str() <= prior
                || !folded.insert(entry.path.to_ascii_lowercase())
                || entry.bytes > MAX_FILE
                || !valid_digest(&entry.sha256)
            {
                return Err("Invalid managed skill resource index");
            }
            total += entry.bytes;
            prior = &entry.path;
        }
        if total > MAX_BYTES || !self.files.iter().any(|e| e.path == "SKILL.md") {
            return Err("Invalid managed skill resource budget");
        }
        Ok(())
    }
    pub(super) fn version_dir(&self) -> String {
        format!("v-{}", self.sha256)
    }
}
pub(super) struct Snapshot {
    pub receipt: Receipt,
    files: BTreeMap<String, Vec<u8>>,
}

pub(super) fn read_regular(dir: &OwnedFd, name: &str) -> Result<Vec<u8>, &'static str> {
    let fd = fs::openat2(
        dir,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH
            | ResolveFlags::NO_XDEV
            | ResolveFlags::NO_SYMLINKS
            | ResolveFlags::NO_MAGICLINKS,
    )
    .map_err(|_| "Resource unavailable or unsafe")?;
    let before = fs::fstat(&fd).map_err(|_| "Resource unavailable")?;
    if !trusted(&before)
        || before.st_nlink != 1
        || FileType::from_raw_mode(before.st_mode) != FileType::RegularFile
        || before.st_size < 0
        || before.st_size as u64 > MAX_FILE as u64
    {
        return Err("Expected an owned, bounded, singly linked regular resource");
    }
    let file = File::from(
        reopen_regular(&fd, OFlags::RDONLY | OFlags::NONBLOCK)
            .map_err(|_| "Resource unavailable")?,
    );
    let mut bytes = Vec::new();
    (&file)
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read resource")?;
    let after = fs::fstat(&file).map_err(|_| "Resource unavailable")?;
    let named = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| "Resource changed")?;
    if bytes.len() != before.st_size as usize || !stable(&before, &after) || !stable(&after, &named)
    {
        return Err("Resource changed during capture");
    }
    Ok(bytes)
}

#[derive(Default)]
struct Capture {
    files: BTreeMap<String, Vec<u8>>,
    entries: usize,
    bytes: usize,
}
impl Capture {
    fn walk(&mut self, dir: &OwnedFd, prefix: &str, depth: usize) -> Result<(), &'static str> {
        let before = fs::fstat(dir).map_err(|_| "Directory unavailable")?;
        if !trusted(&before) || depth > MAX_DEPTH {
            return Err("Unsafe resource directory or depth limit");
        }
        let mut names = BTreeMap::new();
        for entry in fs::Dir::read_from(dir).map_err(|_| "Directory unavailable")? {
            let entry = entry.map_err(|_| "Directory unavailable")?;
            let name = entry
                .file_name()
                .to_str()
                .map_err(|_| "Nonportable resource name")?;
            if matches!(name, "." | "..") {
                continue;
            }
            self.entries += 1;
            if self.entries > MAX_ENTRIES || !portable(name) || name.starts_with('.') {
                return Err(
                    "Resource entry limit or hidden/nonportable name; select a clean skill folder",
                );
            }
            if names
                .insert(name.to_ascii_lowercase(), name.to_owned())
                .is_some()
            {
                return Err("Case-insensitive resource collision");
            }
        }
        for name in names.values() {
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if !resource_path(&path) {
                return Err("Resource path limit");
            }
            let stat = fs::statat(dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW)
                .map_err(|_| "Resource changed")?;
            match FileType::from_raw_mode(stat.st_mode) {
                FileType::Directory => {
                    let child = open_beneath_dir(dir, Path::new(name))
                        .map_err(|_| "Unsafe or mounted resource directory")?;
                    if !stable(
                        &stat,
                        &fs::fstat(&child).map_err(|_| "Resource directory changed")?,
                    ) {
                        return Err("Resource directory changed");
                    }
                    self.walk(&child, &path, depth + 1)?;
                }
                FileType::RegularFile => {
                    if name.eq_ignore_ascii_case("SKILL.md") && path != "SKILL.md" {
                        return Err("Nested or ambiguous skill manifest; select one skill folder");
                    }
                    if self.files.len() >= MAX_FILES {
                        return Err("Resource file limit");
                    }
                    let data = read_regular(dir, name)?;
                    self.bytes += data.len();
                    if self.bytes > MAX_BYTES {
                        return Err("Resource byte limit");
                    }
                    self.files.insert(path, data);
                }
                _ => return Err("Linked or special resource refused"),
            }
        }
        if !stable(&before, &fs::fstat(dir).map_err(|_| "Directory changed")?) {
            return Err("Resource directory changed during capture");
        }
        Ok(())
    }
}
fn index(files: &BTreeMap<String, Vec<u8>>) -> Vec<Entry> {
    files
        .iter()
        .map(|(path, data)| Entry {
            path: path.clone(),
            bytes: data.len(),
            sha256: digest(data),
        })
        .collect()
}
fn capture(dir: &OwnedFd) -> Result<BTreeMap<String, Vec<u8>>, &'static str> {
    let mut c = Capture::default();
    c.walk(dir, "", 0)?;
    Ok(c.files)
}
impl Snapshot {
    pub fn from_source(path: &Path) -> Result<Self, String> {
        let source = path
            .to_str()
            .filter(|s| origin_valid(s))
            .ok_or("Use an absolute canonical skill folder")?;
        let dir = open_absolute_dir(path).map_err(|_| "Unsafe skill source")?;
        let before = fs::fstat(&dir).map_err(|_| "Source unavailable")?;
        let files = capture(&dir)?;
        let named = open_absolute_dir(path).map_err(|_| "Source changed")?;
        if !stable(&before, &fs::fstat(&named).map_err(|_| "Source changed")?) {
            return Err("Source changed during capture".into());
        }
        Self::from_files(source.to_owned(), None, files)
    }
    pub(super) fn from_repository(
        provenance: super::repository::Provenance,
        files: BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, String> {
        Self::from_files(provenance.origin(), Some(provenance), files)
    }
    fn from_files(
        source: String,
        provenance: Option<super::repository::Provenance>,
        files: BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, String> {
        let doc = std::str::from_utf8(
            files
                .get("SKILL.md")
                .ok_or("Select a folder containing SKILL.md")?,
        )
        .map_err(|_| "Manifest is not UTF-8")?;
        let meta = metadata::parse(doc)?;
        let mut receipt = Receipt {
            format: if provenance.is_some() { 2 } else { 1 },
            name: meta.name,
            source,
            sha256: String::new(),
            files: index(&files),
            provenance,
        };
        receipt.sha256 = receipt.calculated()?;
        receipt.validate()?;
        if serde_json::to_vec(&receipt)
            .map_err(|_| "Cannot encode receipt")?
            .len()
            > MAX_FILE
        {
            return Err("Resource index exceeds receipt limit".into());
        }
        Ok(Self { receipt, files })
    }
    pub fn preview(&self) -> Result<serde_json::Value, String> {
        let doc = std::str::from_utf8(&self.files["SKILL.md"]).map_err(|_| "Invalid manifest")?;
        Ok(
            serde_json::json!({"receipt": self.receipt, "metadata": metadata::parse(doc)?,
            "read_only": true, "approved": false, "scripts_executed": false,
            "note": "Review all indexed bytes; install requires this exact digest. Source and archive integrity only, not publisher attestation."}),
        )
    }
    pub fn write(&self, dir: &OwnedFd) -> Result<(), String> {
        let version = self.receipt.version_dir();
        fs::mkdirat(dir, version.as_str(), Mode::RWXU).map_err(|_| "Cannot stage skill version")?;
        let root =
            open_beneath_dir(dir, Path::new(&version)).map_err(|_| "Cannot open staged version")?;
        for (path, bytes) in &self.files {
            let mut current = rustix::io::dup(&root).map_err(|_| "Cannot duplicate staged root")?;
            let mut parts = path.split('/').peekable();
            while let Some(part) = parts.next() {
                if parts.peek().is_none() {
                    publish_new(&current, OsStr::new(part), bytes)
                        .map_err(|_| "Cannot stage skill resource")?;
                } else {
                    match fs::mkdirat(&current, part, Mode::RWXU) {
                        Ok(()) => {
                            fs::fsync(&current).map_err(|_| "Cannot sync resource directory")?
                        }
                        Err(rustix::io::Errno::EXIST) => (),
                        Err(_) => return Err("Cannot create staged resource directory".into()),
                    }
                    current = open_beneath_dir(&current, Path::new(part))
                        .map_err(|_| "Cannot open staged resource directory")?;
                }
            }
        }
        fs::fsync(&root).map_err(|_| "Cannot sync staged version")?;
        let bytes = serde_json::to_vec(&self.receipt).map_err(|_| "Cannot encode receipt")?;
        publish_new(dir, OsStr::new(POINTER), &bytes)
            .map_err(|_| "Cannot publish staged receipt")?;
        fs::fsync(dir).map_err(|_| "Cannot sync staged skill")?;
        verify(dir, &self.receipt)
    }
}

pub(super) fn receipt(dir: &OwnedFd) -> Result<Receipt, &'static str> {
    let data = read_regular(dir, POINTER)?;
    let r: Receipt = serde_json::from_slice(&data).map_err(|_| "Invalid managed skill receipt")?;
    r.validate()?;
    Ok(r)
}
pub(super) fn verify(dir: &OwnedFd, r: &Receipt) -> Result<(), String> {
    if receipt(dir)? != *r {
        return Err("Managed skill receipt changed".into());
    }
    let mut names = BTreeSet::new();
    for entry in fs::Dir::read_from(dir).map_err(|_| "Managed skill unavailable")? {
        let entry = entry.map_err(|_| "Managed skill unavailable")?;
        let name = entry
            .file_name()
            .to_str()
            .map_err(|_| "Invalid managed skill layout")?;
        if !matches!(name, "." | "..") {
            names.insert(name.to_owned());
        }
        if names.len() > 2 {
            return Err("Unexpected managed skill files".into());
        }
    }
    if names != BTreeSet::from([POINTER.to_owned(), r.version_dir()]) {
        return Err("Invalid managed skill layout".into());
    }
    let version = open_beneath_dir(dir, Path::new(&r.version_dir()))
        .map_err(|_| "Managed skill version unavailable")?;
    if index(&capture(&version)?) != r.files {
        return Err("Managed skill content changed".into());
    }
    Ok(())
}
pub(super) fn read_indexed(dir: &OwnedFd, r: &Receipt, path: &str) -> Result<String, &'static str> {
    if !resource_path(path) {
        return Err("Invalid skill resource path");
    }
    let entry = r
        .files
        .iter()
        .find(|e| e.path == path)
        .ok_or("Resource not in approved skill version")?;
    let version = open_beneath_dir(dir, Path::new(&r.version_dir()))
        .map_err(|_| "Managed skill version unavailable")?;
    let data = read_regular(&version, path)?;
    if data.len() != entry.bytes || digest(&data) != entry.sha256 {
        return Err("Managed skill resource changed; operator review required");
    }
    String::from_utf8(data).map_err(|_| "Resource is not UTF-8 text")
}
