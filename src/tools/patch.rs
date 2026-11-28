//! Exact, hash-guarded text patches.

use sha2::{Digest, Sha256};

use super::filesystem::{MAX_TEXT_BYTES, MutationError, MutationRoot, read_text};
use super::write::{RecordStage, check_size, publish};
use MutationError::Rejected;

pub(super) fn apply_patch(
    root: &MutationRoot,
    path: &str,
    expected_sha256: &str,
    old: &str,
    new: &str,
    record_stage: &mut RecordStage<'_>,
) -> Result<String, MutationError> {
    if expected_sha256.len() != 64 || !expected_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(Rejected("Expected a 64-digit SHA-256 value"));
    }
    check_size(old)?;
    check_size(new)?;
    if old.is_empty() {
        return Err(Rejected("Patch target must be nonempty"));
    }

    let target = root.target(path)?;
    let prior = target
        .metadata()?
        .ok_or(Rejected("Patch target does not exist"))?;
    let file = target.open_existing(&prior)?;
    let input = read_text(&file, &prior)?;
    if !expected_sha256.eq_ignore_ascii_case(&checksum(&input)) {
        return Err(Rejected("Patch conflict: SHA-256 does not match"));
    }

    let start = input
        .find(old)
        .ok_or(Rejected("Patch target text was not found"))?;
    // Start just after the first match's initial character to catch overlaps.
    let next = start
        + old
            .chars()
            .next()
            .expect("nonempty patch target")
            .len_utf8();
    if input[next..].contains(old) {
        return Err(Rejected("Patch target text occurs more than once"));
    }
    let size = input.len() - old.len() + new.len();
    if size > MAX_TEXT_BYTES {
        return Err(Rejected("Patched file exceeds the 65536-byte limit"));
    }
    let mut updated = String::with_capacity(size);
    updated.push_str(&input[..start]);
    updated.push_str(new);
    updated.push_str(&input[start + old.len()..]);

    publish(&target, Some((&file, &prior)), &updated, record_stage)?;
    Ok(checksum(&updated))
}

/// Apply all replacements in memory before one audited publication. The
/// original file descriptor and metadata remain pinned through publication.
pub(super) fn edit_file(
    root: &MutationRoot,
    path: &str,
    args: &serde_json::Map<String, serde_json::Value>,
    record_stage: &mut RecordStage<'_>,
) -> Result<String, MutationError> {
    use serde_json::Value;
    let boolean = |map: &serde_json::Map<String, Value>, key: &str| {
        match map.get(key) {
            None => Ok(false),
            Some(v) => v.as_bool().ok_or(Rejected("Expected boolean edit option")),
        }
    };
    let dry_run = boolean(args, "dry_run")?;
    let expected = match args.get("expected_sha256") {
        None => None,
        Some(v) => Some(v.as_str().filter(|s| s.len()==64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or(Rejected("Expected a 64-digit SHA-256 value"))?),
    };
    let mut edits = Vec::new();
    let batch = args.contains_key("edits");
    if batch {
        if args.keys().any(|k| !matches!(k.as_str(), "path" | "edits" | "expected_sha256" | "dry_run")) {
            return Err(Rejected("Unexpected batch edit argument"));
        }
        let list = args["edits"].as_array().filter(|a| !a.is_empty() && a.len() <= 64)
            .ok_or(Rejected("Expected 1 to 64 edits"))?;
        for item in list {
            let edit = item.as_object().ok_or(Rejected("Expected edit object"))?;
            if edit.keys().any(|k| !matches!(k.as_str(), "old_text" | "new_text" | "replace_all")) {
                return Err(Rejected("Unexpected edit argument"));
            }
            edits.push((
                edit.get("old_text").and_then(Value::as_str).ok_or(Rejected("Missing old_text"))?,
                edit.get("new_text").and_then(Value::as_str).ok_or(Rejected("Missing new_text"))?,
                boolean(edit, "replace_all")?,
            ));
        }
    } else {
        if args.keys().any(|k| !matches!(k.as_str(), "path" | "target" | "replacement" | "replace_all" | "expected_sha256" | "dry_run")) {
            return Err(Rejected("Unexpected edit argument"));
        }
        edits.push((
            args.get("target").and_then(Value::as_str).ok_or(Rejected("Missing target"))?,
            args.get("replacement").and_then(Value::as_str).ok_or(Rejected("Missing replacement"))?,
            boolean(args, "replace_all")?,
        ));
    }
    let mut total = 0usize;
    for (old,new,_) in &edits {
        if old.is_empty() { return Err(Rejected("Target text must be nonempty")); }
        check_size(old)?;
        check_size(new)?;
        total = total.saturating_add(old.len()).saturating_add(new.len());
    }
    if total > MAX_TEXT_BYTES * 2 {
        return Err(Rejected("Aggregate edit text exceeds limit"));
    }
    let target = root.target(path)?;
    let prior = target.metadata()?.ok_or(Rejected("Target file does not exist"))?;
    let file = target.open_existing(&prior)?;
    let mut updated = read_text(&file, &prior)?;
    if expected.is_some_and(|sha| !sha.eq_ignore_ascii_case(&checksum(&updated))) {
        return Err(Rejected("Edit conflict: SHA-256 does not match"));
    }
    for (old,new,all) in edits {
        let start = updated.find(old).ok_or(Rejected("Target text was not found in file"))?;
        if batch && !all {
            let next = start + old.chars().next().expect("nonempty checked").len_utf8();
            if updated[next..].contains(old) {
                return Err(Rejected("Batch target text occurs more than once"));
            }
        }
        let count = if all { updated.matches(old).count() } else { 1 };
        let size = updated.len() - count * old.len() + count * new.len();
        if size > MAX_TEXT_BYTES {
            return Err(Rejected("Updated file exceeds the 65536-byte limit"));
        }
        updated = if all { updated.replace(old,new) } else { updated.replacen(old,new,1) };
    }
    if !dry_run {
        publish(&target, Some((&file, &prior)), &updated, record_stage)?;
    }
    Ok(checksum(&updated))
}

pub(super) fn checksum(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
