//! A single explicitly authorized check per managed generation. A dispatch
//! intent without a signed job receipt is ambiguous and is never replayed.
use super::*;
use crate::goals::runner::Controller;
use crate::goals::supervisor::{ManagedRun, watch_progress};
use mcp_gateway::core::lifecycle::JobState;

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(in crate::goals) struct Selection {
    pub reviewer: String,
    pub profile: String,
    pub stdout_sha256: String,
}

impl Selection {
    pub(in crate::goals) fn valid(&self) -> bool {
        text(&self.reviewer, 128) && text(&self.profile, 128) && hex(&self.stdout_sha256, 64)
    }

    pub(in crate::goals) fn authorize(
        &self,
        config: &Path,
        settings: &Configuration,
        goal: &Goal,
    ) -> Result<String, String> {
        let (_, profiles) = settings.jobs.as_ref().ok_or("Review jobs unavailable")?;
        let profile = profiles
            .independent_review_profile(&self.profile)
            .ok_or("Automatic review needs a bounded check profile")?;
        let principal = reviewer(
            settings,
            goal,
            Some(&goal.workspace),
            &self.reviewer,
            &profile,
        )?;
        if !scoped_root_safe(settings)
            || !principal.tools.iter().all(|tool| {
                matches!(
                    tool,
                    Tool::ReviewRun
                        | Tool::JobStatus
                        | Tool::JobLogs
                        | Tool::JobWait
                        | Tool::JobCancel
                        | Tool::ListJobs
                )
            })
        {
            return Err("Automatic review requires a dedicated scoped reviewer".into());
        }
        validate_root(config, settings, &principal.root)?;
        Ok(format!(
            "{:x}",
            Sha256::digest(
                json!([
                    "veyl-managed-review-principal-v1",
                    principal.id,
                    principal.root,
                    principal.credential_digest(),
                    profile,
                    profiles.review_executable_binding(&profile.name)?,
                    self.stdout_sha256
                ])
                .to_string()
                .as_bytes()
            )
        ))
    }
}

pub(super) struct Fence<'a> {
    config: &'a Path,
    pub(super) run: &'a ManagedRun,
    deadline: u64,
    binding: &'a str,
    selection: &'a Selection,
}

impl Fence<'_> {
    pub(super) fn check_live(&self) -> Result<(), String> {
        if self.run.stop_requested()
            || self.run.shutdown_requested()
            || self.run.expired()
            || crate::http::unix_seconds() >= self.deadline
        {
            return Err("Automatic review budget or authorization ended".into());
        }
        Ok(())
    }

    pub(super) fn check(&self, goal: &Goal, settings: &Configuration) -> Result<(), String> {
        self.check_live()?;
        if !pending(goal)
            || goal.state != State::Paused
            || !goal.reported_ready()
            || !goal
                .execution
                .review_owner_authorized(goal, settings, self.run, self.config)
            || self.selection.authorize(self.config, settings, goal)? != self.binding
        {
            return Err("Automatic review authority or revision changed".into());
        }
        Ok(())
    }
}

pub(in crate::goals) fn reconcile(
    controller: &Controller<'_>,
    run: &ManagedRun,
    selection: &Selection,
    binding: &str,
    deadline: u64,
    initial: &Goal,
) -> Result<(), String> {
    let config = controller.config;
    let id = controller.goal_id;
    let fence = Fence {
        config,
        run,
        deadline,
        binding,
        selection,
    };
    let mut goal = snapshot(config, id)?;
    if goal.revision != initial.revision {
        return Err("Automatic review revision changed".into());
    }
    if goal.review.is_none() {
        publish_review(
            config,
            id,
            goal.revision,
            Some((
                &selection.reviewer,
                &selection.profile,
                &selection.stdout_sha256,
            )),
            None,
            Some(&fence),
        )?;
        crash_at("prepared");
        goal = snapshot(config, id)?;
    }
    let plan = goal
        .review
        .as_ref()
        .filter(|plan| plan.automatic && !plan.accepted())
        .ok_or("Automatic review attempt unavailable")?;
    let operation = plan.operation();
    let reviewer = &plan.reviewer;
    let root = &goal.workspace;
    let jobs = &controller.jobs;
    if !plan.dispatching {
        let (_policy, settings) = controller.authority()?;
        fence.check(&goal, &settings)?;
        let principal = settings
            .clients
            .iter()
            .find(|client| &client.id == reviewer)
            .ok_or("Automatic reviewer unavailable")?;
        if plan.profile.timeout_seconds
            > run
                .remaining()
                .min(deadline.saturating_sub(crate::http::unix_seconds()))
        {
            return Err("Automatic check cannot fit in the remaining run budget".into());
        }
        // An admission error can occur after the signed receipt is written.
        // Reconcile by the exact request key below without retrying dispatch.
        let result = dispatch(
            config,
            &settings,
            principal,
            Some(jobs),
            LaunchRequest {
                goal_id: id.to_owned(),
                request_id: plan.request_id.clone(),
            },
            |id, phase| {
                controller
                    .audit
                    .record_runtime_mode(
                        "local_operator",
                        &format!("goal_automatic_review/{id}"),
                        "standard",
                        phase,
                        crate::http::unix_seconds(),
                    )
                    .is_ok()
            },
            Some(&fence),
        );
        if result.is_ok() {
            crash_at("launched");
        }
    }
    let read_status = || {
        jobs.scoped_status(reviewer, root, &operation)?
            .ok_or_else(|| "Automatic review dispatch uncertain; no replay".to_owned())
    };
    let status = read_status()?;
    let job_id = status["job_id"]
        .as_str()
        .filter(|id| is_id(id))
        .ok_or("Automatic review job identity unavailable")?;
    loop {
        let wake = watch_progress(Some((&controller.job_path, job_id)), config)?;
        if run.shutdown_requested() {
            return Ok(());
        }
        let active = || -> Result<Goal, String> {
            let (_policy, settings) = controller.authority()?;
            let current = snapshot(config, id)?;
            fence.check(&current, &settings)?;
            if current
                .review
                .as_ref()
                .is_none_or(|plan| !plan.dispatching || plan.operation() != operation)
            {
                return Err("Automatic review attempt superseded".into());
            }
            Ok(current)
        };
        let current = match active() {
            Ok(current) => current,
            Err(reason) => {
                jobs.owned_tool(Tool::JobCancel, job_id, reviewer, &serde_json::Map::new())
                    .map_err(|_| "Automatic review stopped; cancellation could not be verified")?;
                return Err(reason);
            }
        };
        let status = read_status()?;
        match status["state"].as_str() {
            Some("completed") => {
                if let Some(wake) = pending_link_watch(controller, &current)? {
                    run.wait(&wake, deadline, false, false)?;
                    continue;
                }
                crash_at("before_accept");
                publish_review(config, id, current.revision, None, None, Some(&fence))?;
                return Ok(());
            }
            Some("starting" | "running" | "uncertain") => {
                // Recheck policy even when the scoped receipt and goal are idle.
                run.wait(
                    &wake,
                    crate::http::unix_seconds().saturating_add(2).min(deadline),
                    false,
                    false,
                )?;
            }
            _ => return Err("Automatic check did not produce a successful receipt".into()),
        }
    }
}

fn pending_link_watch(
    controller: &Controller<'_>,
    goal: &Goal,
) -> Result<Option<OwnedFd>, String> {
    for job_id in goal
        .jobs
        .iter()
        .filter(|id| !goal.job_receipts.contains_key(*id))
    {
        // Install the receipt watch first so concurrent settlement wakes this
        // review. The next iteration rechecks the owner, revision and budget.
        let wake = watch_progress(Some((&controller.job_path, job_id)), controller.config)?;
        let state = controller
            .jobs
            .owned_receipt_state(job_id, &goal.owner)
            .map_err(|_| "Linked job receipt unavailable during automatic review")?;
        // Public status can project a known active receipt as uncertain
        // after reopening the job store. Only the signed state is authoritative.
        if state.active() {
            return Ok(Some(wake));
        }
        if state == JobState::Uncertain {
            return Err("Linked job receipt requires reconciliation before automatic review".into());
        }
    }
    Ok(None)
}

pub(super) fn crash_at(stage: &str) {
    #[cfg(feature = "test-hooks")]
    if std::env::var("VEYL_TEST_AUTOMATIC_REVIEW_CRASH").as_deref() == Ok(stage) {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
    #[cfg(not(feature = "test-hooks"))]
    let _ = stage;
}

pub(in crate::goals) fn pending(goal: &Goal) -> bool {
    goal.state == State::Paused
        && (goal.execution.automatic_review_pending(goal.revision)
            || goal.review.as_ref().is_some_and(|plan| {
                plan.automatic
                    && !plan.accepted()
                    && goal
                        .execution
                        .automatic_review_pending(plan.revision.saturating_sub(1))
            }))
}
