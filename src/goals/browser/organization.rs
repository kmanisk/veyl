//! Local project organization is metadata, never a provider or job grant.
use super::{BrowserRegistry, is_id, load, message_id, policy, project_scope, record};
use mcp_gateway::security::audit::AuditPhase;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Assignment {
    revision: u64,
    group: Option<String>,
    previous: Option<Previous>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Previous {
    group: Option<String>,
}

fn valid_group(group: &str) -> bool {
    !group.is_empty()
        && group.trim() == group
        && group.chars().count() <= 60
        && !group.chars().any(char::is_control)
}

impl Assignment {
    // Archived incarnations are retained, never silently evicted. A
    // fresh enrollment of the same goal/conversation must not accept
    // a dashboard revision captured before it was stopped and rearmed.
    pub(super) fn rearmed<'a>(history: impl Iterator<Item = &'a Self>) -> Result<Self, String> {
        let revision = match history.map(|assignment| assignment.revision).max() {
            Some(previous) => previous
                .checked_add(1)
                .ok_or("Organization revision exhausted")?,
            None => 0,
        };
        Ok(Self {
            revision,
            ..Self::default()
        })
    }

    pub(super) fn empty(&self) -> bool {
        self.revision == 0
    }

    pub(super) fn valid(&self) -> bool {
        if self.empty() {
            return self.group.is_none() && self.previous.is_none();
        }
        self.group.as_deref().is_none_or(valid_group)
            && self.previous.as_ref().is_none_or(|previous| {
                previous.group.as_deref().is_none_or(valid_group) && previous.group != self.group
            })
    }

    pub(super) fn view(&self) -> Value {
        json!({"revision":self.revision,"group":self.group,"undo_available":self.previous.is_some()})
    }

    fn references(&self, group: &str) -> bool {
        self.group.as_deref() == Some(group)
            || self
                .previous
                .as_ref()
                .is_some_and(|p| p.group.as_deref() == Some(group))
    }

    // Catalog mutations are not individual chat moves: a deleted group
    // must not be resurrected by an older undo or stale revision.
    fn relabel(&mut self, old: &str, new: Option<&str>) -> Result<(), String> {
        if !self.references(old) {
            return Ok(());
        }
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Organization revision exhausted")?;
        if self.group.as_deref() == Some(old) {
            self.group = new.map(str::to_owned);
            if new.is_none() {
                self.previous = None;
            }
        }
        if self
            .previous
            .as_ref()
            .is_some_and(|p| p.group.as_deref() == Some(old))
        {
            if let Some(new) = new {
                self.previous = Some(Previous {
                    group: Some(new.to_owned()),
                });
            } else {
                self.previous = None;
            }
        }
        if self
            .previous
            .as_ref()
            .is_some_and(|p| p.group == self.group)
        {
            self.previous = None;
        }
        Ok(())
    }

    fn change(&mut self, revision: u64, change: Change) -> Result<(), String> {
        if revision != self.revision {
            return Err("Inspect current project organization before changing it".into());
        }
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or("Organization revision exhausted")?;
        let next = match change {
            Change::Move { group } if valid_group(&group) => Some(group),
            Change::Move { .. } => return Err("Group name must contain 1–60 non-control characters, without surrounding whitespace".into()),
            Change::Clear => None,
            Change::Undo => {
                let previous = self.previous.take().ok_or("No organization change to undo")?;
                self.group = previous.group;
                self.revision = next_revision;
                return Ok(());
            }
        };
        if next == self.group {
            return Err("Organization is unchanged".into());
        }
        self.previous = Some(Previous {
            group: std::mem::replace(&mut self.group, next),
        });
        self.revision = next_revision;
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Move { group: String },
    Clear,
    Undo,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    goal_id: String,
    conversation: String,
    project_scope: String,
    revision: u64,
    change: Change,
    confirm: bool,
}

pub(super) fn apply(config: &Path, request: Request) -> Result<Value, String> {
    if !request.confirm
        || !is_id(&request.goal_id)
        || !message_id(&request.conversation)
        || project_scope(&request.project_scope) != Some(request.project_scope.as_str())
    {
        return Err("Confirm the exact enrolled project conversation".into());
    }
    let (_guard, settings, _) = policy(config)?;
    let store = super::super::runner::open_goal_store(config)?;
    let browser = store.goal_browser_records()?;
    let mut sessions = BrowserRegistry::read(&browser)?;
    let enrollment = sessions
        .entries
        .get_mut(&request.conversation)
        .filter(|e| {
            e.goal == request.goal_id
                && e.project_scope.as_deref() == Some(request.project_scope.as_str())
                && !e.uncertain()
        })
        .ok_or("Project enrollment unavailable or unsettled")?;
    enrollment
        .organization
        .change(request.revision, request.change)?;
    let view = enrollment.organization.view();
    record(&settings, &request.goal_id, AuditPhase::Intent)?;
    sessions.write(&browser)?;
    record(&settings, &request.goal_id, AuditPhase::Success)?;
    Ok(view)
}

// Explicit names survive removal of their last member. Existing implicit
// labels remain valid; migration does not rewrite any enrollment.
const MAX_EXPLICIT_PER_PROJECT: usize = 16;
const MAX_EXPLICIT_TOTAL: usize = 64;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Catalog {
    revision: u64,
    projects: BTreeMap<String, BTreeSet<String>>,
}

impl Catalog {
    pub(super) fn empty(&self) -> bool {
        self.revision == 0 && self.projects.is_empty()
    }

    pub(super) fn valid(&self) -> bool {
        if self.revision == 0 {
            return self.projects.is_empty();
        }
        self.projects.len() <= MAX_EXPLICIT_TOTAL
            && self.projects.values().map(BTreeSet::len).sum::<usize>() <= MAX_EXPLICIT_TOTAL
            && self.projects.iter().all(|(scope, groups)| {
                project_scope(scope) == Some(scope.as_str())
                    && !groups.is_empty()
                    && groups.len() <= MAX_EXPLICIT_PER_PROJECT
                    && groups.iter().all(|group| valid_group(group))
            })
    }

    fn names<'a>(&'a self, scope: &str) -> impl Iterator<Item = &'a str> + use<'a> {
        self.projects
            .get(scope)
            .into_iter()
            .flatten()
            .map(String::as_str)
    }

    fn remove(&mut self, scope: &str, group: &str) {
        if let Some(groups) = self.projects.get_mut(scope) {
            groups.remove(group);
            if groups.is_empty() {
                self.projects.remove(scope);
            }
        }
    }
}

// The snapshot covers the exact scope, current enrollment identities,
// all membership revisions/undo state, and monotonic catalog revision.
// It is a compare-and-swap token, not an authentication credential.
fn catalog_token(sessions: &BrowserRegistry, scope: &str) -> String {
    let entries: Vec<_> = sessions
        .entries
        .values()
        .filter(|entry| entry.project_scope.as_deref() == Some(scope))
        .map(|entry| {
            json!({
                "goal":entry.goal,"conversation":entry.conversation,
                "organization":entry.organization,"uncertain":entry.uncertain()
            })
        })
        .collect();
    let payload = json!({
        "scope":scope, "revision":sessions.group_catalog.revision,
        "groups":sessions.group_catalog.names(scope).collect::<Vec<_>>(),
        "entries":entries
    });
    format!("{:x}", Sha256::digest(payload.to_string().as_bytes()))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum CatalogChange {
    Create { name: String },
    Rename { group: String, name: String },
    Delete { group: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CatalogRequest {
    project_scope: String,
    expected: String,
    change: CatalogChange,
    confirm: bool,
}

pub(super) fn apply_catalog(config: &Path, request: CatalogRequest) -> Result<Value, String> {
    let scope = request.project_scope.as_str();
    if !request.confirm || project_scope(scope) != Some(scope) {
        return Err("Confirm the exact project catalog change".into());
    }
    let (_guard, settings, _) = policy(config)?;
    let store = super::super::runner::open_goal_store(config)?;
    let browser = store.goal_browser_records()?;
    let mut sessions = BrowserRegistry::read(&browser)?;
    if !sessions
        .entries
        .values()
        .any(|entry| entry.project_scope.as_deref() == Some(scope))
    {
        return Err("Project has no current enrollment".into());
    }
    if request.expected != catalog_token(&sessions, scope) {
        return Err("Inspect the current project catalog before changing it".into());
    }
    let mut names: BTreeSet<String> = sessions
        .group_catalog
        .names(scope)
        .map(str::to_owned)
        .collect();
    names.extend(
        sessions
            .entries
            .values()
            .filter(|entry| entry.project_scope.as_deref() == Some(scope))
            .filter_map(|entry| entry.organization.group.clone()),
    );
    let (old, new) = match request.change {
        CatalogChange::Create { name } => (None, Some(name)),
        CatalogChange::Rename { group, name } => (Some(group), Some(name)),
        CatalogChange::Delete { group } => (Some(group), None),
    };
    if old.as_ref().is_some_and(|name| !names.contains(name))
        || new
            .as_ref()
            .is_some_and(|name| !valid_group(name) || names.contains(name))
    {
        return Err("Group unavailable or name invalid or already used".into());
    }
    if let Some(old) = &old {
        if sessions.entries.values().any(|entry| {
            entry.project_scope.as_deref() == Some(scope)
                && entry.organization.references(old)
                && entry.uncertain()
        }) {
            return Err("Settle affected enrollment receipts before editing the group".into());
        }
        for entry in sessions
            .entries
            .values_mut()
            .filter(|entry| entry.project_scope.as_deref() == Some(scope))
        {
            entry.organization.relabel(old, new.as_deref())?;
        }
        sessions.group_catalog.remove(scope, old);
    }
    if let Some(new) = new {
        sessions
            .group_catalog
            .projects
            .entry(scope.to_owned())
            .or_default()
            .insert(new);
    }
    sessions.group_catalog.revision = sessions
        .group_catalog
        .revision
        .checked_add(1)
        .ok_or("Catalog revision exhausted")?;
    if !sessions.group_catalog.valid() {
        return Err("Project group catalog capacity reached".into());
    }
    let audit = format!("project/{scope}");
    record(&settings, &audit, AuditPhase::Intent)?;
    sessions.write(&browser)?;
    record(&settings, &audit, AuditPhase::Success)?;
    Ok(json!({"status":"catalog_updated"}))
}

// The paired local operator can browse the bounded current enrollment
// ledger without scanning all goals or exposing delivery/receipt data.
// Group names are scoped by exact canonical provider project identity.
pub(super) fn overview(config: &Path) -> Result<Value, String> {
    let store = super::super::runner::open_goal_store(config)?;
    let goals = load(&store)?;
    let browser = store.goal_browser_records()?;
    let sessions = BrowserRegistry::read(&browser)?;
    type Groups<'a> = BTreeMap<Option<&'a str>, Vec<Value>>;
    let mut projects: BTreeMap<&str, Groups<'_>> = BTreeMap::new();
    for enrollment in sessions.entries.values() {
        let Some(scope) = enrollment.project_scope.as_deref() else {
            continue;
        };
        let Some(goal) = goals.goals.get(&enrollment.goal) else {
            continue;
        };
        projects
            .entry(scope)
            .or_default()
            .entry(enrollment.organization.group.as_deref())
            .or_default()
            .push(json!({
                "goal_id": enrollment.goal,
                "description": goal.description.chars().take(256).collect::<String>(),
                "status": enrollment.state()
            }));
    }
    for (scope, groups) in &mut projects {
        for name in sessions.group_catalog.names(scope) {
            groups.entry(Some(name)).or_default();
        }
    }
    Ok(
        json!({"projects":projects.into_iter().map(|(scope, groups)| {
        json!({"project_scope":scope,"catalog_token":catalog_token(&sessions,scope),"related_folders_supported":true,"groups":groups.into_iter().map(|(group, chats)| {
            json!({"group":group,"chats":chats})
        }).collect::<Vec<_>>()})
    }).collect::<Vec<_>>() }),
    )
}
