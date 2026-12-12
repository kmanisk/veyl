//! Compact, authenticated terminal receipt evidence. Goal links do not grant
//! access to a job, and a captured receipt is not independent acceptance.
use super::{invalid, receipt::State, store::Store};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::Path};
use subtle::ConstantTimeEq;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JobEvidence {
    receipt_sha256: String,
    state: State,
    exit_code: Option<i32>,
    stdout_sha256: Option<String>,
    stderr_sha256: Option<String>,
    output_truncated: bool,
    tag: String,
}

fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}

impl JobEvidence {
    pub(crate) fn valid(&self) -> bool {
        !self.state.active()
            && self.state != State::Uncertain
            && digest(&self.receipt_sha256)
            && digest(&self.tag)
            && self.stdout_sha256.as_deref().is_none_or(digest)
            && self.stderr_sha256.as_deref().is_none_or(digest)
    }

    fn mac(&self, store: &Store, goal: &str, owner: &str, job: &str) -> io::Result<String> {
        let body = serde_json::to_vec(&(
            "veyl-goal-evidence-v1",
            goal,
            owner,
            job,
            &self.receipt_sha256,
            self.state,
            self.exit_code,
            &self.stdout_sha256,
            &self.stderr_sha256,
            self.output_truncated,
        ))?;
        Ok(store.evidence_mac(&body))
    }
}

pub(crate) fn verify(
    state: &Path,
    goal: &str,
    owner: &str,
    proofs: &BTreeMap<String, JobEvidence>,
) -> io::Result<()> {
    if proofs.is_empty() {
        return Ok(());
    }
    let store = Store::open(state, false)?;
    for (job, proof) in proofs {
        if !proof.valid()
            || !bool::from(
                proof
                    .tag
                    .as_bytes()
                    .ct_eq(proof.mac(&store, goal, owner, job)?.as_bytes()),
            )
        {
            return Err(invalid());
        }
    }
    Ok(())
}

// Called under the goal registry lock, before durable publication. The job
// transaction serializes retention with snapshot/pin creation. Only pending
// links need a pin: terminal summaries survive ordinary receipt eviction.
pub(crate) fn prepare(
    state: &Path,
    goal: &str,
    owner: &str,
    ids: &[String],
    existing: &mut BTreeMap<String, JobEvidence>,
    previously_linked: &[String],
    terminal: bool,
) -> io::Result<()> {
    let store = Store::open(state, false)?;
    let _transaction = store.lock(false)?;
    existing.retain(|id, _| ids.contains(id));
    for id in ids {
        if let Some(proof) = existing.get(id) {
            if !proof.valid()
                || !bool::from(
                    proof
                        .tag
                        .as_bytes()
                        .ct_eq(proof.mac(&store, goal, owner, id)?.as_bytes()),
                )
            {
                return Err(invalid());
            }
            continue;
        }
        let job = match store.job(id) {
            Ok(job) => job,
            Err(e) if e.kind() == io::ErrorKind::NotFound && previously_linked.contains(id) => {
                continue;
            }
            Err(e) => return Err(e),
        };
        let (mut receipt, receipt_sha256) = job.read_with_digest()?;
        if receipt.client_id != owner {
            return Err(invalid());
        }
        // The signed terminal publication already commits to these metadata.
        // Capturing metadata does not require reading mutable log contents.
        if !receipt.state.active() && receipt.state != State::Uncertain {
            let mut proof = JobEvidence {
                receipt_sha256,
                state: receipt.state,
                exit_code: receipt.exit_code,
                stdout_sha256: receipt.stdout_sha256,
                stderr_sha256: receipt.stderr_sha256,
                output_truncated: receipt.stdout_truncated || receipt.stderr_truncated,
                tag: String::new(),
            };
            proof.tag = proof.mac(&store, goal, owner, id)?;
            existing.insert(id.clone(), proof);
        } else if !terminal && !receipt.linked_goals.iter().any(|g| g == goal) {
            if receipt.linked_goals.len() >= 32 {
                return Err(invalid());
            }
            // A strict global cap bounds conservative pins after interrupted
            // publications. Capacity exhaustion denies a new pending link.
            let mut count = 0usize;
            for candidate in store.jobs()? {
                match store.job(&candidate)?.read() {
                    Ok(r) => count += r.linked_goals.len(),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e),
                }
                if count >= 64 {
                    return Err(io::Error::other("Goal evidence pin capacity reached"));
                }
            }
            receipt.linked_goals.push(goal.to_owned());
            job.save(&receipt)?;
        }
    }
    Ok(())
}

/// Run only after the goal publication succeeded. An interrupted cleanup
/// leaves a conservative pin, never an evicted unrecorded receipt.
pub(crate) fn release(
    state: &Path,
    goal: &str,
    owner: &str,
    previous: &[String],
    current: &[String],
    captured: &BTreeMap<String, JobEvidence>,
    terminal: bool,
) -> io::Result<()> {
    if previous.is_empty() && current.is_empty() {
        return Ok(());
    }
    let store = Store::open(state, false)?;
    let _transaction = store.lock(false)?;
    for id in previous.iter().chain(current) {
        if !terminal && current.contains(id) && !captured.contains_key(id) {
            continue;
        }
        let job = match store.job(id) {
            Ok(job) => job,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        let mut receipt = job.read()?;
        if receipt.client_id != owner {
            return Err(invalid());
        }
        let before = receipt.linked_goals.len();
        receipt.linked_goals.retain(|g| g != goal);
        if receipt.linked_goals.len() != before {
            job.save(&receipt)?;
        }
    }
    Ok(())
}

pub(crate) enum LinkDisposition<'a> {
    Keep,
    Discard,
    Captured(&'a JobEvidence),
}

/// Reconcile only links belonging to goals in this exact registry. Unknown
/// goals/policies and invalid captured tags retain their pins.
pub(crate) fn reconcile<'a>(
    state: &Path,
    disposition: impl Fn(&str, &str, &str) -> LinkDisposition<'a>,
) -> io::Result<()> {
    let store = Store::open(state, false)?;
    let _transaction = store.lock(false)?;
    for id in store.jobs()? {
        let job = store.job(&id)?;
        let mut receipt = match job.read() {
            Ok(r) => r,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if receipt.linked_goals.is_empty() {
            continue;
        }
        let mut retained = Vec::new();
        for goal in &receipt.linked_goals {
            let keep =
                match disposition(goal, &receipt.client_id, &id) {
                    LinkDisposition::Keep => true,
                    LinkDisposition::Discard => false,
                    LinkDisposition::Captured(proof) => {
                        !proof.valid()
                            || !bool::from(proof.tag.as_bytes().ct_eq(
                                proof.mac(&store, goal, &receipt.client_id, &id)?.as_bytes(),
                            ))
                    }
                };
            if keep {
                retained.push(goal.clone());
            }
        }
        if retained != receipt.linked_goals {
            receipt.linked_goals = retained;
            job.save(&receipt)?;
        }
    }
    Ok(())
}
