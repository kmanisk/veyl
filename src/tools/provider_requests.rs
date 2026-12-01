//! Inert human requests. Only metadata is inspected; no command is executed.
use super::Error;
use crate::tools::MutationRoot;
use rustix::fs::{self, FileType, Mode, OFlags, ResolveFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_OPEN: usize = 20;
const MAX_RETAINED: usize = 60;
const MAX_TIMEOUT: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RequestState {
    Pending,
    Approved,
    Denied,
    Cancelled,
    TimedOut,
}
impl RequestState {
    pub(super) fn operator(s: &str) -> Result<Self, Error> {
        match s {
            "approved" => Ok(Self::Approved),
            "denied" => Ok(Self::Denied),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(Error::InvalidArguments),
        }
    }
}
fn default_workdir() -> String {
    ".".to_owned()
}
fn default_timeout() -> u64 {
    3600
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    command: String,
    #[serde(default = "default_workdir")]
    workdir: String,
    purpose: String,
    #[serde(default)]
    expected: Vec<String>,
    #[serde(default)]
    constraints: String,
    #[serde(default = "default_timeout")]
    timeout_seconds: u64,
}
fn relative(path: &str, limit: usize) -> bool {
    !path.is_empty()
        && path.len() <= limit
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| {
            !part.is_empty() && !matches!(part, "." | ".." | ".git") && !part.starts_with(".mcp-")
        })
}
fn safe_text(s: &str, max: usize) -> bool {
    s.len() <= max
        && !s
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}
impl Input {
    fn valid(&self) -> bool {
        !self.command.trim().is_empty()
            && safe_text(&self.command, 8192)
            && (self.workdir == "." || relative(&self.workdir, 500))
            && !self.purpose.trim().is_empty()
            && safe_text(&self.purpose, 300)
            && safe_text(&self.constraints, 300)
            && self.expected.len() <= 10
            && self.expected.iter().all(|p| relative(p, 500))
            && (1..=MAX_TIMEOUT).contains(&self.timeout_seconds)
    }
    fn path(&self, relative: &str) -> String {
        if self.workdir == "." {
            relative.to_owned()
        } else {
            format!("{}/{relative}", self.workdir)
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    pub(super) id: String,
    input: Input,
    pub(super) state: RequestState,
    created_at: u64,
    expires_at: u64,
    resolved_at: Option<u64>,
    operator_uid: Option<u32>,
}
pub(super) fn valid_id(id: &str) -> bool {
    id.strip_prefix("ur_").is_some_and(|s| {
        s.len() == 12
            && s.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    })
}
pub(super) fn valid_records(rows: &[Request]) -> bool {
    rows.len() <= MAX_RETAINED
        && rows
            .iter()
            .filter(|r| r.state == RequestState::Pending)
            .count()
            <= MAX_OPEN
        && rows
            .iter()
            .enumerate()
            .all(|(i, r)| r.valid() && !rows[..i].iter().any(|p| p.id == r.id))
}
impl Request {
    fn valid(&self) -> bool {
        valid_id(&self.id)
            && self.input.valid()
            && self.created_at > 0
            && self.created_at.checked_add(self.input.timeout_seconds) == Some(self.expires_at)
            && match self.state {
                RequestState::Pending => self.resolved_at.is_none() && self.operator_uid.is_none(),
                RequestState::TimedOut => {
                    self.resolved_at.is_some_and(|at| at >= self.expires_at)
                        && self.operator_uid.is_none()
                }
                _ => {
                    self.resolved_at
                        .is_some_and(|at| at >= self.created_at && at < self.expires_at)
                        && self.operator_uid.is_some()
                }
            }
    }
    pub(super) fn expire(&mut self, now: u64) -> bool {
        if self.state == RequestState::Pending && now >= self.expires_at {
            self.state = RequestState::TimedOut;
            self.resolved_at = Some(now);
            true
        } else {
            false
        }
    }
    pub(super) fn resolve(&mut self, state: RequestState, now: u64, uid: u32) -> Result<(), Error> {
        if self.state != RequestState::Pending
            || now < self.created_at
            || now >= self.expires_at
            || !matches!(
                state,
                RequestState::Approved | RequestState::Denied | RequestState::Cancelled
            )
        {
            return Err(Error::InvalidArguments);
        }
        self.state = state;
        self.resolved_at = Some(now);
        self.operator_uid = Some(uid);
        Ok(())
    }
    pub(super) fn view(&self, root: &MutationRoot, allowed: &dyn Fn(&str) -> bool) -> Value {
        let expected: Vec<_> = self
            .input
            .expected
            .iter()
            .map(|name| {
                let path = self.input.path(name);
                let mut result = json!({"path":name,"state":"unchecked"});
                if !allowed(&path) {
                    return result;
                }
                match open(root, &path, false) {
                    Ok(fd) => {
                        if let Ok(stat) = fs::fstat(fd)
                            && stat.st_nlink == 1
                            && FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile
                            && !root.is_protected(&stat)
                        {
                            result = json!({"path":name,"state":"found","size":stat.st_size,
                            "mtime_seconds":stat.st_mtime,"mtime_nanoseconds":stat.st_mtime_nsec});
                        }
                    }
                    Err(rustix::io::Errno::NOENT) => {
                        result["state"] = json!("missing");
                    }
                    Err(_) => {}
                }
                result
            })
            .collect();
        json!({"id":self.id,"state":self.state,"created_at":self.created_at,"expires_at":self.expires_at,
            "resolved_at":self.resolved_at,"expected":expected,"executes":false})
    }
}
fn open(
    root: &MutationRoot,
    path: &str,
    directory: bool,
) -> Result<rustix::fd::OwnedFd, rustix::io::Errno> {
    fs::openat2(
        root.directory(),
        path,
        OFlags::PATH
            | OFlags::NOFOLLOW
            | OFlags::CLOEXEC
            | if directory {
                OFlags::DIRECTORY
            } else {
                OFlags::empty()
            },
        Mode::empty(),
        ResolveFlags::BENEATH
            | ResolveFlags::NO_XDEV
            | ResolveFlags::NO_SYMLINKS
            | ResolveFlags::NO_MAGICLINKS,
    )
}
pub(super) fn create<'a>(
    rows: &'a mut Vec<Request>,
    args: &Value,
    root: &MutationRoot,
    allowed: &dyn Fn(&str) -> bool,
    now: u64,
) -> Result<&'a Request, Error> {
    if args
        .as_object()
        .is_none_or(|m| m.values().any(Value::is_null))
    {
        return Err(Error::InvalidArguments);
    }
    let mut input = Input::deserialize(args).map_err(|_| Error::InvalidArguments)?;
    input.purpose = input.purpose.trim().to_owned();
    input.constraints = input.constraints.trim().to_owned();
    if !input.valid()
        || !allowed(&input.workdir)
        || input.expected.iter().any(|p| !allowed(&input.path(p)))
    {
        return Err(Error::InvalidArguments);
    }
    let fd = open(root, &input.workdir, true).map_err(|_| Error::InvalidArguments)?;
    if root.is_protected(&fs::fstat(fd).map_err(|_| Error::InvalidArguments)?) {
        return Err(Error::InvalidArguments);
    }
    if let Some(index) = rows.iter().position(|r| {
        r.state == RequestState::Pending
            && r.input.command.trim() == input.command.trim()
            && r.input.workdir == input.workdir
    }) {
        return Ok(&rows[index]);
    }
    if rows.len() >= MAX_RETAINED
        || rows
            .iter()
            .filter(|r| r.state == RequestState::Pending)
            .count()
            >= MAX_OPEN
    {
        return Err(Error::Capacity);
    }
    let mut random = [0u8; 6];
    getrandom::fill(&mut random).map_err(|_| Error::Storage)?;
    let id = format!(
        "ur_{:012x}",
        u64::from_be_bytes([
            0, 0, random[0], random[1], random[2], random[3], random[4], random[5]
        ])
    );
    if rows.iter().any(|r| r.id == id) {
        return Err(Error::Storage);
    }
    let expires_at = now
        .checked_add(input.timeout_seconds)
        .ok_or(Error::InvalidArguments)?;
    rows.push(Request {
        id,
        input,
        state: RequestState::Pending,
        created_at: now,
        expires_at,
        resolved_at: None,
        operator_uid: None,
    });
    rows.last().ok_or(Error::Storage)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_state_is_immutable_and_expiry_wins() {
        let input = Input::deserialize(
            &json!({"command":"inert","purpose":"operator","timeout_seconds":2}),
        )
        .unwrap();
        let mut r = Request {
            id: "ur_abcdef123456".into(),
            input,
            state: RequestState::Pending,
            created_at: 10,
            expires_at: 12,
            resolved_at: None,
            operator_uid: None,
        };
        assert!(r.valid());
        assert!(r.resolve(RequestState::TimedOut, 11, 1000).is_err());
        assert!(r.resolve(RequestState::Approved, 12, 1000).is_err());
        assert!(r.expire(12));
        assert!(r.valid());
        assert!(!r.expire(13));
        assert!(r.resolve(RequestState::Approved, 11, 1000).is_err());
        assert_eq!(r.state, RequestState::TimedOut);
    }
    #[test]
    fn validates_request_bounds_and_paths() {
        for path in ["../x", "/etc/passwd", ".git/config", "a//b", "a/.mcp-stage"] {
            assert!(!relative(path, 500));
        }
        assert!(relative("a/b", 500));
        assert!(valid_id("ur_123456abcdef"));
        assert!(!valid_id("ur_123456ABCDEF"));
        let input =
            Input::deserialize(&json!({"command":"x".repeat(8193),"purpose":"test"})).unwrap();
        assert!(!input.valid());
    }
}
