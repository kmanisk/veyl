//! Opt-in, foreground-owned userspace Tailscale node.
use super::oauth_provider::Plan;
use crate::http::operator::{PolicyFile, parse_unique_json};
use base64::{Engine, engine::general_purpose::STANDARD};
use mcp_gateway::security::linux_fs::open_operator_dir;
use rustix::{
    fd::OwnedFd,
    fs::{self, FileType, FlockOperation, Mode, OFlags, RenameFlags},
    process::{self, Pid, Signal},
};
use serde::{
    Deserializer,
    de::{self, IgnoredAny, MapAccess, Visitor},
};
use serde_json::{Map, Value, json};
use std::{
    collections::HashSet,
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

// The user-systemd mount sandbox can map host root to overflowuid.
// Never infer root ownership from that value: an unsandboxed, ordinary-user
// pre-start validates the fixed binaries and records their exact identities.
const ATTESTATION: &str = ".executable-attestation.json";
const BINARIES: [&str; 2] = ["/usr/bin/tailscaled", "/usr/bin/tailscale"];
const STATE: &str = "tailscaled.state";
const PERSISTED_SERVE: &str =
    "Managed identity contains persisted Serve routes; retire them before adoption";

fn invocation() -> Result<String, String> {
    std::env::var("INVOCATION_ID")
        .ok()
        .filter(|v| v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Managed service requires a valid systemd invocation ID".into())
}

fn executable_identity(path: &str, owner: u32) -> Result<(PathBuf, Value), String> {
    if !BINARIES.contains(&path) {
        return Err("Unexpected Tailscale executable".into());
    }
    let p = Path::new(path)
        .canonicalize()
        .map_err(|_| "Install Tailscale using your package manager first")?;
    let m = p
        .symlink_metadata()
        .map_err(|_| "Cannot inspect Tailscale executable")?;
    if !m.is_file() || m.uid() != owner || m.mode() & 0o7022 != 0 || m.mode() & 0o111 == 0 {
        return Err("Unsafe Tailscale executable".into());
    }
    // All canonical ancestors must be controlled by the same trusted owner.
    // The attested device/inode and timestamps bind the actual executable,
    // not just a path or the namespace's ambiguous overflow UID.
    for ancestor in p.ancestors().skip(1) {
        let a = ancestor
            .symlink_metadata()
            .map_err(|_| "Cannot inspect executable directory")?;
        if !a.is_dir() || a.uid() != owner || a.mode() & 0o022 != 0 {
            return Err("Unsafe Tailscale executable directory".into());
        }
    }
    let identity = serde_json::json!({
        "path": p, "device": m.dev(), "inode": m.ino(), "mode": m.mode(),
        "size": m.len(), "ctime": m.ctime(), "ctime_nsec": m.ctime_nsec(),
        "mtime": m.mtime(), "mtime_nsec": m.mtime_nsec()
    });
    Ok((p, identity))
}

fn attestation(home: &Path) -> Result<Value, String> {
    let dir = private_dir(home, "tailnet", false)?;
    let f = fs::openat(&dir, ATTESTATION, OFlags::RDONLY | OFlags::NOFOLLOW
        | OFlags::CLOEXEC | OFlags::NONBLOCK, Mode::empty())
        .map_err(|_| "Missing managed executable attestation; update the generated service with veyl service install while stopped")?;
    let m = fs::fstat(&f).map_err(|_| "Cannot inspect managed executable attestation")?;
    if FileType::from_raw_mode(m.st_mode) != FileType::RegularFile
        || m.st_uid != process::geteuid().as_raw()
        || m.st_mode & 0o7777 != 0o600
        || m.st_nlink != 1
        || m.st_size > 16384
    {
        return Err("Unsafe managed executable attestation".into());
    }
    let mut data = Vec::new();
    File::from(f)
        .take(16385)
        .read_to_end(&mut data)
        .map_err(|_| "Cannot read managed executable attestation")?;
    if data.len() > 16384 {
        return Err("Oversized managed executable attestation".into());
    }
    let doc: Value =
        serde_json::from_slice(&data).map_err(|_| "Invalid managed executable attestation")?;
    if doc["invocation"] != invocation()? {
        return Err("Stale managed executable attestation".into());
    }
    Ok(doc)
}

fn binary(path: &str) -> Result<PathBuf, String> {
    if let Ok((p, _)) = executable_identity(path, 0) {
        return Ok(p);
    }
    let overflow = std::fs::read_to_string("/proc/sys/kernel/overflowuid")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .ok_or("Cannot inspect namespace overflow UID")?;
    // Explicitly reject this fallback in a namespace mapping host UID 0,
    // and reject the operator's own UID as the overflow owner.
    let map =
        std::fs::read_to_string("/proc/self/uid_map").map_err(|_| "Cannot inspect UID map")?;
    let mappings: Vec<Vec<u64>> = map
        .lines()
        .map(|line| {
            line.split_whitespace()
                .filter_map(|part| part.parse().ok())
                .collect()
        })
        .collect();
    if overflow == 0
        || overflow == process::geteuid().as_raw()
        || mappings.is_empty()
        || mappings.iter().any(|m| m.len() != 3 || m[1] == 0)
    {
        return Err("Unsafe Tailscale executable".into());
    }
    let (p, identity) = executable_identity(path, overflow)?;
    let doc = attestation(&crate::unified::home_dir()?)?;
    if doc["binaries"][path] != identity {
        return Err("Managed Tailscale executable changed after preflight".into());
    }
    Ok(p)
}

// Invoked by the exact generated user unit before its mount sandbox.
// No subprocess, privilege escalation, arbitrary path, or secret output.
pub(crate) fn verify_service_binaries() -> Result<(), String> {
    if process::geteuid().is_root() {
        return Err("Run managed preflight as ordinary user".into());
    }
    let home = crate::unified::home_dir()?;
    let policy = crate::http::operator::PolicyFile::preview(&crate::unified::config_path(&home))?;
    if !policy.tailnet.as_ref().is_some_and(|t| t.managed_node) {
        return Ok(());
    }
    let invocation = invocation()?;
    let dir = private_dir(&home, "tailnet", false)?;
    fs::flock(&dir, FlockOperation::NonBlockingLockExclusive)
        .map_err(|_| "Managed node already in use during preflight")?;
    let mut binaries = serde_json::Map::new();
    for path in BINARIES {
        binaries.insert(path.into(), executable_identity(path, 0)?.1);
    }
    match fs::statat(&dir, ATTESTATION, fs::AtFlags::SYMLINK_NOFOLLOW) {
        Ok(m)
            if FileType::from_raw_mode(m.st_mode) == FileType::RegularFile
                && m.st_uid == process::geteuid().as_raw()
                && m.st_mode & 0o7777 == 0o600
                && m.st_nlink == 1 =>
        {
            fs::unlinkat(&dir, ATTESTATION, fs::AtFlags::empty())
                .map_err(|_| "Cannot retire previous executable attestation")?
        }
        Err(rustix::io::Errno::NOENT) => (),
        _ => return Err("Unsafe existing managed executable attestation".into()),
    }
    let data =
        serde_json::to_vec(&serde_json::json!({"invocation": invocation, "binaries": binaries}))
            .map_err(|_| "Cannot encode executable attestation")?;
    mcp_gateway::security::linux_fs::publish_new(&dir, std::ffi::OsStr::new(ATTESTATION), &data)
        .map_err(|_| "Cannot publish managed executable attestation")?;
    Ok(())
}
fn directory(home: &Path) -> PathBuf {
    crate::unified::state_root(home).join("tailnet")
}
pub(crate) fn socket(home: &Path) -> PathBuf {
    directory(home).join("daemon.sock")
}
fn private_dir(home: &Path, name: &str, create: bool) -> Result<OwnedFd, String> {
    let root = open_operator_dir(&crate::unified::state_root(home))
        .map_err(|_| "Private Veyl state unavailable")?;
    if create {
        match fs::mkdirat(&root, name, Mode::from_raw_mode(0o700)) {
            Ok(()) => fs::fsync(&root).map_err(|_| "Cannot sync managed state")?,
            Err(rustix::io::Errno::EXIST) => (),
            Err(_) => return Err("Cannot create managed state".into()),
        }
    }
    let dir = open_operator_dir(&crate::unified::state_root(home).join(name))
        .map_err(|_| "Run veyl tailnet login first")?;
    let m = fs::fstat(&dir).map_err(|_| "Cannot inspect managed state")?;
    if m.st_uid != process::geteuid().as_raw() || m.st_mode & 0o7777 != 0o700 {
        return Err("Managed node requires owner-only state directory".into());
    }
    Ok(dir)
}
// Read the private key store through the verified directory handle.
fn read_state(dir: &OwnedFd, required: bool) -> Result<Option<Vec<u8>>, String> {
    const LIMIT: u64 = 8 * 1024 * 1024;
    let file = match fs::openat(
        dir,
        STATE,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(file) => file,
        Err(rustix::io::Errno::NOENT) if !required => return Ok(None),
        Err(_) => return Err("Managed Tailscale identity file unavailable or unsafe".into()),
    };
    let metadata = fs::fstat(&file).map_err(|_| "Cannot inspect managed identity")?;
    if FileType::from_raw_mode(metadata.st_mode) != FileType::RegularFile
        || metadata.st_uid != process::geteuid().as_raw()
        || metadata.st_mode & 0o7777 != 0o600
        || metadata.st_nlink != 1
    {
        return Err("Managed Tailscale identity requires a private, singly-linked file".into());
    }
    let mut bytes = Vec::new();
    File::from(file)
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read managed identity")?;
    if bytes.len() as u64 > LIMIT {
        return Err("Managed identity store exceeds the safety limit".into());
    }
    Ok(Some(bytes))
}

fn state_keys(bytes: &[u8]) -> Result<Map<String, Value>, String> {
    struct StateKeys;
    impl<'de> Visitor<'de> for StateKeys {
        type Value = Map<String, Value>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a Tailscale state object with unique keys")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut input: M) -> Result<Self::Value, M::Error> {
            let mut keys = Map::new();
            while let Some((key, value)) = input.next_entry()? {
                if keys.insert(key, value).is_some() {
                    return Err(de::Error::custom("duplicate Tailscale state key"));
                }
            }
            Ok(keys)
        }
    }
    let mut parser = serde_json::Deserializer::from_slice(bytes);
    parser
        .deserialize_map(StateKeys)
        .and_then(|keys| parser.end().map(|()| keys))
        .map_err(|_| "Unsupported managed Tailscale state format".into())
}

fn persisted_routes(keys: &Map<String, Value>) -> impl Iterator<Item = (&str, Option<Value>)> {
    keys.iter()
        .filter(|(key, _)| *key == "_serve" || key.starts_with("_serve/"))
        .map(|(key, value)| {
            let decoded = value
                .as_str()
                .and_then(|s| STANDARD.decode(s).ok())
                .and_then(|bytes| parse_unique_json(&bytes).ok());
            (key.as_str(), decoded)
        })
        .filter(|(_, doc)| {
            !doc.as_ref()
                .is_some_and(|doc| doc.is_null() || doc.as_object().is_some_and(Map::is_empty))
        })
}

// Adoption, login and the child may only read and reject persisted routes.
fn check_state(dir: &OwnedFd, required: bool) -> Result<(), String> {
    let Some(bytes) = read_state(dir, required)? else {
        return Ok(());
    };
    let keys = state_keys(&bytes)?;
    if required && !keys.get("_current-profile").is_some_and(Value::is_string) {
        return Err("No saved Tailscale profile to adopt".into());
    }
    if persisted_routes(&keys).next().is_some() {
        return Err(PERSISTED_SERVE.into());
    }
    Ok(())
}

fn only_entry(value: &Value) -> Option<(&str, &Value)> {
    let fields = value.as_object().filter(|fields| fields.len() == 1)?;
    fields
        .iter()
        .next()
        .map(|(name, value)| (name.as_str(), value))
}

fn foreground_funnel_session(session: &Value, hostname: Option<&str>) -> Option<()> {
    session.as_object().filter(|fields| fields.len() == 3)?;
    let (port, tcp) = only_entry(&session["TCP"])?;
    let (authority, web) = only_entry(&session["Web"])?;
    let (host, web_port) = authority.rsplit_once(':')?;
    if !matches!(port, "443" | "8443" | "10000")
        || web_port != port
        || *tcp != json!({"HTTPS": true})
        || !host.ends_with(".ts.net")
        || host.len() > 253
        || host.split('.').count() < 4
        || !host.split('.').all(valid_label)
        || hostname.is_some_and(|expected| expected != host)
        || session["AllowFunnel"] != json!({authority: true})
    {
        return None;
    }
    let proxy = web["Handlers"]["/"]["Proxy"].as_str()?;
    let local_port = proxy.strip_prefix("http://127.0.0.1:")?;
    if !local_port.bytes().all(|b| b.is_ascii_digit())
        || !local_port.parse::<u16>().is_ok_and(|p| p != 0)
        || *web != json!({"Handlers": {"/": {"Proxy": proxy}}})
    {
        return None;
    }
    Some(())
}

fn foreground_funnel(doc: &Value, hostname: Option<&str>) -> bool {
    let Some(("Foreground", sessions)) = only_entry(doc) else {
        return false;
    };
    sessions.as_object().is_some_and(|sessions| {
        !sessions.is_empty()
            && sessions
                .values()
                .all(|session| foreground_funnel_session(session, hostname).is_some())
    })
}

// The document was already parsed and checked for duplicate keys. Use token
// offsets to keep the original bytes outside the verified Serve values.
fn clear_serve_values(
    bytes: &[u8],
    count: usize,
    stale: &HashSet<&str>,
) -> Result<Vec<u8>, String> {
    let mut remaining = bytes
        .trim_ascii_start()
        .strip_prefix(b"{")
        .ok_or(PERSISTED_SERVE)?;
    let mut rewritten = Vec::with_capacity(bytes.len());
    let mut copied = 0;
    for _ in 0..count {
        let mut key_token = serde_json::Deserializer::from_slice(remaining).into_iter::<String>();
        let key = key_token
            .next()
            .and_then(Result::ok)
            .ok_or(PERSISTED_SERVE)?;
        let value_start = remaining[key_token.byte_offset()..]
            .trim_ascii_start()
            .strip_prefix(b":")
            .ok_or(PERSISTED_SERVE)?
            .trim_ascii_start();
        let mut value_token =
            serde_json::Deserializer::from_slice(value_start).into_iter::<IgnoredAny>();
        value_token
            .next()
            .and_then(Result::ok)
            .ok_or(PERSISTED_SERVE)?;
        remaining = &value_start[value_token.byte_offset()..];
        if stale.contains(key.as_str()) {
            rewritten.extend_from_slice(&bytes[copied..bytes.len() - value_start.len()]);
            rewritten.extend_from_slice(br#""e30=""#);
            copied = bytes.len() - remaining.len();
        }
        remaining = remaining
            .trim_ascii_start()
            .strip_prefix(b",")
            .unwrap_or(remaining);
    }
    rewritten.extend_from_slice(&bytes[copied..]);
    Ok(rewritten)
}

fn replace_state(dir: &OwnedFd, bytes: &[u8]) -> Result<(), String> {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|_| "Cannot generate managed state staging name")?;
    let stage = format!(".tailscaled-state-{:032x}", u128::from_le_bytes(nonce));
    let private = Mode::RUSR | Mode::WUSR;
    let mut file = File::from(
        fs::openat(
            dir,
            &stage,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            private,
        )
        .map_err(|_| "Cannot stage managed identity")?,
    );
    let result = (|| {
        fs::fchmod(&file, private).map_err(|_| "Cannot secure staged managed identity")?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Cannot sync staged managed identity")?;
        fs::renameat(dir, &stage, dir, STATE).map_err(|_| "Cannot replace managed identity")?;
        fs::fsync(dir).map_err(|_| "Managed identity replaced but directory sync failed")?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::unlinkat(dir, &stage, fs::AtFlags::empty());
    }
    result
}

// Tailscale's file store base64-encodes each StateKey value. The active
// profile value decodes to its preference key (profile-ID), while the Serve
// configuration uses _serve/ID. Require the registry to corroborate both.
fn active_serve_profile(keys: &Map<String, Value>) -> Option<String> {
    let current = STANDARD
        .decode(keys.get("_current-profile")?.as_str()?)
        .ok()?;
    let current = std::str::from_utf8(&current).ok()?;
    let id = current.strip_prefix("profile-")?;
    if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let prefs = STANDARD.decode(keys.get(current)?.as_str()?).ok()?;
    if !parse_unique_json(&prefs).ok()?.is_object() {
        return None;
    }
    let registry = STANDARD.decode(keys.get("_profiles")?.as_str()?).ok()?;
    let registry = parse_unique_json(&registry).ok()?;
    let profiles = registry.as_object()?;
    let profile = profiles.get(id)?;
    if profile["ID"].as_str() != Some(id) || profile["Key"].as_str() != Some(current) {
        return None;
    }
    if profiles.iter().any(|(other, profile)| {
        other != id
            && (profile["ID"].as_str() == Some(id) || profile["Key"].as_str() == Some(current))
    }) {
        return None;
    }
    Some(id.to_owned())
}

// Call only with the exclusive identity lease and after checking for a daemon.
fn recover_state(dir: &OwnedFd, home: &Path) -> Result<(), String> {
    let Some(bytes) = read_state(dir, false)? else {
        return Ok(());
    };
    let keys = state_keys(&bytes)?;
    let mut routes = persisted_routes(&keys).peekable();
    if routes.peek().is_none() {
        return Ok(());
    }
    let policy =
        PolicyFile::preview(&crate::unified::config_path(home)).map_err(|_| PERSISTED_SERVE)?;
    let hostname = policy
        .tailnet
        .as_ref()
        .filter(|t| t.managed_node)
        .map(|t| t.hostname.as_str())
        .ok_or(PERSISTED_SERVE)?;
    let profile = active_serve_profile(&keys);
    if profile.is_none()
        && (keys.contains_key("_current-profile") || keys.contains_key("_profiles"))
    {
        return Err(PERSISTED_SERVE.into());
    }
    let mut stale = HashSet::new();
    for (key, decoded) in routes {
        if (key != "_serve" && key.strip_prefix("_serve/") != profile.as_deref())
            || !decoded.is_some_and(|doc| foreground_funnel(&doc, Some(hostname)))
        {
            return Err(PERSISTED_SERVE.into());
        }
        stale.insert(key);
    }
    let rewritten = clear_serve_values(&bytes, keys.len(), &stale)?;
    replace_state(dir, &rewritten)?;
    eprintln!("Retired stale Veyl foreground Funnel state");
    Ok(())
}

fn daemon_uses(path: &Path) -> Result<bool, String> {
    let state_path = path.join(STATE);
    for entry in std::fs::read_dir("/proc").map_err(|_| "Cannot check identity users")? {
        let Ok(entry) = entry else { continue };
        let root = entry.path();
        if !root
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|pid| pid.parse::<u32>().is_ok())
            || !entry
                .metadata()
                .is_ok_and(|m| m.uid() == process::geteuid().as_raw())
            || std::fs::read(root.join("comm")).as_deref().ok() != Some(b"tailscaled\n")
        {
            continue;
        }
        let args = match std::fs::read(root.join("cmdline")) {
            Ok(args) => args,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                return Err(
                    "Cannot verify that another Tailscale process has released the identity".into(),
                );
            }
        };
        let mut args = args.split(|&b| b == 0);
        while let Some(arg) = args.next() {
            let location = arg
                .strip_prefix(b"--statedir=")
                .or_else(|| arg.strip_prefix(b"--state="))
                .or_else(|| {
                    matches!(arg, b"--state" | b"--statedir" | b"-state" | b"-statedir")
                        .then(|| args.next())
                        .flatten()
                })
                .or_else(|| arg.strip_prefix(b"-statedir="))
                .or_else(|| arg.strip_prefix(b"-state="));
            if let Some(location) = location {
                let supplied = Path::new(std::ffi::OsStr::from_bytes(location));
                let resolved = if supplied.is_absolute() {
                    supplied.to_path_buf()
                } else {
                    root.join("cwd").join(supplied)
                };
                if resolved == path
                    || resolved == state_path
                    || resolved
                        .canonicalize()
                        .is_ok_and(|p| p == path || p == state_path)
                {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

fn socket_live(path: &Path) -> Result<bool, String> {
    match path.symlink_metadata() {
        Ok(m) if m.file_type().is_socket() && m.uid() == process::geteuid().as_raw() => {
            match UnixStream::connect(path) {
                Ok(_) => Ok(true),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                    ) =>
                {
                    Ok(false)
                }
                Err(_) => Err("Cannot verify managed socket".into()),
            }
        }
        Ok(_) => Err("Unexpected object at managed socket path".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("Cannot inspect managed socket".into()),
    }
}
pub(crate) struct Node {
    child: Child,
    home: PathBuf,
    lock: OwnedFd,
}
impl Node {
    pub(crate) fn start(home: &Path, create: bool) -> Result<Self, String> {
        if process::geteuid().is_root() {
            return Err("Run managed Tailscale as ordinary user".into());
        }
        let _ = daemon_executable()?;
        let dir = private_dir(home, "tailnet", create)?;
        fs::flock(&dir, FlockOperation::NonBlockingLockExclusive)
            .map_err(|_| "Managed node already in use")?;
        let sock = socket(home);
        if socket_live(&sock)? || daemon_uses(&directory(home))? {
            return Err("Managed identity already in use; refusing replacement".into());
        }
        if create {
            check_state(&dir, false)?;
        } else {
            recover_state(&dir, home)?;
        }
        if sock.symlink_metadata().is_ok() {
            fs::unlinkat(&dir, "daemon.sock", fs::AtFlags::empty())
                .map_err(|_| "Cannot remove stale managed socket")?;
        }
        let exe = std::env::current_exe().map_err(|_| "Cannot resolve Veyl executable")?;
        // The daemon keeps the same file description locked until it exits,
        // including the interval between parent death and signal delivery.
        let child_lock = dir
            .try_clone()
            .map_err(|_| "Cannot retain managed daemon lock")?;
        let child = Command::new(exe)
            .arg("--managed-tailnet-child")
            .arg(std::process::id().to_string())
            .env("HOME", home)
            .stdin(Stdio::from(child_lock))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot launch managed Tailscale")?;
        let mut node = Self {
            child,
            home: home.to_owned(),
            lock: dir,
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if node
                .child
                .try_wait()
                .map_err(|_| "Cannot inspect managed daemon")?
                .is_some()
            {
                return Err("Managed daemon exited during startup".into());
            }
            if socket_live(&sock)? {
                return Ok(node);
            }
            if Instant::now() >= deadline {
                return Err("Managed LocalAPI startup timed out".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    pub(crate) fn plan(&self, port: u16) -> Result<Plan, String> {
        Plan::detect_dedicated(Some(socket(&self.home)), Some(port), true)
    }
}
impl Drop for Node {
    fn drop(&mut self) {
        if self.child.try_wait().is_ok_and(|status| status.is_none()) {
            if let Some(pid) = Pid::from_raw(self.child.id() as i32) {
                let _ = process::kill_process(pid, Signal::TERM);
            }
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline
                && self.child.try_wait().is_ok_and(|status| status.is_none())
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            if self.child.try_wait().is_ok_and(|status| status.is_none()) {
                let _ = self.child.kill();
            }
        }
        let _ = self.child.wait();
        let path = socket(&self.home);
        if path.symlink_metadata().is_ok() && socket_live(&path) == Ok(false) {
            let _ = fs::unlinkat(&self.lock, "daemon.sock", fs::AtFlags::empty());
        }
    }
}

fn daemon_executable() -> Result<PathBuf, String> {
    #[cfg(feature = "test-hooks")]
    if let Some(path) = std::env::var_os("VEYL_TEST_MANAGED_TAILSCALED") {
        return Ok(path.into());
    }
    binary("/usr/bin/tailscaled")
}
// Kernel parent-death signal survives exec; check parent again after arming.
pub(crate) fn child(args: &[OsString]) -> Result<(), String> {
    if args.len() != 1 || process::geteuid().is_root() {
        return Err("Invalid managed launch".into());
    }
    let parent = args[0]
        .to_str()
        .and_then(|v| v.parse::<i32>().ok())
        .and_then(Pid::from_raw)
        .ok_or("Invalid parent")?;
    if process::getppid() != Some(parent) {
        return Err("Managed node parent changed".into());
    }
    process::set_parent_process_death_signal(Some(Signal::KILL))
        .map_err(|_| "Cannot arm parent-death signal")?;
    if process::getppid() != Some(parent) {
        return Err("Managed node parent changed".into());
    }
    let home = crate::unified::home_dir()?;
    let dir = private_dir(&home, "tailnet", false)?;
    let expected = fs::fstat(&dir).map_err(|_| "Cannot check managed state identity")?;
    let actual = fs::fstat(std::io::stdin()).map_err(|_| "Missing managed identity lease")?;
    if (expected.st_dev, expected.st_ino) != (actual.st_dev, actual.st_ino) {
        return Err("Managed identity lease differs from selected state".into());
    }
    fs::flock(std::io::stdin(), FlockOperation::NonBlockingLockExclusive)
        .map_err(|_| "Managed identity lease is unavailable")?;
    check_state(&dir, false)?;
    let error = Command::new(daemon_executable()?)
        .env_clear()
        .env("HOME", &home)
        .env("PATH", "/usr/bin:/bin")
        .arg("--tun=userspace-networking")
        .arg("--port=0")
        .arg(format!("--statedir={}", directory(&home).display()))
        .arg(format!("--socket={}", socket(&home).display()))
        .exec();
    Err(format!("Managed Tailscale exec failed: {error}"))
}
fn adopt_preview(home: &Path) -> Result<(), String> {
    let path = crate::unified::state_root(home);
    let root = open_operator_dir(&path).map_err(|_| "Private Veyl state unavailable")?;
    let preview = path.join("tailnet-preview");
    let dir = private_dir(home, "tailnet-preview", false)
        .map_err(|_| "Private preview identity unavailable")?;
    fs::flock(&dir, FlockOperation::NonBlockingLockExclusive)
        .map_err(|_| "Preview identity is already in use")?;
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", process::geteuid().as_raw())));
    let preview_socket = runtime_dir.join("veyl-tailnet-preview.sock");
    if daemon_uses(&preview)? || socket_live(&preview_socket)? {
        return Err("Stop the independent preview daemon before adopting its identity".into());
    }
    check_state(&dir, true)?;
    fs::renameat_with(
        &root,
        "tailnet-preview",
        &root,
        "tailnet",
        RenameFlags::NOREPLACE,
    )
    .map_err(|_| "Cannot move preview identity into an unoccupied managed directory")?;
    fs::fsync(&root).map_err(
        |_| "Identity moved but directory sync failed; inspect the state before retrying",
    )?;
    println!("Moved the existing preview identity into Veyl's managed directory.");
    println!("Use the existing preview hostname when migrating the OAuth issuer.");
    Ok(())
}

fn valid_label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub(crate) fn run(args: &[OsString]) -> Result<(), String> {
    const HELP: &str = "Usage: veyl tailnet login [--hostname LABEL] [--public-port 443|8443|10000]\n       veyl tailnet adopt-preview --yes\nStop the gateway before changing its isolated Tailnet identity.";
    if args == ["--help"] || args == ["login", "--help"] {
        println!("{HELP}");
        return Ok(());
    }
    let Some(action) = args.first().and_then(|arg| arg.to_str()) else {
        return Err(HELP.into());
    };
    let adopt = args == ["adopt-preview", "--yes"];
    let (mut hostname, mut port) = (None, None);
    if !adopt {
        if action != "login" {
            return Err(HELP.into());
        }
        let mut rest = args[1..].iter();
        while let Some(option) = rest.next() {
            let value = rest.next().and_then(|s| s.to_str()).ok_or(HELP)?;
            match option.to_str() {
                Some("--hostname") if hostname.is_none() && valid_label(value) => {
                    hostname = Some(value)
                }
                Some("--public-port") if port.is_none() => {
                    port = Some(
                        value
                            .parse::<u16>()
                            .ok()
                            .filter(|p| matches!(p, 443 | 8443 | 10000))
                            .ok_or(HELP)?,
                    );
                }
                _ => return Err(HELP.into()),
            }
        }
    }
    let home = crate::unified::home_dir()?;
    if process::geteuid().is_root() {
        return Err("Run as ordinary gateway user".into());
    }
    if crate::unified::is_serve_live(&home)? || crate::service_cli::veyl_unit_is_active(&home)? {
        return Err("Stop Veyl before changing its managed node".into());
    }
    let _ = crate::unified::ensure_minimal_empty_registry(&home)?;
    let _lock = crate::unified::acquire_serve_lock(&home)?;
    if adopt {
        return adopt_preview(&home);
    }
    let saved = crate::http::operator::PolicyFile::preview(&crate::unified::config_path(&home))?;
    let saved_tailnet = saved.tailnet.as_ref().filter(|t| t.managed_node);
    let label = hostname
        .or_else(|| saved_tailnet.and_then(|t| t.hostname.split('.').next()))
        .unwrap_or("veyl");
    let port = port
        .or_else(|| saved_tailnet.map(|t| t.mcp_https_port))
        .unwrap_or(443);
    let node = Node::start(&home, true)?;
    let status = Command::new(binary("/usr/bin/tailscale")?)
        .env_clear()
        .env("HOME", &home)
        .env("PATH", "/usr/bin:/bin")
        .arg(format!("--socket={}", socket(&home).display()))
        .args([
            "up",
            "--hostname",
            label,
            "--accept-dns=false",
            "--accept-routes=false",
            "--netfilter-mode=off",
        ])
        .status()
        .map_err(|_| "Cannot start Tailscale login")?;
    if !status.success() {
        return Err("Tailscale login failed".into());
    }
    let plan = node.plan(port)?;
    println!("MANAGED_MCP_URL={}/mcp", plan.origin());
    if saved.oauth.is_some() && saved.tailnet.is_some() {
        println!(
            "Node saved. Use veyl up for the saved issuer or explicitly migrate the issuer while stopped."
        );
    } else {
        println!("Node saved. Run veyl up --managed-tailnet --public-port {port}");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use mcp_gateway::security::linux_fs::publish_new;
    use std::{
        ffi::OsStr,
        fs as stdfs,
        os::unix::fs::{DirBuilderExt, PermissionsExt},
    };

    const HOST: &str = "node.fixture.ts.net";

    fn session(port: u16) -> Value {
        let authority = format!("{HOST}:{port}");
        json!({
            "TCP": {port.to_string(): {"HTTPS": true}},
            "Web": {authority.clone(): {"Handlers": {"/": {"Proxy": "http://127.0.0.1:7331"}}}},
            "AllowFunnel": {authority: true}
        })
    }

    struct TestHome(PathBuf);

    impl TestHome {
        fn new() -> Self {
            let home = std::env::temp_dir().join(format!(
                "veyl-managed-state-{}",
                crate::http::operator::revision().unwrap()
            ));
            stdfs::DirBuilder::new().mode(0o700).create(&home).unwrap();
            let fixture = Self(home);
            stdfs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(directory(&fixture.0))
                .unwrap();
            let root = open_operator_dir(&crate::unified::state_root(&fixture.0)).unwrap();
            let config = json!({"clients": [], "policy_version": 4, "default_mode": "standard", "tailscale_serve": {
                "hostname": HOST, "mcp_https_port": 443, "admin_https_port": 9443,
                "foreground_oauth_443": true, "managed_node": true
            }});
            publish_new(
                &root,
                OsStr::new("clients.json"),
                config.to_string().as_bytes(),
            )
            .unwrap();
            let policy = PolicyFile::preview(&crate::unified::config_path(&fixture.0)).unwrap();
            assert_eq!(policy.tailnet.unwrap().hostname, HOST);
            fixture
        }

        fn locked_dir(&self) -> OwnedFd {
            let dir = private_dir(&self.0, "tailnet", false).unwrap();
            fs::flock(&dir, FlockOperation::NonBlockingLockExclusive).unwrap();
            dir
        }
    }

    impl Drop for TestHome {
        fn drop(&mut self) {
            let _ = stdfs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn labels() {
        for s in ["veyl", "veyl-2", "x"] {
            assert!(valid_label(s));
        }
        for s in ["", "-a", "a-", "A", "a.b", "a/b"] {
            assert!(!valid_label(s));
        }
    }
    #[test]
    fn reject_other_objects() {
        assert!(socket_live(Path::new("/dev/null")).is_err());
    }

    #[test]
    fn retired_serve_preserves_unrelated_state_bytes_and_private_mode() {
        let home = TestHome::new();
        let dir = home.locked_dir();
        let stale = STANDARD.encode(
            json!({"Foreground": {"one": session(443), "two": session(8443), "three": session(10000)}})
                .to_string(),
        );
        let current = STANDARD.encode("profile-5da0");
        let profiles =
            STANDARD.encode(json!({"5da0": {"ID": "5da0", "Key": "profile-5da0"}}).to_string());
        let original = format!(
            r#"{{ "_current-profile": "{current}", "_profiles": "{profiles}", "profile-5da0": "e30=", "_ser\u0076e": "{stale}",
    "_serve/foreign": "bnVsbA==", "opaque": "\u0041,/}}",
    "_serve/5da0": "{stale}", "extra": [false, {{"x": 2.50}}] }}
"#
        );
        publish_new(&dir, OsStr::new(STATE), original.as_bytes()).unwrap();
        let path = directory(&home.0).join(STATE);
        let inode = path.metadata().unwrap().ino();

        assert_eq!(check_state(&dir, true).unwrap_err(), PERSISTED_SERVE);
        assert_eq!(check_state(&dir, false).unwrap_err(), PERSISTED_SERVE);
        recover_state(&dir, &home.0).unwrap();
        assert_eq!(
            stdfs::read(&path).unwrap(),
            original.replace(&stale, "e30=").as_bytes()
        );
        let meta = path.metadata().unwrap();
        assert_ne!(meta.ino(), inode);
        assert_eq!(meta.permissions().mode() & 0o7777, 0o600);
        assert_eq!(meta.nlink(), 1);
        check_state(&dir, false).unwrap();
        recover_state(&dir, &home.0).unwrap();
        assert_eq!(path.metadata().unwrap().ino(), meta.ino());
    }

    #[test]
    fn foreground_funnel_requires_exact_route_shape() {
        let session = session(443);
        let active = json!({"Foreground": {"one": session}});
        assert!(foreground_funnel(&active, Some(HOST)));
        assert!(!foreground_funnel(&active, Some("other.fixture.ts.net")));
        for config in [
            json!({"Foreground": {}}),
            json!({"Foreground": {"one": session}, "Web": {}}),
            json!({"Foreground": {"one": session}, "Services": {}}),
            json!({"Foreground": {"one": session, "two": {"TCP": {}}}}),
            session.clone(),
        ] {
            assert!(!foreground_funnel(&config, None), "{config}");
        }
        for proxy in [
            "http://localhost:7331",
            "http://192.0.2.1:7331",
            "http://127.0.0.1:0",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:7331/",
            "http://127.0.0.1:+7331",
        ] {
            let mut invalid = active.clone();
            invalid["Foreground"]["one"]["Web"][format!("{HOST}:443")]["Handlers"]["/"]["Proxy"] =
                json!(proxy);
            assert!(!foreground_funnel(&invalid, None), "{proxy}");
        }
    }

    #[test]
    fn scoped_recovery_requires_real_current_profile_registry() {
        let home = TestHome::new();
        let dir = home.locked_dir();
        let path = directory(&home.0).join(STATE);
        let owned = STANDARD.encode(json!({"Foreground": {"one": session(443)}}).to_string());
        let valid_profiles = json!({"5da0": {"ID": "5da0", "Key": "profile-5da0"}});
        let valid = json!({"_current-profile": STANDARD.encode("profile-5da0"),
            "_profiles": STANDARD.encode(valid_profiles.to_string()),
            "profile-5da0": "e30=", "_serve/5da0": owned});
        let mut bad = Vec::new();
        for current in [
            json!("5da0"),
            json!("profile-5da0"),
            json!("invalid!"),
            json!(STANDARD.encode("profile-dead")),
            json!(STANDARD.encode("profile-../5da0")),
        ] {
            let mut fixture = valid.clone();
            fixture["_current-profile"] = current;
            bad.push(fixture);
        }
        for profiles in [
            json!({}),
            json!({"5da0": {"ID": "dead", "Key": "profile-5da0"}}),
            json!({"5da0": {"ID": "5da0", "Key": "profile-dead"}}),
            json!({"5da0": {"ID": "5da0", "Key": "profile-5da0"},
                "dead": {"ID": "dead", "Key": "profile-5da0"}}),
        ] {
            let mut fixture = valid.clone();
            fixture["_profiles"] = json!(STANDARD.encode(profiles.to_string()));
            bad.push(fixture);
        }
        let mut missing = valid.clone();
        missing.as_object_mut().unwrap().remove("profile-5da0");
        bad.push(missing);
        let mut malformed_prefs = valid.clone();
        malformed_prefs["profile-5da0"] = json!("AAEC/w==");
        bad.push(malformed_prefs);
        let mut duplicate = valid.clone();
        duplicate["_profiles"] = json!(STANDARD.encode(br#"{"5da0":{"ID":"5da0","Key":"profile-5da0"},"5da0":{"ID":"5da0","Key":"profile-5da0"}}"#));
        bad.push(duplicate);
        for fixture in bad {
            let before = fixture.to_string();
            stdfs::write(&path, &before).unwrap();
            stdfs::set_permissions(&path, stdfs::Permissions::from_mode(0o600)).unwrap();
            let inode = path.metadata().unwrap().ino();
            assert_eq!(recover_state(&dir, &home.0).unwrap_err(), PERSISTED_SERVE);
            assert_eq!(stdfs::read_to_string(&path).unwrap(), before);
            assert_eq!(path.metadata().unwrap().ino(), inode);
        }
        stdfs::write(&path, valid.to_string()).unwrap();
        recover_state(&dir, &home.0).unwrap();
        let mut expected = valid;
        expected["_serve/5da0"] = json!("e30=");
        assert_eq!(
            serde_json::from_slice::<Value>(&stdfs::read(&path).unwrap()).unwrap(),
            expected
        );
    }

    #[test]
    fn foreign_or_ambiguous_serve_blocks_all_recovery() {
        let home = TestHome::new();
        let dir = home.locked_dir();
        let path = directory(&home.0).join(STATE);
        let owned = STANDARD.encode(json!({"Foreground": {"one": session(443)}}).to_string());
        let duplicate = STANDARD.encode(br#"{"Foreground":{"unknown":{}},"Foreground":{}}"#);
        for (key, foreign) in [
            ("_serve/other", owned.clone()),
            ("_serve/5da0", duplicate),
            ("_serve/5da0", "invalid base64".into()),
        ] {
            let before =
                json!({"_current-profile": STANDARD.encode("profile-5da0"), "_profiles": STANDARD.encode(json!({"5da0":{"ID":"5da0","Key":"profile-5da0"}}).to_string()), "profile-5da0":"e30=", "_serve": owned, key: foreign}).to_string();
            stdfs::write(&path, &before).unwrap();
            stdfs::set_permissions(&path, stdfs::Permissions::from_mode(0o600)).unwrap();
            let inode = path.metadata().unwrap().ino();
            assert_eq!(recover_state(&dir, &home.0).unwrap_err(), PERSISTED_SERVE);
            assert_eq!(stdfs::read_to_string(&path).unwrap(), before);
            assert_eq!(path.metadata().unwrap().ino(), inode);
        }
    }

    #[test]
    fn legacy_route_recovery_rejects_malformed_profile_metadata() {
        let home = TestHome::new();
        let dir = home.locked_dir();
        let path = directory(&home.0).join(STATE);
        let stale = STANDARD.encode(json!({"Foreground": {"one": session(443)}}).to_string());
        let fixture = json!({"_serve": stale, "_current-profile": "malformed!"});
        let before = fixture.to_string();
        publish_new(&dir, OsStr::new(STATE), before.as_bytes()).unwrap();
        let inode = path.metadata().unwrap().ino();
        assert_eq!(recover_state(&dir, &home.0).unwrap_err(), PERSISTED_SERVE);
        assert_eq!(stdfs::read_to_string(&path).unwrap(), before);
        assert_eq!(path.metadata().unwrap().ino(), inode);

        stdfs::write(&path, json!({"_serve": stale}).to_string()).unwrap();
        recover_state(&dir, &home.0).unwrap();
        assert_eq!(
            stdfs::read_to_string(&path).unwrap(),
            r#"{"_serve":"e30="}"#
        );
    }
}
