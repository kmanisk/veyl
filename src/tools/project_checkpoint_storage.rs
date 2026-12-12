//! A single signed project metadata schema for both legacy and ranged records.
//! The v3 magic authenticates a different interpretation of the content string
//! via the domain-separated MAC. The v2 experiment was never adopted.
use super::super::fail;
use super::{
    BINARY_BYTES, BYTES, CHANGED, Entry, FILES, FileState, INVALID, MAX_TEXT_BYTES, MutationError,
    Project, RECORD, Rejected, Store, TREE_BYTES, TREE_FILES, TREE_META_LIMIT, TREE_RECORD,
    Uncertain, denied, same_snapshot, write_json,
};
use crate::jobs::store::hmac;
use mcp_gateway::{
    core::timeshift::valid_id,
    security::linux_fs::{publish_new, publish_new_with_deadline, reopen_regular},
};
use rustix::{
    fd::AsFd,
    fs::{self, AtFlags, FileType, Mode, OFlags, ResolveFlags, Stat},
};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    ffi::OsStr,
    fs::File,
    io::{self, Write},
    os::unix::fs::FileExt,
    time::Instant,
};

pub(super) const MAGIC: &[u8; 8] = b"VEYLPC3\n";
const META_LIMIT: usize = 128 * 1024;
const FOOTER: usize = 36;

#[derive(Clone, Copy)]
pub(super) struct Range {
    pub(super) offset: u64,
    pub(super) size: usize,
    pub(super) digest: [u8; 32],
}

const HEX: &[u8; 16] = b"0123456789abcdef";

#[inline(never)]
pub(super) fn hex_digest(digest: &[u8; 32]) -> String {
    let mut result = String::with_capacity(64);
    for &byte in digest {
        result.push(char::from(HEX[usize::from(byte >> 4)]));
        result.push(char::from(HEX[usize::from(byte & 15)]));
    }
    result
}

fn nibble(byte: u8) -> Result<u8, MutationError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(INVALID),
    }
}

impl Range {
    #[inline(never)]
    pub(super) fn encode(self) -> Result<String, MutationError> {
        let offset = u32::try_from(self.offset).map_err(|_| INVALID)?;
        let size = u32::try_from(self.size).map_err(|_| INVALID)?;
        let mut result = String::with_capacity(80);
        for byte in offset
            .to_be_bytes()
            .into_iter()
            .chain(size.to_be_bytes())
            .chain(self.digest)
        {
            result.push(char::from(HEX[usize::from(byte >> 4)]));
            result.push(char::from(HEX[usize::from(byte & 15)]));
        }
        Ok(result)
    }

    #[inline(never)]
    pub(super) fn decode(encoded: &str) -> Result<Self, MutationError> {
        let bytes = encoded.as_bytes();
        if bytes.len() != 80 {
            return Err(INVALID);
        }
        let mut decoded = [0; 40];
        for (out, pair) in decoded.iter_mut().zip(bytes.as_chunks::<2>().0) {
            *out = (nibble(pair[0])? << 4) | nibble(pair[1])?;
        }
        let offset = u64::from(u32::from_be_bytes(
            decoded[..4].try_into().map_err(|_| INVALID)?,
        ));
        let size = u32::from_be_bytes(decoded[4..8].try_into().map_err(|_| INVALID)?) as usize;
        let digest = decoded[8..].try_into().map_err(|_| INVALID)?;
        Ok(Self {
            offset,
            size,
            digest,
        })
    }

    #[inline(never)]
    pub(super) fn text(text: &str) -> Self {
        Self {
            offset: 0,
            size: text.len(),
            digest: Sha256::digest(text.as_bytes()).into(),
        }
    }
}

// The v3 key is derived with a distinct domain: a valid legacy signature
// cannot be repurposed as metadata, even if a legacy string looks like a range.
fn ranged_key(key: &[u8; 32]) -> [u8; 32] {
    hmac(key, MAGIC)
}

#[inline(never)]
fn valid_mac(key: &[u8; 32], bytes: &[u8], mac: &[u8; 32]) -> bool {
    hmac(key, bytes)
        .iter()
        .zip(mac)
        .fold(0u8, |a, (x, y)| a | (x ^ y))
        == 0
}

#[cold]
#[inline(never)]
fn corrupt() -> MutationError {
    denied(fail())
}

#[inline]
fn checked_open(store: &Store, name: &str) -> io::Result<(File, Stat)> {
    let handle = fs::openat2(
        &store.directory,
        name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_XDEV | ResolveFlags::NO_SYMLINKS,
    )?;
    let st = fs::fstat(&handle)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || st.st_nlink != 1
        || st.st_uid != rustix::process::geteuid().as_raw()
        || st.st_mode & 0o7777 != 0o600
        || st.st_size < 0
        || usize::try_from(st.st_size).map_or(true, |n| n > TREE_RECORD)
    {
        return Err(fail());
    }
    let file = File::from(reopen_regular(handle, OFlags::RDONLY | OFlags::NONBLOCK)?);
    let actual = fs::fstat(&file)?;
    if actual.st_nlink != 1 || !same_snapshot(&st, &actual) {
        return Err(fail());
    }
    Ok((file, actual))
}

fn check_descriptor(file: &File, expected: &Stat) -> Result<(), MutationError> {
    let actual = fs::fstat(file).map_err(|_| CHANGED)?;
    if actual.st_nlink != 1 || !same_snapshot(expected, &actual) {
        return Err(CHANGED);
    }
    Ok(())
}

// Shared by stored content and live descriptor verification. Exactly one
// scratch slice; no separate hash or retained per-file content buffer.
#[inline(never)]
pub(super) fn read_verified<'a>(
    file: &File,
    range: Range,
    scratch: &'a mut [u8],
) -> Result<&'a str, MutationError> {
    let bytes = scratch.get_mut(..range.size).ok_or(INVALID)?;
    file.read_exact_at(bytes, range.offset)
        .map_err(|_| CHANGED)?;
    let actual: [u8; 32] = Sha256::digest(&*bytes).into();
    if actual != range.digest {
        return Err(CHANGED);
    }
    std::str::from_utf8(bytes).map_err(|_| CHANGED)
}

// Raw byte streams use the same signed range representation and one scratch
// buffer. Copy and hash together before publishing an anonymous stage.
pub(super) fn stream_digest(
    file: &File,
    offset: u64,
    size: usize,
    scratch: &mut [u8],
    mut output: Option<&mut File>,
) -> Result<[u8; 32], MutationError> {
    if scratch.is_empty() || size > BINARY_BYTES {
        return Err(INVALID);
    }
    let mut hash = Sha256::new();
    let mut position = 0usize;
    while position < size {
        let count = (size - position).min(scratch.len());
        let buffer = &mut scratch[..count];
        file.read_exact_at(buffer, offset.checked_add(position as u64).ok_or(INVALID)?)
            .map_err(|_| CHANGED)?;
        hash.update(&*buffer);
        if let Some(out) = output.as_deref_mut() {
            out.write_all(buffer)
                .map_err(|_| Rejected("Cannot write checkpoint bytes"))?;
        }
        position += count;
    }
    Ok(hash.finalize().into())
}

pub(super) fn stream_verified(
    file: &File,
    range: Range,
    scratch: &mut [u8],
    output: Option<&mut File>,
) -> Result<(), MutationError> {
    if stream_digest(file, range.offset, range.size, scratch, output)? != range.digest {
        return Err(CHANGED);
    }
    Ok(())
}

pub(super) fn range_of(content: &str, ranged: bool) -> Result<Range, MutationError> {
    if ranged {
        Range::decode(content)
    } else {
        Ok(Range::text(content))
    }
}

pub(super) struct Loaded {
    pub(super) record: Project,
    descriptor: Option<(File, Stat)>,
}
impl Loaded {
    pub(super) fn ranged(&self) -> bool {
        self.descriptor.is_some()
    }

    pub(super) fn copy_binary(
        &self,
        content: &str,
        scratch: &mut [u8],
        output: &mut File,
    ) -> Result<(), MutationError> {
        let (file, stat) = self.descriptor.as_ref().ok_or(INVALID)?;
        if !self.record.binary {
            return Err(INVALID);
        }
        check_descriptor(file, stat)?;
        stream_verified(file, Range::decode(content)?, scratch, Some(output))?;
        check_descriptor(file, stat)
    }

    #[inline]
    pub(super) fn read_range<'a>(
        &self,
        range: Range,
        scratch: &'a mut [u8],
    ) -> Result<&'a str, MutationError> {
        let (file, stat) = self.descriptor.as_ref().ok_or(INVALID)?;
        check_descriptor(file, stat)?;
        let text = read_verified(file, range, scratch)?;
        check_descriptor(file, stat)?;
        Ok(text)
    }
}

#[inline(never)]
pub(super) fn append_entry(
    output: &mut File,
    entry: Entry<'_>,
    offset: &mut u64,
) -> Result<Entry<'static>, MutationError> {
    append_entry_limit(output, entry, offset, BYTES)
}

pub(super) fn append_entry_limit(
    output: &mut File,
    entry: Entry<'_>,
    offset: &mut u64,
    limit: usize,
) -> Result<Entry<'static>, MutationError> {
    let Entry { path, parent, file } = entry;
    let file = match file {
        None => None,
        Some(state) => {
            let mut range = Range::text(&state.content);
            range.offset = *offset;
            let next = offset.checked_add(range.size as u64).ok_or(INVALID)?;
            if next > (MAGIC.len() + limit) as u64 {
                return Err(Rejected("Project checkpoint exceeds combined text limit"));
            }
            output
                .write_all(state.content.as_bytes())
                .map_err(|_| Rejected("Cannot write checkpoint data"))?;
            *offset = next;
            Some(Box::new(FileState {
                identity: state.identity,
                uid: state.uid,
                gid: state.gid,
                mode: state.mode,
                modified: state.modified,
                changed: state.changed,
                accessed: state.accessed,
                content: Cow::Owned(range.encode()?),
            }))
        }
    };
    Ok(Entry { path, parent, file })
}

#[inline(never)]
fn validate_record(
    record: &Project,
    id: &str,
    owner: &str,
    ranged: bool,
) -> Result<(), MutationError> {
    let files = if record.whole_project {
        TREE_FILES
    } else {
        FILES
    };
    let bytes = if record.binary {
        BINARY_BYTES
    } else if record.whole_project {
        TREE_BYTES
    } else {
        BYTES
    };
    if record.id != id
        || record.owner != owner
        || (!record.whole_project && record.files.is_empty() && record.directories.is_empty())
        || record.files.len() + record.directories.len() > files
        || ((record.whole_project || record.binary) && (!ranged || !record.directories.is_empty()))
        || !record.files.is_empty() && !record.directories.is_empty()
        || ranged && !record.directories.is_empty()
        || record.tree_inventory.as_ref().is_some_and(|i| {
            !record.whole_project || !record.binary || super::batch::is_undo(record) || !i.valid()
        })
    {
        return Err(corrupt());
    }
    let mut total = 0usize;
    for entry in &record.files {
        if let Some(file) = &entry.file {
            let size = if ranged {
                Range::decode(&file.content)?.size
            } else {
                file.content.len()
            };
            if size
                > if record.binary {
                    BINARY_BYTES
                } else {
                    MAX_TEXT_BYTES
                }
                || file.accessed.is_some() != record.binary
                || file
                    .accessed
                    .as_ref()
                    .is_some_and(|t| !(0..1_000_000_000).contains(&t[1]))
            {
                return Err(corrupt());
            }
            total = total.checked_add(size).ok_or(INVALID)?;
            if total > bytes {
                return Err(corrupt());
            }
        }
    }
    Ok(())
}

// One concrete Serde reader instantiation for both record formats.
#[inline(never)]
fn decode_project(text: &str) -> Result<Project, MutationError> {
    serde_json::from_str(text).map_err(|_| corrupt())
}

#[cold]
#[inline(never)]
fn load_legacy(file: &File, size: usize, key: &[u8; 32]) -> Result<Project, MutationError> {
    if size > RECORD {
        return Err(corrupt());
    }
    let mut bytes = vec![0; size];
    file.read_exact_at(&mut bytes, 0).map_err(|_| CHANGED)?;
    let envelope: super::super::Envelope = serde_json::from_slice(&bytes).map_err(|_| corrupt())?;
    drop(bytes);
    if !valid_mac(key, envelope.payload.as_bytes(), &envelope.mac) {
        return Err(corrupt());
    }
    decode_project(&envelope.payload)
}

#[inline]
fn load_ranged(
    file: &File,
    size: usize,
    key: &[u8; 32],
    scratch: &mut [u8],
) -> Result<(Project, usize), MutationError> {
    let footer_start = size
        .checked_sub(FOOTER)
        .filter(|n| *n >= MAGIC.len())
        .ok_or(INVALID)?;
    let mut footer = [0u8; FOOTER];
    file.read_exact_at(&mut footer, footer_start as u64)
        .map_err(|_| CHANGED)?;
    let length = u32::from_le_bytes(footer[32..].try_into().map_err(|_| INVALID)?) as usize;
    if length == 0 || length > TREE_META_LIMIT {
        return Err(corrupt());
    }
    let start = footer_start
        .checked_sub(length)
        .filter(|n| *n >= MAGIC.len() && *n <= MAGIC.len() + BINARY_BYTES)
        .ok_or(INVALID)?;
    // Metadata length depends on path count/length, not file-content bytes.
    // Reuse the scratch for ordinary metadata. Preserve the existing upper bound.
    let mut overflow;
    let metadata = if length <= scratch.len() {
        &mut scratch[..length]
    } else {
        overflow = vec![0; length];
        &mut overflow
    };
    file.read_exact_at(metadata, start as u64)
        .map_err(|_| CHANGED)?;
    let mac: &[u8; 32] = footer[..32].try_into().map_err(|_| INVALID)?;
    if !valid_mac(&ranged_key(key), metadata, mac) {
        return Err(corrupt());
    }
    let text = std::str::from_utf8(metadata).map_err(|_| corrupt())?;
    let record = decode_project(text)?;
    let limit = if record.binary {
        BINARY_BYTES
    } else if record.whole_project {
        TREE_BYTES
    } else {
        BYTES
    };
    if start > MAGIC.len() + limit || (!record.whole_project && length > META_LIMIT) {
        return Err(corrupt());
    }
    Ok((record, start))
}

// Small signed metadata normally fits in an on-demand stack buffer. Large
// trees spill once to the heap; never buffer file contents here.
pub(super) struct Metadata<'a> {
    inline: &'a mut [u8],
    len: usize,
    spill: Vec<u8>,
    limit: usize,
}

impl<'a> Metadata<'a> {
    pub(super) fn new(inline: &'a mut [u8], limit: usize) -> Self {
        Self {
            inline,
            len: 0,
            spill: Vec::new(),
            limit,
        }
    }

    pub(super) fn bytes(&self) -> &[u8] {
        if self.spill.is_empty() {
            &self.inline[..self.len]
        } else {
            &self.spill
        }
    }
}

impl Write for Metadata<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let end = self
            .len
            .checked_add(bytes.len())
            .filter(|n| *n <= self.limit)
            .ok_or_else(|| io::Error::other("Project checkpoint exceeds metadata limit"))?;
        if self.spill.is_empty() && end <= self.inline.len() {
            self.inline[self.len..end].copy_from_slice(bytes);
        } else {
            if self.spill.is_empty() {
                self.spill.reserve(end);
                self.spill.extend_from_slice(&self.inline[..self.len]);
            }
            self.spill.extend_from_slice(bytes);
        }
        self.len = end;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[inline(never)]
fn write_ranged_metadata(
    file: &mut File,
    record: &Project,
    key: &[u8; 32],
) -> Result<(), MutationError> {
    let mut inline = [0u8; 4096];
    let mut metadata = Metadata {
        inline: &mut inline,
        len: 0,
        spill: Vec::new(),
        limit: if record.whole_project {
            TREE_META_LIMIT
        } else {
            META_LIMIT
        },
    };
    write_json(&mut metadata, record)?;
    let bytes = metadata.bytes();
    let len = u32::try_from(bytes.len()).map_err(|_| INVALID)?;
    let mac = hmac(&ranged_key(key), bytes);
    file.write_all(bytes)
        .and_then(|()| file.write_all(&mac))
        .and_then(|()| file.write_all(&len.to_le_bytes()))
        .map_err(|_| Rejected("Cannot write checkpoint metadata"))
}

impl Store {
    #[inline(never)]
    pub(super) fn load_project(
        &self,
        id: &str,
        scratch: &mut [u8],
    ) -> Result<Loaded, MutationError> {
        if !valid_id(id) {
            return Err(INVALID);
        }
        let name = format!("{id}.json");
        let (file, stat) = checked_open(self, &name).map_err(denied)?;
        let size = usize::try_from(stat.st_size).map_err(|_| CHANGED)?;
        let mut magic = [0; MAGIC.len()];
        file.read_exact_at(&mut magic, 0).map_err(|_| corrupt())?;
        let ranged = &magic == MAGIC;
        let (record, end) = if ranged {
            load_ranged(&file, size, &self.key, scratch)?
        } else {
            (load_legacy(&file, size, &self.key)?, 0)
        };
        validate_record(&record, id, &self.owner, ranged)?;
        if ranged {
            let mut offset = MAGIC.len() as u64;
            for entry in &record.files {
                if let Some(state) = &entry.file {
                    let range = Range::decode(&state.content)?;
                    let next = offset.checked_add(range.size as u64).ok_or(INVALID)?;
                    if range.offset != offset || next > end as u64 {
                        return Err(corrupt());
                    }
                    if record.binary {
                        stream_verified(&file, range, scratch, None)?;
                    } else {
                        read_verified(&file, range, scratch)?;
                    }
                    offset = next;
                }
            }
            if offset != end as u64 {
                return Err(corrupt());
            }
        }
        check_descriptor(&file, &stat)?;
        let named = fs::statat(&self.directory, name.as_str(), AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|_| CHANGED)?;
        if named.st_nlink != 1 || !same_snapshot(&stat, &named) {
            return Err(CHANGED);
        }
        Ok(Loaded {
            record,
            descriptor: ranged.then_some((file, stat)),
        })
    }

    fn check_capacity(&self) -> Result<(), MutationError> {
        if self.ids().map_err(denied)?.len() >= self.limit {
            return Err(Rejected(
                "Project checkpoint retention full; clear an owned checkpoint",
            ));
        }
        Ok(())
    }

    // Same concrete serializer for legacy directory records and ranged files.
    #[inline(never)]
    fn encode_project(record: &Project) -> Result<Vec<u8>, MutationError> {
        let mut bytes = Vec::new();
        write_json(&mut bytes, record)?;
        Ok(bytes)
    }

    #[cold]
    #[inline(never)]
    pub(super) fn publish_project(&self, record: &Project) -> Result<(), MutationError> {
        self.check_capacity()?;
        let payload = String::from_utf8(Self::encode_project(record)?).map_err(|_| INVALID)?;
        let mac = hmac(&self.key, payload.as_bytes());
        let bytes =
            serde_json::to_vec(&super::super::Envelope { payload, mac }).map_err(|_| INVALID)?;
        if bytes.len() > RECORD {
            return Err(Rejected("Project checkpoint exceeds record limit"));
        }
        publish_new(
            &self.directory,
            OsStr::new(&format!("{}.json", record.id)),
            &bytes,
        )
        .map_err(|_| Uncertain)
    }

    pub(super) fn publish_v3(
        &self,
        id: &str,
        capture: impl FnOnce(&mut File) -> Result<Project, MutationError>,
    ) -> Result<Project, MutationError> {
        self.publish_v3_deadline(id, None, capture)
    }

    pub(super) fn publish_v3_deadline(
        &self,
        id: &str,
        deadline: Option<Instant>,
        capture: impl FnOnce(&mut File) -> Result<Project, MutationError>,
    ) -> Result<Project, MutationError> {
        let mut capture = Some(capture);
        self.publish_ranged(id, deadline, &mut |file| {
            capture.take().ok_or(INVALID)?(file)
        })
    }

    #[inline(never)]
    fn publish_ranged(
        &self,
        id: &str,
        deadline: Option<Instant>,
        capture: &mut dyn FnMut(&mut File) -> Result<Project, MutationError>,
    ) -> Result<Project, MutationError> {
        self.check_capacity()?;
        let mut outcome = None;
        let mut error = None;
        let result = publish_new_with_deadline(
            self.directory.as_fd(),
            OsStr::new(&format!("{id}.json")),
            &mut |file| {
                let attempt = (|| {
                    file.write_all(MAGIC)
                        .map_err(|_| Rejected("Cannot write checkpoint data"))?;
                    let record = capture(file)?;
                    validate_record(&record, id, &self.owner, true)?;
                    write_ranged_metadata(file, &record, &self.key)?;
                    Ok(record)
                })();
                match attempt {
                    Ok(record) => {
                        outcome = Some(record);
                        Ok(())
                    }
                    Err(err) => {
                        error = Some(err);
                        Err(io::Error::other("Checkpoint staging rejected"))
                    }
                }
            },
            deadline,
        );
        if let Some(error) = error {
            return Err(error);
        }
        result.map_err(|_| Uncertain)?;
        outcome.ok_or(Uncertain)
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;

    #[test]
    fn metadata_inline_spill_and_limit_preserve_bytes() {
        let mut inline = [0; 8];
        let mut metadata = Metadata {
            inline: &mut inline,
            len: 0,
            spill: Vec::new(),
            limit: 12,
        };
        metadata.write_all(b"12345678").unwrap();
        assert_eq!(metadata.bytes(), b"12345678");
        assert!(metadata.spill.is_empty());
        metadata.write_all(b"90").unwrap();
        assert_eq!(metadata.bytes(), b"1234567890");
        assert!(metadata.write_all(b"abc").is_err());
        assert_eq!(metadata.bytes(), b"1234567890");
        metadata.write_all(b"ab").unwrap();
        assert_eq!(metadata.bytes(), b"1234567890ab");
    }
}
