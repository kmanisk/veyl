//! Inert, explicitly approved configuration import. The approval JSON is a
//! complete, bounded snapshot, not a pointer to a mutable source document.
//! Exact command replay uses A2's retained executable and policy transaction.
use std::collections::BTreeSet;
use std::io::{self, Read};
use std::path::Path;

use mcp_gateway::security::{
    audit::{AuditPhase, AuditSink},
    linux_fs::{open_absolute_dir, reopen_regular},
};
use rustix::fs::{self, FileType, Mode, OFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Catalog, MAX_SERVERS, native, server_name};
use crate::http::operator::{PolicyFile, parse_unique_json};

const MAX_SOURCE: u64 = 65_536;
const MAX_ENTRIES: usize = 32;
const MAX_APPROVAL: usize = 4096;

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    format: u8,
    id: String,
    provider: Provider,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "transport", rename_all = "snake_case", deny_unknown_fields)]
enum Provider {
    Native {
        command: String,
        args: Vec<String>,
        identity: native::Identity,
    },
    LoopbackHttp {
        url: String,
    },
    PinnedHttps {
        url: String,
        connect_ip: String,
        trust: String,
        private_ca: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        oauth: Option<Value>,
    },
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "unsafe import input")
}

fn source_bytes(path: &Path) -> io::Result<Vec<u8>> {
    let dir = open_absolute_dir(path.parent().ok_or_else(invalid)?)?;
    let handle = fs::openat(
        &dir,
        path.file_name().ok_or_else(invalid)?,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let before = fs::fstat(&handle)?;
    if FileType::from_raw_mode(before.st_mode) != FileType::RegularFile
        || before.st_nlink != 1
        || before.st_mode & 0o7022 != 0
        || before.st_uid != rustix::process::geteuid().as_raw()
        || !(1..=MAX_SOURCE as i64).contains(&before.st_size)
    {
        return Err(invalid());
    }
    let file = std::fs::File::from(reopen_regular(&handle, OFlags::RDONLY)?);
    let mut bytes = Vec::new();
    (&file).take(MAX_SOURCE + 1).read_to_end(&mut bytes)?;
    let after = fs::fstat(&file)?;
    if bytes.len() as u64 > MAX_SOURCE
        || bytes.len() as i64 != before.st_size
        || (
            before.st_mode,
            before.st_uid,
            before.st_nlink,
            before.st_size,
            before.st_mtime,
            before.st_mtime_nsec,
            before.st_ctime,
            before.st_ctime_nsec,
        ) != (
            after.st_mode,
            after.st_uid,
            after.st_nlink,
            after.st_size,
            after.st_mtime,
            after.st_mtime_nsec,
            after.st_ctime,
            after.st_ctime_nsec,
        )
    {
        return Err(invalid());
    }
    Ok(bytes)
}

// No shell syntax, expansion, interpreter or package-runner entry point.
// This is not proof that an arbitrary ELF is trustworthy: it remains
// operator-reviewed, content-pinned and isolated at every execution.
fn native_command(command: &str) -> bool {
    if !super::absolute(command)
        || !command
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-'))
    {
        return false;
    }
    let Some(name) = Path::new(command).file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    !matches!(
        name,
        "sh" | "bash"
            | "dash"
            | "zsh"
            | "fish"
            | "ksh"
            | "csh"
            | "tcsh"
            | "env"
            | "busybox"
            | "node"
            | "nodejs"
            | "npm"
            | "npx"
            | "pnpm"
            | "yarn"
            | "uv"
            | "uvx"
            | "pipx"
            | "ruby"
            | "perl"
            | "php"
            | "java"
            | "deno"
            | "bun"
            | "docker"
            | "podman"
            | "sudo"
            | "doas"
            | "timeout"
            | "flatpak"
            | "snap"
            | "make"
            | "cmake"
            | "cargo"
            | "curl"
            | "wget"
            | "git"
            | "xargs"
            | "systemd-run"
    ) && !name.starts_with("python")
        && !name.starts_with("pip")
}

fn loopback_url(url: &str) -> bool {
    url.len() <= 80
        && super::http::endpoint(url, None).is_ok_and(|(uri, _)| {
            uri.scheme_str() == Some("http")
                && uri.host() == Some("127.0.0.1")
                && matches!(uri.path(), "/" | "/mcp")
        })
}

impl Approval {
    fn valid(&self) -> bool {
        self.format == 1
            && server_name(&self.id)
            && match &self.provider {
                Provider::Native {
                    command,
                    args,
                    identity,
                } => {
                    native_command(command)
                        && native::safe_args(args)
                        && identity.validate()
                        && identity.mode == 0o500
                }
                Provider::LoopbackHttp { url } => loopback_url(url),
                Provider::PinnedHttps {
                    url,
                    connect_ip,
                    trust,
                    private_ca,
                    oauth,
                } => {
                    super::remote_policy::valid(url, connect_ip, trust, *private_ca, oauth.as_ref())
                }
            }
    }
    fn encoded(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|_| "Cannot encode import approval".into())
    }
    fn digest(&self) -> Result<String, String> {
        let mut hash = Sha256::new();
        hash.update(b"veyl-config-import-v1\0");
        hash.update(self.encoded()?.as_bytes());
        Ok(format!("{:x}", hash.finalize()))
    }
    fn parse(raw: &str, expected: &str) -> Result<Self, String> {
        if raw.len() > MAX_APPROVAL || !native::valid_hash(expected) {
            return Err("Invalid import approval".into());
        }
        let parsed: Self = serde_json::from_value(parse_unique_json(raw.as_bytes())?)
            .map_err(|_| "Invalid import approval")?;
        if !parsed.valid() || parsed.digest()? != expected {
            return Err("Import approval identity mismatch".into());
        }
        Ok(parsed)
    }
}

fn classify(id: &str, raw: &Value) -> Result<Approval, &'static str> {
    let fields = raw.as_object().ok_or("invalid_definition")?;
    // Never echo rejected keys or values, including environment and headers.
    if fields.keys().any(|k| {
        !matches!(
            k.as_str(),
            "type"
                | "transport"
                | "command"
                | "args"
                | "env"
                | "url"
                | "headers"
                | "enabled"
                | "disabled"
                | "connect_ip"
                | "trust"
                | "private_ca"
                | "oauth"
        )
    }) {
        return Err("unsupported_fields");
    }
    if ["env", "headers"].iter().any(|key| {
        fields
            .get(*key)
            .is_some_and(|v| !v.as_object().is_some_and(serde_json::Map::is_empty))
    }) {
        return Err("credentials_or_environment_not_imported");
    }
    if (fields.contains_key("type") && fields.contains_key("transport"))
        || (fields.contains_key("enabled") && fields.contains_key("disabled"))
        || ["enabled", "disabled"]
            .iter()
            .any(|key| fields.get(*key).is_some_and(|v| !v.is_boolean()))
    {
        return Err("ambiguous_definition");
    }
    let kind = fields.get("type").or_else(|| fields.get("transport"));
    let provider = if let Some(command) = fields.get("command") {
        if fields.contains_key("url")
            || fields.contains_key("headers")
            || ["connect_ip", "trust", "private_ca", "oauth"]
                .iter()
                .any(|k| fields.contains_key(*k))
            || kind.is_some_and(|v| v.as_str() != Some("stdio"))
        {
            return Err("ambiguous_or_unsupported_transport");
        }
        let command = command
            .as_str()
            .filter(|s| native_command(s))
            .ok_or("absolute_native_binary_required")?;
        let args: Vec<String> = match fields.get("args") {
            None => Vec::new(),
            Some(value) => {
                serde_json::from_value(value.clone()).map_err(|_| "unsupported_arguments")?
            }
        };
        if !native::safe_args(&args) {
            return Err("unsupported_arguments");
        }
        let (identity, _) = native::inspect(Path::new(command))
            .map_err(|_| "unsafe_or_unavailable_native_binary")?;
        Provider::Native {
            command: command.into(),
            args,
            identity: identity.into_managed(),
        }
    } else if let Some(url) = fields.get("url") {
        if fields.contains_key("args")
            || fields.contains_key("env")
            || kind.is_some_and(|v| !matches!(v.as_str(), Some("http" | "streamable-http")))
        {
            return Err("ambiguous_or_unsupported_transport");
        }
        let url = url.as_str().ok_or("invalid_url")?;
        if ["connect_ip", "trust", "private_ca", "oauth"]
            .iter()
            .any(|k| fields.contains_key(*k))
        {
            let connect_ip = fields
                .get("connect_ip")
                .and_then(Value::as_str)
                .ok_or("explicit_numeric_route_required")?;
            let trust = fields
                .get("trust")
                .and_then(Value::as_str)
                .ok_or("explicit_remote_trust_required")?;
            let private_ca = fields
                .get("private_ca")
                .map(|v| v.as_bool().ok_or("invalid_private_ca"))
                .transpose()?
                .unwrap_or(false);
            let oauth = fields.get("oauth");
            if !super::remote_policy::valid(url, connect_ip, trust, private_ca, oauth) {
                return Err("unsafe_or_unsupported_remote_policy");
            }
            Provider::PinnedHttps {
                url: url.into(),
                connect_ip: connect_ip.into(),
                trust: trust.into(),
                private_ca,
                oauth: oauth.cloned(),
            }
        } else {
            if !loopback_url(url) {
                return Err("remote_or_unsafe_url_deferred");
            }
            Provider::LoopbackHttp { url: url.into() }
        }
    } else {
        return Err("unsupported_transport");
    };
    Ok(Approval {
        format: 1,
        id: id.into(),
        provider,
    })
}

pub(super) fn plan(path: &Path) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the unprivileged operator identity".into());
    }
    let bytes = source_bytes(path).map_err(|_| "Unsafe or unavailable import file")?;
    let doc = parse_unique_json(&bytes)?;
    let envelope = doc
        .as_object()
        .filter(|o| o.len() == 1)
        .ok_or("Expected one MCP server map")?;
    let (format, raw) = envelope
        .iter()
        .next()
        .ok_or("Expected one MCP server map")?;
    if !matches!(format.as_str(), "mcpServers" | "servers" | "mcp_servers") {
        return Err("Unsupported configuration envelope".into());
    }
    let map = raw
        .as_object()
        .filter(|m| !m.is_empty() && m.len() <= MAX_ENTRIES)
        .ok_or("Invalid MCP server map size")?;
    let mut entries = Vec::with_capacity(map.len());
    let mut invalid_ids = 0;
    for (id, raw) in map {
        if !server_name(id) {
            invalid_ids += 1;
            continue;
        }
        entries.push(match classify(id, raw) {
            Ok(approval) => json!({"id":id,"status":"ready","enabled":false,
                "approval":approval.encoded()?,"sha256":approval.digest()?}),
            Err(reason) => json!({"id":id,"status":"blocked","reason":reason}),
        });
    }
    Ok(
        json!({"format":format,"entries":entries,"invalid_ids":invalid_ids,
        "inert":true,"requires_operator_approval":true}),
    )
}

pub(super) fn apply(
    path: &Path,
    policy: &PolicyFile,
    mut document: Value,
    transaction: (&str, bool),
    pairs: &[&str],
    audit: &AuditSink,
    now: u64,
) -> Result<Value, String> {
    let (marker, recovering) = transaction;
    if pairs.is_empty() || !pairs.len().is_multiple_of(2) || pairs.len() / 2 > MAX_SERVERS {
        return Err("Select 1 to 8 approval JSON and SHA256 pairs".into());
    }
    let mut approvals = Vec::new();
    let mut ids = BTreeSet::new();
    for pair in pairs.as_chunks::<2>().0 {
        let approval = Approval::parse(pair[0], pair[1])?;
        if !ids.insert(approval.id.clone()) {
            return Err("Duplicate selected provider".into());
        }
        approvals.push(approval);
    }
    if document.get("mcp_servers").is_none() {
        document["mcp_servers"] = json!({});
    }
    let servers = document["mcp_servers"]
        .as_object()
        .ok_or("Invalid server map")?;
    if !recovering && ids.iter().any(|id| servers.contains_key(id)) {
        return Err("Selected provider already exists".into());
    }
    let missing = ids.iter().filter(|id| !servers.contains_key(*id)).count();
    if servers.len() + missing > MAX_SERVERS {
        return Err("Upstream capacity exceeded".into());
    }
    if recovering && missing != 0 && missing != ids.len() {
        return Err("Import recovery found partial policy; refusing".into());
    }
    // Complete validation before staging any bytes. On recovery the retained
    // bytes, not the original source, are the exact approved artifact.
    if !recovering {
        for approval in &approvals {
            if let Provider::Native {
                command, identity, ..
            } = &approval.provider
            {
                let (actual, _) = native::inspect(Path::new(command))
                    .map_err(|_| "Native import source changed")?;
                if actual.into_managed() != *identity {
                    return Err("Native import source changed".into());
                }
            }
        }
    }
    let mut candidates = Vec::new();
    for approval in &approvals {
        let mut candidate = match &approval.provider {
            Provider::Native {
                command,
                args,
                identity,
            } => {
                let (path, actual) = native::stage(
                    path,
                    &approval.id,
                    Path::new(command),
                    &identity.version(),
                    recovering,
                )
                .map_err(|_| "Native import staging rejected")?;
                if actual != *identity {
                    return Err("Native import identity changed".into());
                }
                json!({"transport":"stdio","command":path,"args":args,"enabled":false,"native_identity":identity})
            }
            Provider::LoopbackHttp { url } => json!({"transport":"http","url":url,"enabled":false}),
            Provider::PinnedHttps {
                url,
                connect_ip,
                trust,
                private_ca,
                oauth,
            } => {
                let mut candidate = json!({"transport":"http","url":url,"connect_ip":connect_ip,"remote_trust":trust,"private_ca":private_ca,"enabled":false});
                if let Some(auth) = oauth {
                    candidate["oauth"] = auth.clone();
                }
                candidate
            }
        };
        if let Some(previous) = servers.get(&approval.id) {
            candidate["registration_id"] = previous["registration_id"].clone();
            if !recovering || *previous != candidate {
                return Err("Import recovery identity mismatch".into());
            }
        } else {
            candidate["registration_id"] = json!(super::new_registration_id()?);
        }
        candidates.push((approval.id.clone(), candidate));
    }
    let servers = document["mcp_servers"]
        .as_object_mut()
        .ok_or("Invalid server map")?;
    for (id, candidate) in candidates {
        servers.insert(id, candidate);
    }
    Catalog::parse(&document)?;
    let digests = approvals
        .iter()
        .map(Approval::digest)
        .collect::<Result<Vec<_>, _>>()?;
    policy.commit_edit(&document, marker, |phase: AuditPhase| {
        audit.record_config_import(&ids, &digests, phase, now)
    })?;
    Ok(json!({"operation":"config-import","ids":ids,"enabled":false,"grants_added":0}))
}
