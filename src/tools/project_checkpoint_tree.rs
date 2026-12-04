//! Git-aware bounded whole-tree capture, reusing the signed range store.
use super::{
    CHANGED, Entry, INVALID, Identity, MutationError, MutationRoot, Project, Rejected, Store,
    TREE_FILES, binary, check_path, denied, id, path_valid, scoped, storage::MAGIC, verify_target,
};
use serde_json::Value;
use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(10);
const EXPIRED: MutationError = Rejected("Project tree capture budget exceeded");

fn check_budget(deadline: Instant) -> Result<(), MutationError> {
    if Instant::now() >= deadline {
        Err(EXPIRED)
    } else {
        Ok(())
    }
}

// Existing restricted read-only Git worker, never an unconfined command.
// Inventory only: no index write, Git objects, filters, hooks, or remote I/O.
pub(super) fn git(
    root: &MutationRoot,
    argv: Vec<String>,
    deadline: Instant,
) -> Result<Value, MutationError> {
    check_budget(deadline)?;
    let spec = crate::jobs::GitToolRequest {
        repo: root.path().to_owned(),
        argv,
        readonly: true,
        network: false,
        native: false,
        isolated_index: true,
    };
    let input = serde_json::to_vec(&spec).map_err(|_| INVALID)?;
    let exe = std::env::current_exe().map_err(denied)?;
    let mut cmd = Command::new(exe);
    cmd.env_clear().arg("--git-tool-worker");
    let (status, output, _) = crate::linux_command::capture_with_input(
        &mut cmd,
        &input,
        1_048_576,
        deadline.saturating_duration_since(Instant::now()),
    )
    .map_err(|_| Rejected("Project Git inventory unavailable or timed out"))?;
    check_budget(deadline)?;
    if !status.success() {
        return Err(Rejected("Project Git inventory confinement failed"));
    }
    serde_json::from_slice(&output).map_err(|_| INVALID)
}

pub(super) fn inventory(
    root: &MutationRoot,
    allowed: &dyn Fn(&str) -> bool,
    deadline: Instant,
) -> Result<Vec<String>, MutationError> {
    // No linked worktree/gitdir redirection or bare repository in this increment.
    mcp_gateway::security::linux_fs::open_beneath_dir(root.directory(), Path::new(".git"))
        .map_err(|_| Rejected("Project root requires an in-tree Git directory"))?;
    let reply = git(
        root,
        [
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "--deduplicate",
            "-z",
            "--",
            ".",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        deadline,
    )?;
    if reply["exit_code"].as_i64() != Some(0) {
        return Err(Rejected("Project Git inventory failed"));
    }
    let raw = reply["stdout"].as_str().ok_or(INVALID)?;
    // The existing worker converts invalid UTF-8 lossily. Refuse ambiguity.
    if raw.contains('\u{fffd}') || (!raw.is_empty() && !raw.ends_with('\0')) {
        return Err(INVALID);
    }
    let mut paths = Vec::new();
    for path in raw.split_terminator('\0') {
        // Exclude gateway-owned staging names, never inventory .git.
        if path
            .split('/')
            .any(|p| p == ".git" || p.starts_with(".mcp-"))
        {
            continue;
        }
        if !path_valid(path) || !allowed(path) {
            return Err(INVALID);
        }
        if paths.len() >= TREE_FILES {
            return Err(Rejected("Project tree exceeds file limit"));
        }
        paths.push(path.to_owned());
    }
    paths.sort_unstable();
    paths.dedup();
    Ok(paths)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn capture(
    store: &Store,
    root: &MutationRoot,
    owner: &str,
    at: u64,
    request: &str,
    mutation_path: Option<&str>,
    allowed: &dyn Fn(&str) -> bool,
    scratch: &mut [u8],
) -> Result<Project, MutationError> {
    let deadline = Instant::now() + BUDGET;
    let identity = Identity::dir(root.directory())?;
    for key in store.ids().map_err(denied)? {
        check_budget(deadline)?;
        let record = store.load_project(&key, scratch)?.record;
        if record.request_id == request {
            if !record.whole_project || !scoped(&record, root, &identity, allowed) {
                return Err(CHANGED);
            }
            check_budget(deadline)?;
            return Ok(record);
        }
    }
    let original = inventory(root, allowed, deadline)?;
    let original_dirs = super::batch_dirs::inventory(root, allowed, deadline, Some(&original))?;
    let mut paths = original.clone();
    if let Some(path) = mutation_path {
        check_path(path, allowed)?;
        if !paths.iter().any(|p| p == path) {
            let target = root.snapshot_target(path)?;
            if target.metadata()?.is_none() {
                let ignored = git(
                    root,
                    vec!["check-ignore".into(), "-q".into(), "--".into(), path.into()],
                    deadline,
                )?;
                match ignored["exit_code"].as_i64() {
                    Some(0) => (),
                    Some(1) if paths.len() < TREE_FILES => paths.push(path.to_owned()),
                    _ => {
                        return Err(Rejected(
                            "Project new-path inventory failed or exceeded limit",
                        ));
                    }
                }
            }
        }
    }
    paths.sort_unstable();
    let checkpoint = id()?;
    // The existing policy/store locks are already held. This updater lock
    // is nonblocking, so a concurrent update refuses capture instead of
    // deadlocking. Publish the durable compatible-reader floor before any
    // record using the new signed coverage schema can become visible.
    let floor = crate::update_cli::PersistentStateFence::lock()
        .map_err(|_| Rejected("Checkpoint format update fence unavailable"))?;
    floor
        .publish_checkpoint_plan()
        .map_err(|_| Rejected("Checkpoint format floor unavailable"))?;
    // Release the heap PathBuf before publish_v3_deadline while holding the flock FD.
    let _floor_lock = floor.into_lock();
    store.publish_v3_deadline(&checkpoint, Some(deadline), |output| {
        let mut files: Vec<Entry<'static>> = Vec::with_capacity(paths.len());
        let mut offset = MAGIC.len() as u64;
        for path in &paths {
            check_budget(deadline)?;
            let target = root.snapshot_target(path)?;
            files.push(binary::capture_entry(
                &target,
                path,
                output,
                &mut offset,
                scratch,
            )?);
            #[cfg(feature = "test-hooks")]
            if request.starts_with("auto:") {
                super::crash_auto_at("mid_capture");
            }
        }
        // Detect changing inventory before revalidating every captured inode.
        if inventory(root, allowed, deadline)? != original {
            return Err(CHANGED);
        }
        for saved in &files {
            check_budget(deadline)?;
            verify_target(&root.snapshot_target(&saved.path)?, saved, scratch)?;
        }
        check_budget(deadline)?;
        if super::batch_dirs::inventory(root, allowed, deadline, Some(&original))? != original_dirs
        {
            return Err(CHANGED);
        }
        let tree_inventory = super::batch_dirs::Inventory::capture(original_dirs)?;
        Ok(Project {
            id: checkpoint.clone(),
            owner: owner.to_owned(),
            root: root.path().to_owned(),
            identity,
            request_id: request.to_owned(),
            at,
            files,
            whole_project: true,
            binary: true,
            directories: Vec::new(),
            tree_inventory: Some(tree_inventory),
        })
    })
}
