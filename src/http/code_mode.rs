//! Bounded structured Code Mode. The evaluator sees data only; the broker
//! alone owns live authorization, workspace descriptors and durable writes.
use super::{AuditPhase, Client, Configuration, State};
use crate::tools::{
    MutationRoot,
    provider_sessions::json_bytes,
    registry::{Tool, tool_text},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    process::Command,
    time::{Duration, Instant},
};

const STEPS: usize = 32;
const WRITE_PATHS: usize = 16;
const INPUT: u64 = 64_000;
const OUTPUT: u64 = 40 * 1024;
const EVAL_INPUT: u64 = 128 * 1024;
const EVAL_TIME: Duration = Duration::from_secs(2);
const WALL_MS: u64 = 20_000;
type Error = &'static str;
type Result<T> = std::result::Result<T, Error>;
const INVALID: Error = "CODE_MODE_INVALID";
const LIMIT: Error = "CODE_MODE_LIMIT";
const TIMEOUT: Error = "CODE_MODE_TIMEOUT";
const DENIED: Error = "CODE_MODE_TOOL_DENIED";
const UNCERTAIN: Error = "CODE_MODE_OUTCOME_UNCERTAIN";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    ReadFile,
    WriteFile,
}
impl Kind {
    fn tool(self) -> Tool {
        match self {
            Self::ReadFile => Tool::ReadFile,
            Self::WriteFile => Tool::WriteFile,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    step: usize,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Text {
    Literal(String),
    Reference(Reference),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Condition {
    step: usize,
    equals: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overwrite: Option<bool>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Step {
    tool: Kind,
    arguments: Arguments,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    when: Option<Condition>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    steps: Vec<Step>,
    #[serde(default = "wall_default")]
    timeout_ms: u64,
}
fn wall_default() -> u64 {
    WALL_MS
}

fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && !path.chars().any(char::is_control)
        && path.split('/').all(|p| {
            !p.is_empty()
                && !matches!(p, "." | ".." | ".git" | ".gitignore")
                && !p.starts_with(".mcp-")
        })
}

impl Program {
    fn parse(args: Option<&Value>) -> Result<Self> {
        let raw = args.ok_or(INVALID)?;
        if json_bytes(raw).map_err(|_| LIMIT)? > INPUT {
            return Err(LIMIT);
        }
        let rows = raw.get("steps").and_then(Value::as_array).ok_or(INVALID)?;
        if rows.is_empty() || rows.len() > STEPS {
            return Err(LIMIT);
        }
        // Deny all non-allowlisted names before any capture or child launch.
        for row in rows {
            if !matches!(
                row.get("tool").and_then(Value::as_str),
                Some("read_file" | "write_file")
            ) {
                return Err(DENIED);
            }
            if row.get("when") == Some(&Value::Null)
                || row
                    .get("arguments")
                    .and_then(Value::as_object)
                    .is_some_and(|a| a.values().any(Value::is_null))
            {
                return Err(INVALID);
            }
        }
        let program = Self::deserialize(raw).map_err(|_| INVALID)?;
        if program.timeout_ms == 0 || program.timeout_ms > WALL_MS {
            return Err(LIMIT);
        }
        for (index, step) in program.steps.iter().enumerate() {
            let a = &step.arguments;
            if !valid_path(&a.path)
                || step
                    .when
                    .as_ref()
                    .is_some_and(|c| c.step >= index || c.equals.len() > OUTPUT as usize)
                || match step.tool {
                    Kind::ReadFile => a.content.is_some() || a.overwrite.is_some(),
                    Kind::WriteFile => match a.content.as_ref() {
                        Some(Text::Literal(s)) => s.len() > INPUT as usize,
                        Some(Text::Reference(r)) => r.step >= index,
                        None => true,
                    },
                }
            {
                return Err(INVALID);
            }
        }
        if program.paths().len() > WRITE_PATHS {
            return Err(LIMIT);
        }
        Ok(program)
    }
    fn paths(&self) -> Vec<&str> {
        let mut paths = Vec::new();
        for step in &self.steps {
            let path = step.arguments.path.as_str();
            if step.tool == Kind::WriteFile && !paths.contains(&path) {
                paths.push(path);
            }
        }
        paths
    }
}

fn prior(results: &[Option<String>], step: usize) -> Result<&str> {
    results
        .get(step)
        .and_then(Option::as_deref)
        .ok_or("CODE_MODE_REFERENCE_UNAVAILABLE")
}

fn resolve(step: &Step, results: &[Option<String>]) -> Result<Option<Value>> {
    if let Some(condition) = &step.when
        && prior(results, condition.step)? != condition.equals
    {
        return Ok(None);
    }
    let a = &step.arguments;
    let mut args = json!({"path":a.path});
    if let Some(content) = &a.content {
        let text = match content {
            Text::Literal(s) => s.as_str(),
            Text::Reference(r) => prior(results, r.step)?,
        };
        if text.len() > INPUT as usize {
            return Err(LIMIT);
        }
        args["content"] = json!(text);
    }
    if let Some(overwrite) = a.overwrite {
        args["overwrite"] = json!(overwrite);
    }
    Ok(Some(args))
}

#[derive(Serialize)]
struct EvalInput<'a> {
    step: &'a Step,
    results: &'a [Option<String>],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EvalRequest {
    step: Step,
    results: Vec<Option<String>>,
}

/// Exact fixed-code worker, no interpreter source, no filesystem or network
/// API, and no process creation. Kernel limits are lowered only in this child.
pub(crate) fn evaluate(_hang: bool) -> io::Result<()> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    for (resource, cap) in [
        (Resource::Cpu, 2),
        (Resource::As, 32 * 1024 * 1024),
        (Resource::Core, 0),
    ] {
        let old = getrlimit(resource);
        let maximum = old.maximum.map_or(cap, |n| n.min(cap));
        let current = old.current.map_or(maximum, |n| n.min(maximum));
        setrlimit(
            resource,
            Rlimit {
                current: Some(current),
                maximum: Some(maximum),
            },
        )?;
    }
    let mut input = Vec::new();
    io::stdin().take(EVAL_INPUT + 1).read_to_end(&mut input)?;
    if input.len() as u64 > EVAL_INPUT {
        return Err(io::Error::other(LIMIT));
    }
    #[cfg(feature = "test-hooks")]
    if _hang {
        std::thread::sleep(Duration::from_secs(4));
    }
    let request: EvalRequest = serde_json::from_slice(&input).map_err(io::Error::other)?;
    if request.results.len() >= STEPS {
        return Err(io::Error::other(LIMIT));
    }
    let reply = match resolve(&request.step, &request.results) {
        Ok(args) => json!({"arguments":args}),
        Err(code) => json!({"error":code}),
    };
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, &reply).map_err(io::Error::other)?;
    output.flush()
}

fn evaluate_step(
    step: &Step,
    results: &[Option<String>],
    deadline: Instant,
    budget: &mut Duration,
) -> Result<Option<Value>> {
    let input = serde_json::to_vec(&EvalInput { step, results }).map_err(|_| INVALID)?;
    if input.len() as u64 > EVAL_INPUT {
        return Err(LIMIT);
    }
    let started = Instant::now();
    let remaining = deadline.saturating_duration_since(started).min(*budget);
    if remaining.is_zero() {
        return Err(TIMEOUT);
    }
    let mut command = Command::new("/proc/self/exe");
    command.env_clear();
    #[cfg(feature = "test-hooks")]
    let hook =
        !results.is_empty() && std::env::var_os("VEYL_TEST_CODE_MODE_EVAL_TIMEOUT").is_some();
    #[cfg(not(feature = "test-hooks"))]
    let hook = false;
    command.arg(if hook {
        "--code-mode-worker-hang"
    } else {
        "--code-mode-worker"
    });
    let run = crate::linux_command::capture_with_input(
        &mut command,
        &input,
        EVAL_INPUT as usize,
        remaining,
    );
    *budget = budget.saturating_sub(started.elapsed());
    let (status, stdout, stderr) = run.map_err(|e| {
        if e.kind() == io::ErrorKind::TimedOut {
            TIMEOUT
        } else {
            "CODE_MODE_SANDBOX_UNAVAILABLE"
        }
    })?;
    if !status.success() || !stderr.is_empty() {
        return Err("CODE_MODE_SANDBOX_UNAVAILABLE");
    }
    if Instant::now() >= deadline || budget.is_zero() {
        return Err(TIMEOUT);
    }
    let raw: Value = serde_json::from_slice(&stdout).map_err(|_| INVALID)?;
    let obj = raw.as_object().filter(|o| o.len() == 1).ok_or(INVALID)?;
    if obj.contains_key("error") {
        return Err("CODE_MODE_REFERENCE_UNAVAILABLE");
    }
    let args = obj.get("arguments").ok_or(INVALID)?;
    // The unprivileged evaluator does not confer authority. Verify its
    // exact finite result against the already validated broker inputs.
    let expected = resolve(step, results)?;
    if expected.as_ref().unwrap_or(&Value::Null) != args {
        return Err(INVALID);
    }
    Ok(expected)
}

struct Change<'a> {
    path: &'a str,
    digest: String,
}

struct Broker<'a> {
    state: &'a State,
    settings: &'a Configuration,
    client: &'a Client,
    root: &'a MutationRoot,
    owner: &'a str,
    request: &'a str,
    allowed: &'a dyn Fn(&str) -> bool,
    expires: u64,
    cancellation: Option<&'a crate::upstream::Cancellation>,
}

impl Broker<'_> {
    fn permits(&self, tool: Tool) -> bool {
        super::permit_tool_grant(
            tool,
            self.client,
            self.state,
            self.settings,
            super::audit("policy.checked"),
            super::unix_seconds(),
            false,
        )
        .is_ok()
    }
    fn policy(&self) -> bool {
        super::operator::PolicyFile::input_snapshot(self.state.policy.path(), &self.settings.digest)
            .is_ok()
            && self.state.mutations.available()
            && self.permits(Tool::CosCodeMode)
    }
    fn check(&self, deadline: Instant) -> Result<()> {
        if Instant::now() >= deadline
            || super::unix_seconds() >= self.expires
            || self.cancellation.is_some_and(|c| c.check().is_err())
        {
            return Err(TIMEOUT);
        }
        if !self.policy() {
            return Err(DENIED);
        }
        Ok(())
    }
    fn checkpoint(&self, args: &Value) -> Result<Value> {
        let reply = self.state.mutations.project_checkpoint_scoped(
            Some(args),
            self.root,
            &self.client.id,
            super::unix_seconds(),
            self.allowed,
            Some((self.owner, self.request, false)),
        );
        let text = reply_text(&reply).ok_or(UNCERTAIN)?;
        serde_json::from_str(text).map_err(|_| UNCERTAIN)
    }
    fn rollback(&self, checkpoint: &str, changes: &[Change<'_>]) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        if !self.policy() || !self.permits(Tool::RewindRestore) || !self.permits(Tool::WriteFile) {
            return Err(UNCERTAIN);
        }
        let view = self.checkpoint(&json!({"action":"preview","checkpoint":checkpoint}))?;
        let files = view["files"].as_array().ok_or(UNCERTAIN)?;
        // Prevalidate the entire changed set; never restore an unexecuted
        // path, and never overwrite a different current digest.
        for change in changes {
            let row = files
                .iter()
                .find(|v| v["path"] == change.path)
                .ok_or(UNCERTAIN)?;
            if row["restorable"] != true
                || row["current_sha256"] != change.digest
                || row["expect"].as_str().is_none()
            {
                return Err(UNCERTAIN);
            }
        }
        for change in changes.iter().rev() {
            if !self.policy()
                || !self.permits(Tool::RewindRestore)
                || !self.permits(Tool::WriteFile)
            {
                return Err(UNCERTAIN);
            }
            let row = files
                .iter()
                .find(|v| v["path"] == change.path)
                .ok_or(UNCERTAIN)?;
            self.checkpoint(
                &json!({"action":"restore","checkpoint":checkpoint,"path":change.path,
                "expect":row["expect"],"confirm":true}),
            )?;
        }
        Ok(())
    }
    fn run(&self, program: Program, number: u64, deadline: Instant) -> Value {
        let paths = program.paths();
        if program
            .steps
            .iter()
            .any(|s| !self.permits(s.tool.tool()) || !(self.allowed)(&s.arguments.path))
            || !paths.is_empty() && !self.permits(Tool::RewindRestore)
        {
            return error(DENIED, None, false);
        }
        if let Err(code) = self.check(deadline) {
            return error(code, None, false);
        }
        let checkpoint = if paths.is_empty() {
            None
        } else {
            if !self.state.mutations.capture_command_turn(
                self.root,
                &self.client.id,
                super::unix_seconds(),
                (self.owner, self.request, self.allowed),
            ) {
                return error("PROVIDER_CAPTURE_FAILED", None, false);
            }
            if let Err(code) = self.check(deadline) {
                return error(code, None, false);
            }
            let label = format!("code:{}:{number}", self.request);
            let capture = match self
                .checkpoint(&json!({"action":"capture_binary","request_id":label,"paths":paths}))
            {
                Ok(value) => value,
                Err(code) => return error(code, None, false),
            };
            let Some(id) = capture["checkpoint"].as_str() else {
                return error(UNCERTAIN, None, false);
            };
            Some(id.to_owned())
        };
        #[cfg(feature = "test-hooks")]
        crash_at("after_capture");
        let mut results = Vec::with_capacity(program.steps.len());
        let mut changes: Vec<Change<'_>> = Vec::with_capacity(paths.len());
        let mut budget = EVAL_TIME;
        let mut bytes = 0u64;
        let outcome = (|| -> Result<Value> {
            for step in &program.steps {
                self.check(deadline)?;
                if !self.permits(step.tool.tool()) || !(self.allowed)(&step.arguments.path) {
                    return Err(DENIED);
                }
                let Some(args) = evaluate_step(step, &results, deadline, &mut budget)? else {
                    results.push(None);
                    continue;
                };
                self.check(deadline)?;
                if !self.permits(step.tool.tool()) {
                    return Err(DENIED);
                }
                let path = step.arguments.path.as_str();
                let text = match step.tool {
                    Kind::ReadFile => {
                        let record = |phase| {
                            self.state.mutations.record_activity_mode(
                                &self.client.id,
                                "read_file",
                                "standard",
                                phase,
                            )
                        };
                        if !record(AuditPhase::Intent) {
                            return Err(DENIED);
                        }
                        let value = self.root.read(path);
                        if !record(if value.is_ok() {
                            AuditPhase::Success
                        } else {
                            AuditPhase::Failure
                        }) {
                            return Err(UNCERTAIN);
                        }
                        value.map_err(|_| "CODE_MODE_PATH_DENIED")?
                    }
                    Kind::WriteFile => {
                        let reply = self.state.mutations.call_fenced(
                            Tool::WriteFile,
                            Some(&args),
                            self.root,
                            &self.client.id,
                            super::unix_seconds(),
                            (self.owner, self.request, self.allowed),
                        );
                        let Some(text) = reply_text(&reply) else {
                            if !self.state.mutations.available()
                                || reply["content"][0]["text"]
                                    .as_str()
                                    .is_some_and(|s| s.contains("uncertain"))
                            {
                                return Err(UNCERTAIN);
                            }
                            return Err("CODE_MODE_TOOL_FAILED");
                        };
                        let value: Value = serde_json::from_str(text).map_err(|_| UNCERTAIN)?;
                        let digest = value["sha256"]
                            .as_str()
                            .filter(|s| s.len() == 64)
                            .ok_or(UNCERTAIN)?;
                        if let Some(existing) = changes.iter_mut().find(|c| c.path == path) {
                            existing.digest = digest.to_owned();
                        } else {
                            changes.push(Change {
                                path,
                                digest: digest.to_owned(),
                            });
                        }
                        #[cfg(feature = "test-hooks")]
                        crash_at("after_write");
                        text.to_owned()
                    }
                };
                bytes = bytes.checked_add(text.len() as u64).ok_or(LIMIT)?;
                if bytes > OUTPUT {
                    return Err("CODE_MODE_OUTPUT_LIMIT");
                }
                results.push(Some(text));
                self.check(deadline)?;
            }
            let response = tool_text(
                false,
                &json!({"results":results,"checkpoint":checkpoint}).to_string(),
            );
            if json_bytes(&response).map_err(|_| LIMIT)? > OUTPUT {
                return Err("CODE_MODE_OUTPUT_LIMIT");
            }
            Ok(response)
        })();
        match outcome {
            Ok(value) => value,
            Err(code) => {
                let restored = code != UNCERTAIN
                    && checkpoint
                        .as_deref()
                        .is_none_or(|id| self.rollback(id, &changes).is_ok());
                error(
                    if restored { code } else { UNCERTAIN },
                    checkpoint.as_deref(),
                    restored && !changes.is_empty(),
                )
            }
        }
    }
}

fn reply_text(reply: &Value) -> Option<&str> {
    (reply["isError"] == false)
        .then(|| reply["content"][0]["text"].as_str())
        .flatten()
}

fn error(code: Error, checkpoint: Option<&str>, rolled_back: bool) -> Value {
    tool_text(
        true,
        &json!({"code":code,"checkpoint":checkpoint,"rolled_back":rolled_back}).to_string(),
    )
}

#[cfg(feature = "test-hooks")]
fn crash_at(point: &str) {
    if std::env::var("VEYL_TEST_CODE_MODE_CRASH").as_deref() == Ok(point) {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch(
    state: &State,
    settings: &Configuration,
    client: &Client,
    root: &MutationRoot,
    args: Option<&Value>,
    owner: &str,
    request: &str,
    allowed: &dyn Fn(&str) -> bool,
    expires: u64,
    number: u64,
    cancellation: Option<&crate::upstream::Cancellation>,
) -> Value {
    let started = Instant::now();
    let program = match Program::parse(args) {
        Ok(p) => p,
        Err(code) => return error(code, None, false),
    };
    let broker = Broker {
        state,
        settings,
        client,
        root,
        owner,
        request,
        allowed,
        expires,
        cancellation,
    };
    if !state
        .mutations
        .record_activity_mode(&client.id, "exec", "standard", AuditPhase::Intent)
    {
        return error(DENIED, None, false);
    }
    let timeout = program.timeout_ms;
    let reply = broker.run(program, number, started + Duration::from_millis(timeout));
    let phase = if reply["isError"] == false {
        AuditPhase::Success
    } else if reply["content"][0]["text"]
        .as_str()
        .is_some_and(|s| s.contains(UNCERTAIN))
    {
        AuditPhase::Uncertain
    } else {
        AuditPhase::Failure
    };
    if !state
        .mutations
        .record_activity_mode(&client.id, "exec", "standard", phase)
    {
        return error(UNCERTAIN, None, false);
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_and_resolves_only_prior_text() {
        let p=Program::parse(Some(&json!({"steps":[{"tool":"read_file","arguments":{"path":"a"}},{"tool":"write_file","arguments":{"path":"b","content":{"step":0}},"when":{"step":0,"equals":"hello"}}]}))).unwrap();
        assert_eq!(
            resolve(&p.steps[1], &[Some("hello".into())]).unwrap(),
            Some(json!({"path":"b","content":"hello"}))
        );
        assert_eq!(resolve(&p.steps[1], &[Some("other".into())]).unwrap(), None);
        assert!(resolve(&p.steps[1], &[None]).is_err());
    }
    #[test]
    fn rejects_unknown_tools_forward_references_and_escapes() {
        for tool in [
            "exec",
            "session_finish",
            "agents",
            "exec_command",
            "upstreams_call",
            "job_start",
        ] {
            assert!(matches!(
                Program::parse(Some(&json!({"steps":[{"tool":tool,"arguments":{}}]}))),
                Err(DENIED)
            ));
        }
        for path in [
            "../outside",
            "/etc/passwd",
            ".git/config",
            "a/.mcp-stage",
            "a/../b",
        ] {
            assert!(
                Program::parse(Some(
                    &json!({"steps":[{"tool":"read_file","arguments":{"path":path}}]})
                ))
                .is_err()
            );
        }
        assert!(Program::parse(Some(&json!({"steps":[{"tool":"write_file","arguments":{"path":"a","content":{"step":0}}}]}))).is_err());
        assert!(
            Program::parse(Some(
                &json!({"steps":vec![json!({"tool":"read_file","arguments":{"path":"a"}});33]})
            ))
            .is_err()
        );
    }
}
