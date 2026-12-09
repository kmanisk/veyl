//! Bounded, metadata-only operator view of this gateway's MCP calls.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mcp_gateway::core::lifecycle::ActivityRecord as Record;
pub(super) use mcp_gateway::core::lifecycle::ActivityStatus as Status;
use serde_json::{Value, json};

use crate::tools::registry::Tool;
use mcp_gateway::security::policy::Action;

#[derive(Clone, Copy)]
pub(super) struct Outcome {
    pub status: Status,
    pub reason: Option<&'static str>,
}

impl Outcome {
    pub(super) fn plain(status: Status) -> Self {
        Self {
            status,
            reason: None,
        }
    }

    pub(super) fn upstream_error(reason: &'static str) -> Self {
        let status = match reason {
            "Upstream call timed out" => Status::TimedOut,
            "Upstream call cancelled" => Status::Canceled,
            _ => Status::Failure,
        };
        Self {
            status,
            reason: Some(reason),
        }
    }
}

const RECENT_CALLS: usize = 128;
const RECENT_ADMISSIONS: usize = 32;

struct Active {
    record: Record,
    started: Instant,
    session: Option<String>,
}

#[derive(Default)]
struct Records {
    sequence: u64,
    active: BTreeMap<u64, Active>,
    recent: VecDeque<(u64, Record, Option<String>)>,
    sessions: BTreeSet<String>,
    admissions: VecDeque<(u64, Record)>,
}

impl Records {
    fn next(&mut self) -> Option<u64> {
        self.sequence = self.sequence.checked_add(1)?;
        Some(self.sequence)
    }
}

#[derive(Default)]
pub(super) struct Activity(Mutex<Records>);

impl Activity {
    pub(super) fn open_session(&self, id: &str) -> bool {
        self.0.lock().is_ok_and(|mut records| records.sessions.insert(id.to_owned()))
    }

    /// Called under the session-map lock. A late worker completion has no
    /// active slot and therefore cannot re-create an ended session's records.
    pub(super) fn close_session(&self, id: &str) {
        if let Ok(mut records) = self.0.lock() {
            records.sessions.remove(id);
            records.active.retain(|_, active| active.session.as_deref() != Some(id));
            records.recent.retain(|(_, _, session)| session.as_deref() != Some(id));
        }
    }

    pub(super) fn start_session(
        self: &Arc<Self>,
        id: &str,
        client: &str,
        payload: &Value,
        upstream: Option<String>,
    ) -> Option<Call> {
        self.start_inner(Some(id), client, payload, upstream)
    }

    #[cfg(test)]
    fn start(
        self: &Arc<Self>,
        client: &str,
        payload: &Value,
        upstream: Option<String>,
    ) -> Option<Call> {
        self.start_inner(None, client, payload, upstream)
    }

    fn start_inner(
        self: &Arc<Self>,
        session: Option<&str>,
        client: &str,
        payload: &Value,
        upstream: Option<String>,
    ) -> Option<Call> {
        if payload["method"] != "tools/call" || payload.get("id").is_none() {
            return None;
        }
        let mut records = self.0.lock().ok()?;
        if session.is_some_and(|id| !records.sessions.contains(id))
            || records.active.len() >= super::MAX_CONNECTIONS {
            return None;
        }
        let sequence = records.next()?;
        let id = format!("call-{sequence}");
        let started = Instant::now();
        let tool = payload["params"]["name"].as_str().and_then(Tool::parse);
        // Copy only server-owned labels. A path, profile, section, upstream
        // name or even an unknown tool name can itself contain a credential.
        let target_summary = if upstream.is_some() {
            "Upstream MCP access"
        } else {
            summary(tool)
        };
        let record = Record {
            kind: "mcp_call",
            call_id: Some(id.clone()),
            time: super::unix_seconds(),
            client: Some(client.to_owned()),
            tool: upstream.map_or_else(
                || Cow::Borrowed(tool.map_or("tools/call", Tool::name)),
                Cow::Owned,
            ),
            status: Status::Running,
            reason: None,
            duration_ms: None,
            target_summary,
        };
        records.active.insert(sequence, Active { record, started, session: session.map(str::to_owned) });
        Some(Call {
            tracker: Arc::clone(self),
            sequence,
            id,
            started,
            finished: false,
        })
    }

    pub(super) fn funnel_admission(&self, client: Option<&str>, status: Status) {
        let Ok(mut records) = self.0.lock() else {
            return;
        };
        let Some(sequence) = records.next() else {
            return;
        };
        let event = Record {
            kind: "funnel_admission",
            call_id: None,
            time: super::unix_seconds(),
            client: client.map(str::to_owned),
            tool: Cow::Borrowed("funnel_admission"),
            status,
            reason: None,
            duration_ms: None,
            target_summary: "Public MCP admission",
        };
        push_bounded(
            &mut records.admissions,
            (sequence, event),
            RECENT_ADMISSIONS,
        );
    }

    #[cfg(test)]
    pub(super) fn active_count(&self) -> usize {
        self.0.lock().map_or(0, |records| records.active.len())
    }

    // One consistent, bounded snapshot for the monitor header. No arguments,
    // client credentials, or completed-call history are copied.
    pub(super) fn active_summary(&self) -> Option<(usize, Vec<Value>)> {
        let records = self.0.lock().ok()?;
        let tools = records
            .active
            .values()
            .rev()
            .take(3)
            .map(|active| {
                json!({"call_id":active.record.call_id,
                   "tool":active.record.tool,
                   "duration_ms":duration_ms(active.started)})
            })
            .collect();
        Some((records.active.len(), tools))
    }

    pub(super) fn view(&self, include_funnel: bool) -> Option<Value> {
        let records = self.0.lock().ok()?;
        // Serialize directly from borrowed completed records. Only active
        // records need a fresh elapsed-time value.
        let mut events: Vec<_> = records
            .recent
            .iter()
            .map(|(seq, record, _)| (*seq, record, None))
            .collect();
        events.extend(records.active.iter().map(|(&sequence, active)| {
            (sequence, &active.record, Some(duration_ms(active.started)))
        }));
        if include_funnel {
            events.extend(
                records
                    .admissions
                    .iter()
                    .map(|(seq, record)| (*seq, record, None)),
            );
        }
        events.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.0));
        let events: Vec<_> = events
            .into_iter()
            .map(|(_, record, elapsed)| {
                let mut value = json!(record);
                if let Some(ms) = elapsed {
                    value["duration_ms"] = json!(ms);
                }
                value
            })
            .collect();
        let mut snapshot = json!({"active_calls": records.active.len()});
        snapshot["events"] = Value::Array(events);
        Some(snapshot)
    }
}

pub(super) struct Call {
    tracker: Arc<Activity>,
    sequence: u64,
    id: String,
    started: Instant,
    finished: bool,
}

impl Call {
    pub(super) fn sequence(&self) -> u64 {
        self.sequence
    }

    pub(super) fn trace_key(&self) -> (String, Instant) {
        (self.id.clone(), self.started)
    }

    pub(super) fn finish(mut self, outcome: Outcome) {
        self.record_outcome(outcome);
    }

    fn record_outcome(&mut self, outcome: Outcome) {
        self.finished = true;
        if let Ok(mut records) = self.tracker.0.lock()
            && let Some(mut call) = records.active.remove(&self.sequence)
        {
            call.record.status = outcome.status;
            call.record.reason = outcome.reason;
            call.record.duration_ms = Some(duration_ms(call.started));
            push_bounded(
                &mut records.recent,
                (self.sequence, call.record, call.session),
                RECENT_CALLS,
            );
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        if !self.finished {
            self.record_outcome(Outcome::plain(Status::Canceled));
        }
    }
}

pub(super) fn duration_ms(started: Instant) -> u64 {
    started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
}

fn push_bounded<T>(queue: &mut VecDeque<T>, item: T, limit: usize) {
    if queue.len() >= limit {
        queue.pop_front();
    }
    queue.push_back(item);
}

fn summary(tool: Option<Tool>) -> &'static str {
    match tool.map(Tool::action) {
        Some(Action::StartJob) => "Start supervised job",
        Some(Action::ProcessStart) => "Start process session",
        Some(Action::ProcessInput) => "Send session input",
        Some(Action::ProcessResize) => "Resize process terminal",
        Some(Action::ShellStatus) => "Inspect process sessions",
        Some(Action::ShellReset) => "Reset process session",
        Some(Action::RunShortJob) => "Run supervised command",
        Some(Action::CancelJob) => "Request job cancellation",
        Some(Action::JobLogs | Action::JobStatus | Action::ListJobs) => "Inspect job state",
        Some(Action::WriteFile | Action::ApplyPatch | Action::Remember) => "Modify file",
        Some(Action::ProjectCheckpoint) => "Manage project checkpoint",
        Some(
            Action::ReadFile
            | Action::ViewImage
            | Action::SearchFiles
            | Action::GitInspect
            | Action::GitStatus
            | Action::GitDiff
            | Action::GitLog
            | Action::ProjectContext
            | Action::SystemContext
            | Action::LoadPathRules
            | Action::ChezmoiInspect,
        ) => "Inspect workspace",
        Some(
            Action::GitAdd
            | Action::GitCommit
            | Action::GitBranch
            | Action::GitCheckout
            | Action::GitRestore
            | Action::GitStash
            | Action::GitReset
            | Action::GitPull
            | Action::GitPush,
        ) => "Git repository operation",
        Some(Action::SystemInspect | Action::SystemInfo | Action::ServiceStatus) => {
            "Inspect gateway or host"
        }
        Some(
            Action::ListSkills
            | Action::ReadSkill
            | Action::ListProjectSkills
            | Action::LoadProjectSkill
            | Action::SkillsValidate,
        ) => "Inspect skills",
        Some(
            Action::ListUpstreams | Action::CallUpstream | Action::McpInspect | Action::McpTest,
        ) => "Upstream MCP access",
        Some(Action::ExtensionsInspect) => "Inspect extensions catalog",
        Some(Action::ProposeExtension) => "Queue extension proposal",
        _ => "Tool invocation",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(tool: &str) -> Value {
        json!({"method":"tools/call","id":1,"params":{"name":tool,
            "arguments":{"command":"curl --header 'Authorization: Bearer CREDENTIAL'",
                         "job_id":"same-fixture-job","path":"/mcp/CREDENTIAL"}}})
    }

    #[test]
    fn simultaneous_calls_are_distinct_and_cleanup_is_monotonic() {
        let tracker = Arc::new(Activity::default());
        let first = tracker.start("client", &payload("job_logs"), None).unwrap();
        let identical = tracker.start("client", &payload("job_logs"), None).unwrap();
        let cancel = tracker
            .start("client", &payload("job_cancel"), None)
            .unwrap();
        assert_eq!(tracker.active_count(), 3);
        assert_ne!(first.id, identical.id);
        assert_ne!(first.id, cancel.id);
        std::thread::sleep(std::time::Duration::from_millis(12));
        identical.finish(Outcome::plain(Status::Failure));
        cancel.finish(Outcome::plain(Status::TimedOut));
        assert_eq!(tracker.active_count(), 1);
        drop(first);
        let view = tracker.view(false).unwrap();
        assert_eq!(view["active_calls"], 0);
        assert_eq!(view["events"][0]["status"], "timed_out");
        assert_eq!(view["events"][1]["status"], "failure");
        assert_eq!(view["events"][2]["status"], "canceled");
        assert!(
            view["events"]
                .as_array()
                .unwrap()
                .iter()
                .all(|event| event["duration_ms"].as_u64().unwrap() >= 12)
        );
        assert!(!view.to_string().contains("CREDENTIAL"));
    }

    #[test]
    fn session_close_discards_only_its_activity_and_late_outcomes() {
        let tracker = Arc::new(Activity::default());
        assert!(tracker.open_session("private-a"));
        assert!(tracker.open_session("private-b"));
        assert!(!tracker.open_session("private-a"));
        tracker.start_session("private-a", "alice", &payload("read_file"), None)
            .unwrap().finish(Outcome::plain(Status::Success));
        let late = tracker.start_session("private-a", "alice", &payload("job_wait"), None).unwrap();
        tracker.start_session("private-b", "bob", &payload("read_file"), None)
            .unwrap().finish(Outcome::plain(Status::Success));
        assert_eq!(tracker.view(false).unwrap()["events"].as_array().unwrap().len(), 3);
        tracker.close_session("private-a");
        late.finish(Outcome::plain(Status::Success));
        assert!(tracker.start_session("private-a", "alice", &payload("read_file"), None).is_none());
        let view = tracker.view(false).unwrap();
        assert_eq!(view["events"].as_array().unwrap().len(), 1);
        assert_eq!(view["events"][0]["client"], "bob");
        assert!(!view.to_string().contains("private-b"));
        tracker.close_session("private-b");
        assert!(tracker.view(false).unwrap()["events"].as_array().unwrap().is_empty());
    }

    #[test]
    fn history_and_live_slots_are_independently_bounded() {
        let tracker = Arc::new(Activity::default());
        let active: Vec<_> = (0..super::super::MAX_CONNECTIONS)
            .map(|_| {
                tracker
                    .start("client", &payload("read_file"), None)
                    .unwrap()
            })
            .collect();
        assert!(
            tracker
                .start("client", &payload("read_file"), None)
                .is_none()
        );
        drop(active);
        for _ in 0..(RECENT_CALLS + RECENT_ADMISSIONS) {
            tracker
                .start("client", &payload("CREDENTIAL"), None)
                .unwrap()
                .finish(Outcome::plain(Status::Success));
            tracker.funnel_admission(None, Status::Failure);
        }
        let view = tracker.view(true).unwrap();
        assert_eq!(
            view["events"].as_array().unwrap().len(),
            RECENT_CALLS + RECENT_ADMISSIONS
        );
        assert_eq!(view["events"][0]["duration_ms"], Value::Null);
        assert_eq!(
            tracker.view(false).unwrap()["events"]
                .as_array()
                .unwrap()
                .len(),
            RECENT_CALLS
        );
        assert!(!view.to_string().contains("CREDENTIAL"));
    }
}
