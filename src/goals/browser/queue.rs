//! Opt-in FIFO admission for Veyl-originated provider turns. A held slot
//! is never expired, refunded or released merely by pause, stop or timeout.
use super::*;

const WAIT_LEASE: u64 = 30;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Slot {
    Waiting { sequence: u64, seen: u64 },
    Held,
}

impl Enrollment {
    pub(super) fn held(&self) -> bool {
        matches!(self.slot, Some(Slot::Held))
    }
    fn waiting(&self, now: u64) -> Option<u64> {
        match self.slot {
            Some(Slot::Waiting { sequence, seen })
                if self.active(now)
                    && !self.uncertain()
                    && seen <= now
                    && now - seen < WAIT_LEASE =>
            {
                Some(sequence)
            }
            _ => None,
        }
    }
    pub(super) fn clear_wait(&mut self) {
        if matches!(self.slot, Some(Slot::Waiting { .. })) {
            self.slot = None;
        }
    }
    pub(super) fn settle_matches(&self, user: &str, assistant: &str) -> bool {
        match &self.delivery {
            Delivery::Delivered {
                user: expected,
                assistant: old,
                ..
            } => expected == user && old != assistant,
            Delivery::BootstrapDelivered { user: expected, .. } => expected == user,
            _ => false,
        }
    }
}

impl BrowserRegistry {
    pub(super) fn held_count(&self) -> usize {
        self.entries.values().filter(|e| e.held()).count()
    }
    pub(super) fn waiting_count(&self) -> usize {
        let now = crate::http::unix_seconds();
        self.entries
            .values()
            .filter(|e| e.waiting(now).is_some())
            .count()
    }
    pub(super) fn slots_valid(&self) -> bool {
        let mut sequences = BTreeSet::new();
        self.generation_limit <= MAX_CHATS
            && self.held_count() <= self.generation_limit
            && self.history.iter().all(|e| e.slot.is_none())
            && self.entries.values().all(|e| match e.slot {
                None => true,
                Some(Slot::Held) => {
                    self.generation_limit > 0
                        && !matches!(e.delivery, Delivery::Ready | Delivery::BootstrapReady)
                }
                Some(Slot::Waiting { sequence, seen }) => {
                    self.generation_limit > 0
                        && sequence > 0
                        && sequence <= self.queue_sequence
                        && seen > 0
                        && sequences.insert(sequence)
                        && !e.uncertain()
                }
            })
    }
    /// Called only after all existing admission preflight checks. A waiter
    /// records no prompt and spends no turn. Retain the original enrollment
    /// on queueing rather than persisting an unadmitted selection change.
    pub(super) fn reserve_slot(
        &mut self,
        store: &Store,
        e: &mut Enrollment,
    ) -> Result<Option<Value>, String> {
        if self.generation_limit == 0 {
            return Ok(None);
        }
        if e.held() {
            return Ok(Some(e.status("generation_not_settled")));
        }
        let now = crate::http::unix_seconds();
        let mut original = self
            .entries
            .get(&e.conversation)
            .cloned()
            .ok_or("Enrollment unavailable")?;
        let sequence = match original.waiting(now) {
            Some(n) => n,
            None => {
                self.queue_sequence = self
                    .queue_sequence
                    .checked_add(1)
                    .ok_or("Generation queue sequence exhausted")?;
                self.queue_sequence
            }
        };
        let ahead = self
            .entries
            .values()
            .filter(|other| {
                other.conversation != e.conversation
                    && other.waiting(now).is_some_and(|n| n < sequence)
            })
            .count();
        if self.held_count() >= self.generation_limit
            || ahead >= self.generation_limit - self.held_count()
        {
            original.slot = Some(Slot::Waiting {
                sequence,
                seen: now,
            });
            self.save(store, &original)?;
            let mut result = original.status("generation_queued");
            result["queue_position"] = json!(ahead + 1);
            return Ok(Some(result));
        }
        // The caller atomically saves the slot together with the reserved
        // receipt and decremented budget. No separate grant publication.
        e.slot = Some(Slot::Held);
        Ok(None)
    }
}
