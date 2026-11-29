//! Capped, nonblocking per-stream capture and bounded MCP excerpts.

use std::fs::File;
use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use rustix::fd::AsFd;
use rustix::fs::{self, OFlags};
use serde_json::{Value, json};

use super::receipt::Receipt;
use super::store::JobDir;

pub(super) const EXCERPT_BYTES: usize = 4096;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TailReceipt {
    observed_bytes: u64,
    omitted_bytes: u64,
    suffix_base64: String,
}

struct Tail {
    bytes: VecDeque<u8>,
    cap: usize,
}

impl Tail {
    fn new(cap: usize) -> Self {
        Self { bytes: VecDeque::with_capacity(cap), cap }
    }

    fn append(&mut self, bytes: &[u8]) {
        if self.cap == 0 { return; }
        if bytes.len() >= self.cap {
            self.bytes.clear();
            self.bytes.extend(&bytes[bytes.len() - self.cap..]);
        } else {
            let excess = (self.bytes.len() + bytes.len()).saturating_sub(self.cap);
            self.bytes.drain(..excess);
            self.bytes.extend(bytes);
        }
    }
}

pub(super) struct Log {
    file: File,
    remaining: usize,
    prefix_limit: usize,
    observed: u64,
    prefix_hash: Sha256,
    tail: Tail,
    pub truncated: bool,
    pub ended: bool,
}

impl Log {
    pub fn open(job: &JobDir<'_>, name: &'static str, limit: usize, head_tail: bool) -> io::Result<Self> {
        let tail_cap = if head_tail { (limit / 2).min(EXCERPT_BYTES) } else { 0 };
        Ok(Self {
            file: job.open_log(name, OFlags::WRONLY)?,
            remaining: limit - tail_cap,
            prefix_limit: limit - tail_cap,
            observed: 0,
            prefix_hash: Sha256::new(),
            tail: Tail::new(tail_cap),
            truncated: false,
            ended: false,
        })
    }

    pub fn drain(&mut self, pipe: &mut impl Read) -> io::Result<bool> {
        if self.ended {
            return Ok(false);
        }
        let mut buffer = [0; 8192];
        let mut progress = false;
        // Budget each pass so a noisy child cannot starve timeout or cancel.
        for _ in 0..8 {
            let read = match pipe.read(&mut buffer) {
                Ok(0) => {
                    self.ended = true;
                    break;
                }
                Ok(read) => read,
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            progress = true;
            let retain = self.remaining.min(read);
            self.remaining -= retain;
            self.truncated |= retain < read;
            self.file.write_all(&buffer[..retain])?;
            self.prefix_hash.update(&buffer[..retain]);
            self.observed = self.observed.checked_add(read as u64).ok_or_else(super::invalid)?;
            self.tail.append(&buffer[retain..read]);
        }
        Ok(progress)
    }

    pub fn sync(&self) -> io::Result<()> {
        self.file.sync_all()
    }

    pub fn retained_bytes(&self, _limit: usize) -> usize {
        self.prefix_limit - self.remaining
    }

    pub fn prefix_sha256(&self) -> String {
        format!("{:x}", self.prefix_hash.clone().finalize())
    }

    pub fn tail_receipt(&self) -> TailReceipt {
        let suffix = self.tail.bytes.iter().copied().collect::<Vec<_>>();
        TailReceipt {
            observed_bytes: self.observed,
            omitted_bytes: self.observed.saturating_sub((self.retained_bytes(0) + suffix.len()) as u64),
            suffix_base64: STANDARD.encode(suffix),
        }
    }
}

pub(super) fn tail_view(receipt: &Receipt, max_bytes: usize, base64: bool) -> io::Result<Value> {
    if !receipt.head_tail || receipt.state.active() || receipt.state == super::receipt::State::Uncertain {
        return Err(super::api::argument_error("Terminal suffix unavailable"));
    }
    let mut result = json!({"job_id": receipt.job_id, "ended": true, "tail": true});
    for (name, prefix, capture) in [
        ("stdout", receipt.stdout_bytes, receipt.stdout_tail.as_ref()),
        ("stderr", receipt.stderr_bytes, receipt.stderr_tail.as_ref()),
    ] {
        let capture = capture.ok_or_else(super::invalid)?;
        let bytes = STANDARD.decode(&capture.suffix_base64).map_err(|_| super::invalid())?;
        if bytes.len() > EXCERPT_BYTES.min(receipt.max_output_bytes / 2)
            || (prefix as u64).checked_add(bytes.len() as u64)
                .and_then(|v| v.checked_add(capture.omitted_bytes)) != Some(capture.observed_bytes)
        { return Err(super::invalid()); }
        let view = &bytes[bytes.len().saturating_sub(max_bytes)..];
        result[name] = json!(String::from_utf8_lossy(view));
        result[format!("{name}_observed_bytes")] = json!(capture.observed_bytes);
        result[format!("{name}_omitted_bytes")] = json!(capture.omitted_bytes);
        result[format!("{name}_source_offset")] = json!(capture.observed_bytes - view.len() as u64);
        result[format!("{name}_view_truncated")] = json!(view.len() < bytes.len());
        if base64 {
            result[format!("{name}_base64")] = json!(STANDARD.encode(view));
        }
    }
    if base64 { result["encoding"] = json!("base64"); }
    Ok(result)
}

pub(super) fn nonblocking(pipe: impl AsFd) -> io::Result<()> {
    let flags = fs::fcntl_getfl(&pipe)? | OFlags::NONBLOCK;
    fs::fcntl_setfl(&pipe, flags)?;
    Ok(())
}

pub(super) fn excerpts(job: &JobDir<'_>, receipt: &Receipt) -> io::Result<Value> {
    excerpts_offset(job, receipt, 0, EXCERPT_BYTES.min(receipt.max_output_bytes))
}

pub(super) fn excerpts_offset(
    job: &JobDir<'_>,
    receipt: &Receipt,
    offset: usize,
    max_bytes: usize,
) -> io::Result<Value> {
    let mut value = excerpts_streams(job, receipt, offset, offset, max_bytes)?;
    let stdout = value["next_stdout_offset"]
        .as_u64()
        .ok_or_else(super::invalid)?;
    let stderr = value["next_stderr_offset"]
        .as_u64()
        .ok_or_else(super::invalid)?;
    let object = value.as_object_mut().ok_or_else(super::invalid)?;
    for key in [
        "stdout_offset",
        "stderr_offset",
        "next_stdout_offset",
        "next_stderr_offset",
    ] {
        object.remove(key);
    }
    value["offset"] = json!(offset);
    value["next_offset"] = json!(stdout.max(stderr));
    Ok(value)
}

/// Independent byte cursors prevent a busy stream from skipping delayed
/// output on the other stream. Text remains a lossy UTF-8 preview.
pub(super) fn excerpts_streams(
    job: &JobDir<'_>,
    receipt: &Receipt,
    stdout_offset: usize,
    stderr_offset: usize,
    max_bytes: usize,
) -> io::Result<Value> {
    excerpts_encoded(job, receipt, stdout_offset, stderr_offset, max_bytes, false)
}

pub(super) fn excerpts_encoded(
    job: &JobDir<'_>,
    receipt: &Receipt,
    stdout_offset: usize,
    stderr_offset: usize,
    max_bytes: usize,
    base64: bool,
) -> io::Result<Value> {
    let limit = max_bytes.min(receipt.max_output_bytes);
    let stdout = excerpt_offset(
        job,
        "stdout.log",
        stdout_offset,
        limit,
        receipt.stdout_truncated,
    )?;
    let stderr = excerpt_offset(
        job,
        "stderr.log",
        stderr_offset,
        limit,
        receipt.stderr_truncated,
    )?;
    let next_stdout = stdout_offset
        .checked_add(stdout.2)
        .ok_or_else(super::invalid)?;
    let next_stderr = stderr_offset
        .checked_add(stderr.2)
        .ok_or_else(super::invalid)?;
    let mut result = json!({
        "job_id": receipt.job_id,
        "stdout": String::from_utf8_lossy(&stdout.0), "stderr": String::from_utf8_lossy(&stderr.0),
        "stdout_offset": stdout_offset, "stderr_offset": stderr_offset,
        "next_stdout_offset": next_stdout, "next_stderr_offset": next_stderr,
        "ended": !receipt.state.active(),
        "stdout_truncated": stdout.1, "stderr_truncated": stderr.1,
    });
    if base64 {
        result["encoding"] = json!("base64");
        result["stdout_base64"] = json!(encode_base64(&stdout.0));
        result["stderr_base64"] = json!(encode_base64(&stderr.0));
    }
    Ok(result)
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn excerpt_offset(
    job: &JobDir<'_>,
    name: &'static str,
    offset: usize,
    limit: usize,
    truncated: bool,
) -> io::Result<(Vec<u8>, bool, usize)> {
    let mut file = match job.open_log(name, OFlags::RDONLY) {
        Ok(file) => file,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok((Vec::new(), false, 0)),
        Err(err) => return Err(err),
    };
    if offset > 0 {
        use std::io::Seek;
        file.seek(std::io::SeekFrom::Start(offset as u64))?;
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    let truncated = truncated || bytes.len() > limit;
    bytes.truncate(limit);
    let consumed = bytes.len();
    Ok((bytes, truncated, consumed))
}

#[cfg(test)]
mod tests {
    use super::{encode_base64, Tail};

    #[test]
    fn tail_is_bounded_and_keeps_exact_suffix() {
        let mut tail = Tail::new(4);
        for chunk in [b"ab".as_slice(), b"cde", b"0123456789", b"xy"] {
            tail.append(chunk);
            assert!(tail.bytes.len() <= 4);
        }
        assert_eq!(tail.bytes.iter().copied().collect::<Vec<_>>(), b"89xy");
        let mut disabled = Tail::new(0);
        disabled.append(b"ignored");
        assert!(disabled.bytes.is_empty());
    }

    #[test]
    fn base64_preserves_binary_and_padding() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(&[0, 255, 128]), "AP+A");
    }
}
