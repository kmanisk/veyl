//! Bounded content identity for reviewed package bundles. The verified root
//! descriptor is the descriptor mounted read-only by the upstream worker.
use mcp_gateway::security::linux_fs::reopen_regular;
use rustix::{
    fd::OwnedFd,
    fs::{self, FileType, Mode, OFlags, ResolveFlags},
};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read},
};

const MAX_ENTRIES: usize = 8192;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const FLAGS: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_XDEV)
    .union(ResolveFlags::NO_MAGICLINKS);

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "reviewed bundle identity rejected",
    )
}
fn stamp(s: &fs::Stat) -> (u64, u64, u32, u32, u64, i64, i64, u64, i64, u64) {
    (
        s.st_dev,
        s.st_ino,
        s.st_mode,
        s.st_uid,
        s.st_nlink,
        s.st_size,
        s.st_mtime,
        s.st_mtime_nsec,
        s.st_ctime,
        s.st_ctime_nsec,
    )
}
struct Identity {
    hash: Sha256,
    entries: usize,
    remaining: u64,
    uid: u32,
}
impl Identity {
    fn directory(&mut self, fd: &OwnedFd, depth: usize) -> io::Result<()> {
        let before = fs::fstat(fd)?;
        if depth > 16 || before.st_uid != self.uid || before.st_mode & 0o7777 != 0o700 {
            return Err(invalid());
        }
        let mut names = Vec::new();
        for entry in fs::Dir::read_from(fd)? {
            let entry = entry?;
            if matches!(entry.file_name().to_bytes(), b"." | b"..") {
                continue;
            }
            self.entries = self
                .entries
                .checked_add(1)
                .filter(|n| *n <= MAX_ENTRIES)
                .ok_or_else(invalid)?;
            let name = entry.file_name().to_str().map_err(|_| invalid())?;
            if name.len() > 255
                || name.chars().any(char::is_control)
                || name.contains('\\')
                || name.contains(':')
            {
                return Err(invalid());
            }
            names.push(OsString::from(name));
        }
        names.sort_unstable();
        let mut folded = std::collections::BTreeSet::new();
        if names
            .iter()
            .any(|n| !folded.insert(n.to_string_lossy().to_lowercase()))
        {
            return Err(invalid());
        }
        self.hash.update(b"D");
        self.hash.update((names.len() as u64).to_be_bytes());
        for name in names {
            let bytes = name.as_encoded_bytes();
            self.hash.update((bytes.len() as u64).to_be_bytes());
            self.hash.update(bytes);
            let child = fs::openat2(
                fd,
                &name,
                OFlags::PATH | OFlags::CLOEXEC,
                Mode::empty(),
                FLAGS,
            )?;
            let before = fs::fstat(&child)?;
            if before.st_uid != self.uid {
                return Err(invalid());
            }
            match FileType::from_raw_mode(before.st_mode) {
                FileType::Directory => {
                    let child = fs::openat(
                        &child,
                        ".",
                        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
                        Mode::empty(),
                    )?;
                    self.directory(&child, depth + 1)?;
                }
                FileType::RegularFile
                    if before.st_mode & 0o7777 == 0o600 && before.st_nlink == 1 =>
                {
                    let size = u64::try_from(before.st_size).map_err(|_| invalid())?;
                    self.remaining = self.remaining.checked_sub(size).ok_or_else(invalid)?;
                    self.hash.update(b"F");
                    self.hash.update(size.to_be_bytes());
                    let mut file = File::from(reopen_regular(&child, OFlags::RDONLY)?);
                    let mut buf = [0u8; 32768];
                    let mut remaining = size;
                    while remaining > 0 {
                        let count = file.read(&mut buf[..remaining.min(32768) as usize])?;
                        if count == 0 {
                            return Err(invalid());
                        }
                        self.hash.update(&buf[..count]);
                        remaining -= count as u64;
                    }
                    if file.read(&mut buf[..1])? != 0 || stamp(&before) != stamp(&fs::fstat(&file)?)
                    {
                        return Err(invalid());
                    }
                }
                _ => return Err(invalid()),
            }
        }
        if stamp(&before) != stamp(&fs::fstat(fd)?) {
            return Err(invalid());
        }
        Ok(())
    }
}

pub(crate) fn digest(fd: &OwnedFd) -> io::Result<String> {
    let mut state = Identity {
        hash: Sha256::new(),
        entries: 0,
        remaining: MAX_BYTES,
        uid: rustix::process::geteuid().as_raw(),
    };
    state.hash.update(b"veyl-reviewed-bundle-v1\0");
    state.directory(fd, 0)?;
    Ok(format!("{:x}", state.hash.finalize()))
}
