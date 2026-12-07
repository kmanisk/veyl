//! Operator-pinned native ELF executable identity. No execution during inspection.

use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use mcp_gateway::security::linux_fs::{open_absolute_dir, publish_new_with, reopen_regular};
use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, ResolveFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_VERSIONS: usize = 32;
const MAX_STORE_BYTES: u64 = 256 * 1024 * 1024;
const STORE: &str = "native-versions";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Identity {
    pub sha256: String,
    pub bytes: u64,
    pub mode: u32,
}

pub(super) fn valid_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Only literal, credential-free stdio selectors; no general argv yet.
pub(crate) fn safe_args<T: AsRef<std::ffi::OsStr>>(args: &[T]) -> bool {
    args.is_empty()
        || (args.len() == 1
            && args[0]
                .as_ref()
                .to_str()
                .is_some_and(|arg| matches!(arg, "mcp" | "stdio" | "--stdio" | "--mcp")))
}

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "native executable identity rejected",
    )
}

impl Identity {
    pub(super) fn into_managed(mut self) -> Self {
        self.mode = 0o500;
        self
    }

    pub(super) fn version(&self) -> String {
        // Length and mode are fixed-width fields; sha256 is canonical lowercase.
        let mut digest = Sha256::new();
        digest.update(b"veyl-native-v1\0");
        digest.update(self.sha256.as_bytes());
        digest.update(self.bytes.to_be_bytes());
        digest.update(self.mode.to_be_bytes());
        format!("{:x}", digest.finalize())
    }

    pub(crate) fn validate(&self) -> bool {
        valid_hash(&self.sha256)
            && (64..=MAX_BYTES).contains(&self.bytes)
            && matches!(self.mode, 0o500 | 0o555 | 0o700 | 0o755)
    }

    /// The exact descriptor read for the hash is returned for the sandbox bind.
    /// An unrelated outside same-UID writer is not part of the sandbox threat model.
    pub(crate) fn verify(&self, path: &Path) -> io::Result<File> {
        if !self.validate() {
            return Err(denied());
        }
        let (actual, file) = inspect(path)?;
        if &actual != self {
            return Err(denied());
        }
        Ok(file)
    }
}

pub(crate) fn inspect(path: &Path) -> io::Result<(Identity, File)> {
    if !path.is_absolute() || path.canonicalize()? != path {
        return Err(denied());
    }
    let parent = open_absolute_dir(path.parent().ok_or_else(denied)?)?;
    let pinned = fs::openat(
        parent,
        path.file_name().ok_or_else(denied)?,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let before = fs::fstat(&pinned)?;
    let mode = before.st_mode & 0o7777;
    let bytes = u64::try_from(before.st_size).map_err(|_| denied())?;
    if FileType::from_raw_mode(before.st_mode) != FileType::RegularFile
        || before.st_nlink != 1
        || ![0, rustix::process::geteuid().as_raw()].contains(&before.st_uid)
        || !matches!(mode, 0o500 | 0o555 | 0o700 | 0o755)
        || !(64..=MAX_BYTES).contains(&bytes)
    {
        return Err(denied());
    }
    let mut file = File::from(reopen_regular(&pinned, OFlags::RDONLY)?);
    let mut header = [0u8; 64];
    file.read_exact(&mut header)?;
    // Only native little-endian ELF64 x86-64 executable or PIE, not scripts.
    if header[..7] != [0x7f, b'E', b'L', b'F', 2, 1, 1]
        || !matches!(u16::from_le_bytes([header[16], header[17]]), 2 | 3)
        || u16::from_le_bytes([header[18], header[19]]) != 62
    {
        return Err(denied());
    }
    let mut hash = Sha256::new();
    hash.update(header);
    let mut remaining = bytes - 64;
    let mut buffer = [0u8; 16384];
    while remaining != 0 {
        let count = remaining.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..count])?;
        hash.update(&buffer[..count]);
        remaining -= count as u64;
    }
    if file.read(&mut buffer[..1])? != 0 {
        return Err(denied());
    }
    let after = fs::fstat(&file)?;
    if before.st_mode != after.st_mode
        || before.st_size != after.st_size
        || before.st_nlink != after.st_nlink
        || before.st_uid != after.st_uid
        || before.st_mtime != after.st_mtime
        || before.st_mtime_nsec != after.st_mtime_nsec
        || before.st_ctime != after.st_ctime
        || before.st_ctime_nsec != after.st_ctime_nsec
    {
        return Err(denied());
    }
    file.rewind()?;
    Ok((
        Identity {
            sha256: format!("{:x}", hash.finalize()),
            bytes,
            mode,
        },
        file,
    ))
}

pub(crate) fn valid_version_name(name: &str) -> bool {
    name.rsplit_once("--")
        .is_some_and(|(id, version)| super::server_name(id) && valid_hash(version))
}

fn version_name(id: &str, version: &str) -> io::Result<String> {
    if !super::server_name(id) || !valid_hash(version) {
        return Err(denied());
    }
    Ok(format!("{id}--{version}"))
}

fn store(config: &Path, create: bool) -> io::Result<(OwnedFd, PathBuf)> {
    let parent = config.parent().ok_or_else(denied)?;
    let root = open_absolute_dir(parent)?;
    let stat = fs::fstat(&root)?;
    if stat.st_uid != rustix::process::geteuid().as_raw() || stat.st_mode & 0o777 != 0o700 {
        return Err(denied());
    }
    if create {
        match fs::mkdirat(&root, STORE, Mode::RWXU) {
            Ok(()) => fs::fsync(&root)?,
            Err(rustix::io::Errno::EXIST) => (),
            Err(error) => return Err(error.into()),
        }
    }
    let store = fs::openat2(
        &root,
        STORE,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?;
    let stat = fs::fstat(&store)?;
    if stat.st_uid != rustix::process::geteuid().as_raw() || stat.st_mode & 0o777 != 0o700 {
        return Err(denied());
    }
    Ok((store, parent.join(STORE)))
}

pub(super) fn retained(config: &Path, id: &str, version: &str) -> io::Result<(PathBuf, Identity)> {
    let (_store, path) = store(config, false)?;
    let file = path.join(version_name(id, version)?);
    let (identity, _) = inspect(&file)?;
    if identity.mode != 0o500 || identity.version() != version {
        return Err(denied());
    }
    Ok((file, identity))
}

/// Publish inert version bytes before the existing policy transaction. A
/// matching published version is recoverable without the original source.
pub(super) fn stage(
    config: &Path,
    id: &str,
    source: &Path,
    version: &str,
    recovering: bool,
) -> io::Result<(PathBuf, Identity)> {
    if recovering {
        return retained(config, id, version);
    }
    let (identity, mut input) = inspect(source)?;
    let identity = identity.into_managed();
    if identity.version() != version {
        return Err(denied());
    }
    let name = version_name(id, version)?;
    let (dir, root) = store(config, true)?;
    let path = root.join(&name);
    match fs::statat(&dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => return retained(config, id, version),
        Err(rustix::io::Errno::NOENT) => (),
        Err(error) => return Err(error.into()),
    }
    let mut count = 0;
    let mut total = 0u64;
    for entry in fs::Dir::read_from(&dir)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .to_str()
            .map(str::to_owned)
            .map_err(|_| denied())?;
        if matches!(name.as_str(), "." | "..") {
            continue;
        }
        let (id, digest) = name.rsplit_once("--").ok_or_else(denied)?;
        if version_name(id, digest)? != name {
            return Err(denied());
        }
        let stat = fs::statat(&dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW)?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
            || stat.st_nlink != 1
            || stat.st_uid != rustix::process::geteuid().as_raw()
        {
            return Err(denied());
        }
        count += 1;
        total = total
            .checked_add(u64::try_from(stat.st_size).map_err(|_| denied())?)
            .ok_or_else(denied)?;
        if count >= MAX_VERSIONS || total > MAX_STORE_BYTES {
            return Err(denied());
        }
    }
    if total
        .checked_add(identity.bytes)
        .is_none_or(|size| size > MAX_STORE_BYTES)
    {
        return Err(denied());
    }
    publish_new_with(dir.as_fd(), std::ffi::OsStr::new(&name), &mut |output| {
        let mut remaining = identity.bytes;
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 16384];
        while remaining != 0 {
            let count = remaining.min(buffer.len() as u64) as usize;
            input.read_exact(&mut buffer[..count])?;
            output.write_all(&buffer[..count])?;
            hash.update(&buffer[..count]);
            remaining -= count as u64;
        }
        if input.read(&mut buffer[..1])? != 0 || format!("{:x}", hash.finalize()) != identity.sha256
        {
            return Err(denied());
        }
        fs::fchmod(output, Mode::from_bits_truncate(identity.mode))?;
        Ok(())
    })?;
    let verified = retained(config, id, version)?;
    if verified.0 != path || verified.1 != identity {
        return Err(denied());
    }
    Ok(verified)
}

pub(super) fn purge(config: &Path, id: &str, version: &str) -> io::Result<()> {
    let (file, identity) = retained(config, id, version)?;
    let (dir, root) = store(config, false)?;
    let name = version_name(id, version)?;
    if file != root.join(&name) || identity.mode != 0o500 {
        return Err(denied());
    }
    remove_private(&dir, &name, false)
}

pub(super) fn discard_stage(config: &Path, name: &str) -> io::Result<()> {
    let valid = name.strip_prefix(".mcp-publish-").is_some_and(|suffix| {
        suffix.len() == 32
            && suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    });
    if !valid {
        return Err(denied());
    }
    let (dir, _) = store(config, false)?;
    remove_private(&dir, name, true)
}

fn remove_private(dir: &OwnedFd, name: &str, stage: bool) -> io::Result<()> {
    let handle = fs::openat2(
        dir,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?;
    let stat = fs::fstat(&handle)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_nlink != 1
        || stat.st_uid != rustix::process::geteuid().as_raw()
        || !(stat.st_mode & 0o7777 == 0o500 || (stage && stat.st_mode & 0o7777 == 0o600))
    {
        return Err(denied());
    }
    let current = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
    if (current.st_dev, current.st_ino) != (stat.st_dev, stat.st_ino) {
        return Err(denied());
    }
    fs::unlinkat(dir, name, AtFlags::empty())?;
    fs::fsync(dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_identity_rejects_unbounded_or_noncanonical_metadata() {
        let good = Identity {
            sha256: "a".repeat(64),
            bytes: 64,
            mode: 0o755,
        };
        assert!(good.validate());
        for bad in [
            Identity {
                sha256: "A".repeat(64),
                ..good.clone()
            },
            Identity {
                bytes: MAX_BYTES + 1,
                ..good.clone()
            },
            Identity {
                mode: 0o4755,
                ..good.clone()
            },
            Identity {
                mode: 0o777,
                ..good.clone()
            },
            Identity {
                bytes: 63,
                ..good.clone()
            },
        ] {
            assert!(!bad.validate());
        }
        assert!(
            serde_json::from_value::<Identity>(serde_json::json!({
                "sha256": good.sha256, "bytes": 64, "mode": 493, "extra": true
            }))
            .is_err()
        );
    }
}
