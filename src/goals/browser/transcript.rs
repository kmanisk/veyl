//! Operator-captured visible text, stored separately from dispatch authority.
use super::*;

const MAX_TURNS: usize = 16;
const MAX_TEXT: usize = 1536;
const RETAIN_SECONDS: u64 = 7 * 24 * 60 * 60;

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Turn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    assistant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_key: Option<String>,
    user_text: String,
    assistant_text: String,
}

impl Turn {
    fn valid(&self) -> bool {
        let identity_valid = match (&self.user, &self.assistant, &self.turn_key) {
            (Some(user), Some(assistant), None) => {
                message_id(user) && message_id(assistant) && user != assistant
            }
            (None, None, Some(key)) => message_id(key),
            _ => false,
        };
        identity_valid
            && [&self.user_text, &self.assistant_text]
                .into_iter()
                .all(|text| {
                    !text.trim().is_empty()
                        && text.len() <= MAX_TEXT
                        && text
                            .chars()
                            .all(|c| !c.is_control() || matches!(c, '\n' | '\t' | '\r'))
                })
    }

    fn same_provider_turn(&self, other: &Self) -> bool {
        self.assistant == other.assistant && self.turn_key == other.turn_key
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Row {
    sequence: u64,
    goal: String,
    conversation: String,
    captured_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    event_sequence: Option<u64>,
    turn: Turn,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Captures {
    sequence: u64,
    rows: Vec<Row>,
}

impl Captures {
    fn load(store: &Store) -> Result<Self, String> {
        let captures: Self = store
            .read_optional()?
            .map(decode)
            .transpose()?
            .unwrap_or_default();
        if captures.rows.len() > MAX_TURNS
            || !captures
                .rows
                .windows(2)
                .all(|rows| rows[0].sequence < rows[1].sequence)
            || !captures.rows.iter().enumerate().all(|(index, row)| {
                row.sequence != 0
                    && row.sequence <= captures.sequence
                    && row.captured_at != 0
                    && is_id(&row.goal)
                    && message_id(&row.conversation)
                    && row.turn.valid()
                    && !captures.rows[..index].iter().any(|previous| {
                        previous.goal == row.goal
                            && previous.conversation == row.conversation
                            && previous.turn.same_provider_turn(&row.turn)
                    })
            })
        {
            return Err("Transcript state unavailable".into());
        }
        Ok(captures)
    }

    fn save(&self, store: &Store) -> Result<(), String> {
        store.write(&json!(self), false)
    }

    fn expire(&mut self, now: u64) {
        self.rows
            .retain(|row| now.saturating_sub(row.captured_at) < RETAIN_SECONDS);
    }
}

pub(super) fn capture(
    store: &Store,
    enrollment: &Enrollment,
    settings: &crate::http::admission::Configuration,
    turn: Turn,
) -> Result<Value, String> {
    if !turn.valid() {
        return Err("Visible turn text or identity is invalid".into());
    }
    let records = store.goal_transcript_records()?;
    let mut captures = Captures::load(&records)?;
    let captured_at = crate::http::unix_seconds();
    captures.expire(captured_at);
    if let Some(existing) = captures.rows.iter().find(|row| {
        row.goal == enrollment.goal
            && row.conversation == enrollment.conversation
            && row.turn.same_provider_turn(&turn)
    }) {
        if existing.turn != turn {
            return Err("Visible turn differs from the retained capture".into());
        }
        return Ok(json!({
            "ok":true, "saved":true, "duplicate":true, "status":"transcript_captured",
            "sequence":existing.sequence.to_string()
        }));
    }
    if captures.rows.len() >= MAX_TURNS {
        return Err("Transcript capacity reached. Review and clear retained turns".into());
    }
    captures.sequence = captures
        .sequence
        .checked_add(1)
        .ok_or("Transcript sequence exhausted")?;
    record(settings, &enrollment.goal, AuditPhase::Intent)?;
    let event_sequence = super::super::chronological::visible(store, &enrollment.goal, captured_at)?;
    captures.rows.push(Row {
        sequence: captures.sequence,
        goal: enrollment.goal.clone(),
        conversation: enrollment.conversation.clone(),
        captured_at,
        event_sequence: Some(event_sequence),
        turn,
    });
    captures.save(&records)?;
    record(settings, &enrollment.goal, AuditPhase::Success)?;
    Ok(json!({
        "ok":true, "saved":true, "duplicate":false, "status":"transcript_captured",
        "sequence":captures.sequence.to_string()
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Clear {
    confirm: bool,
    sequence: String,
}

pub(crate) fn dashboard(config: &Path, id: &str, clear: Option<Clear>) -> Result<Value, String> {
    if !is_id(id) {
        return Err("Invalid goal identity".into());
    }
    let (_policy, settings, _) = policy(config)?;
    let store = super::super::runner::open_goal_store(config)?;
    let goals = load(&store)?;
    let goal = goals.goals.get(id).ok_or("Goal unavailable")?;
    let _owner = super::super::review::owner_guard(config, &settings, goal)?;
    let records = store.goal_transcript_records()?;
    let mut captures = Captures::load(&records)?;
    captures.expire(crate::http::unix_seconds());
    let sequence = captures
        .rows
        .iter()
        .rev()
        .find(|row| row.goal == id)
        .map_or(0, |row| row.sequence)
        .to_string();
    if let Some(clear) = clear {
        if !clear.confirm || sequence == "0" || clear.sequence != sequence {
            return Err("Clear requires confirmation of the current transcript sequence".into());
        }
        captures.rows.retain(|row| row.goal != id);
        record(&settings, id, AuditPhase::Intent)?;
        captures.save(&records)?;
        record(&settings, id, AuditPhase::Success)?;
        return Ok(json!({"cleared":true}));
    }
    let turns = captures
        .rows
        .iter()
        .filter(|row| row.goal == id)
        .map(|row| {
            json!({
                    "sequence":row.sequence.to_string(), "source":"chatgpt_visible_turn",
                    "conversation":row.conversation, "captured_at":row.captured_at,
            "provider_reference":row.turn.turn_key.as_ref().or(row.turn.assistant.as_ref()),
            "provider_identity":if row.turn.turn_key.is_some() {"turn_key"} else {"message_pair"},
                    "user_text":row.turn.user_text, "assistant_text":row.turn.assistant_text
                })
        })
        .collect::<Vec<_>>();
    Ok(json!({"goal_id":id,"turns":turns,"sequence":sequence}))
}


pub(in crate::goals) fn event_texts(
    store: &Store,
    goal: &str,
) -> Result<std::collections::BTreeMap<u64, (String, String)>, String> {
    let mut captures = Captures::load(&store.goal_transcript_records()?)?;
    captures.expire(crate::http::unix_seconds());
    Ok(captures.rows.into_iter().filter_map(|row| {
        let sequence = row.event_sequence.filter(|_| row.goal == goal)?;
        Some((sequence, (row.turn.user_text, row.turn.assistant_text)))
    }).collect())
}
