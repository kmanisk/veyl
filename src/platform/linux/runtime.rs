//! Explicit local, on-demand prerequisite checks. Never grants authority.
use mcp_gateway::{platform, security::linux_fs};
use rustix::process::{self, PidfdFlags};
use serde_json::{Value, json};
use std::path::Path;

fn status(available: bool) -> &'static str {
    if available {
        "available"
    } else {
        "unavailable"
    }
}

pub(super) fn report() -> Value {
    let descriptor = linux_fs::open_absolute_dir(Path::new("/")).is_ok();
    let procfs = linux_fs::open_proc_fd_dir().is_ok();
    let pidfd = procfs && process::pidfd_open(process::getpid(), PidfdFlags::empty()).is_ok();
    // Use the same no-op sandbox probe used by job admission. Do not
    // mount the caller's current directory just to inspect capabilities.
    let sandbox =
        descriptor && procfs && crate::jobs::probe_sandbox_at(Path::new("/usr/lib")).is_ok();
    let systemd = crate::service_cli::probe_user_manager().is_ok();
    let mut result = platform::report();
    result["runtime"] = json!({
        "descriptor_resolution": status(descriptor),
        "procfs": status(procfs),
        "pidfd": status(pidfd),
        "sandbox": status(sandbox),
        "systemd_user_manager": status(systemd),
    });
    result["authority"] = json!("not_evaluated");
    result["runtime_note"] = json!(
        "Local prerequisite snapshot only; every operation still requires its own admission and containment checks."
    );
    result
}
