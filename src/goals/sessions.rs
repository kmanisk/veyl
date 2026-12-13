//! Paired-local coherent session metadata. The existing goal lock covers
//! every participating registry. No raw transcripts, credentials or proofs.
use super::*;

const PAGE: usize = 16;
const TIMELINE_PAGE: usize = 32;

#[derive(Clone, Copy, Ord, PartialOrd, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Source {
    Goal,
    Checkpoint,
    Native,
    Browser,
}

pub(super) struct Timeline(Vec<(u64, Source, u64, Value)>);

impl Timeline {
    pub(super) fn push(&mut self, at: u64, source: Source, sequence: u64, kind: Value) {
        self.0.push((at, source, sequence, kind));
    }
}

pub(crate) fn timeline(config: &Path, id: &str) -> Result<Value, String> {
    if !is_id(id) {
        return Err("Invalid goal identity".into());
    }
    let store = runner::open_goal_store(config)?;
    let mut registry = load(&store)?;
    retention::include_archive(&store, &mut registry, id)?;
    let goal = registry.goals.get(id).ok_or("Goal unavailable")?;
    let mut timeline = Timeline(Vec::new());
    timeline.push(goal.created_at, Source::Goal, 1, json!("created"));
    for (index, row) in goal.checkpoints.iter().enumerate() {
        timeline.push(row.at, Source::Checkpoint, index as u64 + 1, json!("saved"));
    }
    goal.execution.session_timeline(&mut timeline);
    browser::session_timeline(&store, id, &mut timeline)?;
    let Timeline(mut rows) = timeline;
    rows.sort_unstable_by_key(|(at, source, sequence, _)| (*at, *source, *sequence));
    let first = rows.len().saturating_sub(TIMELINE_PAGE);
    let events: Vec<_> = rows.into_iter().skip(first).map(|(at, source, sequence, kind)| {
        json!({"at":at,"source":source,"sequence":sequence.to_string(),"kind":kind})
    }).collect();
    Ok(json!({"goal_id":id,"events":events,"older_retained":first>0}))
}

pub(crate) fn owner_state(
    config: &Path,
    id: &str,
    owner: &Owner<'_>,
) -> Result<Option<(u64, Value)>, String> {
    let store = runner::open_goal_store(config)?;
    let mut registry = load(&store)?;
    retention::include_archive(&store, &mut registry, id)?;
    Ok(registry.goals.get(id).filter(|goal| goal.owned_by(Some(owner))).map(|goal| {
        (goal.revision, json!({
            "goal_id":id, "state":goal.state, "updated_at":goal.updated_at
        }))
    }))
}

pub(crate) fn inspect(config: &Path, id: &str) -> Result<Value, String> {
    if !is_id(id) {
        return Err("Invalid goal identity".into());
    }
    let store = runner::open_goal_store(config)?;
    let mut registry = load(&store)?;
    retention::include_archive(&store, &mut registry, id)?;
    let goal = registry.goals.get(id).ok_or("Goal unavailable")?;
    let checkpoints: Vec<_> = goal
        .checkpoints
        .iter()
        .enumerate()
        .rev()
        .take(PAGE)
        .map(|(index, row)| json!({"index":index+1,"at":row.at}))
        .collect();
    let jobs: Vec<_> = goal
        .jobs
        .iter()
        .rev()
        .take(PAGE)
        .map(|job| {
            // This is a link, not a job authorization. Do not claim the receipt
            // has been reverified by this diagnostic read.
            json!({"job_id":job,"has_retained_receipt":goal.job_receipts.contains_key(job)})
        })
        .collect();
    Ok(json!({
        "goal_id":id,
        "revision":goal.revision.to_string(),
        "state":goal.state,
        "created_at":goal.created_at,
        "updated_at":goal.updated_at,
        "checkpoints":{"total":goal.checkpoints.len(),"recent":checkpoints},
        "linked_jobs":{"total":goal.jobs.len(),"recent":jobs},
        "native":goal.execution.session_summary(PAGE),
        "workers":goal.workers.session_summary(PAGE),
        "browser":browser::session_summary(&store,id,PAGE)?,
    }))
}
