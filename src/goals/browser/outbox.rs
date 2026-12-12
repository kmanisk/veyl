//! Ordered operator inputs for ordinary authorized browser turns.
//! This is part of the existing enrollment transaction, never a send API.
use super::*;
use std::collections::VecDeque;

const MAX_INPUT: usize = 2048;
const MAX_PENDING: usize = 8;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Outbox {
    revision: u64,
    entry: Option<Entry>,
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    pending: VecDeque<QueuedInput>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct QueuedInput {
    goal_revision: u64,
    text: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
enum Entry {
    Queued(QueuedInput),
    Reserved { delivery: String, text: String },
}

fn input_valid(text: &str) -> bool {
    !text.trim().is_empty()
        && text.len() <= MAX_INPUT
        && !text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
}

impl Outbox {
    pub(super) fn empty(&self) -> bool {
        self.revision == 0 && self.entry.is_none() && self.pending.is_empty()
    }

    pub(super) fn valid(&self, delivery: &Delivery) -> bool {
        if self.count() > MAX_PENDING
            || self
                .inputs()
                .any(|row| self.revision == 0 || row.goal_revision == 0 || !input_valid(&row.text))
        {
            return false;
        }
        match (&self.entry, delivery) {
            (
                _,
                Delivery::BootstrapReady
                | Delivery::BootstrapClaimed { .. }
                | Delivery::BootstrapSending { .. },
            ) if self.queued() => false,
            (None, _) => true,
            (Some(Entry::Queued(_)), _) => matches!(
                delivery,
                Delivery::Ready | Delivery::Delivered { .. } | Delivery::BootstrapDelivered { .. }
            ),
            (Some(Entry::Reserved { delivery: id, text }), _) => {
                self.revision > 0
                    && input_valid(text)
                    && is_id(id)
                    && matches!(delivery, Delivery::Claimed { id: expected, .. }
                        | Delivery::Sending { id: expected, .. }
                        | Delivery::Delivered { id: expected, .. } if expected == id)
            }
        }
    }

    pub(super) fn rearmed<'a>(history: impl Iterator<Item = &'a Outbox>) -> Result<Self, String> {
        let revision = history
            .map(|row| row.revision)
            .max()
            .map(|revision| {
                revision
                    .checked_add(1)
                    .ok_or("Input outbox revision exhausted")
            })
            .transpose()?
            .unwrap_or(0);
        Ok(Self {
            revision,
            ..Self::default()
        })
    }

    fn advance(&mut self) -> Result<(), String> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Input outbox revision exhausted")?;
        Ok(())
    }

    pub(super) fn queued(&self) -> bool {
        self.inputs().next().is_some()
    }

    pub(super) fn stale(&self, revision: u64) -> bool {
        self.inputs()
            .next()
            .is_some_and(|row| row.goal_revision != revision)
    }

    fn first_entry(&self) -> Option<&QueuedInput> {
        match &self.entry {
            Some(Entry::Queued(row)) => Some(row),
            _ => None,
        }
    }

    fn inputs(&self) -> impl Iterator<Item = &QueuedInput> {
        self.first_entry().into_iter().chain(&self.pending)
    }

    fn count(&self) -> usize {
        self.pending.len() + usize::from(self.first_entry().is_some())
    }

    fn cancel(&mut self, index: usize) -> Result<(), String> {
        match (self.first_entry(), index) {
            (Some(_), 0) => self.entry = None,
            (head, index) => {
                self.pending
                    .remove(index - usize::from(head.is_some()))
                    .ok_or("No queued input at that position")?;
            }
        }
        self.advance()
    }

    pub(super) fn reserve(&mut self, id: &str, revision: u64) -> Result<(), String> {
        if self.stale(revision) {
            return Err("Queued input revision changed".into());
        }
        // Fence every delivery, including ordinary sends without queued
        // input. An empty view from before a turn is not a fresh edit grant.
        self.advance()?;
        let next = match self.entry.take() {
            Some(Entry::Queued(row)) => Some(row),
            _ => self.pending.pop_front(),
        };
        self.entry = next.map(|row| Entry::Reserved {
            delivery: id.to_owned(),
            text: row.text,
        });
        Ok(())
    }

    // Reset a resolved record when leaving its conversation. Never copy
    // queued input to a new provider route or bootstrap attempt.
    pub(super) fn reset(&mut self) -> Result<(), String> {
        self.advance()?;
        self.entry = None;
        self.pending.clear();
        Ok(())
    }

    pub(super) fn prompt(&self, goal: &str, id: &str, loop_mode: bool) -> String {
        let mut value = super::prompt(goal, id, loop_mode);
        if let Some(Entry::Reserved { delivery, text }) = &self.entry
            && delivery == id
        {
            value.push_str("\n\nExplicit operator input for this continuation (within the existing approved goal and grants):\n");
            value.push_str(text);
        }
        value
    }

    pub(super) fn view(&self, e: &Enrollment, goal_revision: u64) -> Value {
        let queued = self.inputs().next();
        let (phase, bytes, bound_revision) = match (&self.entry, queued) {
            (Some(Entry::Reserved { text, .. }), _) if e.uncertain() => {
                ("reserved", text.len(), None)
            }
            (_, Some(row)) => (
                if row.goal_revision == goal_revision {
                    "queued"
                } else {
                    "stale"
                },
                row.text.len(),
                Some(row.goal_revision.to_string()),
            ),
            (Some(Entry::Reserved { text, .. }), None) => ("delivered", text.len(), None),
            _ => ("empty", 0, None),
        };
        let count = self.count();
        let can_queue = !e.stopped
            && !e.uncertain()
            && e.remaining > 0
            && e.deadline > crate::http::unix_seconds()
            && !matches!(e.delivery, Delivery::BootstrapReady);
        json!({"revision":self.revision.to_string(),"goal_revision":goal_revision.to_string(),
            "conversation":e.conversation,"phase":phase,"bytes":bytes,"bound_revision":bound_revision,
            "pending_count":count, "can_queue":can_queue,
            "can_append":can_queue && count < queue_limit(e),
            "can_revalidate":can_queue && self.inputs().any(|row| row.goal_revision != goal_revision),
            "can_cancel":self.queued() && !e.uncertain()})
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Change {
    Queue { text: String },
    Append { text: String },
    Cancel {},
    CancelAt { index: usize },
    Revalidate {},
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    goal_id: String,
    conversation: String,
    revision: String,
    goal_revision: String,
    change: Change,
    confirm: bool,
}

fn queue_limit(e: &Enrollment) -> usize {
    MAX_PENDING.min(e.remaining as usize)
}

pub(super) fn change(config: &Path, req: Request) -> Result<Value, String> {
    if !req.confirm || !is_id(&req.goal_id) || !message_id(&req.conversation) {
        return Err("Confirm the exact local input change".into());
    }
    let (_guard, settings, policy) = policy(config)?;
    let store = super::super::runner::open_goal_store(config)?;
    let goals = load(&store)?;
    let goal = goals.goals.get(&req.goal_id).ok_or("Goal unavailable")?;
    let browser = store.goal_browser_records()?;
    let mut sessions = BrowserRegistry::read(&browser)?;
    let mut e = sessions
        .entries
        .get(&req.conversation)
        .filter(|e| e.goal == req.goal_id)
        .cloned()
        .ok_or("Browser enrollment unavailable")?;
    if req.revision != e.outbox.revision.to_string()
        || req.goal_revision != goal.revision.to_string()
        || e.uncertain()
    {
        return Err("Inspect the current goal and input outbox before editing".into());
    }
    if !matches!(&req.change, Change::Cancel {} | Change::CancelAt { .. })
        && (e.stopped
            || e.remaining == 0
            || e.deadline <= crate::http::unix_seconds()
            || e.policy != policy
            || matches!(e.delivery, Delivery::BootstrapReady)
            || matches!(autonomy_admission(&store)?, AutonomyAdmission::Disabled)
            || !goal_allowed(goal, &store, &settings)?)
    {
        return Err("Input requires an actionable existing enrollment".into());
    }
    let append = matches!(&req.change, Change::Append { .. });
    match req.change {
        Change::Queue { text } | Change::Append { text } => {
            let count = e.outbox.count();
            if !input_valid(&text) {
                return Err("Expected bounded operator input text".into());
            }
            if append && count >= queue_limit(&e) {
                return Err("The input queue reached its limit for this enrollment".into());
            }
            let input = QueuedInput {
                goal_revision: goal.revision,
                text,
            };
            if append && count > 0 {
                e.outbox.pending.push_back(input);
            } else {
                if e.outbox.first_entry().is_none() && count > 0 {
                    e.outbox.pending.pop_front();
                }
                e.outbox.entry = Some(Entry::Queued(input));
            }
            e.outbox.advance()?;
        }
        Change::Cancel {} => e.outbox.cancel(0)?,
        Change::CancelAt { index } => e.outbox.cancel(index)?,
        Change::Revalidate {} => {
            if !e
                .outbox
                .inputs()
                .any(|row| row.goal_revision != goal.revision)
            {
                return Err("No stale queued inputs to confirm".into());
            }
            if let Some(Entry::Queued(row)) = &mut e.outbox.entry {
                row.goal_revision = goal.revision;
            }
            for row in &mut e.outbox.pending {
                row.goal_revision = goal.revision;
            }
            e.outbox.advance()?;
        }
    }
    record(&settings, &e.goal, AuditPhase::Intent)?;
    sessions.save(&browser, &e)?;
    record(&settings, &e.goal, AuditPhase::Success)?;
    Ok(e.outbox.view(&e, goal.revision))
}
