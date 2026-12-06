//! Startup-only readiness for hosts that use systemd-timesyncd.
//! Never changes the system clock or reanchors a live OAuth grant store.

use std::{
    fs, io,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

const SYNC_MARKER: &str = "/run/systemd/timesync/synchronized";
const WAIT_LIMIT: Duration = Duration::from_secs(300);
const POLL_INTERVAL: Duration = Duration::from_secs(1);

fn marker_ready(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err("Veyl: unexpected time synchronization marker type".into()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(format!(
            "Veyl: cannot inspect time synchronization marker: {err}"
        )),
    }
}

fn timesyncd_expected(status: &str) -> Result<bool, String> {
    let property = |key| status.lines().find_map(|line| line.strip_prefix(key));
    match property("LoadState=") {
        Some("not-found" | "masked") => return Ok(false),
        Some("loaded") => {}
        _ => return Err("Veyl: cannot determine host time synchronization provider".into()),
    }
    let enabled =
        property("UnitFileState=").ok_or("Veyl: missing time synchronization unit file state")?;
    let active =
        property("ActiveState=").ok_or("Veyl: missing time synchronization active state")?;
    Ok(matches!(enabled, "enabled" | "enabled-runtime")
        || matches!(active, "active" | "activating" | "reloading"))
}

fn wait_until(
    mut ready: impl FnMut() -> Result<bool, String>,
    limit: Duration,
    interval: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + limit;
    loop {
        if ready()? {
            return Ok(());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("Veyl: host clock synchronization timed out; check systemd-timesyncd and restart Veyl".into());
        }
        std::thread::sleep(remaining.min(interval));
    }
}

pub(crate) fn wait_for_host_clock() -> Result<(), String> {
    let marker = Path::new(SYNC_MARKER);
    // On a synchronized boot, the common path is one filesystem lookup.
    if marker_ready(marker)? {
        return Ok(());
    }
    if !Path::new("/run/systemd/system").is_dir() {
        return Ok(());
    }

    let mut command = Command::new("/usr/bin/systemctl");
    command.env_clear().args([
        "--system",
        "--no-pager",
        "show",
        "--property=LoadState",
        "--property=UnitFileState",
        "--property=ActiveState",
        "systemd-timesyncd.service",
    ]);
    let (status, bytes) = crate::linux_command::capture(&mut command, 4096, Duration::from_secs(5))
        .map_err(|err| format!("Veyl: cannot query host time synchronization: {err}"))?;
    if !status.success() {
        return Err("Veyl: host time synchronization provider query failed".into());
    }
    let properties = std::str::from_utf8(&bytes)
        .map_err(|_| "Veyl: invalid time synchronization provider status")?;
    if !timesyncd_expected(properties)? {
        // Do not require a timesyncd-specific marker on chrony, ntpd, or
        // manually managed clocks. The existing durable clock checks still apply.
        return Ok(());
    }
    eprintln!("Veyl: waiting for host clock synchronization before OAuth startup");
    wait_until(|| marker_ready(marker), WAIT_LIMIT, POLL_INTERVAL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_provider_waits_even_before_activation() {
        assert!(
            timesyncd_expected("LoadState=loaded\nUnitFileState=enabled\nActiveState=inactive")
                .unwrap()
        );
        assert!(
            timesyncd_expected("LoadState=loaded\nUnitFileState=disabled\nActiveState=activating")
                .unwrap()
        );
        assert!(
            !timesyncd_expected("LoadState=loaded\nUnitFileState=disabled\nActiveState=inactive")
                .unwrap()
        );
        assert!(!timesyncd_expected("LoadState=not-found\n").unwrap());
        assert!(!timesyncd_expected("LoadState=masked\n").unwrap());
        assert!(timesyncd_expected("LoadState=loaded\n").is_err());
        assert!(timesyncd_expected("invalid").is_err());
    }

    #[test]
    fn already_ready_never_sleeps() {
        assert!(wait_until(|| Ok(true), Duration::ZERO, Duration::from_secs(1)).is_ok());
    }

    #[test]
    fn bounded_wait_rechecks_and_succeeds() {
        let mut calls = 0;
        assert!(
            wait_until(
                || {
                    calls += 1;
                    Ok(calls == 2)
                },
                Duration::from_secs(1),
                Duration::from_millis(1)
            )
            .is_ok()
        );
        assert_eq!(calls, 2);
    }

    #[test]
    fn timeout_and_probe_errors_fail_closed() {
        assert!(wait_until(|| Ok(false), Duration::ZERO, Duration::from_secs(1)).is_err());
        assert_eq!(
            wait_until(
                || Err("probe failed".into()),
                Duration::from_secs(1),
                Duration::from_secs(1)
            ),
            Err("probe failed".into())
        );
    }
}
