//! Run only operator-configured Standard job profiles over a dedicated SSH key.
use super::{MAX_REQUEST, Project, absolute, open_workspace};
use crate::http::admission::parse_clients;
use crate::http::operator::{PolicyFile, verify_approvals};
use crate::jobs::{JobPolicy, Jobs};
use mcp_gateway::core::capability::ExecutionMode;
use mcp_gateway::core::tools::{Tool, tool_text};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Endpoint {
    pub(super) identity_file: String,
    pub(super) policy: String,
    pub(super) client: String,
}

fn client_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn disjoint(a: &Path, b: &Path) -> bool {
    !a.starts_with(b) && !b.starts_with(a)
}

impl Endpoint {
    pub(super) fn validate(&self, project: &Project) -> Result<(), String> {
        if !absolute(&self.identity_file)
            || !absolute(&self.policy)
            || !client_id(&self.client)
            || self.identity_file == project.identity_file
            || self.identity_file == project.known_hosts_file
            || !disjoint(Path::new(&self.policy), Path::new(&project.workspace))
        {
            return Err("Expected a separate SSH job identity, policy and workspace".into());
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Request {
    Start {
        profile: String,
        request_id: String,
    },
    Status {
        job_id: Option<String>,
        request_id: Option<String>,
    },
    Logs {
        job_id: String,
        offset: Option<u64>,
        max_bytes: Option<u16>,
    },
    Cancel {
        job_id: String,
    },
    List {
        cursor: Option<String>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    workspace: String,
    policy: String,
    client: String,
    request: Request,
}

impl Request {
    fn arguments(self) -> Result<(Tool, Value), String> {
        match self {
            Self::Start {
                profile,
                request_id,
            } => Ok((
                Tool::JobStart,
                json!({
                    "profile": profile, "request_id": request_id,
                }),
            )),
            Self::Status {
                job_id: Some(id),
                request_id: None,
            } => Ok((Tool::JobStatus, json!({"job_id": id}))),
            Self::Status {
                job_id: None,
                request_id: Some(id),
            } => Ok((Tool::JobStatus, json!({"request_id": id}))),
            Self::Logs {
                job_id,
                offset,
                max_bytes,
            } => {
                let max_bytes = max_bytes.unwrap_or(4096);
                if !(1..=8192).contains(&max_bytes) {
                    return Err("Expected log limit between 1 and 8192 bytes".into());
                }
                Ok((
                    Tool::JobLogs,
                    json!({
                        "job_id": job_id, "offset": offset.unwrap_or_default(), "max_bytes": max_bytes,
                    }),
                ))
            }
            Self::Cancel { job_id } => Ok((Tool::JobCancel, json!({"job_id": job_id}))),
            Self::List { cursor } => Ok((
                Tool::ListJobs,
                cursor.map_or_else(|| json!({}), |cursor| json!({"cursor":cursor})),
            )),
            _ => Err("Expected exactly one job or request identifier".into()),
        }
    }
}

pub(super) fn read_request() -> Result<Request, String> {
    read()
}

fn read<T: DeserializeOwned>() -> Result<T, String> {
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take((MAX_REQUEST + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "SSH job request unavailable")?;
    if bytes.len() > MAX_REQUEST {
        return Err("SSH job request exceeds limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "Expected exact SSH job arguments".into())
}

pub(super) fn call(project: &Project, request: Request) -> Result<String, String> {
    let endpoint = project
        .jobs
        .as_ref()
        .ok_or("SSH job access has not been configured")?;
    call_endpoint(project, endpoint, request)
}

pub(super) fn call_endpoint(
    project: &Project,
    endpoint: &Endpoint,
    request: Request,
) -> Result<String, String> {
    let payload = serde_json::to_vec(&Wire {
        workspace: project.workspace.clone(),
        policy: endpoint.policy.clone(),
        client: endpoint.client.clone(),
        request,
    })
    .map_err(|_| "Invalid SSH job arguments")?;
    if payload.len() > MAX_REQUEST {
        return Err("SSH job request exceeds limit".into());
    }
    let command = format!(
        "{} ssh-project serve-jobs --workspace {} --policy {} --client {}",
        project.remote_veyl, project.workspace, endpoint.policy, endpoint.client
    );
    let failure = "SSH job delivery uncertain; reconcile using the original request identifier";
    let bytes = project
        .exchange_wire(&payload, &command, &endpoint.identity_file)
        .map_err(|_| failure)?;
    let reply: Value = serde_json::from_slice(&bytes).map_err(|_| failure)?;
    let text = reply["content"][0]["text"].as_str().ok_or(failure)?;
    match reply["isError"].as_bool() {
        Some(false) => Ok(text.into()),
        Some(true) => Err(text.into()),
        None => Err(failure.into()),
    }
}

fn execute(workspace: &str, policy: &str, owner: &str, request: Request) -> Result<Value, String> {
    if !absolute(policy) || !client_id(owner) {
        return Err("SSH job admission unavailable".into());
    }
    let _root = open_workspace(workspace)?;
    let policy = Path::new(policy);
    let workspace = Path::new(workspace);
    if !disjoint(policy, workspace) {
        return Err("SSH job policy must be outside the workspace".into());
    }
    let guard = PolicyFile::try_admit(policy).map_err(|_| "Remote job policy unavailable")?;
    let settings = parse_clients(policy, &guard.bytes()?)?;
    if !settings.managed {
        return Err("Remote SSH jobs require a managed policy".into());
    }
    verify_approvals(&settings)?;
    let (tool, args) = request.arguments()?;
    let client = settings
        .clients
        .iter()
        .find(|client| {
            client.id == owner
                && client.mode == ExecutionMode::Standard
                && !client.is_disabled()
                && client.expires_at > crate::http::unix_seconds()
                && client.root == workspace
                && client.extra_roots.is_empty()
                && client.job_extra_roots.is_empty()
                && client.tools.contains(&tool)
                && client.actions.contains(&tool.action())
        })
        .ok_or("Remote SSH job profile or principal unavailable")?;
    let root = client
        .job_root
        .as_ref()
        .ok_or("Remote job workspace unavailable")?;
    let (state_dir, profiles) = settings
        .jobs
        .as_ref()
        .ok_or("Remote job service unavailable")?;
    let audit = settings
        .audit_log
        .as_deref()
        .ok_or("Remote job audit unavailable")?;
    if !disjoint(state_dir, workspace)
        || !audit.parent().is_some_and(|path| disjoint(path, workspace))
    {
        return Err("Remote job state and audit must be outside the workspace".into());
    }
    let admission = JobPolicy {
        goal_binding: None,
        confined_authority: None,
        scoped_operation: None,
        oauth_family: false,
        oauth_bounded_workspace: false,
        yolo: false,
        session: None,
        native_authority: None,
        oauth: None,
        full: false,
        job_runtime_limit_seconds: client.job_runtime_limit_seconds,
        native_default_timeout: None,
        job_cpu_percent_limit: client.job_cpu_percent_limit,
        job_memory_bytes_limit: client.job_memory_bytes_limit,
        job_output_limit_bytes: client.job_output_limit_bytes,
        job_retention_count: client.job_retention_count,
        broad: None,
        workspace_mounts: Some(&[]),
    };
    if tool == Tool::JobStart
        && !args["profile"]
            .as_str()
            .is_some_and(|name| profiles.ssh_profile_within_limits(name, &admission))
    {
        return Err("SSH job profile is unavailable or exceeds its granted limits".into());
    }
    let jobs = Jobs::open(state_dir, profiles.clone(), audit, settings.audit_limits)?;
    if tool == Tool::JobStart {
        jobs.confined_goal_preflight(root)
            .map_err(|_| "SSH job startup requires a safe workspace, kernel isolation and kernel resource ceilings")?;
    }
    let reply = jobs.call(tool, Some(&args), owner, root, admission);
    if tool != Tool::JobStart || reply["isError"] == true {
        return Ok(reply);
    }
    let unsettled = "SSH job was accepted but runner handoff is uncertain; retrieve the original request identifier";
    let mut accepted: Value =
        serde_json::from_str(reply["content"][0]["text"].as_str().ok_or(unsettled)?)
            .map_err(|_| unsettled)?;
    let id = accepted["job_id"].as_str().ok_or(unsettled)?;
    let Value::Object(confirmed) = jobs.confirm_ssh_handoff(owner, id).map_err(|_| unsettled)?
    else {
        return Err(unsettled.into());
    };
    accepted.as_object_mut().ok_or(unsettled)?.extend(confirmed);
    Ok(tool_text(false, &accepted.to_string()))
}

pub(super) fn serve(workspace: &str, policy: &str, owner: &str) -> Result<(), String> {
    let reply = read::<Wire>()
        .and_then(|wire| {
            if wire.workspace != workspace || wire.policy != policy || wire.client != owner {
                return Err("SSH job endpoint identity does not match the grant".into());
            }
            execute(workspace, policy, owner, wire.request)
        })
        .unwrap_or_else(|error| tool_text(true, &error));
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &reply).map_err(|_| "SSH job reply unavailable")?;
    out.write_all(b"\n")
        .map_err(|_| "SSH job reply unavailable".into())
}
