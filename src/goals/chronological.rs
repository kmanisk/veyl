//! Bounded excerpts and tool metadata under the goal registry lock.
use super::*;

const RETAINED: usize = 64;
const PAGE_LIMIT: usize = 100;
const STREAM_LIMIT: usize = 4;
const KINDS: [&str; 5] = [
    "goal_created",
    "checkpoint",
    "visible_turn",
    "tool_call",
    "tool_result",
];

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Event {
    GoalCreated,
    Checkpoint,
    VisibleTurn,
    ToolCall {
        tool: String,
    },
    ToolResult {
        tool: String,
        call_sequence: u64,
        success: bool,
    },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Row {
    at: u64,
    sequence: u64,
    event: Event,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(transparent)]
pub(super) struct Journal(Vec<Row>);

impl Journal {
    pub(super) fn valid(&self) -> bool {
        self.0.len() <= RETAINED
            && self.0.windows(2).all(|pair| {
                pair[0].sequence.checked_add(1) == Some(pair[1].sequence)
                    && pair[0].at <= pair[1].at
            })
            && self.0.iter().all(|row| {
                row.sequence > 0
                    && row.at > 0
                    && match &row.event {
                        Event::ToolCall { tool } => Tool::parse(tool).is_some(),
                        Event::ToolResult {
                            tool,
                            call_sequence,
                            ..
                        } => {
                            Tool::parse(tool).is_some() && (1..row.sequence).contains(call_sequence)
                        }
                        _ => true,
                    }
            })
    }

    fn append(&mut self, at: u64, event: Event) -> Result<u64, String> {
        let (previous, latest) = self.0.last().map_or((0, 0), |row| (row.sequence, row.at));
        let sequence = previous.checked_add(1).ok_or("Event sequence exhausted")?;
        if self.0.len() == RETAINED {
            self.0.remove(0);
        }
        self.0.push(Row {
            at: at.max(latest),
            sequence,
            event,
        });
        Ok(sequence)
    }

    fn seed(goal: &Goal) -> Result<Self, String> {
        let mut journal = Self::default();
        journal.append(goal.created_at, Event::GoalCreated)?;
        for checkpoint in &goal.checkpoints {
            journal.append(checkpoint.at, Event::Checkpoint)?;
        }
        Ok(journal)
    }
}

fn journal<'a>(registry: &'a mut Registry, id: &str) -> Result<&'a mut Journal, String> {
    use std::collections::btree_map::Entry;
    Ok(match registry.chronology.entry(id.to_owned()) {
        Entry::Occupied(entry) => entry.into_mut(),
        Entry::Vacant(entry) => {
            let goal = registry.goals.get(id).ok_or("Goal unavailable")?;
            entry.insert(Journal::seed(goal)?)
        }
    })
}

pub(super) fn checkpoint(registry: &mut Registry, id: &str) -> Result<(), String> {
    journal(registry, id)?.append(crate::http::unix_seconds(), Event::Checkpoint)?;
    Ok(())
}

pub(super) fn visible(store: &Store, id: &str, at: u64) -> Result<u64, String> {
    let mut registry = load(store)?;
    let sequence = journal(&mut registry, id)?.append(at, Event::VisibleTurn)?;
    store.write(&json!(registry), false)?;
    Ok(sequence)
}

pub(crate) struct Call {
    goal: String,
    tool: String,
    sequence: u64,
}

pub(crate) fn start(
    config: &Path,
    owner: &Owner<'_>,
    conversation: &[u8; 32],
    policy_digest: &[u8; 32],
    tool: Tool,
) -> Result<Option<Call>, String> {
    let store = runner::open_goal_store(config)?;
    let Some(id) = browser::signed_conversation_goal(&store, conversation, policy_digest)? else {
        return Ok(None);
    };
    let mut registry = load(&store)?;
    if get(&registry, &id, Some(owner)).is_err() {
        return Ok(None);
    }
    let tool = match tool {
        Tool::CosApplyPatch => "apply_patch",
        Tool::CosExecCommand => "exec_command",
        Tool::CosWriteStdin => "write_stdin",
        _ => tool.name(),
    }
    .to_owned();
    let sequence = journal(&mut registry, &id)?.append(
        crate::http::unix_seconds(),
        Event::ToolCall { tool: tool.clone() },
    )?;
    store.write(&json!(registry), false)?;
    Ok(Some(Call {
        goal: id,
        tool,
        sequence,
    }))
}

impl Call {
    pub(crate) fn finish(self, config: &Path, success: bool) -> Result<(), String> {
        let store = runner::open_goal_store(config)?;
        let mut registry = load(&store)?;
        journal(&mut registry, &self.goal)?.append(
            crate::http::unix_seconds(),
            Event::ToolResult {
                tool: self.tool,
                call_sequence: self.sequence,
                success,
            },
        )?;
        store.write(&json!(registry), false)
    }
}

#[derive(Clone)]
pub(crate) struct Query {
    goal: String,
    after: u64,
    limit: usize,
    kinds: Vec<String>,
}

fn number(value: &str) -> Option<u64> {
    (!value.is_empty()
        && value.bytes().all(|b| b.is_ascii_digit())
        && (value.len() == 1 || !value.starts_with('0')))
    .then(|| value.parse().ok())
    .flatten()
}

impl Query {
    pub(crate) fn parse(raw: &str, path_id: Option<&str>) -> Option<Self> {
        if raw.len() > 512 {
            return None;
        }
        let values = if raw.is_empty() {
            BTreeMap::new()
        } else {
            mcp_gateway::http_common::oauth_http::parse_oauth_form(raw.as_bytes())?
        };
        if values
            .keys()
            .any(|key| !matches!(key.as_str(), "goal_id" | "after" | "limit" | "kinds"))
        {
            return None;
        }
        let goal = match (values.get("goal_id"), path_id) {
            (Some(id), None) => id.as_str(),
            (None, Some(id)) => id,
            _ => return None,
        };
        if !is_id(goal) {
            return None;
        }
        let after = values.get("after").map_or(Some(0), |v| number(v))?;
        let limit = usize::try_from(values.get("limit").map_or(Some(32), |v| number(v))?).ok()?;
        if !(1..=PAGE_LIMIT).contains(&limit) {
            return None;
        }
        let mut kinds = Vec::new();
        if let Some(value) = values.get("kinds") {
            for kind in value.split(',') {
                if !KINDS.contains(&kind) || kinds.iter().any(|k| k == kind) {
                    return None;
                }
                kinds.push(kind.to_owned());
            }
        }
        Some(Self {
            goal: goal.to_owned(),
            after,
            limit,
            kinds,
        })
    }

    pub(crate) fn stream(&mut self, cursor: Option<&str>) -> Option<()> {
        if let Some(cursor) = cursor {
            self.after = number(cursor)?;
        }
        self.limit = self.limit.min(STREAM_LIMIT);
        Some(())
    }

    pub(crate) fn after(&self) -> String {
        self.after.to_string()
    }

    pub(crate) fn advance(&mut self, page: &Value) {
        if let Some(after) = page["next_after"].as_str().and_then(number) {
            self.after = after;
        }
    }

    pub(crate) fn read(&self, config: &Path, owner: Option<&Owner<'_>>) -> Result<Value, String> {
        let store = runner::open_goal_store(config)?;
        let mut registry = load(&store)?;
        super::retention::include_archive(&store, &mut registry, &self.goal)?;
        let goal = get(&registry, &self.goal, owner)?;
        let legacy;
        let journal = if let Some(journal) = registry.chronology.get(&self.goal) {
            journal
        } else {
            legacy = Journal::seed(goal)?;
            &legacy
        };
        let high = journal.0.last().map_or(0, |row| row.sequence);
        if self.after > high {
            return Err("Event cursor is ahead of current revision".into());
        }
        let selected = |kind: &str| self.kinds.is_empty() || self.kinds.iter().any(|k| k == kind);
        let mut turns = if selected(KINDS[2])
            && journal
                .0
                .iter()
                .any(|row| row.sequence > self.after && matches!(row.event, Event::VisibleTurn))
        {
            browser::transcript::event_texts(&store, &self.goal)?
        } else {
            BTreeMap::new()
        };
        let mut next = self.after;
        let mut events = Vec::new();
        let mut has_more = false;
        for row in journal.0.iter().filter(|row| row.sequence > self.after) {
            let (kind, source, fields) = match &row.event {
                Event::GoalCreated => (KINDS[0], "goal", json!({})),
                Event::Checkpoint => (KINDS[1], "checkpoint", json!({})),
                Event::VisibleTurn => {
                    let Some((user, assistant)) = turns.remove(&row.sequence) else {
                        next = row.sequence;
                        continue;
                    };
                    (
                        KINDS[2],
                        "chatgpt_visible_turn",
                        json!({
                            "user_text": redact(&user), "assistant_text": redact(&assistant),
                        }),
                    )
                }
                Event::ToolCall { tool } => (
                    KINDS[3],
                    "provider",
                    json!({
                        "tool": tool, "summary": "Signed tool call", "status": "started",
                    }),
                ),
                Event::ToolResult {
                    tool,
                    call_sequence,
                    success,
                } => (
                    KINDS[4],
                    "provider",
                    json!({
                        "tool": tool, "summary": "Signed tool outcome",
                        "status": if *success { "success" } else { "error" },
                        "call_sequence": call_sequence.to_string(),
                    }),
                ),
            };
            if selected(kind) {
                if events.len() == self.limit {
                    has_more = true;
                    break;
                }
                let mut event = fields;
                event["sequence"] = json!(row.sequence.to_string());
                event["at"] = json!(row.at);
                event["source"] = json!(source);
                event["kind"] = json!(kind);
                events.push(event);
            }
            next = row.sequence;
        }
        let retained_from = journal.0.first().map_or(0, |row| row.sequence);
        Ok(json!({
            "goal_id": self.goal, "events": events, "next_after": next.to_string(),
            "high_watermark": high.to_string(), "retained_from": retained_from.to_string(),
            "has_more": has_more, "history_gap": self.after != 0 && retained_from > self.after.saturating_add(1),
        }))
    }
}

fn redact(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    // Withhold the entire excerpt when credentials or configuration may span lines.
    if [
        "token",
        "password",
        "passwd",
        "secret",
        "bearer",
        "cookie",
        "credential",
        "authorization",
        "private key",
        "api key",
        "api_key",
        "-----begin",
        "sk-",
        "ghp_",
        "gho_",
        "github_pat_",
        "xoxb-",
        "akia",
        ".env",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
        || text.split_whitespace().any(|word| {
            word.len() >= 28
                && word
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-+=.".contains(&b))
        })
    {
        return "[redacted]".into();
    }
    let mut out = String::with_capacity(text.len());
    for part in text.split_inclusive(char::is_whitespace) {
        let word = part.trim_end_matches(char::is_whitespace);
        if word.contains(['/', '\\', '@']) {
            out.push_str("[redacted]");
        } else {
            out.push_str(word);
        }
        out.push_str(&part[word.len()..]);
    }
    out
}
