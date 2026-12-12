//! Local project annotations over the goal owner's existing approved roots.
use super::{BrowserRegistry, load, policy, project_scope, record};
use mcp_gateway::security::audit::AuditPhase;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

const MAX_PROJECTS: usize = 16;
const MAX_FOLDERS: usize = 10;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    revision: u64,
    projects: BTreeMap<String, Project>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Project {
    owner: String,
    workspace: PathBuf,
    folders: BTreeMap<PathBuf, [u64; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Update {
    project_scope: String,
    expected: String,
    folders: Vec<PathBuf>,
    confirm: bool,
}

fn valid_path(path: &Path) -> bool {
    path.is_absolute()
        && path
            .to_str()
            .is_some_and(|text| text.len() < 1024 && !text.chars().any(char::is_control))
}

impl Catalog {
    fn valid(&self) -> bool {
        self.projects.len() <= MAX_PROJECTS
            && (self.projects.is_empty() || self.revision > 0)
            && self.projects.iter().all(|(scope, project)| {
                project_scope(scope) == Some(scope.as_str())
                    && !project.owner.is_empty()
                    && project.owner.len() <= 256
                    && valid_path(&project.workspace)
                    && !project.folders.is_empty()
                    && project.folders.len() <= MAX_FOLDERS
                    && project
                        .folders
                        .keys()
                        .all(|folder| valid_path(folder) && folder != &project.workspace)
            })
    }
}

pub(super) fn read(config: &Path, scope: &str) -> Result<Value, String> {
    access(config, scope, None)
}

pub(super) fn update(config: &Path, request: Update) -> Result<Value, String> {
    access(config, &request.project_scope, Some(&request))
}

fn access(config: &Path, scope: &str, request: Option<&Update>) -> Result<Value, String> {
    if project_scope(scope) != Some(scope) {
        return Err("Exact project scope required".into());
    }
    let (_policy, settings, _) = policy(config)?;
    let store = super::super::runner::open_goal_store(config)?;
    let goals = load(&store)?;
    let sessions = BrowserRegistry::read(&store.goal_browser_records()?)?;
    let mut project_goals = sessions
        .entries
        .values()
        .filter(|enrollment| enrollment.project_scope.as_deref() == Some(scope))
        .map(|enrollment| goals.goals.get(&enrollment.goal));
    let goal = project_goals
        .next()
        .flatten()
        .ok_or("Project has no current enrollment")?;
    if project_goals.any(|other| {
        other.is_none_or(|other| goal.owner != other.owner || goal.workspace != other.workspace)
    }) {
        return Err("Related folders require a single enrolled owner and workspace".into());
    }
    let mut available = BTreeMap::new();
    let now = crate::http::unix_seconds();
    if let Some(client) = settings.clients.iter().find(|client| {
        client.id == goal.owner
            && client.root == goal.workspace
            && !client.is_disabled()
            && client.expires_at > now
            && client.explicit_extra_roots
    }) {
        for root in &client.extra_roots {
            if valid_path(root.path())
                && crate::inspection::remote_project_allowed(root.path(), config, &settings)
                && let Ok(pinned) = root.strict_alias_scope()
                && let Ok(stat) = rustix::fs::fstat(pinned.directory())
            {
                available.insert(root.path(), [stat.st_dev, stat.st_ino]);
            }
        }
    }

    let records = store.goal_related_folder_records()?;
    let data = records.read_optional()?;
    let initial = data.is_none();
    let mut catalog: Catalog = data.map(super::decode).transpose()?.unwrap_or_default();
    if !catalog.valid() {
        return Err("Invalid related folder registry".into());
    }
    let token = |revision| {
        super::sha(
            json!([scope, goal.owner, goal.workspace, revision, available])
                .to_string()
                .as_bytes(),
        )
    };
    if let Some(request) = request {
        if !request.confirm || request.expected != token(catalog.revision) {
            return Err("Review the current project folders and confirm the change".into());
        }
        let unique: BTreeSet<_> = request.folders.iter().collect();
        if unique.len() != request.folders.len() || unique.len() > MAX_FOLDERS {
            return Err("Choose at most ten distinct related folders".into());
        }
        let saved = catalog
            .projects
            .get(scope)
            .filter(|project| project.owner == goal.owner && project.workspace == goal.workspace);
        let mut selected = BTreeMap::new();
        for folder in unique {
            // Keep an unavailable saved entry at its original identity.
            // Adding a new entry requires a currently approved descriptor.
            let identity = saved
                .and_then(|project| project.folders.get(folder))
                .or_else(|| available.get(folder.as_path()))
                .ok_or("Choose a folder from the owner's approved roots")?;
            selected.insert(folder.clone(), *identity);
        }
        if selected.is_empty() {
            catalog.projects.remove(scope);
        } else {
            catalog.projects.insert(
                scope.to_owned(),
                Project {
                    owner: goal.owner.clone(),
                    workspace: goal.workspace.clone(),
                    folders: selected,
                },
            );
        }
        catalog.revision = catalog
            .revision
            .checked_add(1)
            .ok_or("Folder revision exhausted")?;
        if !catalog.valid() {
            return Err("Related folder registry capacity reached".into());
        }
        let audit = format!("project/{scope}/related-folders");
        record(&settings, &audit, AuditPhase::Intent)?;
        if let Err(error) = records.write(&json!(catalog), initial) {
            let _ = record(&settings, &audit, AuditPhase::Uncertain);
            return Err(error);
        }
        record(&settings, &audit, AuditPhase::Success)?;
    }
    let folders: Vec<_> = catalog
        .projects
        .get(scope)
        .filter(|project| project.owner == goal.owner && project.workspace == goal.workspace)
        .into_iter()
        .flat_map(|project| &project.folders)
        .map(
            |(path, id)| json!({"path":path,"available":available.get(path.as_path()) == Some(id)}),
        )
        .collect();
    Ok(json!({
        "token":token(catalog.revision),
        "available":available.keys().collect::<Vec<_>>(),
        "folders":folders
    }))
}
