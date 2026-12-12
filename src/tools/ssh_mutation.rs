//! Remote SSH mutations use the same guarded publication as native file tools.
use super::filesystem::{MAX_TEXT_BYTES, MutationError, MutationRoot, read_text};
use super::{patch, write};
use rustix::fs::Stat;
use rustix::process::geteuid;
use serde::Deserialize;
use serde::Serialize;
use serde_json::json;

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    Write {
        content: String,
        expected_sha256: Option<String>,
    },
    Edit {
        expected_sha256: String,
        target: String,
        replacement: String,
    },
    Patch {
        expected_sha256: String,
        old: String,
        new: String,
    },
}

pub(crate) fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl Request {
    pub(crate) fn validate(&self) -> Result<(), String> {
        let valid = match self {
            Self::Write {
                content,
                expected_sha256,
            } => {
                content.len() <= MAX_TEXT_BYTES && expected_sha256.as_deref().is_none_or(valid_hash)
            }
            Self::Edit {
                expected_sha256,
                target,
                replacement,
            }
            | Self::Patch {
                expected_sha256,
                old: target,
                new: replacement,
            } => {
                valid_hash(expected_sha256)
                    && !target.is_empty()
                    && target.len() <= MAX_TEXT_BYTES
                    && replacement.len() <= MAX_TEXT_BYTES
            }
        };
        if valid {
            Ok(())
        } else {
            Err("Invalid bounded text mutation or expected SHA-256".into())
        }
    }
}

fn check_original(metadata: &Stat) -> Result<(), MutationError> {
    if metadata.st_uid != geteuid().as_raw()
        || metadata.st_mode & 0o7022 != 0
        || metadata.st_nlink != 1
    {
        return Err(MutationError::Rejected(
            "Unsafe remote target ownership, permissions or links",
        ));
    }
    Ok(())
}

pub(crate) fn execute(
    root: &MutationRoot,
    path: &str,
    request: &Request,
) -> Result<String, (String, bool)> {
    fn apply(root: &MutationRoot, path: &str, request: &Request) -> Result<String, MutationError> {
        let mut check = |_: &_, prior: Option<(&std::fs::File, &Stat)>, _: &str| {
            if let Some((_, stat)) = prior {
                check_original(stat)?;
            }
            Ok(())
        };
        match request {
            Request::Write {
                content,
                expected_sha256,
            } => {
                let target = root.target(path)?;
                match (target.metadata()?, expected_sha256.as_deref()) {
                    (Some(prior), Some(expected)) => {
                        check_original(&prior)?;
                        let file = target.open_existing(&prior)?;
                        let previous = read_text(&file, &prior)?;
                        if !expected.eq_ignore_ascii_case(&patch::checksum(&previous)) {
                            return Err(MutationError::Rejected(
                                "Remote write conflict: SHA-256 does not match",
                            ));
                        }
                        write::publish(&target, Some((&file, &prior)), content, &mut check)?;
                    }
                    (None, None) => write::publish(&target, None, content, &mut check)?,
                    _ => {
                        return Err(MutationError::Rejected(
                            "Remote write requires matching target presence",
                        ));
                    }
                }
                Ok(patch::checksum(content))
            }
            Request::Edit {
                expected_sha256,
                target,
                replacement,
            } => {
                let args = json!({
                    "expected_sha256": expected_sha256, "target": target, "replacement": replacement,
                });
                let map = args
                    .as_object()
                    .ok_or(MutationError::Rejected("Invalid remote edit"))?;
                patch::edit_file(root, path, map, &mut check)
            }
            Request::Patch {
                expected_sha256,
                old,
                new,
            } => patch::apply_patch(root, path, expected_sha256, old, new, &mut check),
        }
    }
    apply(root, path, request).map_err(|error| match error {
        MutationError::Rejected(message) => (message.into(), false),
        MutationError::Uncertain => (
            "Remote mutation outcome uncertain; inspect the remote file".into(),
            true,
        ),
    })
}
