//! Explicit external SSH workspace. OpenSSH owns authentication;
//! the remote helper owns descriptor-anchored filesystem admission.
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fd::{AsFd, OwnedFd},
    fs::{self, FileType, Mode, OFlags, ResolveFlags},
    process::geteuid,
};
use serde::{Deserialize, Serialize};

#[path = "ssh_project/catalog.rs"]
pub(crate) mod catalog;
#[path = "ssh_project/job.rs"]
mod job;
#[path = "ssh_project/mutation.rs"]
mod mutation;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufRead, Read, Write},
    os::unix::process::CommandExt,
    path::{Component, Path},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const MAX_FILE: usize = 65_536;
const MAX_REQUEST: usize = 4096;
const MAX_MUTATION_REQUEST: usize = 12 * MAX_FILE + MAX_REQUEST;
const MAX_REPLY: usize = 6 * MAX_FILE + 1024;
const DEADLINE: Duration = Duration::from_secs(15);
const HELP: &str = "usage: veyl ssh-project read|list|stat|mutate --project FILE --path RELATIVE\n       veyl ssh-project mcp|job --project FILE\n       veyl ssh-project serve --workspace ABSOLUTE [--write-audit ABSOLUTE] (remote helper)\n       veyl ssh-project serve-jobs --workspace ABSOLUTE --policy ABSOLUTE --client ID (remote helper)";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    host: String,
    user: String,
    port: u16,
    identity_file: String,
    known_hosts_file: String,
    remote_veyl: String,
    workspace: String,
    #[serde(default)]
    inspect: bool,
    #[serde(default)]
    write_audit: Option<String>,
    #[serde(default)]
    jobs: Option<job::Endpoint>,
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    #[default]
    Read,
    List,
    Stat,
    Modify,
}

impl Operation {
    fn is_read(&self) -> bool {
        *self == Self::Read
    }

    fn accepts(self, path: &str) -> bool {
        relative(path) || (matches!(self, Self::List | Self::Stat) && path == ".")
    }

    fn tool(self) -> (&'static str, &'static str) {
        match self {
            Self::Read => (
                "read_file",
                "Read UTF-8 file within the explicitly configured remote SSH workspace",
            ),
            Self::List => (
                "list_directory",
                "List up to 128 approved entries in a remote SSH directory",
            ),
            Self::Stat => (
                "get_file_info",
                "Inspect type and size within the remote SSH workspace",
            ),
            Self::Modify => (
                "mutate",
                "Apply an explicitly authorized atomic remote text mutation",
            ),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    #[serde(default, skip_serializing_if = "Operation::is_read")]
    operation: Operation,
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mutation: Option<crate::tools::ssh_mutation::Request>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Metadata {
    File { bytes: u64 },
    Directory,
}

impl Metadata {
    fn checked(fd: impl AsFd) -> Result<Self, String> {
        let stat = fs::fstat(fd).map_err(|_| "Remote entry metadata unavailable")?;
        if stat.st_uid != geteuid().as_raw() || stat.st_mode & 0o022 != 0 {
            return Err("Remote entry owner or permissions rejected".into());
        }
        match FileType::from_raw_mode(stat.st_mode) {
            FileType::Directory => Ok(Self::Directory),
            FileType::RegularFile if stat.st_nlink == 1 => Ok(Self::File {
                bytes: u64::try_from(stat.st_size).map_err(|_| "Invalid remote file size")?,
            }),
            _ => Err("Remote entry type or links rejected".into()),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    metadata: Metadata,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Listing {
    entries: Vec<Entry>,
    truncated: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
enum Reply {
    Ok { text: String },
    Directory { listing: Listing },
    Metadata { metadata: Metadata },
    Updated { sha256: String },
    Error { message: String },
}

const MAX_ENTRIES: usize = 128;
const MAX_SCAN: usize = 4096;
const CONFINED: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS)
    .union(ResolveFlags::NO_XDEV);

fn absolute(value: &str) -> bool {
    // Keep SSH option token expansion and remote shell parsing out of the
    // configuration grammar. No whitespace, percent, tilde or shell syntax.
    value.len() <= 1024
        && value.starts_with('/')
        && value != "/"
        && value.split('/').skip(1).all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        })
}

fn relative(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 2048
        && !value.chars().any(char::is_control)
        && value
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && Path::new(value)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

fn checked_file(file: &File, max: usize) -> Result<(), String> {
    let stat = fs::fstat(file).map_err(|_| "File metadata unavailable")?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_nlink != 1
        || stat.st_uid != geteuid().as_raw()
        || stat.st_mode & 0o022 != 0
        || stat.st_size < 0
        || stat.st_size as u64 > max as u64
    {
        return Err("File ownership, type, links, permissions or size rejected".into());
    }
    Ok(())
}

fn load_project(path: &str) -> Result<Project, String> {
    if !absolute(path) || geteuid().as_raw() == 0 {
        return Err("Explicit absolute private project file and ordinary user required".into());
    }
    let fd = fs::openat2(
        fs::CWD,
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    )
    .map_err(|_| "Project file unavailable")?;
    let file = File::from(fd);
    checked_file(&file, MAX_REQUEST)?;
    if fs::fstat(&file)
        .map_err(|_| "Project metadata unavailable")?
        .st_mode
        & 0o077
        != 0
    {
        return Err("Project file must be private (0600)".into());
    }
    let mut bytes = Vec::new();
    file.take((MAX_REQUEST + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Project file unreadable")?;
    if bytes.len() > MAX_REQUEST {
        return Err("Project file too large".into());
    }
    let project: Project = serde_json::from_slice(&bytes).map_err(|_| "Invalid SSH project")?;
    project.validate()?;
    Ok(project)
}

fn open_workspace(root: &str) -> Result<OwnedFd, String> {
    if geteuid().as_raw() == 0 || !absolute(root) {
        return Err("Invalid ordinary-user workspace".into());
    }
    let root = fs::openat2(
        fs::CWD,
        root,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    )
    .map_err(|_| "Remote workspace unavailable")?;
    Metadata::checked(&root)?;
    Ok(root)
}

fn scoped_open(root: impl AsFd, path: &str, flags: OFlags) -> Result<OwnedFd, String> {
    fs::openat2(root, path, flags | OFlags::CLOEXEC, Mode::empty(), CONFINED)
        .map_err(|_| "Remote entry unavailable or outside scope".into())
}

fn read_workspace(root: &OwnedFd, path: &str) -> Result<String, String> {
    let fd = scoped_open(root, path, OFlags::RDONLY | OFlags::NONBLOCK)?;
    let file = File::from(fd);
    checked_file(&file, MAX_FILE)?;
    let mut bytes = Vec::new();
    file.take((MAX_FILE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Remote file unreadable")?;
    if bytes.len() > MAX_FILE {
        return Err("Remote file too large".into());
    }
    String::from_utf8(bytes).map_err(|_| "Remote file is not UTF-8".into())
}

fn entry_name(name: &str) -> bool {
    name.len() <= 255 && !name.contains('/') && relative(name)
}

fn list_workspace(root: &OwnedFd, path: &str) -> Result<Listing, String> {
    let dir = scoped_open(
        root,
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NONBLOCK,
    )?;
    Metadata::checked(&dir)?;
    let mut listing = Listing {
        entries: Vec::new(),
        truncated: false,
    };
    for (index, entry) in fs::Dir::read_from(&dir)
        .map_err(|_| "Remote directory unreadable")?
        .enumerate()
    {
        if index >= MAX_SCAN {
            listing.truncated = true;
            break;
        }
        let entry = entry.map_err(|_| "Remote directory entry unreadable")?;
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        if !entry_name(name) {
            continue;
        }
        let Ok(fd) = scoped_open(&dir, name, OFlags::PATH) else {
            continue;
        };
        let Ok(metadata) = Metadata::checked(fd) else {
            continue;
        };
        if listing.entries.len() == MAX_ENTRIES {
            listing.truncated = true;
            break;
        }
        listing.entries.push(Entry {
            name: name.to_owned(),
            metadata,
        });
    }
    listing.entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(listing)
}

fn serve_request(root: &str, write_audit: Option<&str>, request: Request) -> Result<Reply, String> {
    if !request.operation.accepts(&request.path) {
        return Err("Invalid relative remote path".into());
    }
    if request.operation == Operation::Modify {
        let audit = write_audit.ok_or("Remote helper has no explicit write authority")?;
        let content = request.mutation.ok_or("Expected exact remote mutation")?;
        let sha256 = mutation::apply(root, audit, &request.path, content)?;
        return Ok(Reply::Updated { sha256 });
    }
    if request.mutation.is_some() {
        return Err("Unexpected remote mutation content".into());
    }
    let root = open_workspace(root)?;
    match request.operation {
        Operation::Read => read_workspace(&root, &request.path).map(|text| Reply::Ok { text }),
        Operation::List => {
            list_workspace(&root, &request.path).map(|listing| Reply::Directory { listing })
        }
        Operation::Stat => {
            let fd = scoped_open(&root, &request.path, OFlags::PATH)?;
            Metadata::checked(fd).map(|metadata| Reply::Metadata { metadata })
        }
        Operation::Modify => Err("Remote mutation admission unavailable".into()),
    }
}

fn serve(root: &str, write_audit: Option<&str>) -> Result<(), String> {
    let limit = if write_audit.is_some() {
        MAX_MUTATION_REQUEST
    } else {
        MAX_REQUEST
    };
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take((limit + 1) as u64)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| "Remote request unreadable")?;
    if bytes.len() > limit || !bytes.ends_with(b"\n") {
        return Err("Invalid bounded remote request".into());
    }
    let request: Request = serde_json::from_slice(&bytes).map_err(|_| "Invalid remote request")?;
    let reply = match serve_request(root, write_audit, request) {
        Ok(reply) => reply,
        Err(message) => Reply::Error { message },
    };
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &reply).map_err(|_| "Remote reply unavailable")?;
    out.write_all(b"\n")
        .and_then(|_| out.flush())
        .map_err(|_| "Remote reply unavailable".into())
}

struct Connection(Child);

impl Drop for Connection {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn wait(fd: impl AsFd, flags: PollFlags, deadline: Instant) -> io::Result<()> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    let timeout = Timespec {
        tv_sec: left.as_secs() as i64,
        tv_nsec: i64::from(left.subsec_nanos()),
    };
    if poll(&mut [PollFd::new(&fd, flags)], Some(&timeout))? == 0 {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(())
}

fn nonblocking(fd: impl AsFd) -> io::Result<()> {
    fs::fcntl_setfl(&fd, fs::fcntl_getfl(&fd)? | OFlags::NONBLOCK)?;
    Ok(())
}

impl Project {
    fn validate(&self) -> Result<(), String> {
        if self.port == 0
            || self.host.is_empty()
            || self.host.len() > 253
            || !self.host.as_bytes()[0].is_ascii_alphanumeric()
            || !self
                .host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            || self.user.is_empty()
            || self.user.len() > 64
            || !self.user.as_bytes()[0].is_ascii_alphabetic()
            || !self
                .user
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || !absolute(&self.identity_file)
            || !absolute(&self.known_hosts_file)
            || !absolute(&self.remote_veyl)
            || !absolute(&self.workspace)
            || self
                .write_audit
                .as_deref()
                .is_some_and(|path| !absolute(path))
        {
            return Err("Invalid explicit SSH host, user, port or path".into());
        }
        if let Some(jobs) = &self.jobs {
            jobs.validate(self)?;
        }
        Ok(())
    }

    fn operations(&self) -> &[Operation] {
        if self.inspect {
            &[Operation::Read, Operation::List, Operation::Stat]
        } else {
            &[Operation::Read]
        }
    }

    fn call(&self, operation: Operation, path: &str) -> Result<String, String> {
        if !self.operations().contains(&operation) {
            return Err("Remote inspection requires explicit project opt-in".into());
        }
        if !operation.accepts(path) {
            return Err("Invalid relative remote path".into());
        }
        self.exchange(
            Request {
                operation,
                path: path.to_owned(),
                mutation: None,
            },
            &self.identity_file,
        )
        .map_err(|_| "SSH connection, authentication, deadline or response failed".to_owned())?
    }

    fn mutate(
        &self,
        path: &str,
        mutation: crate::tools::ssh_mutation::Request,
    ) -> Result<String, String> {
        self.mutate_using(path, mutation, &self.identity_file)
    }

    fn mutate_using(
        &self,
        path: &str,
        mutation: crate::tools::ssh_mutation::Request,
        identity_file: &str,
    ) -> Result<String, String> {
        if self.write_audit.is_none() || !Operation::Modify.accepts(path) {
            return Err("Expected an explicitly writable project and relative file path".into());
        }
        mutation.validate()?;
        self.exchange(
            Request {
                operation: Operation::Modify,
                path: path.into(),
                mutation: Some(mutation),
            },
            identity_file,
        )
        .map_err(|_| {
            "SSH mutation outcome uncertain; inspect remote file before retrying".to_owned()
        })?
    }

    fn exchange(
        &self,
        request: Request,
        identity_file: &str,
    ) -> io::Result<Result<String, String>> {
        let operation = request.operation;
        let mut payload = serde_json::to_vec(&request)?;
        payload.push(b'\n');
        let limit = if operation == Operation::Modify {
            MAX_MUTATION_REQUEST
        } else {
            MAX_REQUEST
        };
        if payload.len() > limit {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut command = format!(
            "{} ssh-project serve --workspace {}",
            self.remote_veyl, self.workspace
        );
        if operation == Operation::Modify {
            let audit = self
                .write_audit
                .as_deref()
                .ok_or(io::ErrorKind::PermissionDenied)?;
            command.push_str(" --write-audit ");
            command.push_str(audit);
        }
        let bytes = self.exchange_wire(&payload, &command, identity_file)?;
        match (operation, serde_json::from_slice::<Reply>(&bytes)?) {
            (Operation::Read, Reply::Ok { text }) if text.len() <= MAX_FILE => Ok(Ok(text)),
            (Operation::Stat, Reply::Metadata { metadata }) => {
                Ok(Ok(serde_json::to_string(&metadata)?))
            }
            (Operation::List, Reply::Directory { listing })
                if listing.entries.len() <= MAX_ENTRIES
                    && listing.entries.iter().all(|entry| entry_name(&entry.name))
                    && listing
                        .entries
                        .windows(2)
                        .all(|pair| pair[0].name < pair[1].name) =>
            {
                Ok(Ok(serde_json::to_string(&listing)?))
            }
            (Operation::Modify, Reply::Updated { sha256 })
                if crate::tools::ssh_mutation::valid_hash(&sha256) =>
            {
                Ok(Ok(json!({"sha256": sha256}).to_string()))
            }
            (_, Reply::Error { message }) if message.len() <= 256 => Ok(Err(message)),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }

    fn exchange_wire(
        &self,
        payload: &[u8],
        command: &str,
        identity_file: &str,
    ) -> io::Result<Vec<u8>> {
        let deadline = Instant::now() + DEADLINE;
        let mut connection = Connection(
            Command::new("/usr/bin/ssh")
                .args([
                    "-F",
                    "/dev/null",
                    "-T",
                    "-o",
                    "BatchMode=yes",
                    "-o",
                    "StrictHostKeyChecking=yes",
                    "-o",
                    "GlobalKnownHostsFile=/dev/null",
                    "-o",
                    "UpdateHostKeys=no",
                    "-o",
                    "VerifyHostKeyDNS=no",
                    "-o",
                    "IdentitiesOnly=yes",
                    "-o",
                    "IdentityAgent=none",
                    "-o",
                    "PreferredAuthentications=publickey",
                    "-o",
                    "PasswordAuthentication=no",
                    "-o",
                    "KbdInteractiveAuthentication=no",
                    "-o",
                    "ClearAllForwardings=yes",
                    "-o",
                    "ForwardAgent=no",
                    "-o",
                    "ForwardX11=no",
                    "-o",
                    "ControlMaster=no",
                    "-o",
                    "ControlPath=none",
                    "-o",
                    "ProxyCommand=none",
                    "-o",
                    "ProxyJump=none",
                    "-o",
                    "PermitLocalCommand=no",
                    "-o",
                    "ConnectTimeout=5",
                    "-o",
                    "ConnectionAttempts=1",
                    "-o",
                    "ServerAliveInterval=5",
                    "-o",
                    "ServerAliveCountMax=1",
                ])
                .arg("-o")
                .arg(format!("UserKnownHostsFile={}", self.known_hosts_file))
                .arg("-i")
                .arg(identity_file)
                .arg("-p")
                .arg(self.port.to_string())
                .arg("-l")
                .arg(&self.user)
                .arg("--")
                .arg(&self.host)
                // All components were validated by absolute(); never interpolate
                // a caller-supplied file path into the remote command.
                .arg(command)
                .env_clear()
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .process_group(0)
                .spawn()?,
        );
        let mut input = connection.0.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut output = connection
            .0
            .stdout
            .take()
            .ok_or(io::ErrorKind::BrokenPipe)?;
        nonblocking(&input)?;
        nonblocking(&output)?;
        let mut remaining = payload;
        while !remaining.is_empty() {
            wait(&input, PollFlags::OUT, deadline)?;
            match input.write(remaining) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => remaining = &remaining[n..],
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
        }
        drop(input);
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            wait(&output, PollFlags::IN, deadline)?;
            match output.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) if bytes.len() + n <= MAX_REPLY => bytes.extend_from_slice(&buffer[..n]),
                Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
        }
        loop {
            if let Some(status) = connection.0.try_wait()? {
                if !status.success() {
                    return Err(io::ErrorKind::ConnectionAborted.into());
                }
                break;
            }
            if Instant::now() >= deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(bytes)
    }

    fn mcp(&self) -> Result<(), String> {
        let mut session = mcp_gateway::core::protocol::Session::new(
            "veyl-ssh-project",
            env!("CARGO_PKG_VERSION"),
        );
        crate::transport::run_dispatch(io::stdin().lock(), io::stdout().lock(), |message| {
            session.dispatch(
                message,
                || self.operations().iter().map(|operation| {
                    let (name, description) = operation.tool();
                    json!({
                        "name": name, "description": description,
                        "inputSchema": {"type": "object", "properties": {"path": {"type": "string"}},
                            "required": ["path"], "additionalProperties": false}
                    })
                }).collect(),
                |name, args| {
                    let operation = self.operations().iter().copied()
                        .find(|operation| operation.tool().0 == name)?;
                    let result = args.and_then(Value::as_object).filter(|args| args.len() == 1)
                        .and_then(|args| args.get("path")).and_then(Value::as_str)
                        .ok_or("Exact relative path required".to_owned())
                        .and_then(|path| self.call(operation, path));
                    Some(match result {
                        Ok(text) => mcp_gateway::core::tools::tool_text(false, &text),
                        Err(error) => mcp_gateway::core::tools::tool_text(true, &error),
                    })
                },
            )
        }).map_err(|_| "SSH MCP stdio unavailable".into())
    }
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    match args {
        [help] if help == "--help" => {
            println!("{HELP}");
            Ok(())
        }
        [action, flag, root] if action == "serve" && flag == "--workspace" => serve(root, None),
        [action, workspace, root, audit_flag, audit]
            if action == "serve" && workspace == "--workspace" && audit_flag == "--write-audit" =>
        {
            serve(root, Some(audit))
        }
        [
            action,
            workspace,
            root,
            policy_flag,
            policy,
            client_flag,
            client,
        ] if action == "serve-jobs"
            && workspace == "--workspace"
            && policy_flag == "--policy"
            && client_flag == "--client" =>
        {
            job::serve(root, policy, client)
        }
        [action, flag, config] if action == "job" && flag == "--project" => {
            println!(
                "{}",
                job::call(&load_project(config)?, job::read_request()?)?
            );
            Ok(())
        }
        [action, flag, config, path_flag, path]
            if action == "mutate" && flag == "--project" && path_flag == "--path" =>
        {
            let project = load_project(config)?;
            let mut input = Vec::new();
            io::stdin()
                .lock()
                .take((MAX_MUTATION_REQUEST + 1) as u64)
                .read_to_end(&mut input)
                .map_err(|_| "Mutation input unavailable")?;
            if input.len() > MAX_MUTATION_REQUEST {
                return Err("Mutation input exceeds limit".into());
            }
            let request =
                serde_json::from_slice(&input).map_err(|_| "Invalid exact mutation input")?;
            println!("{}", project.mutate(path, request)?);
            Ok(())
        }
        [action, flag, config, path_flag, path] if flag == "--project" && path_flag == "--path" => {
            let operation = match action.as_str() {
                "read" => Operation::Read,
                "list" => Operation::List,
                "stat" => Operation::Stat,
                _ => return Err(HELP.into()),
            };
            let text = load_project(config)?.call(operation, path)?;
            let mut out = io::stdout().lock();
            out.write_all(text.as_bytes())
                .map_err(|_| "Output unavailable")?;
            if !operation.is_read() {
                out.write_all(b"\n").map_err(|_| "Output unavailable")?;
            }
            Ok(())
        }
        [action, flag, config] if action == "mcp" && flag == "--project" => {
            load_project(config)?.mcp()
        }
        _ => Err(HELP.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_and_option_grammar_is_inert() {
        for path in [
            "/", "/a/../b", "/a//b", "/a b", "/a/%h", "/a/$(id)", "/a;id", "/a/~", "/a/\n",
        ] {
            assert!(!absolute(path), "{path:?}");
        }
        assert!(absolute("/home/user/project-1"));
        for path in ["", "/etc/passwd", "../x", "a/../b", "a//b", "./x", "a/\n"] {
            assert!(!relative(path), "{path:?}");
        }
        assert!(relative("sub/file name.txt"));
    }
}
