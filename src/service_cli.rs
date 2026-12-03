//! Systemd user-unit generation and explicit, file-only installation.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use mcp_gateway::security::linux_fs::{open_operator_dir, publish_new, reopen_regular};
use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;

use crate::http::operator::{PolicyFile, verify_approvals};

const UNIT: &str = "mcp-gateway.service";
const UNIT_VEYL: &str = "veyl.service";
const HELP: &str = "usage: veyl service install [--enable-now] [--dry-run] [--confirm | --yes] [--listen IP:PORT] [--funnel-socket PATH]\n\
                   veyl service uninstall [--confirm | --yes] [--dry-run]\n\
                   veyl service <enable|disable|start|stop|restart> [--now] [--dry-run] [--confirm | --yes]\n\
                   veyl service <status|diagnostics|print-unit|validate>\n\
                   Legacy unit compatibility: veyl service on|install|... --config PATH [--listen IP:PORT]";

pub(crate) fn run(args: &[OsString]) -> Result<(), String> {
    if args.iter().any(|arg| arg == "--help") {
        println!("{HELP}");
        return Ok(());
    }
    let use_legacy = args.iter().any(|arg| arg == "--config")
        || args.first().is_some_and(|arg| arg == "on");
    if !use_legacy {
        return run_unified(args);
    }
    let action = args.first().and_then(|arg| arg.to_str()).ok_or(HELP)?;
    if action == "on" {
        // The verb is explicit operator consent. Use the same ownership,
        // configuration validation and lifecycle checks as the individual steps.
        let options = &args[1..];
        if options
            .iter()
            .any(|arg| arg == "--confirm" || arg == "--dry-run")
        {
            return Err(HELP.into());
        }
        for step in ["install", "start", "enable"] {
            let mut command = vec![OsString::from(step), "--confirm".into()];
            command.extend_from_slice(options);
            run(&command)?;
        }
        return Ok(());
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| valid_path(path))
        .ok_or("HOME must be an absolute directory")?;
    let target = home.join(".config/systemd/user").join(UNIT);
    if matches!(action, "status" | "diagnostics") && args.len() == 1 {
        return status(&target, action == "diagnostics");
    }

    let mut dry_run = false;
    let mut confirm = false;
    let mut config = None;
    let mut listen = None;
    let mut args = args[1..].iter();
    while let Some(key) = args.next() {
        match key.to_str() {
            Some("--dry-run")
                if matches!(
                    action,
                    "install" | "uninstall" | "enable" | "disable" | "start" | "stop" | "restart"
                ) && !dry_run =>
            {
                dry_run = true;
            }
            Some("--confirm")
                if matches!(
                    action,
                    "install" | "uninstall" | "enable" | "disable" | "start" | "stop" | "restart"
                ) && !confirm =>
            {
                confirm = true;
            }
            Some("--config") if config.is_none() => {
                config = Some(PathBuf::from(args.next().ok_or(HELP)?))
            }
            Some("--listen") if listen.is_none() => {
                listen = Some(args.next().and_then(|value| value.to_str()).ok_or(HELP)?);
            }
            _ => return Err(HELP.into()),
        }
    }
    if !matches!(
        (action, dry_run, confirm),
        ("print-unit" | "validate", false, false)
            | (
                "enable" | "disable" | "start" | "stop" | "restart",
                false,
                true
            )
            | ("install", true, false)
            | ("install", false, true)
            | ("uninstall", _, true)
            | (
                "enable" | "disable" | "start" | "stop" | "restart",
                true,
                false
            )
    ) {
        return Err(HELP.into());
    }

    let config = config.unwrap_or_else(|| home.join(".config/mcp-gateway/clients.json"));
    let address: SocketAddrV4 = listen
        .unwrap_or("127.0.0.1:7331")
        .parse()
        .map_err(|_| "Expected a fixed IPv4 loopback listen address")?;
    let executable = env::current_exe().map_err(|_| "Gateway executable unavailable")?;
    let unit = render_existing(&target, &executable, &config, address)?;
    if action == "validate" {
        verify_approvals(&PolicyFile::preview(&config)?)?;
        println!("Configuration valid for {}", address);
        return Ok(());
    }
    if matches!(action, "enable" | "disable" | "start" | "stop" | "restart") {
        if matches!(action, "enable" | "start" | "restart") {
            if dry_run {
                verify_approvals(&PolicyFile::preview(&config)?)?;
            } else {
                let policy = PolicyFile::lock(&config, false)?;
                verify_approvals(&policy.snapshot()?)?;
            }
        }
        if dry_run {
            println!(
                "SERVICE_PLAN action={action} destination={} activation=none",
                target.display()
            );
            return Ok(());
        }
        return lifecycle(action, &target, unit.as_bytes());
    }
    if action == "uninstall" {
        return if dry_run {
            println!(
                "SERVICE_PLAN action=uninstall destination={} activation=none data=preserved",
                target.display()
            );
            Ok(())
        } else {
            uninstall(&target, unit.as_bytes())
        };
    }
    match (action, dry_run) {
        ("print-unit", _) => print!("{unit}"),
        (_, true) => {
            println!(
                "SERVICE_PLAN destination={} activation=none",
                target.display()
            );
            print!("{unit}");
        }
        (_, false) => {
            if rustix::process::geteuid().is_root() {
                return Err("Service installation requires the unprivileged gateway owner".into());
            }
            let policy = PolicyFile::lock(&config, false)?;
            verify_approvals(&policy.snapshot()?)?;
            let dir = unit_directory(&home)
                .map_err(|error| format!("User unit directory unavailable: {error}"))?;
            if owned_unit(&target, unit.as_bytes(), false).is_ok_and(|found| found) {
                println!(
                    "SERVICE_UNIT=UNCHANGED destination={} activation=none",
                    target.display()
                );
                return Ok(());
            }
            publish_new(&dir, OsStr::new(UNIT), unit.as_bytes())
                .map_err(|error| format!("User unit was not installed: {error}"))?;
            println!(
                "SERVICE_UNIT=WRITTEN destination={} activation=none",
                target.display()
            );
        }
    }
    Ok(())
}

/// Explicitly switch the matching installed unit to foreground operation.
/// Never stop an unrelated or overridden service.
pub(crate) fn portable(args: &[OsString]) -> Result<(), String> {
    let has_legacy_flags = args.iter().any(|a| a == "--config" || a == "--listen");
    if !has_legacy_flags {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| valid_path(p))
            .ok_or("HOME must be absolute")?;
        let target = home.join(".config/systemd/user").join(UNIT_VEYL);
        if target.symlink_metadata().is_ok()
        {
            let exe = verified_current_exe()?;
            verified_unified_unit(&home, &target, &exe)?;
            manager(&["stop", UNIT_VEYL])?;
            manager(&["disable", UNIT_VEYL])?;
            println!("Veyl user service stopped and disabled.");
        }
        return crate::serve_cmd::serve(args);
    }
    let (mut config, mut listen) = (None, None);
    let mut options = args.iter();
    while let Some(arg) = options.next() {
        match arg.to_str() {
            Some("--config") if config.is_none() => {
                config = Some(PathBuf::from(options.next().ok_or(HELP)?))
            }
            Some("--listen") if listen.is_none() => {
                listen = Some(
                    options
                        .next()
                        .and_then(|v| v.to_str())
                        .ok_or(HELP)?
                        .parse::<SocketAddrV4>()
                        .map_err(|_| "Invalid IPv4 listener")?,
                )
            }
            _ => return Err(HELP.into()),
        }
    }
    let config = config.ok_or("Missing configuration")?;
    let listen = listen.ok_or("Missing listener")?;
    let executable = env::current_exe().map_err(|_| "Gateway executable unavailable")?;
    verify_approvals(&PolicyFile::preview(&config)?)?;
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| valid_path(p))
        .ok_or("HOME must be absolute")?;
    let target = home.join(".config/systemd/user").join(UNIT);
    let expected = render_existing(&target, &executable, &config, listen)?;
    if owned_unit(&target, expected.as_bytes(), false).map_err(|error| error.to_string())? {
        lifecycle("stop", &target, expected.as_bytes())?;
        lifecycle("disable", &target, expected.as_bytes())?;
        println!("Veyl user service stopped and disabled. Use veyl service on to restore it.");
    }
    crate::http::run(args.to_vec())
}

/// Keep an exact previously generated unit usable through the migrated
/// gateway alias. Never accept an arbitrary symlink or altered unit.
fn render_existing(
    target: &Path,
    executable: &Path,
    config: &Path,
    address: SocketAddrV4,
) -> Result<String, String> {
    let standard = render(executable, config, address)?;
    if executable.file_name().is_some_and(|name| name == "veyl") {
        let alias = executable.with_file_name("mcp-gateway");
        if crate::update_cli::verified_gateway_alias(&alias)? {
            let legacy = render(&alias, config, address)?;
            if owned_unit(target, legacy.as_bytes(), false).is_ok_and(|found| found) {
                return Ok(legacy);
            }
        }
    }
    Ok(standard)
}

fn render(executable: &Path, config: &Path, address: SocketAddrV4) -> Result<String, String> {
    if *address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
        return Err("Service requires a fixed 127.0.0.1 port".into());
    }
    let executable = quote(executable)?;
    let config = quote(config)?;
    Ok(format!(
        "[Unit]\nDescription=Local Rust MCP gateway\nStartLimitIntervalSec=60\nStartLimitBurst=3\n\n\
         [Service]\nType=simple\nExecStart={executable} http --listen {address} --config {config}\n\
         Restart=on-failure\nRestartSec=2s\nTimeoutStopSec=20s\nKillMode=process\n\
         MemoryMax=512M\nTasksMax=128\nUMask=0077\nNoNewPrivileges=yes\nProtectSystem=full\n\
         UnsetEnvironment=LD_PRELOAD LD_LIBRARY_PATH RUST_LOG\nStandardOutput=journal\nStandardError=journal\n\n\
         [Install]\nWantedBy=default.target\n"
    ))
}

fn valid_path(path: &Path) -> bool {
    path.is_absolute()
        && !path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
}

fn quote(path: &Path) -> Result<String, String> {
    let path = path
        .to_str()
        .filter(|_| valid_path(path))
        .filter(|value| !value.chars().any(char::is_control))
        .ok_or("Unit paths must be absolute UTF-8 paths without control characters")?;
    let escaped = path
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    Ok(format!("\"{escaped}\""))
}

fn checked(directory: impl AsFd) -> io::Result<()> {
    let stat = fs::fstat(directory)?;
    if stat.st_uid != rustix::process::geteuid().as_raw() || stat.st_mode & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "directory must be controlled by its owner",
        ));
    }
    Ok(())
}

fn unit_directory(home: &Path) -> io::Result<OwnedFd> {
    let mut directory = open_operator_dir(home)?;
    checked(&directory)?;
    for name in [".config", "systemd", "user"] {
        match fs::mkdirat(&directory, name, Mode::RUSR | Mode::WUSR | Mode::XUSR) {
            Ok(()) => fs::fsync(&directory)?,
            Err(Errno::EXIST) => (),
            Err(error) => return Err(error.into()),
        }
        directory = fs::openat(
            &directory,
            name,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        checked(&directory)?;
    }
    Ok(directory)
}

fn uninstall(path: &Path, expected: &[u8]) -> Result<(), String> {
    if rustix::process::geteuid().is_root() {
        return Err("Service uninstallation requires the unprivileged gateway owner".into());
    }
    if let Ok(properties) = query_unit()
        && properties["FragmentPath"]
            .as_str()
            .is_some_and(|fragment| Path::new(fragment) == path)
        && (!matches!(
            properties["ActiveState"].as_str(),
            Some("inactive" | "failed")
        ) || matches!(
            properties["UnitFileState"].as_str(),
            Some("enabled" | "enabled-runtime" | "linked" | "linked-runtime")
        ))
    {
        return Err("Stop and disable the Veyl unit before uninstalling it".into());
    }
    let result = owned_unit(path, expected, true)
        .map_err(|error| format!("User unit was not removed: {error}"))?;
    let state = if result { "REMOVED" } else { "ABSENT" };
    println!(
        "SERVICE_UNIT={state} destination={} activation=none data=preserved",
        path.display()
    );
    Ok(())
}

fn owned_unit(path: &Path, expected: &[u8], remove: bool) -> io::Result<bool> {
    owned_unit_named(path, UNIT, expected, remove)
}

fn owned_unit_named(path: &Path, unit_name: &str, expected: &[u8], remove: bool) -> io::Result<bool> {
    let refuse = || io::Error::other("unit does not match the generated configuration");
    let directory = match open_operator_dir(path.parent().ok_or_else(refuse)?) {
        Ok(directory) => directory,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    checked(&directory)?;
    let handle = match fs::openat(
        &directory,
        unit_name,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(handle) => handle,
        Err(Errno::NOENT) => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let metadata = fs::fstat(&handle)?;
    if FileType::from_raw_mode(metadata.st_mode) != FileType::RegularFile
        || metadata.st_uid != rustix::process::geteuid().as_raw()
        || metadata.st_mode & 0o7777 != 0o600
        || metadata.st_nlink != 1
    {
        return Err(refuse());
    }

    let mut content = Vec::new();
    File::from(reopen_regular(handle, OFlags::RDONLY)?)
        .take(expected.len() as u64 + 1)
        .read_to_end(&mut content)?;
    let current = fs::statat(&directory, unit_name, AtFlags::SYMLINK_NOFOLLOW)?;
    let identity = |meta: &fs::Stat| {
        (
            meta.st_dev,
            meta.st_ino,
            meta.st_ctime,
            meta.st_ctime_nsec,
            meta.st_nlink,
        )
    };
    let legacy = std::str::from_utf8(expected)
        .map_err(|_| refuse())?
        .replace("ProtectSystem=full\n", "");
    if (content != expected && !(remove && content == legacy.as_bytes()))
        || identity(&metadata) != identity(&current)
    {
        return Err(refuse());
    }
    if remove {
        fs::unlinkat(&directory, unit_name, AtFlags::empty())?;
        fs::fsync(&directory)?;
    }
    Ok(true)
}

fn manager(args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("/usr/bin/systemctl");
    command
        .args(["--user", "--no-pager", "--no-ask-password"])
        .args(args);
    let (status, bytes) = crate::linux_command::capture(
        &mut command,
        32_768,
        Duration::from_secs(if args[0] == "show" { 2 } else { 27 }),
    )
    .map_err(|error| format!("User systemd manager unavailable: {error}"))?;
    if !status.success() {
        return Err(format!(
            "User systemd rejected {} ({status}). Inspect service diagnostics.",
            args[0]
        ));
    }
    String::from_utf8(bytes).map_err(|_| "Invalid systemd reply".into())
}

fn query_unit() -> Result<Value, String> {
    query_unit_named(UNIT)
}

/// Query only the user manager, without installing or loading a Veyl unit.
pub(crate) fn probe_user_manager() -> Result<(), String> {
    if rustix::process::geteuid().is_root() {
        return Err("User manager requires an unprivileged operator".into());
    }
    let reply = manager(&["show", "--property", "Version"])?;
    if reply.lines().any(|line| line.strip_prefix("Version=").is_some_and(|v| !v.is_empty())) {
        Ok(())
    } else {
        Err("Invalid user manager response".into())
    }
}

fn query_unit_named(unit_name: &str) -> Result<Value, String> {
    let properties = "LoadState,ActiveState,SubState,UnitFileState,FragmentPath,DropInPaths,MainPID,Result,NRestarts,MemoryCurrent,TasksCurrent,NeedDaemonReload";
    let output = manager(&["show", "--property", properties, unit_name])?;
    let properties: Vec<_> = properties.split(',').collect();
    let fields = output
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| properties.contains(key))
        .map(|(key, value)| (key.to_owned(), json!(value)))
        .collect();
    Ok(Value::Object(fields))
}

pub(crate) fn legacy_unit_is_active(home: &Path) -> Result<bool, String> {
    installed_unit_is_active(home, UNIT)
}

pub(crate) fn veyl_unit_is_active(home: &Path) -> Result<bool, String> {
    installed_unit_is_active(home, UNIT_VEYL)
}

fn installed_unit_is_active(home: &Path, name: &str) -> Result<bool, String> {
    let unit = home.join(".config/systemd/user").join(name);
    match unit.symlink_metadata() {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Err("Unexpected user unit file type".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err("Cannot inspect user service unit".into()),
    }
    unit_active(&query_unit_named(name)?)
}

fn unit_active(state: &Value) -> Result<bool, String> {
    match state["ActiveState"].as_str() {
        Some("active" | "activating" | "reloading" | "deactivating" | "refreshing") => Ok(true),
        Some("inactive" | "failed") if state["MainPID"] == "0" => Ok(false),
        _ => Err("User systemd service state is unknown or inconsistent".into()),
    }
}

fn verified_current_exe() -> Result<PathBuf, String> {
    let exe = env::current_exe().map_err(|_| "Gateway executable unavailable")?;
    let canonical = exe
        .canonicalize()
        .map_err(|_| "Gateway executable path unavailable")?;
    let meta = std::fs::symlink_metadata(&canonical)
        .map_err(|_| "Cannot inspect gateway executable")?;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if !meta.file_type().is_file() || meta.permissions().mode() & 0o111 == 0 || meta.mode() & 0o022 != 0 {
        return Err("Gateway executable permissions are unsafe for systemd service use".into());
    }
    Ok(canonical)
}

fn render_veyl(
    executable: &Path,
    listen: Option<SocketAddrV4>,
    funnel_socket: Option<&Path>,
) -> Result<String, String> {
    let unit = render_veyl_legacy(executable, listen, funnel_socket)?;
    let exe = quote(executable)?;
    Ok(unit.replacen("[Service]\nType=simple\n", &format!(
        "[Service]\nType=simple\nExecStartPre=+{exe} serve verify-managed-binaries\n"), 1))
}

fn render_veyl_legacy(
    executable: &Path,
    listen: Option<SocketAddrV4>,
    funnel_socket: Option<&Path>,
) -> Result<String, String> {
    let exe_quoted = quote(executable)?;
    let mut exec = format!("{exe_quoted} serve");
    let mut recover = format!("{exe_quoted} serve recover-shared-oauth");
    if let Some(addr) = listen {
        if *addr.ip() != Ipv4Addr::LOCALHOST {
            return Err("Service listener must bind to 127.0.0.1".into());
        }
        exec.push_str(&format!(" --listen {addr}"));
    }
    if let Some(sock) = funnel_socket {
        let sock_quoted = quote(sock)?;
        exec.push_str(&format!(" --funnel-socket {sock_quoted}"));
        recover.push_str(&format!(" --funnel-socket {sock_quoted}"));
    }
    Ok(format!(
        "[Unit]\nDescription=Veyl unified MCP gateway\nStartLimitIntervalSec=60\nStartLimitBurst=3\n\n\
         [Service]\nType=simple\nExecStart={exec}\nExecStopPost={recover}\n\
         Restart=on-failure\nRestartSec=2s\nTimeoutStopSec=20s\nKillMode=process\n\
         MemoryMax=512M\nTasksMax=128\nUMask=0077\nNoNewPrivileges=yes\nProtectSystem=full\n\
         UnsetEnvironment=LD_PRELOAD LD_LIBRARY_PATH RUST_LOG\nStandardOutput=journal\nStandardError=journal\n\n\
         [Install]\nWantedBy=default.target\n"
    ))
}

fn owned_veyl_listener(path: &Path, executable: &Path) -> io::Result<Option<SocketAddrV4>> {
    let directory = match open_operator_dir(path.parent().ok_or_else(|| io::Error::other("bad unit parent"))?) {
        Ok(d) => d,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    checked(&directory)?;
    let handle = match fs::openat(
        &directory,
        UNIT_VEYL,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(h) => h,
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let meta = fs::fstat(&handle)?;
    if FileType::from_raw_mode(meta.st_mode) != FileType::RegularFile
        || meta.st_uid != rustix::process::geteuid().as_raw()
        || meta.st_mode & 0o7777 != 0o600
        || meta.st_nlink != 1
    {
        return Err(io::Error::other("unit permissions/ownership invalid"));
    }
    let mut content = String::new();
    File::from(reopen_regular(handle, OFlags::RDONLY)?)
        .take(4097)
        .read_to_string(&mut content)?;
    let exe_q = quote(executable).map_err(io::Error::other)?;
    let Some(exec_line) = content.lines().find(|l| l.starts_with("ExecStart=")) else {
        return Err(io::Error::other("unit does not match generated veyl.service"));
    };
    let cmd = exec_line.trim_start_matches("ExecStart=");
    if !cmd.starts_with(&format!("{exe_q} serve")) {
        return Err(io::Error::other("unit ExecStart does not match verified veyl serve"));
    }
    // Check optional --listen / --funnel-socket args and match exact template.
    let tail = cmd[format!("{exe_q} serve").len()..].trim();
    let mut listen = None;
    let mut socket = None;
    let parts: Vec<&str> = if tail.is_empty() {
        Vec::new()
    } else {
        tail.split_whitespace().collect()
    };
    let mut i = 0;
    while i < parts.len() {
        match parts[i] {
            "--listen" if i + 1 < parts.len() && listen.is_none() => {
                listen = parts[i + 1].parse::<SocketAddrV4>().ok();
                if listen.is_none() {
                    return Err(io::Error::other("unit ExecStart has invalid listener"));
                }
                i += 2;
            }
            "--funnel-socket" if i + 1 < parts.len() && socket.is_none() => {
                let raw = parts[i + 1].trim_matches('"');
                socket = Some(PathBuf::from(raw));
                i += 2;
            }
            _ => return Err(io::Error::other("unit ExecStart contains unexpected arguments")),
        }
    }
    let expected = render_veyl(executable, listen, socket.as_deref()).map_err(io::Error::other)?;
    let legacy = render_veyl_legacy(executable, listen, socket.as_deref()).map_err(io::Error::other)?;
    if content != expected && content != legacy {
        return Err(io::Error::other("unit does not match generated veyl.service"));
    }
    Ok(Some(listen.unwrap_or_else(|| "127.0.0.1:7331".parse().unwrap())))
}

/// Accept the two installed Veyl entrypoints only if they contain the same
/// executable bytes. Do not extend this to arbitrary paths or unit templates.
fn installed_peers(home: &Path, executable: &Path) -> Vec<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let mut candidates = vec![executable.to_owned()];
    let paths = [home.join(".local/bin/veyl"), home.join(".cargo/bin/veyl")];
    if !paths.contains(&executable.to_owned()) { return candidates; }
    let safe = |path: &Path| std::fs::symlink_metadata(path).ok().filter(|m|
        m.is_file() && m.uid() == rustix::process::geteuid().as_raw()
            && m.mode() & 0o022 == 0 && m.mode() & 0o111 != 0 && m.len() <= 64 * 1024 * 1024);
    let Some(meta) = safe(executable) else { return candidates; };
    for peer in paths {
        if peer == executable || !safe(&peer).is_some_and(|m| m.len()==meta.len()) { continue; }
        let same = std::fs::read(executable).ok().zip(std::fs::read(&peer).ok())
            .is_some_and(|(a,b)| a == b);
        if same { candidates.push(peer); }
    }
    candidates
}

fn owned_unified_executable(home: &Path, target: &Path, executable: &Path) -> Result<PathBuf, String> {
    installed_peers(home, executable).into_iter()
        .find(|exe| unit_is_owned_veyl(target, exe).unwrap_or(false))
        .ok_or("Existing veyl.service is absent or does not match a verified installed executable; refusing lifecycle change".into())
}

fn verified_unified_unit(home: &Path, target: &Path, executable: &Path) -> Result<PathBuf, String> {
    let exe = owned_unified_executable(home, target, executable)?;
    let state = query_unit_named(UNIT_VEYL)?;
    if !unit_matches(&state,target) || state["NeedDaemonReload"] != "no" {
        return Err("Refusing lifecycle change on an overridden, stale or unknown veyl.service".into());
    }
    match state["ActiveState"].as_str() {
        Some("active") if running_binary(&state,&exe) => (),
        Some("inactive" | "failed") if state["MainPID"] == "0" => (),
        _ => return Err("Veyl service is transitioning or executable identity changed".into()),
    }
    Ok(exe)
}

fn unit_is_owned_veyl(path: &Path, executable: &Path) -> io::Result<bool> {
    Ok(owned_veyl_listener(path, executable)?.is_some())
}

pub(crate) fn install_and_start_unified(
    home: &Path,
    enable_now: bool,
    listen: Option<SocketAddrV4>,
    funnel_socket: Option<&Path>,
) -> Result<(), String> {
    if rustix::process::geteuid().is_root() {
        return Err("Service installation requires the unprivileged gateway owner".into());
    }
    if legacy_unit_is_active(home)? {
        return Err(
            "Legacy mcp-gateway.service is active; stop and disable it before starting veyl.service (preserved until you transition)"
                .into(),
        );
    }
    crate::unified::ensure_reconciled(home)?;
    let cfg = crate::unified::config_path(home);
    if !cfg.exists() {
        return Err("No unified policy found (~/.local/state/veyl/clients.json); run 'veyl up' first".into());
    }
    let policy = PolicyFile::lock(&cfg, false)?;
    verify_approvals(&policy.snapshot()?)?;
    drop(policy);

    let executable = verified_current_exe()?;
    let unit = render_veyl(&executable, listen, funnel_socket)?;
    let target = home.join(".config/systemd/user").join(UNIT_VEYL);
    let dir = unit_directory(home).map_err(|e| format!("User unit directory unavailable: {e}"))?;
    let existing = installed_peers(home, &executable).into_iter().any(|exe|
        render_veyl(&exe, listen, funnel_socket).is_ok_and(|expected|
            owned_unit_named(&target, UNIT_VEYL, expected.as_bytes(), false).unwrap_or(false)));
    if !existing {
        if target.symlink_metadata().is_ok() {
            // Only upgrade the byte-exact previously generated unit, stopped,
            // with no overrides. Retain a durable private rollback copy.
            let old_exe = installed_peers(home, &executable).into_iter().find(|exe|
                render_veyl_legacy(exe, listen, funnel_socket).is_ok_and(|expected|
                    owned_unit_named(&target, UNIT_VEYL, expected.as_bytes(), false).unwrap_or(false)))
                .ok_or("Existing veyl.service does not match generated configuration; refusing overwrite")?;
            let state = query_unit_named(UNIT_VEYL)?;
            if !unit_matches(&state, &target) || state["NeedDaemonReload"] != "no"
                || !matches!(state["ActiveState"].as_str(), Some("inactive" | "failed"))
                || state["MainPID"] != "0" || crate::unified::is_serve_live(home)? {
                return Err("Stop Veyl and remove unrelated unit overrides before updating the generated unit".into());
            }
            let legacy = render_veyl_legacy(&old_exe, listen, funnel_socket)?;
            let backup = format!(".veyl-unit-pre-attestation-{}", mcp_gateway::core::session::random_id::<16>().map_err(|_| "Cannot generate unit transaction ID")?);
            publish_new(&dir, OsStr::new(&backup), legacy.as_bytes())
                .map_err(|_| "Cannot retain previous generated service")?;
            let new_unit = render_veyl(&old_exe, listen, funnel_socket)?;
            let staged = format!(".veyl-unit-next-{}", mcp_gateway::core::session::random_id::<16>().map_err(|_| "Cannot generate unit transaction ID")?);
            publish_new(&dir, OsStr::new(&staged), new_unit.as_bytes())
                .map_err(|_| "Cannot stage updated generated service")?;
            if !owned_unit_named(&target, UNIT_VEYL, legacy.as_bytes(), false).unwrap_or(false) {
                return Err("Generated service changed during upgrade".into());
            }
            fs::renameat(&dir, staged.as_str(), &dir, UNIT_VEYL)
                .and_then(|()| fs::fsync(&dir)).map_err(|_| "Cannot publish updated generated service")?;
            println!("SERVICE_UNIT=UPGRADED destination={}", target.display());
        } else {
            publish_new(&dir, OsStr::new(UNIT_VEYL), unit.as_bytes())
                .map_err(|e| format!("User unit was not installed: {e}"))?;
            println!("SERVICE_UNIT=WRITTEN destination={}", target.display());
        }
    } else {
        println!("SERVICE_UNIT=UNCHANGED destination={}", target.display());
    }
    manager(&["daemon-reload"])?;
    if enable_now {
        verified_unified_unit(home, &target, &executable)?;
        if crate::unified::is_serve_live(home).unwrap_or(false) && !veyl_unit_is_active(home)? {
            return Err("Foreground veyl serve is already running; stop it before starting veyl.service".into());
        }
        manager(&["enable", "--now", UNIT_VEYL])?;
        let state = query_unit_named(UNIT_VEYL)?;
        println!(
            "ActiveState={} UnitFileState={}",
            state["ActiveState"].as_str().unwrap_or_default(),
            state["UnitFileState"].as_str().unwrap_or_default()
        );
    } else {
        println!("Installed {}. Opt-in activation: run 'veyl service enable --now' or 'systemctl --user enable --now {}'.", UNIT_VEYL, UNIT_VEYL);
        println!("Optional: run 'loginctl enable-linger' separately if you want {} to stay active after logout.", UNIT_VEYL);
    }
    Ok(())
}

fn run_unified(args: &[OsString]) -> Result<(), String> {
    let action = args.first().and_then(|a| a.to_str()).ok_or(HELP)?;
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| valid_path(path))
        .ok_or("HOME must be an absolute directory")?;
    let target = home.join(".config/systemd/user").join(UNIT_VEYL);

    let mut dry_run = false;
    let mut enable_now = false;
    let mut now_flag = false;
    let mut enable_flag = false;
    let mut listen: Option<SocketAddrV4> = None;
    let mut funnel_socket: Option<PathBuf> = None;
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.to_str() {
            Some("--dry-run") => dry_run = true,
            Some("--confirm" | "--yes") => {}
            Some("--enable-now") => enable_now = true,
            Some("--enable") => enable_flag = true,
            Some("--now") => now_flag = true,
            Some("--listen") if listen.is_none() => {
                let raw = rest.next().and_then(|v| v.to_str()).ok_or(HELP)?;
                listen = Some(raw.parse::<SocketAddrV4>().map_err(|_| "Expected 127.0.0.1:PORT")?);
            }
            Some("--funnel-socket") if funnel_socket.is_none() => {
                funnel_socket = Some(PathBuf::from(rest.next().ok_or(HELP)?));
            }
            _ => return Err(HELP.into()),
        }
    }
    if enable_flag && now_flag {
        enable_now = true;
    }

    match action {
        "status" | "diagnostics" => {
            let present = match target.symlink_metadata() {
                Ok(m) if m.is_file() => "present",
                Ok(_) => "unexpected-file-type",
                Err(e) if e.kind() == io::ErrorKind::NotFound => "missing",
                Err(_) => return Err("Cannot inspect user unit path".into()),
            };
            println!("unit={} unit_file={present} destination={}", UNIT_VEYL, target.display());
            if present != "missing" {
                let fields = query_unit_named(UNIT_VEYL)?;
                for key in ["LoadState", "ActiveState", "SubState", "UnitFileState"] {
                    println!("{key}={}", fields[key].as_str().unwrap_or_default());
                }
            }
            if action == "diagnostics" {
                let veyl_health = query_unit_named(UNIT_VEYL).unwrap_or_else(|_| json!({"LoadState":"unavailable"}));
                let legacy_health = query_unit_named(UNIT).unwrap_or_else(|_| json!({"LoadState":"unavailable"}));
                println!("{}", serde_json::to_string_pretty(&json!({"veyl": veyl_health, "legacy": legacy_health})).unwrap());
            }
            Ok(())
        }
        "print-unit" => {
            let exe = verified_current_exe()?;
            let unit = render_veyl(&exe, listen, funnel_socket.as_deref())?;
            print!("{unit}");
            Ok(())
        }
        "validate" => {
            crate::unified::ensure_reconciled(&home)?;
            let cfg = crate::unified::config_path(&home);
            verify_approvals(&PolicyFile::preview(&cfg)?)?;
            println!("Configuration valid for unified state ({})", cfg.display());
            Ok(())
        }
        "install" => {
            if dry_run {
                println!(
                    "SERVICE_PLAN unit={} destination={} enable_now={}",
                    UNIT_VEYL,
                    target.display(),
                    enable_now
                );
                return Ok(());
            }
            install_and_start_unified(&home, enable_now, listen, funnel_socket.as_deref())
        }
        "uninstall" => {
            if dry_run {
                println!(
                    "SERVICE_PLAN action=uninstall unit={} destination={} data=preserved",
                    UNIT_VEYL,
                    target.display()
                );
                return Ok(());
            }
            if rustix::process::geteuid().is_root() {
                return Err("Service uninstallation requires the unprivileged gateway owner".into());
            }
            let exe = verified_current_exe()?;
            match target.symlink_metadata() {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    println!("SERVICE_UNIT=ABSENT destination={} data=preserved", target.display());
                    return Ok(());
                }
                Err(_) => return Err("Cannot inspect veyl.service".into()),
                Ok(_) => { verified_unified_unit(&home, &target, &exe)?; }
            }
            manager(&["stop", UNIT_VEYL])?;
            manager(&["disable", UNIT_VEYL])?;
            let dir = open_operator_dir(target.parent().ok_or("Missing systemd unit dir")?)
                .map_err(|_| "User unit directory unavailable")?;
            fs::unlinkat(&dir, UNIT_VEYL, AtFlags::empty())
                .and_then(|()| fs::fsync(&dir))
                .map_err(|_| "Failed removing veyl.service")?;
            let _ = manager(&["daemon-reload"]);
            println!("SERVICE_UNIT=REMOVED destination={} data=preserved", target.display());
            Ok(())
        }
        "enable" | "disable" | "start" | "stop" | "restart" => {
            let exe = verified_current_exe()?;
            if dry_run {
                println!("SERVICE_PLAN action={action} destination={} activation=none", target.display());
                return Ok(());
            }
            verified_unified_unit(&home, &target, &exe)?;
            if matches!(action, "enable" | "start" | "restart") && legacy_unit_is_active(&home)? {
                return Err(
                    "Legacy mcp-gateway.service is active; stop and disable it before starting veyl.service"
                        .into(),
                );
            }
            if action == "enable" && (now_flag || enable_now) {
                manager(&["enable", "--now", UNIT_VEYL])?;
            } else {
                manager(&[action, UNIT_VEYL])?;
            }
            let fields = query_unit_named(UNIT_VEYL)?;
            for key in ["LoadState", "ActiveState", "SubState", "UnitFileState"] {
                println!("{key}={}", fields[key].as_str().unwrap_or_default());
            }
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

fn health_named(name: &str) -> Value {
    match query_unit_named(name) {
        Ok(mut status) => {
            let fields = status.as_object_mut().expect("unit fields");
            fields.remove("FragmentPath");
            fields.remove("DropInPaths");
            fields.insert("Unit".into(),json!(name));
            status
        }
        Err(_) => json!({"Unit":name,"LoadState":"manager-unavailable"}),
    }
}

pub(crate) fn health_for(config: &Path) -> Value {
    let unified = crate::unified::home_dir().ok().is_some_and(|home|
        config == crate::unified::config_path(&home));
    health_named(if unified { UNIT_VEYL } else { UNIT })
}

pub(crate) fn health() -> Value {
    let unified = health_named(UNIT_VEYL);
    if unified["LoadState"] == "not-found" { health_named(UNIT) } else { unified }
}

fn status(path: &Path, diagnostics: bool) -> Result<(), String> {
    let present = match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => "present",
        Ok(_) => "unexpected-file-type",
        Err(error) if error.kind() == io::ErrorKind::NotFound => "missing",
        Err(_) => return Err("Cannot inspect user unit path".into()),
    };
    println!("unit_file={present} destination={}", path.display());
    if diagnostics {
        println!("{}", serde_json::to_string_pretty(&health_named(UNIT)).unwrap());
        return Ok(());
    }
    if present == "missing" {
        return Ok(());
    }
    let fields = query_unit()?;
    for key in ["LoadState", "ActiveState", "SubState", "UnitFileState"] {
        println!("{key}={}", fields[key].as_str().unwrap_or_default());
    }
    Ok(())
}

fn unit_matches(properties: &Value, path: &Path) -> bool {
    properties["LoadState"] == "loaded"
        && properties["DropInPaths"] == ""
        && properties["FragmentPath"]
            .as_str()
            .is_some_and(|fragment| Path::new(fragment) == path)
}

fn lifecycle(action: &str, target: &Path, expected: &[u8]) -> Result<(), String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the existing unprivileged Veyl operator".into());
    }
    if !owned_unit(target, expected, false).map_err(|error| error.to_string())? {
        return Err("Install the Veyl user unit first".into());
    }
    let loaded = query_unit()?;
    if loaded["LoadState"] != "not-found" && !unit_matches(&loaded, target) {
        return Err("The user manager has a different or overridden service unit".into());
    }
    // Only reload to discover a newly installed file. Reject a shadowing
    // unit or effective drop-in before submitting any lifecycle operation.
    if loaded["LoadState"] == "not-found" {
        manager(&["daemon-reload"])?;
    }
    if !unit_matches(&query_unit()?, target) {
        return Err("The user manager did not load the expected Veyl unit".into());
    }
    manager(&[action, UNIT])?;
    status(target, false)
}

pub(crate) fn update_unit(home: &Path, config: Option<&Path>) -> &'static str {
    // Legacy installations may explicitly use the unified configuration path.
    // A generated unified unit takes precedence only for its own configuration.
    let unit_dir = home.join(".config/systemd/user");
    if config == Some(crate::unified::config_path(home).as_path())
        && (unit_dir.join(UNIT_VEYL).symlink_metadata().is_ok()
            || unit_dir.join(UNIT).symlink_metadata().is_err())
    {
        UNIT_VEYL
    } else {
        UNIT
    }
}

fn update_owned(home: &Path, config: Option<&Path>, executable: &Path, state: &Value) -> Result<(), String> {
    let name = update_unit(home, config);
    let target = home.join(".config/systemd/user").join(name);
    if !unit_matches(state, &target) || state["NeedDaemonReload"] != "no" {
        return Err("Refusing to update an overridden, stale or unknown service".into());
    }
    let config = config.ok_or("Existing service needs a recognized configuration")?;
    let owned = if name == UNIT_VEYL {
        unit_is_owned_veyl(&target, executable).unwrap_or(false)
    } else {
        render(executable, config, "127.0.0.1:7331".parse().unwrap())
            .is_ok_and(|unit| owned_unit(&target, unit.as_bytes(), false).unwrap_or(false))
    };
    if !owned {
        return Err("Service is not the standard generated Veyl unit; update manually".into());
    }
    Ok(())
}

fn update_query(home: &Path, config: Option<&Path>) -> Result<Value, String> {
    let name = update_unit(home, config);
    let other = if name == UNIT_VEYL { UNIT } else { UNIT_VEYL };
    let state = query_unit_named(name)?;
    let alternate = query_unit_named(other)?;
    if !matches!(alternate["ActiveState"].as_str(), Some("inactive" | "failed"))
        || alternate["MainPID"] != "0"
    {
        return Err("Another Veyl service is active or changing; refusing update".into());
    }
    Ok(state)
}

/// Resolve only the original generated unit and its exact installed binary.
pub(crate) fn update_target(
    home: &Path,
    config: Option<&Path>,
    executables: &[PathBuf],
) -> Result<Option<(PathBuf, bool)>, String> {
    update_target_with_query(home, config, executables, false, || update_query(home, config))
}


pub(crate) fn recovery_target(
    home: &Path,
    config: Option<&Path>,
    executables: &[PathBuf],
) -> Result<Option<(PathBuf, bool)>, String> {
    update_target_with_query(home, config, executables, true, || update_query(home, config))
}

fn update_target_with_query(
    home: &Path,
    config: Option<&Path>,
    executables: &[PathBuf],
    allow_failed: bool,
    query: impl FnOnce() -> Result<Value, String>,
) -> Result<Option<(PathBuf, bool)>, String> {
    let name = update_unit(home, config);
    let target = home.join(".config/systemd/user").join(name);
    let unit_exists = match target.symlink_metadata() {
        Ok(_) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(_) => return Err("Cannot inspect user unit path".into()),
    };
    let listener = "127.0.0.1:7331".parse::<SocketAddrV4>().unwrap();
    let foreground = || -> Result<bool, String> {
        Ok(crate::unified::is_serve_live(home)?
            || std::net::TcpStream::connect_timeout(&listener.into(), Duration::from_millis(200)).is_ok())
    };
    let state = match query() {
        Ok(state) => state,
        Err(e) if unit_exists || e.starts_with("Another Veyl service") => {
            return Err(format!("Cannot safely inspect managed Veyl unit: {e}"));
        }
        Err(_) => {
            if foreground()?
            {
                return Err("Stop the foreground Veyl instance before updating".into());
            }
            return Ok(None);
        }
    };
    if state["LoadState"] == "not-found" {
        if unit_exists {
            return Err("Managed unit exists but is not loaded; inspect systemd before updating".into());
        }
        if foreground()?
        {
            return Err("Stop the foreground Veyl instance before updating".into());
        }
        return Ok(None);
    }
    let executable = executables.iter()
        .find(|exe| update_owned(home, config, exe, &state).is_ok())
        .ok_or("Service is not the standard generated Veyl unit; update manually")?;
    match state["ActiveState"].as_str() {
        Some("failed") if allow_failed => Ok(Some((executable.clone(), false))),
        Some("inactive") => {
            if foreground()?
            {
                return Err("Stop the foreground Veyl instance before updating".into());
            }
            Ok(Some((executable.clone(), false)))
        }
        Some("active") if running_binary(&state, executable) => {
            if name == UNIT_VEYL {
                let address = owned_veyl_listener(&target, executable)
                    .map_err(|_| "Cannot verify unified service listener")?
                    .ok_or("Unified service unit missing")?;
                let ready = crate::unified::read_runtime_status(home)?;
                if address.port() == 0 || ready.as_ref().is_none_or(|runtime| {
                    runtime["mcp_listen"].as_str().and_then(|s| s.parse::<SocketAddrV4>().ok()) != Some(address)
                        || runtime["pid"].as_u64() != state["MainPID"].as_str().and_then(|s| s.parse().ok())
                }) {
                    return Err("Live unified update requires a verified fixed loopback listener; stop ephemeral-listener services before updating".into());
                }
                if !owns_listener(&state, address) {
                    return Err("Cannot verify the running unified service owns its listener".into());
                }
            }
            Ok(Some((executable.clone(), true)))
        }
        _ => Err(
            "Service is not idle or its running executable does not match the installed file"
                .into(),
        ),
    }
}

fn running_binary(state: &Value, executable: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some(pid) = state["MainPID"]
        .as_str()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&pid| pid > 1)
    else {
        return false;
    };
    std::fs::metadata(format!("/proc/{pid}/exe"))
        .ok()
        .zip(std::fs::metadata(executable).ok())
        .is_some_and(|(running, installed)| {
            (running.dev(), running.ino()) == (installed.dev(), installed.ino())
        })
}

// Probe the actual service's socket, not a foreign process on the same port.
// The unified daemon binds its listener before waiting on the updater journal;
// normal runtime-status publication happens only after that journal commits.
fn owns_listener(state: &Value, address: SocketAddrV4) -> bool {
    let Some(pid) = state["MainPID"].as_str().and_then(|s| s.parse::<u32>().ok()).filter(|&p| p > 1) else {
        return false;
    };
    let expected = format!("{:08X}:{:04X}", u32::from_ne_bytes(address.ip().octets()), address.port());
    let Ok(table) = File::open(format!("/proc/{pid}/net/tcp")) else {
        return false;
    };
    let Ok(sockets) = listener_sockets(table, &expected) else {
        return false;
    };
    if sockets.is_empty() { return false; }
    let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { return false; };
    fds.take(1024).filter_map(Result::ok).any(|entry| {
        std::fs::read_link(entry.path()).ok().and_then(|path| path.to_str().map(|s| sockets.contains(s))) == Some(true)
    })
}

// A complete matching row is sufficient. Unrelated rows beyond the scan
// budget cannot invalidate ownership of an already identified listener.
fn listener_sockets(
    source: impl Read,
    expected: &str,
) -> io::Result<std::collections::HashSet<String>> {
    const SCAN_LIMIT: u64 = 1_048_576;
    let mut table = String::new();
    source.take(SCAN_LIMIT).read_to_string(&mut table)?;
    Ok(table.split_inclusive('\n').skip(1).filter_map(|line| {
        if !line.ends_with('\n') {
            return None;
        }
        let mut fields = line.split_whitespace();
        let local_address = fields.nth(1)?;
        let state = fields.nth(1)?;
        if local_address != expected || state != "0A" {
            return None;
        }
        let inode = fields.nth(5)?;
        Some(format!("socket:[{inode}]"))
    }).collect())
}

pub(crate) fn update_stop(home: &Path, config: Option<&Path>, executable: &Path) -> Result<(), String> {
    let name = update_unit(home, config);
    let before = update_query(home, config)?;
    update_owned(home, config, executable, &before)?;
    match before["ActiveState"].as_str() {
        Some("active" | "activating" | "reloading" | "deactivating") if running_binary(&before, executable) => (),
        Some("inactive" | "failed" | "activating" | "deactivating") if before["MainPID"] == "0" => (),
        _ => return Err("Refusing to stop an unverified or transitioning service".into()),
    }
    manager(&["stop", name])?;
    let state = query_unit_named(name)?;
    // A failed unit may retain ActiveState=failed after a successful stop.
    // Rollback may proceed only when systemd confirms no main process.
    if !matches!(state["ActiveState"].as_str(), Some("inactive" | "failed"))
        || state["MainPID"] != "0"
    {
        return Err("Veyl service did not stop; refusing binary replacement".into());
    }
    if state["ActiveState"] == "failed" {
        // Clear start-limit-hit before rollback restarts the restored binary.
        let _ = manager(&["reset-failed", name]);
    }
    Ok(())
}

pub(crate) fn update_start(home: &Path, config: Option<&Path>, executable: &Path) -> Result<(), String> {
    let name = update_unit(home, config);
    let before = update_query(home, config)?;
    update_owned(home, config, executable, &before)?;
    if !matches!(before["ActiveState"].as_str(), Some("inactive" | "failed")) || before["MainPID"] != "0" {
        return Err("Refusing to start an already active or transitioning service".into());
    }
    let listener: SocketAddrV4 = if name == UNIT_VEYL {
        owned_veyl_listener(&home.join(".config/systemd/user").join(name), executable)
            .map_err(|_| "Cannot verify unified service listener")?
            .filter(|addr| addr.port() != 0).ok_or("Unified update requires a fixed loopback listener")?
    } else {
        "127.0.0.1:7331".parse().unwrap()
    };
    manager(&["start", name])?;
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut last_failure = "no readiness probe completed";
    while std::time::Instant::now() < deadline {
        let state = query_unit_named(name)?;
        let listener_owned = name != UNIT_VEYL || owns_listener(&state, listener);
        let reachable = listener_owned
            && std::net::TcpStream::connect_timeout(&listener.into(), Duration::from_millis(200)).is_ok();
        let active = state["ActiveState"] == "active";
        let unit_verified = active
            && unit_matches(&state, &home.join(".config/systemd/user").join(name));
        let binary_verified = unit_verified && running_binary(&state, executable);
        match readiness_failure(active, unit_verified, binary_verified, listener_owned, reachable) {
            None => return Ok(()),
            Some(reason) => last_failure = reason,
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(format!("Updated Veyl service did not become ready (last probe: {last_failure})"))
}

// These are fixed diagnostic labels, not service output or configuration data.
// The readiness predicate and short-circuiting checks are unchanged.
fn readiness_failure(
    active: bool,
    unit_verified: bool,
    binary_verified: bool,
    listener_owned: bool,
    reachable: bool,
) -> Option<&'static str> {
    if !active {
        Some("service not active")
    } else if !unit_verified {
        Some("unit identity not verified")
    } else if !binary_verified {
        Some("running executable not verified")
    } else if !listener_owned {
        Some("expected listener ownership not verified")
    } else if !reachable {
        Some("listener TCP connection failed")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listener_scan_accepts_complete_proof_in_large_tcp_table() {
        const ADDRESS: &str = "0100007F:1CA3";
        const LISTENER: &str = "0: 0100007F:1CA3 00000000:0000 0A 0:0 00:0 0 1000 0 31705";
        const CONNECTED: &str = "1: 0100007F:1CA3 0100007F:BEEF 01 0:0 00:0 0 1000 0 31706\n";
        let table = format!("header\n{LISTENER}\n{}", CONNECTED.repeat(20000));
        assert!(table.len() > 1_048_576);
        assert_eq!(
            listener_sockets(table.as_bytes(), ADDRESS).unwrap(),
            std::collections::HashSet::from(["socket:[31705]".to_owned()])
        );
        let truncated = format!("header\n{CONNECTED}{LISTENER}");
        assert!(listener_sockets(truncated.as_bytes(), ADDRESS).unwrap().is_empty());
        let out_of_budget = format!("header\n{}{LISTENER}\n", CONNECTED.repeat(20000));
        assert!(listener_sockets(out_of_budget.as_bytes(), ADDRESS).unwrap().is_empty());
    }

    #[test]
    fn readiness_diagnostics_preserve_all_admission_conditions() {
        for bits in 0..32 {
            let checks = [1, 2, 4, 8, 16].map(|mask| bits & mask != 0);
            let [active, unit, binary, owned, reachable] = checks;
            assert_eq!(
                readiness_failure(active, unit, binary, owned, reachable).is_none(),
                checks.into_iter().all(|check| check)
            );
        }
        assert_eq!(
            readiness_failure(true, true, true, false, false),
            Some("expected listener ownership not verified")
        );
        assert_eq!(
            readiness_failure(true, true, true, true, false),
            Some("listener TCP connection failed")
        );
    }

    #[test]
    fn installed_service_state_requires_definite_inactivity() {
        for state in ["active", "activating", "reloading", "deactivating", "refreshing"] {
            assert_eq!(unit_active(&json!({"ActiveState":state})), Ok(true));
        }
        for state in ["inactive", "failed"] {
            assert_eq!(unit_active(&json!({"ActiveState":state,"MainPID":"0"})), Ok(false));
            assert!(unit_active(&json!({"ActiveState":state,"MainPID":"42"})).is_err());
            assert!(unit_active(&json!({"ActiveState":state})).is_err());
        }
        assert!(unit_active(&json!({})).is_err());
        assert!(unit_active(&json!({"ActiveState":"unexpected","MainPID":"0"})).is_err());
    }

    #[test]
    fn unavailable_manager_refuses_existing_unit() {
        let home = std::env::temp_dir().join(format!(
            "veyl-service-{}",
            crate::http::operator::revision().unwrap()
        ));
        let unit = home.join(".config/systemd/user").join(UNIT);
        std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
        std::fs::write(&unit, b"unit").unwrap();
        let result =
            update_target_with_query(&home, None, &[], false, || Err("manager unavailable".into()));
        assert!(
            result
                .unwrap_err()
                .contains("Cannot safely inspect managed Veyl unit")
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn unavailable_manager_without_unit_checks_listener() {
        let home = std::env::temp_dir().join(format!(
            "veyl-service-{}",
            crate::http::operator::revision().unwrap()
        ));
        let result =
            update_target_with_query(&home, None, &[], false, || Err("manager unavailable".into()));
        if std::net::TcpStream::connect_timeout(
            &"127.0.0.1:7331".parse().unwrap(),
            Duration::from_millis(200),
        )
        .is_ok()
        {
            assert!(
                result
                    .unwrap_err()
                    .contains("Stop the foreground Veyl instance")
            );
        } else {
            assert_eq!(result.unwrap(), None);
        }
    }

    #[test]
    fn renders_fixed_loopback_unit_and_escapes_systemd_interpolation() {
        let unit = render(
            Path::new("/a path/mcp"),
            Path::new("/home/test/%h/$X/a\"b"),
            "127.0.0.1:7331".parse().unwrap(),
        )
        .unwrap();
        assert!(unit.contains("\"/a path/mcp\" http --listen 127.0.0.1:7331"));
        assert!(unit.contains(r#""/home/test/%%h/$$X/a\"b""#));
        assert!(unit.contains("KillMode=process"));
        assert!(
            render(
                Path::new("/a"),
                Path::new("/b"),
                "0.0.0.0:7331".parse().unwrap()
            )
            .is_err()
        );
    }
}
