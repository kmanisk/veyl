//! Bounded diagnostic history, atomically published with the browser ledger.
//! Never used as authority for sending or recovering a receipt.
use super::*;

const MAX_EVENTS: usize = 128;
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Kind {
    Enrolled,
    Prepared,
    Reserved,
    Authorized,
    Acknowledged,
    Rotated,
    Archived,
    Paused,
    Resumed,
    Stopped,
    Queued,
    Settled,
    Reconciled,
    ReceiptRecovered,
    RotationRecovered,
    Parked,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ParkReason {
    WaitingCheckpoint,
    ProviderLimitVisible,
    ProviderSelectionChanged,
    FreshChatPermissionRequired,
    ProjectHomeUnavailable,
    ProjectRotationNotSupported,
    ProjectRotationNotAuthorized,
    ProjectScopeChanged,
    BootstrapPermissionLost,
    SourceChatChanged,
    UncertainSend,
    BridgeErrorOrUncertainSend,
    NativeHostUnavailable,
    GenerationNotReconciled,
    GoalNotActionable,
    PolicyChanged,
    HistoryFull,
    ActiveLimitReached,
    PausedWithReservedReceipt,
    ConversationChangedOrExpired,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Ready,
    Claimed,
    Sending,
    Delivered,
    BootstrapReady,
    BootstrapClaimed,
    BootstrapSending,
    BootstrapDelivered,
}
impl From<&Delivery> for Phase {
    fn from(d: &Delivery) -> Self {
        match d {
            Delivery::Ready => Self::Ready,
            Delivery::Claimed { .. } => Self::Claimed,
            Delivery::Sending { .. } => Self::Sending,
            Delivery::Delivered { .. } => Self::Delivered,
            Delivery::BootstrapReady => Self::BootstrapReady,
            Delivery::BootstrapClaimed { .. } => Self::BootstrapClaimed,
            Delivery::BootstrapSending { .. } => Self::BootstrapSending,
            Delivery::BootstrapDelivered { .. } => Self::BootstrapDelivered,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    sequence: u64,
    at: u64,
    goal: String,
    kind: Kind,
    phase: Phase,
    remaining: u32,
    paused: bool,
    stopped: bool,
    generation_held: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    park_reason: Option<ParkReason>,
}
impl BrowserRegistry {
    pub(super) fn append_session_timeline(
        &self,
        goal: &str,
        out: &mut crate::goals::sessions::Timeline,
    ) {
        use crate::goals::sessions::Source;
        for event in self.timeline.iter().filter(|event| event.goal == goal) {
            out.push(event.at, Source::Browser, event.sequence, json!(event.kind));
        }
    }

    pub(super) fn timeline_valid(&self) -> bool {
        self.timeline.len() <= MAX_EVENTS
            && self.timeline.last().map_or(0, |e| e.sequence) == self.event_sequence
            && self
                .timeline
                .windows(2)
                .all(|w| w[0].sequence.checked_add(1) == Some(w[1].sequence))
            && self.timeline.iter().all(|e| {
                e.sequence > 0
                    && e.sequence <= self.event_sequence
                    && e.at > 0
                    && is_id(&e.goal)
                    && e.remaining <= MAX_TURNS
                    && (e.kind == Kind::Parked) == e.park_reason.is_some()
            })
    }
    pub(super) fn event(&mut self, e: &Enrollment, kind: Kind) -> Result<(), String> {
        self.event_sequence = self
            .event_sequence
            .checked_add(1)
            .ok_or("Browser timeline sequence exhausted")?;
        if self.timeline.len() == MAX_EVENTS {
            self.timeline.remove(0);
        }
        self.timeline.push(Event {
            sequence: self.event_sequence,
            at: crate::http::unix_seconds(),
            goal: e.goal.clone(),
            kind,
            phase: (&e.delivery).into(),
            remaining: e.remaining,
            paused: e.paused,
            stopped: e.stopped,
            generation_held: e.held(),
            park_reason: None,
        });
        Ok(())
    }
    pub(super) fn park(
        &mut self,
        e: &Enrollment,
        reason: ParkReason,
        store: &Store,
    ) -> Result<(), String> {
        if self
            .timeline
            .iter()
            .rev()
            .find(|event| event.goal == e.goal)
            .is_some_and(|event| event.park_reason == Some(reason))
        {
            return Ok(());
        }
        self.event(e, Kind::Parked)?;
        self.timeline
            .last_mut()
            .ok_or("Timeline unavailable")?
            .park_reason = Some(reason);
        self.write(store)
    }
    pub(super) fn transition(&mut self, e: &Enrollment) -> Result<(), String> {
        let kind = match self.entries.get(&e.conversation) {
            None => match e.delivery {
                Delivery::BootstrapReady => Some(Kind::Prepared),
                Delivery::BootstrapDelivered { .. } => Some(Kind::Rotated),
                _ => Some(Kind::Enrolled),
            },
            Some(old) => {
                let old_phase = Phase::from(&old.delivery);
                let phase = Phase::from(&e.delivery);
                if old_phase != phase {
                    match phase {
                        Phase::Claimed | Phase::BootstrapClaimed => Some(Kind::Reserved),
                        Phase::Sending | Phase::BootstrapSending => Some(Kind::Authorized),
                        Phase::Delivered | Phase::BootstrapDelivered => Some(Kind::Acknowledged),
                        _ => None,
                    }
                } else if e.stopped && !old.stopped {
                    Some(Kind::Stopped)
                } else if e.paused && !old.paused {
                    Some(Kind::Paused)
                } else if !e.paused && old.paused {
                    Some(Kind::Resumed)
                } else if old.held() && !e.held() {
                    Some(Kind::Settled)
                } else if matches!(e.slot, Some(Slot::Waiting { .. }))
                    && !matches!(old.slot, Some(Slot::Waiting { .. }))
                {
                    Some(Kind::Queued)
                } else {
                    None
                }
            }
        };
        if let Some(kind) = kind {
            self.event(e, kind)?;
        }
        Ok(())
    }
    // The browser ledger has a global retained suffix. A goal-specific
    // cursor may advance over unrelated rows without disclosing their data.
    // A retention gap is conservative: missing rows might be for this goal.
    pub(super) fn event_page(&self, goal: &str, after: u64, limit: usize) -> Result<Value, String> {
        if !(1..=32).contains(&limit) || after > self.event_sequence {
            return Err("Invalid or stale event cursor or page limit".into());
        }
        let first = self.timeline.first().map(|e| e.sequence);
        let gap = first.is_some_and(|seq| after.saturating_add(1) < seq);
        let mut rows = self
            .timeline
            .iter()
            .filter(|e| e.goal == goal && e.sequence > after);
        let events: Vec<_> = rows.by_ref().take(limit).collect();
        let more = rows.next().is_some();
        let next = if more {
            events.last().map_or(after, |event| event.sequence)
        } else {
            self.event_sequence
        };
        let projected = events
            .into_iter()
            .map(|event| {
                // Decimal strings preserve the full u64 cursor in JavaScript.
                let mut row = json!(event);
                row["sequence"] = json!(event.sequence.to_string());
                row
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "goal_id": goal,
            "events": projected,
            "next_after": next.to_string(),
            "high_watermark": self.event_sequence.to_string(),
            "retained_from": first.map(|seq| seq.to_string()),
            "history_gap": gap,
            "has_more": more,
        }))
    }

    pub(super) fn recovery_view(&self, e: &Enrollment) -> Value {
        let events: Vec<_> = self
            .timeline
            .iter()
            .filter(|event| event.goal == e.goal)
            .collect();
        let last = events.last().map(|event| event.at);
        let reason = match e.delivery {
            Delivery::Claimed { .. } | Delivery::BootstrapClaimed { .. } => {
                "reserved_not_authorized"
            }
            Delivery::Sending { .. } => "receipt_missing",
            Delivery::BootstrapSending { .. } => "rotation_receipt_missing",
            _ if e.held() => "generation_held",
            _ if e.stopped => "stopped",
            _ if e.paused => "paused",
            _ if e.deadline <= crate::http::unix_seconds() || e.remaining == 0 => {
                "budget_exhausted"
            }
            _ if matches!(e.slot, Some(Slot::Waiting { .. })) => "generation_waiting",
            _ => "no_pending_receipt",
        };
        let park = events.last().and_then(|event| event.park_reason);
        json!({"reason":reason,"phase":Phase::from(&e.delivery),"last_transition_at":last,"last_reported_park":park,
            "age_seconds":last.map(|at|crate::http::unix_seconds().saturating_sub(at)),
            "receipt_recovery_available":matches!(e.delivery,Delivery::Sending{..}),
            "rotation_recovery_available":matches!(e.delivery,Delivery::BootstrapSending{..}),
            "timeline":events,"retained_event_limit":MAX_EVENTS,
            "history_truncated":self.event_sequence>self.timeline.len() as u64})
    }
}
