//! Explicit per-policy projects and separate per-client read and write grants.
use super::{Operation, Project, absolute, checked_file, job};
use crate::http::admission::{Client, Configuration};
use crate::http::operator::PolicyFile;
use mcp_gateway::core::tools::Tool;
use mcp_gateway::security::audit::AuditPhase;
use mcp_gateway::security::linux_fs::open_operator_dir;
use rustix::fs::{self, Mode, OFlags};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::Path;

pub(crate) const CREDENTIAL_DIRECTORY: &str = "ssh-project-credentials";
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

#[derive(Default)]
pub(crate) struct Catalog(BTreeMap<String, ProjectGrant>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectGrant {
    connection: Project,
    clients: BTreeSet<String>,
    #[serde(default)]
    oauth_readers: BTreeSet<String>,
    #[serde(default)]
    oauth_writers: BTreeSet<String>,
    #[serde(default)]
    writers: BTreeSet<String>,
    #[serde(default)]
    write_identity_file: Option<String>,
    #[serde(default)]
    job_clients: BTreeMap<String, job::Endpoint>,
}

impl ProjectGrant {
    fn can_read(&self, principal: &str) -> bool {
        self.clients.contains(principal) || self.oauth_readers.contains(principal)
    }

    fn can_write(&self, principal: &str) -> bool {
        self.writers.contains(principal) || self.oauth_writers.contains(principal)
    }
}

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Discover {},
    Read { project_id: String, path: String },
    List { project_id: String, path: String },
    Stat { project_id: String, path: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MutationRequest {
    project_id: String,
    path: String,
    mutation: crate::tools::ssh_mutation::Request,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JobRequest {
    project_id: String,
    job: job::Request,
}

fn project_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte))
}

impl Catalog {
    pub(crate) fn parse(config: &Path, document: &Value) -> Result<Self, String> {
        let Some(raw) = document.get("ssh_projects") else {
            return Ok(Self::default());
        };
        let catalog: BTreeMap<String, ProjectGrant> = serde_json::from_value(raw.clone())
            .map_err(|_| "Invalid external SSH project catalog")?;
        if document["policy_version"] != 4 || catalog.len() > 16 {
            return Err(
                "External SSH projects require a managed policy and at most 16 entries".into(),
            );
        }
        let credentials = config
            .parent()
            .ok_or("Missing policy directory")?
            .join(CREDENTIAL_DIRECTORY);
        let mut job_principals = BTreeSet::new();
        let mut job_keys = BTreeSet::new();
        for (id, row) in &catalog {
            row.connection.validate()?;
            if !project_id(id)
                || row.clients.is_empty() && row.oauth_readers.is_empty()
                || row.clients.len() + row.oauth_readers.len() > 32
                || !row
                    .oauth_readers
                    .iter()
                    .all(|id| crate::jobs::oauth_owner(id))
                || !row.oauth_readers.is_empty() && !document["oauth"].is_object()
                || !row.clients.iter().all(|id| {
                    document["clients"].as_array().is_some_and(|clients| {
                        clients
                            .iter()
                            .any(|client| client["id"].as_str() == Some(id))
                    })
                })
                || [
                    row.connection.identity_file.as_str(),
                    &row.connection.known_hosts_file,
                ]
                .iter()
                .any(|name| Path::new(name).parent() != Some(credentials.as_path()))
                || !row.writers.is_subset(&row.clients)
                || !row.oauth_writers.is_subset(&row.oauth_readers)
                || row.connection.jobs.is_some()
                || ((!row.writers.is_empty() || !row.oauth_writers.is_empty())
                    && (row.write_identity_file.is_none() || row.connection.write_audit.is_none()))
                || row.write_identity_file.as_deref().is_some_and(|name| {
                    !absolute(name)
                        || name == row.connection.identity_file
                        || name == row.connection.known_hosts_file
                        || Path::new(name).parent() != Some(credentials.as_path())
                })
            {
                return Err(
                    "Invalid project ID, explicit client grant or private credential path".into(),
                );
            }
            for (client, grant) in &row.job_clients {
                grant.validate(&row.connection)?;
                if !row.can_read(client)
                    || Path::new(&grant.identity_file).parent() != Some(credentials.as_path())
                    || row.write_identity_file.as_ref() == Some(&grant.identity_file)
                    || !job_keys.insert(grant.identity_file.as_str())
                    || !job_principals.insert((
                        row.connection.host.to_ascii_lowercase(),
                        row.connection.port,
                        row.connection.user.as_str(),
                        grant.policy.as_str(),
                        grant.client.as_str(),
                    ))
                {
                    return Err(
                        "SSH jobs require a private key and a distinct remote principal".into(),
                    );
                }
            }
        }
        Ok(Self(catalog))
    }

    pub(crate) fn has_client(&self, client: &str) -> bool {
        self.0.values().any(|row| row.can_read(client))
    }

    pub(crate) fn has_writer(&self, client: &str) -> bool {
        self.0.values().any(|row| row.can_write(client))
    }

    pub(crate) fn has_job_client(&self, client: &str) -> bool {
        self.0
            .values()
            .any(|row| row.job_clients.contains_key(client))
    }

    pub(crate) fn dashboard(&self) -> Value {
        json!({"projects": self.0.iter().map(|(id,row)| {
            let mut project = json!({"id": id, "inspect": row.connection.inspect, "clients": row.clients});
            if !row.writers.is_empty() {
                project["writers"] = json!(row.writers);
            }
            if !row.job_clients.is_empty() {
                let static_jobs: Vec<_> = row.job_clients.keys()
                    .filter(|client| row.clients.contains(*client)).collect();
                let oauth_jobs = row.job_clients.len() - static_jobs.len();
                if !static_jobs.is_empty() {
                    project["job_clients"] = json!(static_jobs);
                }
                if oauth_jobs > 0 {
                    project["oauth_jobs"] = json!(oauth_jobs);
                }
            }
            if !row.oauth_readers.is_empty() {
                project["oauth_readers"] = json!(row.oauth_readers.len());
            }
            if !row.oauth_writers.is_empty() {
                project["oauth_writers"] = json!(row.oauth_writers.len());
            }
            project
        }).collect::<Vec<_>>()})
    }

    pub(crate) fn call(
        &self,
        config: &Path,
        settings: &Configuration,
        client: &Client,
        args: Option<&Value>,
        record: impl Fn(AuditPhase) -> bool,
        authorized: impl Fn() -> bool,
    ) -> Result<String, String> {
        let args = args.ok_or("Expected exact SSH project arguments")?;
        let request: Request = serde_json::from_value(args.clone())
            .map_err(|_| "Expected exact SSH project arguments")?;
        self.audited(config, settings, client, record, authorized, || {
            self.execute(config, client, request)
        })
    }

    pub(crate) fn job(
        &self,
        config: &Path,
        settings: &Configuration,
        client: &Client,
        args: Option<&Value>,
        record: impl Fn(AuditPhase) -> bool,
        authorized: impl Fn() -> bool,
    ) -> Result<String, String> {
        let args = args.ok_or("Expected an exact SSH job request")?;
        let request: JobRequest = serde_json::from_value(args.clone())
            .map_err(|_| "Expected an exact SSH job request")?;
        let row = self
            .0
            .get(&request.project_id)
            .ok_or("SSH project unavailable or job grant required")?;
        let endpoint = row
            .job_clients
            .get(client.ssh_principal())
            .ok_or("SSH project unavailable or job grant required")?;
        let _slot = SLOTS
            .try_acquire()
            .map_err(|_| "External SSH workers are busy")?;
        let _admission = PolicyFile::input_snapshot(config, &settings.digest)
            .map_err(|_| "SSH project admission changed")?;
        if client.expires_at <= crate::http::unix_seconds() {
            return Err("SSH project admission expired".into());
        }
        self.audited(config, settings, client, record, authorized, || {
            row.connection
                .check_credentials(config, &endpoint.identity_file)?;
            job::call_endpoint(&row.connection, endpoint, request.job)
        })
    }

    pub(crate) fn mutate(
        &self,
        config: &Path,
        settings: &Configuration,
        client: &Client,
        args: Option<&Value>,
        record: impl Fn(AuditPhase) -> bool,
        authorized: impl Fn() -> bool,
    ) -> Result<String, String> {
        let args = args.ok_or("Expected an exact SSH project mutation")?;
        let request: MutationRequest = serde_json::from_value(args.clone())
            .map_err(|_| "Expected an exact SSH project mutation")?;
        let row = self
            .0
            .get(&request.project_id)
            .filter(|row| row.can_write(client.ssh_principal()))
            .ok_or("SSH project unavailable or write grant required")?;
        let identity = row
            .write_identity_file
            .as_deref()
            .ok_or("SSH writer identity unavailable")?;
        let _slot = SLOTS
            .try_acquire()
            .map_err(|_| "External SSH workers are busy")?;
        let _admission = PolicyFile::input_snapshot(config, &settings.digest)
            .map_err(|_| "SSH project admission changed")?;
        if client.expires_at <= crate::http::unix_seconds() {
            return Err("SSH project admission expired".into());
        }
        self.audited(config, settings, client, record, authorized, || {
            row.connection.check_credentials(config, identity)?;
            row.connection
                .mutate_using(&request.path, request.mutation, identity)
        })
    }

    fn audited(
        &self,
        config: &Path,
        settings: &Configuration,
        client: &Client,
        record: impl Fn(AuditPhase) -> bool,
        authorized: impl Fn() -> bool,
        execute: impl FnOnce() -> Result<String, String>,
    ) -> Result<String, String> {
        if !authorized() {
            return Err("SSH project authorization changed".into());
        }
        if !record(AuditPhase::Intent) {
            return Err("SSH project audit unavailable".into());
        }
        let result = execute();
        // Withhold the reply when the original admission is no longer current.
        let current = PolicyFile::input_snapshot(config, &settings.digest);
        let allowed =
            current.is_ok() && client.expires_at > crate::http::unix_seconds() && authorized();
        if !record(if result.is_ok() && allowed {
            AuditPhase::Success
        } else {
            AuditPhase::Failure
        }) {
            return Err("SSH project audit outcome unavailable".into());
        }
        if !allowed {
            return Err("SSH project admission changed".into());
        }
        result
    }

    fn execute(&self, config: &Path, client: &Client, request: Request) -> Result<String, String> {
        let (operation, project_id, path) = match request {
            Request::Discover {} => {
                return Ok(json!({
                    "projects": self.0.iter().filter(|(_, row)| row.can_read(client.ssh_principal()))
                        .map(|(id,row)| {
                            let mut project = json!({"id": id, "inspect": row.connection.inspect});
                            if row.can_write(client.ssh_principal()) && client.tools.contains(&Tool::SshProjectMutate) {
                                project["write"] = json!(true);
                            }
                            if row.job_clients.contains_key(client.ssh_principal()) && client.tools.contains(&Tool::SshProjectJob) {
                                project["jobs"] = json!(true);
                            }
                            project
                        })
                        .collect::<Vec<_>>()
                })
                .to_string());
            }
            Request::Read { project_id, path } => (Operation::Read, project_id, path),
            Request::List { project_id, path } => (Operation::List, project_id, path),
            Request::Stat { project_id, path } => (Operation::Stat, project_id, path),
        };
        let row = self
            .0
            .get(&project_id)
            .filter(|row| row.can_read(client.ssh_principal()))
            .ok_or("SSH project unavailable or not authorized")?;
        let _slot = SLOTS
            .try_acquire()
            .map_err(|_| "External SSH workers are busy")?;
        row.connection
            .check_credentials(config, &row.connection.identity_file)?;
        row.connection.call(operation, &path)
    }
}

impl Project {
    fn check_credentials(&self, config: &Path, identity: &str) -> Result<(), String> {
        let dir = config
            .parent()
            .ok_or("Missing policy directory")?
            .join(CREDENTIAL_DIRECTORY);
        let dir = open_operator_dir(&dir).map_err(|_| "SSH credential directory unavailable")?;
        if fs::fstat(&dir)
            .map_err(|_| "SSH credential directory unavailable")?
            .st_mode
            & 0o7777
            != 0o700
        {
            return Err("SSH credential directory must be private (0700)".into());
        }
        for path in [identity, self.known_hosts_file.as_str()] {
            let name = Path::new(path)
                .file_name()
                .ok_or("Invalid SSH credential filename")?;
            let fd = fs::openat(
                &dir,
                name,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| "SSH credential unavailable")?;
            let file = File::from(fd);
            checked_file(&file, 65_536)?;
            if fs::fstat(&file)
                .map_err(|_| "SSH credential unavailable")?
                .st_mode
                & 0o077
                != 0
            {
                return Err("SSH credential must be private (0600)".into());
            }
        }
        Ok(())
    }
}
