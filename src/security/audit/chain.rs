//! Bounded, deterministic encoding for the audit ledger.

use std::io::{self, BufRead, Read};

use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub(super) const MAX_RECORD: usize = 16 * 1024;
const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tip {
    pub sequence: u64,
    pub hash: String,
}

impl Default for Tip {
    fn default() -> Self {
        Self {
            sequence: 0,
            hash: GENESIS.to_owned(),
        }
    }
}

pub(super) fn seal(mut record: Value, tip: &Tip) -> io::Result<(Vec<u8>, Tip)> {
    let sequence = tip
        .sequence
        .checked_add(1)
        .ok_or_else(|| broken(u64::MAX))?;
    record["version"] = Value::from(1);
    record["sequence"] = Value::from(sequence);
    record["prev_hash"] = Value::from(tip.hash.clone());
    // The canonical object must not already have a hash field. Compute its
    // digest and encoded length without materializing a second JSON buffer.
    if record.get("hash").is_some() {
        return Err(broken(sequence));
    }
    let (hash, length) = digest_with_length(&record)?;
    const HASH_FIELD_AND_NEWLINE: usize = b",\"hash\":\"\"".len() + 64 + 1;
    let capacity = length
        .checked_add(HASH_FIELD_AND_NEWLINE)
        .filter(|size| *size <= MAX_RECORD)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "audit record exceeds size limit",
            )
        })?;
    record["hash"] = Value::from(hash.clone());
    let mut bytes = Vec::with_capacity(capacity);
    serde_json::to_writer(&mut bytes, &record)?;
    bytes.push(b'\n');
    if bytes.len() != capacity {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "audit record exceeds size limit",
        ));
    }
    Ok((bytes, Tip { sequence, hash }))
}

fn digest(record: &Value) -> io::Result<String> {
    digest_with_length(record).map(|(hash, _)| hash)
}

fn digest_with_length(record: &Value) -> io::Result<(String, usize)> {
    struct HashWriter {
        hash: Sha256,
        length: usize,
    }
    impl io::Write for HashWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.length = self
                .length
                .checked_add(bytes.len())
                .filter(|size| *size <= MAX_RECORD)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "audit record exceeds size limit",
                    )
                })?;
            self.hash.update(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut writer = HashWriter {
        hash: Sha256::new(),
        length: 0,
    };
    serde_json::to_writer(&mut writer, record)?;
    Ok((format!("{:x}", writer.hash.finalize()), writer.length))
}

pub(super) fn read_line(reader: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<usize> {
    line.clear();
    reader.take(MAX_RECORD as u64 + 1).read_until(b'\n', line)
}

pub(super) fn verify_line(line: &[u8], tip: &Tip) -> io::Result<(Tip, Value)> {
    let sequence = tip
        .sequence
        .checked_add(1)
        .ok_or_else(|| broken(u64::MAX))?;
    let invalid = || broken(sequence);
    if line.len() > MAX_RECORD || !line.ends_with(b"\n") {
        return Err(invalid());
    }
    let bytes = &line[..line.len() - 1];
    let mut record: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if serde_json::to_vec(&record)? != bytes
        || record.get("version").and_then(Value::as_u64) != Some(1)
        || record.get("sequence").and_then(Value::as_u64) != Some(sequence)
        || record.get("prev_hash").and_then(Value::as_str) != Some(&tip.hash)
    {
        return Err(invalid());
    }
    let hash = record
        .as_object_mut()
        .and_then(|record| record.remove("hash"))
        .and_then(|value| value.as_str().map(str::to_owned))
        .ok_or_else(invalid)?;
    if digest(&record)? != hash {
        return Err(invalid());
    }
    Ok((Tip { sequence, hash }, record))
}

pub(super) fn broken(sequence: u64) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Broken audit chain or hash at sequence {sequence}"),
    )
}

#[cfg(test)]
mod encoding_tests {
    use super::*;

    #[test]
    fn seal_matches_previous_canonical_encoding() {
        let tip = Tip::default();
        for record in [
            serde_json::json!({"principal":"fixture","tool":"write_file","phase":"intent","unix_seconds":123}),
            serde_json::json!({"principal":"fixture","tool":"write_file","phase":"intent","unix_seconds":123,"staging":{"name":".mcp-stage-test","root":"/tmp/λ\\\"\n","file":[123,456],"fs":{"kind":"volatile","device":12,"fs_type":34}}}),
        ] {
            let mut expected = record.clone();
            expected["version"] = Value::from(1);
            expected["sequence"] = Value::from(1);
            expected["prev_hash"] = Value::from(tip.hash.clone());
            let hash = format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&expected).unwrap())
            );
            expected["hash"] = Value::from(hash.clone());
            let mut expected_bytes = serde_json::to_vec(&expected).unwrap();
            expected_bytes.push(b'\n');
            let (line, next) = seal(record, &tip).unwrap();
            assert_eq!(line, expected_bytes);
            assert_eq!(next.hash, hash);
            assert_eq!(verify_line(&line, &tip).unwrap().0, next);
        }
        assert!(seal(serde_json::json!({"hash":"forged"}), &tip).is_err());
        assert!(seal(serde_json::json!({"oversize":"x".repeat(MAX_RECORD)}), &tip).is_err());
    }
}
