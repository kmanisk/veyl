//! Archive under the goal lock. Until goals.json is replaced, the active
//! record wins, including after a crash between the two publications.
use super::*;
use mcp_gateway::security::audit::AuditSink;
use std::collections::BTreeSet;

const KEEP: usize = 8;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    goal: Goal,
    journal: Option<chronological::Journal>,
}

fn read(store: &Store, registry: &Registry, id: &str) -> Result<Option<Archive>, String> {
    if registry.goals.contains_key(id) || !is_id(id) {
        return Ok(None);
    }
    let Some(value) = store.goal_archive(id)?.read_optional()? else {
        return Ok(None);
    };
    validate_archive(value, id).map(Some)
}

fn validate_archive(value: Value, id: &str) -> Result<Archive, String> {
    let archive: Archive = decode(value)?;
    archive.goal.validate()?;
    if archive.goal.id != id
        || !archive.goal.state.terminal()
        || archive
            .journal
            .as_ref()
            .is_some_and(|journal| !journal.valid())
    {
        return Err("Invalid archived goal".into());
    }
    Ok(archive)
}

pub(super) fn lookup(store: &Store, registry: &Registry, id: &str) -> Result<Option<Goal>, String> {
    Ok(read(store, registry, id)?.map(|archive| archive.goal))
}

// Only use a hydrated registry for read-only requests.
pub(super) fn include_archive(
    store: &Store,
    registry: &mut Registry,
    id: &str,
) -> Result<(), String> {
    if let Some(archive) = read(store, registry, id)? {
        registry.goals.insert(id.to_owned(), archive.goal);
        if let Some(journal) = archive.journal {
            registry.chronology.insert(id.to_owned(), journal);
        }
    }
    Ok(())
}

pub(super) fn status(registry: &Registry) -> Value {
    let terminal = registry
        .goals
        .values()
        .filter(|g| g.state.terminal())
        .count();
    json!({"used":registry.goals.len(),"capacity":MAX_GOALS,"terminal":terminal,"keep":KEEP})
}

fn references(value: &Value, ids: &mut BTreeSet<String>) {
    match value {
        Value::String(s) if is_id(s) => {
            ids.insert(s.clone());
        }
        Value::Array(items) => items.iter().for_each(|v| references(v, ids)),
        Value::Object(map) => {
            for (key, child) in map {
                if is_id(key) {
                    ids.insert(key.clone());
                }
                references(child, ids);
            }
        }
        _ => {}
    }
}

pub(super) fn victims<'a>(
    store: &Store,
    registry: &'a Registry,
    current: Option<&str>,
    jobs_available: bool,
) -> Result<Vec<&'a Goal>, String> {
    let mut terminal: Vec<_> = registry
        .goals
        .values()
        .filter(|goal| goal.state.terminal())
        .collect();
    let pressure = registry.goals.len().saturating_sub(MAX_GOALS);
    if terminal.len() <= KEEP && pressure == 0 {
        return Ok(Vec::new());
    }
    let mut protected = BTreeSet::new();
    for sibling in [
        store.goal_browser_records()?,
        store.goal_schedule_records()?,
        store.goal_transcript_records()?,
        store.goal_related_folder_records()?,
    ] {
        if let Some(value) = sibling.read_optional()? {
            references(&value, &mut protected);
        }
    }
    terminal.sort_unstable_by_key(|g| (Some(g.id.as_str()) == current, g.updated_at, &g.id));
    let mut selected = Vec::new();
    let older = terminal.len().saturating_sub(KEEP);
    for (index, goal) in terminal.into_iter().enumerate() {
        if index >= older && selected.len() >= pressure {
            break;
        }
        if Some(goal.id.as_str()) != current
            && (jobs_available
                || (goal.jobs.is_empty() && goal.review.is_none() && goal.workers.is_empty()))
            && !goal.execution.is_active()
            && !goal.workers.active()
            && !protected.contains(&goal.id)
            && !store.goal_controller_live(&goal.id)?
        {
            selected.push(goal);
        }
    }
    if selected.len() < pressure {
        return Err("Goal storage is full".into());
    }
    Ok(selected)
}

// A crash may have left a signed receipt pinned after publication. Reuse
// startup reconciliation before removing its last live registry reference.
fn reconcile(goal: &Goal, path: &Path) -> std::io::Result<()> {
    let release = |owner: &str, id: &str, op: &crate::jobs::ScopedOperation, digest: &str| {
        crate::jobs::release_review_pin(path, owner, id, op, digest)
    };
    if let Some(review) = &goal.review {
        review.release_published_pin(release)?;
    }
    goal.workers.release_published_pins(release)?;
    crate::jobs::goal_evidence::release(
        path,
        &goal.id,
        &goal.owner,
        &[],
        &goal.jobs,
        &goal.job_receipts,
        true,
    )
}

pub(super) fn stage(
    store: &Store,
    registry: &Registry,
    selected: &[&Goal],
    jobs: Option<&Path>,
) -> Result<Value, String> {
    let mut data = json!(registry);
    for goal in selected {
        let id = goal.id.as_str();
        let journal = data
            .get_mut("chronology")
            .and_then(Value::as_object_mut)
            .and_then(|map| map.remove(id));
        let value = data["goals"]
            .as_object_mut()
            .and_then(|map| map.remove(id))
            .ok_or("Invalid retention selection")?;
        let archived = json!({"goal":value,"journal":journal});
        let destination = store.goal_archive(id)?;
        if let Some(path) = jobs {
            reconcile(goal, path)
                .map_err(|_| "Goal receipt pin reconciliation required before archival")?;
        }
        if let Some(existing) = destination.read_optional()? {
            if existing == archived {
                continue;
            }
            // The registry still owns the goal after an interrupted archive.
            // Preserve its previous snapshot if a retry advanced that same goal.
            let prior = validate_archive(existing.clone(), id)?.goal;
            if prior.revision >= goal.revision
                || prior.owner != goal.owner
                || prior.workspace != goal.workspace
                || prior.request_digest != goal.request_digest
                || prior.created_at != goal.created_at
            {
                return Err("Conflicting archived goal; inspect before cleanup".into());
            }
            let old = store.goal_archive_revision(id, prior.revision)?;
            match old.read_optional()? {
                Some(copy) if copy != existing => {
                    return Err("Conflicting archived revision".into());
                }
                Some(_) => (),
                None => old.write(&existing, false)?,
            }
        }
        destination.write(&archived, false)?;
    }
    Ok(data)
}

pub(super) fn cleanup(args: &[std::ffi::OsString]) -> Result<(), String> {
    let config = resolve_config(match args {
        [] => None,
        [flag, path] if flag == "--config" => Some(path.into()),
        _ => return Err("Usage: veyl goal cleanup [--config PATH]".into()),
    })?;
    let policy = crate::http::operator::PolicyFile::lock(&config, false)?;
    let settings = policy.snapshot()?;
    crate::http::operator::verify_approvals(&settings)?;
    let audit = AuditSink::open_with_limits(
        settings.audit_log.as_ref().ok_or("Goals require audit")?,
        settings.audit_limits,
    )
    .map_err(|_| "Goal audit unavailable")?;
    let store = Store::open_goals(&config)?;
    let registry = load(&store)?;
    let selected = victims(&store, &registry, None, settings.job_state_path().is_some())?;
    let before = registry.goals.len();
    if !selected.is_empty() {
        let record = |phase| {
            audit
                .record_runtime_mode(
                    "local_operator",
                    "goal_cleanup",
                    "standard",
                    phase,
                    crate::http::unix_seconds(),
                )
                .map_err(|_| "Goal cleanup audit unavailable")
        };
        record(AuditPhase::Intent)?;
        if let Err(error) = stage(&store, &registry, &selected, settings.job_state_path())
            .and_then(|data| store.write(&data, false))
        {
            let _ = record(AuditPhase::Uncertain);
            return Err(error);
        }
        record(AuditPhase::Success)?;
    }
    println!(
        "{}",
        json!({"before":before,"after":before-selected.len(),"archived":selected.len(),"keep":KEEP})
    );
    Ok(())
}
