//! Local, explicitly configured reusable worker families. Membership
//! reserves independently authenticated principals; it never grants a tool.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const MAX_FAMILIES: usize = 16;
const MAX_MEMBERS: usize = 8;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(in crate::goals) struct Families {
    revision: u64,
    entries: BTreeMap<String, Family>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Family {
    owner: String,
    workspace: PathBuf,
    limit: usize,
    members: BTreeMap<String, String>,
}

fn name_valid(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 60
        && !name.chars().any(char::is_control)
}

// The stored pin is domain-separated and never included in a response.
fn credential_pin(client: &Client) -> String {
    format!(
        "{:x}",
        Sha256::digest(
            [
                b"veyl-worker-family-v1".as_slice(),
                client.credential_digest().as_slice(),
            ]
            .concat()
        )
    )
}

impl Family {
    fn scoped(&self, goal: &Goal) -> bool {
        self.owner == goal.owner && self.workspace == goal.workspace
    }

    fn active(&self, registry: &Registry) -> usize {
        registry
            .goals
            .values()
            .flat_map(|g| &g.workers.offers)
            .filter(|o| o.active() && self.members.contains_key(&o.worker))
            .count()
    }

    fn accepts(&self, registry: &Registry, goal: &Goal, client: &Client) -> bool {
        self.scoped(goal)
            && eligible(client, goal)
            && self
                .members
                .get(&client.id)
                .is_some_and(|pin| *pin == credential_pin(client))
            && self.active(registry) < self.limit
            && !busy(registry, &client.id)
    }
}

fn busy(registry: &Registry, id: &str) -> bool {
    registry.goals.values().any(|g| {
        g.workers
            .offers
            .iter()
            .any(|o| o.active() && o.worker == id)
    })
}

impl Families {
    pub(in crate::goals) fn empty(&self) -> bool {
        self.revision == 0 && self.entries.is_empty()
    }

    pub(in crate::goals) fn valid(&self) -> bool {
        if self.entries.len() > MAX_FAMILIES || (self.revision == 0 && !self.entries.is_empty()) {
            return false;
        }
        let mut members = BTreeSet::new();
        self.entries.iter().all(|(name, family)| {
            let mut pins = BTreeSet::new();
            name_valid(name)
                && text(&family.owner, 128)
                && family.workspace.is_absolute()
                && (1..=MAX_MEMBERS).contains(&family.members.len())
                && (1..=MAX_ACTIVE.min(family.members.len())).contains(&family.limit)
                && family.members.iter().all(|(id, pin)| {
                    text(id, 128)
                        && id != &family.owner
                        && hex(pin, 64)
                        && members.insert(id)
                        && pins.insert(pin)
                })
        })
    }

    pub(super) fn admit(&self, registry: &Registry, goal: &Goal, client: &Client) -> bool {
        self.entries
            .values()
            .find(|f| f.members.contains_key(&client.id))
            .is_none_or(|f| f.accepts(registry, goal, client))
    }

    pub(super) fn choose<'a>(
        &self,
        registry: &Registry,
        goal: &Goal,
        settings: &'a Configuration,
        name: &str,
        revision: u64,
    ) -> Result<&'a Client, String> {
        if self.revision != revision {
            return Err("Inspect the current worker families before offering".into());
        }
        let family = self
            .entries
            .get(name)
            .filter(|f| f.scoped(goal))
            .ok_or("Worker family unavailable in this owner/workspace")?;
        // Stable policy-independent ordering. No credential creation or
        // automatic provider login. Reuse only an explicitly idle member.
        family
            .members
            .keys()
            .find_map(|id| {
                settings
                    .clients
                    .iter()
                    .find(|c| &c.id == id && family.accepts(registry, goal, c))
            })
            .ok_or("Worker family has no idle eligible member or capacity".into())
    }

    pub(super) fn view(&self, registry: &Registry, goal: &Goal, settings: &Configuration) -> Value {
        json!({"revision":self.revision,"entries":self.entries.iter()
            .filter(|(_,family)|family.scoped(goal)).map(|(name,family)|{
                let active=family.active(registry);
                let available=family.members.keys().filter(|id|settings.clients.iter()
                    .any(|c|&c.id==*id && family.accepts(registry,goal,c))).count();
                json!({"name":name,"limit":family.limit,"active":active,
                    "members":family.members.keys().collect::<Vec<_>>(),
                    "available":available.min(family.limit.saturating_sub(active))})
            }).collect::<Vec<_>>()})
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Change {
    Set {
        name: String,
        members: Vec<String>,
        limit: usize,
    },
    Remove {
        name: String,
    },
}

pub(super) fn change(
    config: &Path,
    id: &str,
    revision: u64,
    change: Change,
    confirm: bool,
) -> Result<Value, String> {
    if !confirm || !is_id(id) {
        return Err("Confirm the exact local worker family change".into());
    }
    let policy = PolicyFile::lock(config, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let audit = AuditSink::open_with_limits(
        settings
            .audit_log
            .as_ref()
            .ok_or("Worker audit unavailable")?,
        settings.audit_limits,
    )
    .map_err(|_| "Worker audit unavailable")?;
    let store = super::super::runner::open_goal_store(config)?;
    let mut registry = load(&store)?;
    let goal = registry.goals.get(id).ok_or("Goal unavailable")?;
    if registry.worker_families.revision != revision {
        return Err("Inspect the current worker families before editing".into());
    }
    let name = match &change {
        Change::Set { name, .. } | Change::Remove { name } => name,
    };
    if !name_valid(name) {
        return Err("Invalid worker family name".into());
    }
    let existing = registry.worker_families.entries.get(name);
    if existing.is_some_and(|f| !f.scoped(goal) || f.active(&registry) > 0) {
        return Err("Worker family scope differs or active assignments must settle".into());
    }
    // Keep OAuth owner admission pinned through publication, not just
    // validation. Removing an idle family never grants authority.
    let _owner = if matches!(&change, Change::Set { .. }) {
        super::super::review::owner_guard(config, &settings, goal)?
    } else {
        None
    };
    let replacement = match change {
        Change::Set {
            ref members, limit, ..
        } => {
            if !can_offer(goal)
                || !(1..=MAX_MEMBERS).contains(&members.len())
                || !(1..=MAX_ACTIVE.min(members.len())).contains(&limit)
            {
                return Err("Invalid worker family capacity or goal state".into());
            }
            // Do not inherit owner authority, or silently rebind a revoked
            // credential. Every replacement is explicit and audited.
            let mut selected = BTreeMap::new();
            let mut pins = BTreeSet::new();
            for member in members {
                let worker = settings
                    .clients
                    .iter()
                    .find(|c| &c.id == member && eligible(c, goal))
                    .ok_or(
                        "Family requires eligible independently authenticated Standard workers",
                    )?;
                let pin = credential_pin(worker);
                if busy(&registry, member)
                    || !pins.insert(pin.clone())
                    || selected.insert(member.clone(), pin).is_some()
                    || registry
                        .worker_families
                        .entries
                        .iter()
                        .any(|(key, f)| key != name && f.members.contains_key(member))
                {
                    return Err("Family member is busy, duplicated or reserved elsewhere".into());
                }
            }
            Some(Family {
                owner: goal.owner.clone(),
                workspace: goal.workspace.clone(),
                limit,
                members: selected,
            })
        }
        Change::Remove { .. } => {
            if existing.is_none() {
                return Err("Worker family unavailable".into());
            }
            None
        }
    };
    let next = revision
        .checked_add(1)
        .ok_or("Worker family revision exhausted")?;
    if let Some(family) = replacement {
        registry
            .worker_families
            .entries
            .insert(name.clone(), family);
    } else {
        registry.worker_families.entries.remove(name);
    }
    registry.worker_families.revision = next;
    if !registry.worker_families.valid() {
        return Err("Worker family catalog capacity reached".into());
    }
    // Publish with the same audited atomic registry transaction as offers.
    // Family changes do not manufacture a new goal revision.
    publish(&store, &registry, id, &|goal_id, phase| {
        audit
            .record_runtime_mode(
                "local_operator",
                &format!("goal_worker_family/{goal_id}/{next}"),
                "standard",
                phase,
                crate::http::unix_seconds(),
            )
            .is_ok()
    })?;
    let goal = registry.goals.get(id).ok_or("Goal unavailable")?;
    Ok(registry.worker_families.view(&registry, goal, &settings))
}
