//! Unified CLI surface: `veyl up`, `veyl down`, `veyl status`,
//! `veyl clients`, and `veyl serve` (while preserving `veyl serve plan`).

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use mcp_gateway::http_common::oauth_http;
use mcp_gateway::security::audit::AuditSink;
use mcp_gateway::security::linux_fs::open_operator_dir;
use serde_json::json;

use crate::http::admission::parse_clients;
use crate::http::operator::{PolicyFile, parse_document, verify_approvals};
use crate::http::{UnifiedRuntimeOptions, UnifiedTunnelLaunch};
use crate::unified;

const UP_HELP: &str = "Usage: veyl up [--root DIR] [--tailscale | --managed-tailnet | --cloudflare] [--workspace-images] [--yolo] [--yes | --confirm-native] [--service] [--adopt-oauth-issuer | --migrate-empty-oauth-issuer] [--open-ui] [--local] [--listen 127.0.0.1:PORT] [--public-port 443|8443|10000] [--funnel-socket PATH] [--cf-hostname HOST --cf-tunnel ID --cf-credentials PATH [--cf-config PATH] [--cf-bin PATH]]\n\
                       Initialize or resume Veyl, selecting an exclusive free public HTTPS port (auto: 443, 8443, 10000). --public-port pins an explicit choice. --funnel-port 443 is a historical shared-route option; use --public-port for independent ingress.";
const DOWN_HELP: &str = "Usage: veyl down\nGracefully stop the running unified Veyl gateway (foreground serve or veyl.service) and tear down only its owned tunnel.";
const STATUS_HELP: &str = "Usage: veyl status [--config PATH] [--json]\nDisplay unified registry state, default_mode, active runtime/service, tunnel, static clients, and OAuth registrations.";
const CLIENTS_HELP: &str = "Usage: veyl clients [list | revoke <ID_OR_NAME> | remove <STATIC_ID>] [--yes] [--config PATH]\nDisconnect with veyl disconnect <ID_OR_NAME>. Remove an already disabled static client with veyl clients remove <STATIC_ID>.";
const SERVE_HELP: &str = "Usage: veyl serve [--config PATH] [--listen 127.0.0.1:PORT] [--tailscale | --cloudflare | --local] [--funnel-port 443|8443|10000] [--funnel-socket PATH] [--open-ui]\n\
                          veyl serve recover-shared-oauth [--config PATH] [--funnel-socket PATH]\n\
                          veyl serve change-funnel-port --public-port 443|8443|10000 --yes [--funnel-socket PATH]\n\
                          veyl serve migrate-dedicated-oauth --funnel-port 8443|10000 --yes [--funnel-socket PATH]\n\
                          veyl serve plan --config PATH [--listen 127.0.0.1:PORT] [--live] [--state-file PATH] [--wait-seconds N]\n\
                          Run the single unified Veyl gateway runtime in the foreground (invoked by `veyl up` and `veyl.service`).";

fn confirm_yolo(yes: bool) -> Result<(), String> {
    if yes {
        return Ok(());
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err("YOLO requires local confirmation or --yes".into());
    }
    eprint!("YOLO allows full Linux user access. Enable? [y/N] ");
    io::stderr()
        .flush()
        .map_err(|_| "Cannot display confirmation")?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|_| "Cannot read confirmation")?;
    if !crate::mode_cli::affirmative(&answer) {
        return Err("Cancelled; no mode or state changed".into());
    }
    Ok(())
}

fn confirm_revoke(label: &str, yes: bool) -> Result<(), String> {
    if yes {
        return Ok(());
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(format!("Revoking {label} non-interactively requires --yes"));
    }
    eprint!("Revoke client {label}? [y/N] ");
    io::stderr()
        .flush()
        .map_err(|_| "Cannot display confirmation")?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|_| "Cannot read confirmation")?;
    if !matches!(answer.trim(), "y" | "Y" | "yes" | "YES") {
        return Err("Cancelled; client not revoked".into());
    }
    Ok(())
}

fn select_workspace(candidate: PathBuf, state_dir: &Path) -> Result<PathBuf, String> {
    let canon = candidate
        .canonicalize()
        .map_err(|_| format!("Workspace unavailable: {}", candidate.display()))?;
    open_operator_dir(&canon).map_err(|_| "Workspace must be an existing owner-accessible directory")?;
    if canon.starts_with(state_dir) || state_dir.starts_with(&canon) || !canon.is_dir() {
        return Err("Choose an existing workspace separate from ~/.local/state/veyl".into());
    }
    Ok(canon)
}

pub(crate) fn serve(args: &[OsString]) -> Result<(), String> {
    if args == ["verify-managed-binaries"] {
        return crate::tailnet::managed::verify_service_binaries();
    }
    if args.first().and_then(|a| a.to_str()) == Some("change-funnel-port") {
        return migrate_dedicated_issuer(&args[1..], true);
    }
    if args.first().and_then(|a| a.to_str()) == Some("migrate-dedicated-oauth") {
        return migrate_dedicated_issuer(&args[1..], false);
    }
    if args.first().and_then(|a| a.to_str()) == Some("recover-shared-oauth") {
        let mut cfg = None;
        let mut sock = None;
        let mut iter = args[1..].iter();
        while let Some(arg) = iter.next() {
            match arg.to_str() {
                Some("--config") if cfg.is_none() => {
                    cfg = Some(PathBuf::from(iter.next().ok_or(SERVE_HELP)?));
                }
                Some("--funnel-socket") if sock.is_none() => {
                    sock = Some(PathBuf::from(iter.next().ok_or(SERVE_HELP)?));
                }
                _ => return Err(SERVE_HELP.into()),
            }
        }
        let path = match cfg {
            Some(path) => path,
            None => unified::config_path(&unified::home_dir()?),
        };
        let recovered = crate::tailnet::oauth_provider::recover_shared(&path, sock.as_deref())?;
        println!("SHARED_OAUTH_RECOVERED={recovered}");
        return Ok(());
    }
    if args.first().and_then(|a| a.to_str()).is_some_and(|sub| {
        matches!(
            sub,
            "plan"
                | "validate"
                | "inspect"
                | "apply"
                | "remove"
                | "rollback"
                | "funnel-plan"
                | "funnel-apply"
                | "funnel-rollback"
                | "funnel-retire-dedicated"
                | "funnel-retire-legacy"
        )
    }) {
        return crate::serve_plan::run(args);
    }
    if args.iter().any(|a| a == "--help") {
        println!("{SERVE_HELP}");
        return Ok(());
    }
    if rustix::process::geteuid().is_root() {
        return Err("Run veyl serve as your normal unprivileged user, not root".into());
    }

    let mut config_override = None;
    let mut listen_override: Option<SocketAddrV4> = None;
    let mut force_tailscale = false;
    let mut force_cloudflare = false;
    let mut force_local = false;
    let mut funnel_port = None;
    let mut funnel_socket = None;
    let mut open_ui = false;
    let mut options = args.iter();
    while let Some(arg) = options.next() {
        match arg.to_str() {
            Some("--config") if config_override.is_none() => {
                config_override = Some(PathBuf::from(options.next().ok_or(SERVE_HELP)?));
            }
            Some("--listen") if listen_override.is_none() => {
                let raw = options.next().and_then(|v| v.to_str()).ok_or(SERVE_HELP)?;
                listen_override = Some(raw.parse::<SocketAddrV4>().map_err(|_| "Invalid IPv4 127.0.0.1 listener")?);
            }
            Some("--tailscale" | "--funnel") => force_tailscale = true,
            Some("--cloudflare") => force_cloudflare = true,
            Some("--local" | "--no-tunnel") => force_local = true,
            Some("--funnel-port") if funnel_port.is_none() => {
                let port = options
                    .next()
                    .and_then(|v| v.to_str())
                    .and_then(|v| v.parse::<u16>().ok())
                    .filter(|p| matches!(p, 443 | 8443 | 10000))
                    .ok_or("Funnel port must be 443, 8443 or 10000")?;
                funnel_port = Some(port);
            }
            Some("--funnel-socket") if funnel_socket.is_none() => {
                funnel_socket = Some(PathBuf::from(options.next().ok_or(SERVE_HELP)?));
            }
            Some("--open-ui") => open_ui = true,
            _ => return Err(SERVE_HELP.into()),
        }
    }
    if usize::from(force_tailscale) + usize::from(force_cloudflare) + usize::from(force_local) > 1 {
        return Err("Choose at most one of --tailscale, --cloudflare, or --local".into());
    }

    let home = unified::home_dir()?;
    if crate::service_cli::legacy_unit_is_active(&home)? {
        return Err(
            "Legacy mcp-gateway.service is active; stop and disable it before starting unified veyl serve (preserved until you transition)"
                .into(),
        );
    }
    let managed_base = home.join(crate::protected_paths::MANAGED_LOGIN_DIR);
    if managed_base.exists() && crate::oauth_cli::managed::is_live_dir(&managed_base)? {
        return Err("Legacy ~/.veyl-login session is active; stop it before starting veyl serve".into());
    }

    // Public OAuth uses wall-time and monotonic anchors. Delay state recovery
    // and tunnel publication until a configured host timesyncd has synced.
    let systemd_unit = std::env::var_os("INVOCATION_ID").is_some();
    if systemd_unit && !force_local {
        crate::boot_clock::wait_for_host_clock()?;
    }

    let recovery_path = config_override.clone().unwrap_or_else(|| unified::config_path(&home));
    if recovery_path.exists() {
        let _runtime = unified::acquire_serve_lock(&home)?;
        crate::mode_cli::recover_global_mode(&recovery_path)?;
        crate::upstream::admin::recover_oauth_scope_rebind(&recovery_path)?;
        crate::workspace_cli::recover(&home, &recovery_path)?;
    }
    let cfg_path = if let Some(explicit) = config_override {
        explicit
    } else {
        let status = unified::ensure_reconciled(&home)?;
        if status == unified::ReconcileStatus::FreshEmpty {
            return Err("Veyl state is not initialized yet; run 'veyl up --root DIR' first".into());
        }
        unified::config_path(&home)
    };

    let _serve_lock = unified::acquire_serve_lock(&home)?;
    crate::mode_cli::recover_global_mode(&cfg_path)?;
    crate::upstream::admin::recover_oauth_scope_rebind(&cfg_path)?;
    crate::workspace_cli::recover(&home, &cfg_path)?;
    crate::workspace_cli::apply_pending(&home, &cfg_path)?;
    let (control, _socket_cleanup) = unified::bind_control_socket(&home)?;

    let policy = PolicyFile::lock(&cfg_path, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    if !force_local && !force_cloudflare && funnel_port.is_some_and(|p| settings.tailnet.as_ref().is_some_and(|t|t.mcp_https_port!=p)) {
        return Err("Configured public port differs; use veyl serve change-funnel-port --public-port PORT --yes while stopped".into());
    }
    drop(policy);

    let managed = !force_local && !force_cloudflare && settings.tailnet.as_ref().is_some_and(|t|t.managed_node);
    let _managed_node = if managed {
        if funnel_socket.is_some() || cfg_path != unified::config_path(&home) {
            return Err("Managed node uses its saved private socket and unified policy".into());
        }
        let node = crate::tailnet::managed::Node::start(&home, false)?;
        funnel_socket=Some(crate::tailnet::managed::socket(&home));
        Some(node)
    } else {None};

    let tunnel = if force_local {
        UnifiedTunnelLaunch::None
    } else if force_cloudflare || (!force_tailscale && settings.cloudflare.is_some()) {
        UnifiedTunnelLaunch::Cloudflare
    } else if force_tailscale
        || settings.tailnet.is_some()
        || settings.oauth.as_ref().is_some_and(|o| o.enabled)
    {
        UnifiedTunnelLaunch::Tailscale {
            socket: funnel_socket,
            port: funnel_port,
        }
    } else {
        UnifiedTunnelLaunch::None
    };

    let initialize_oauth = settings
        .oauth
        .as_ref()
        .is_some_and(|o| o.enabled && !o.state_dir.join("oauth-state.json").exists());

    let is_shared_443 = !settings.tailnet.as_ref().is_some_and(|t|t.foreground_oauth_443) && (funnel_port == Some(443)
        || (funnel_port.is_none() && settings.tailnet.as_ref().is_some_and(|t| t.mcp_https_port == 443)));
    let listen = listen_override.unwrap_or_else(|| {
        // Preserve the conventional local endpoint for migrated static clients.
        // OAuth-only profiles need no fixed local MCP port.
        if !settings.clients.is_empty()
            || settings.tailnet.as_ref().is_some_and(|t| t.mcp_https_port == 443 && !t.foreground_oauth_443)
            || (settings.oauth.is_none() && settings.tailnet.is_none() && settings.cloudflare.is_none())
        {
            SocketAddrV4::new(Ipv4Addr::LOCALHOST, 7331)
        } else {
            SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)
        }
    });
    if !force_local && is_shared_443 {
        crate::tailnet::oauth_provider::validate_shared_port(listen.port())?;
    }

    crate::http::run_unified(UnifiedRuntimeOptions {
        listen: SocketAddr::V4(listen),
        path: cfg_path,
        initialize_oauth,
        tunnel,
        open_ui,
        control,
        status_path: unified::runtime_status_path(&home),
        systemd_unit,
    })
}

/// Explicit offline migration from shared :443 OAuth to a dedicated lease.
/// A new issuer must never reuse an old credential or owner identity.
fn migrate_dedicated_issuer(args: &[OsString], change_port: bool) -> Result<(), String> {
    use mcp_gateway::core::lifecycle::AuditPhase;
    use mcp_gateway::security::linux_fs::publish_new;
    use rustix::fs::{self, Mode};
    let help = if change_port {"Usage: veyl serve change-funnel-port --public-port 443|8443|10000 --yes [--managed-tailnet HOST | --system-tailnet HOST] [--funnel-socket PATH] (gateway stopped; retires old OAuth tokens; re-pair required)"} else {"Usage: veyl serve migrate-dedicated-oauth --funnel-port 8443|10000 --yes [--funnel-socket PATH] (gateway stopped; retires old token families; fresh local approval required)"};
    if args.iter().any(|a| a == "--help") {
        println!("{help}");
        return Ok(());
    }
    if rustix::process::geteuid().is_root() {
        return Err("Run issuer migration as the gateway user".into());
    }
    let (mut port, mut socket, mut yes) = (None, None, false);
    let mut target_node: Option<(bool, String)> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some("--funnel-port" | "--public-port") if port.is_none() => {
                port = Some(iter.next().and_then(|v| v.to_str())
                    .and_then(|v| v.parse::<u16>().ok())
                    .filter(|p| matches!(p,8443|10000) || change_port && *p==443).ok_or(help)?);
            }
            Some("--funnel-socket") if socket.is_none() => {
                socket = Some(PathBuf::from(iter.next().ok_or(help)?));
            }
            Some(provider @ ("--managed-tailnet" | "--system-tailnet")) if change_port && target_node.is_none() => {
                let name = iter.next().and_then(|v| v.to_str()).ok_or(help)?;
                crate::tailnet::Settings::parse(&json!({
                    "hostname":name,"mcp_https_port":8443,"admin_https_port":9443
                }))?;
                target_node = Some((provider == "--managed-tailnet", name.to_owned()));
            }
            Some("--yes") if !yes => yes = true,
            _ => return Err(help.into()),
        }
    }
    let port = port.ok_or(help)?;
    let target_managed = target_node.as_ref().is_some_and(|(managed, _)| *managed);
    if !yes || target_managed && socket.is_some() {return Err(help.into());}
    let target_domain = target_node.as_ref().map(|(_, host)| host.as_str());
    let home = unified::home_dir()?;
    if crate::service_cli::legacy_unit_is_active(&home)?
        || crate::service_cli::veyl_unit_is_active(&home)?
        || unified::is_serve_live(&home)?
    {
        return Err("Stop the gateway before issuer migration".into());
    }
    let _runtime = unified::acquire_serve_lock(&home)?;
    let state = unified::state_root(&home);
    let cfg = unified::config_path(&home);
    if state.join(".migration-pending").symlink_metadata().is_ok() {
        return Err("Resolve interrupted unified migration first".into());
    }
    let policy = PolicyFile::lock(&cfg, true)?;
    let pending = policy.pending_client()?;
    // Unique generation per migration; a return to a previous port never
    // reuses the old registry, owner identity or policy backup.
    let generation = if change_port {
        use sha2::{Digest, Sha256};
        let prefix = if let Some((managed, host)) = &target_node {
            // Bound the transaction marker without truncating the hostname.
            let domain = format!("{:x}", Sha256::digest(host.as_bytes()));
            let provider = if *managed { "managed" } else { "system" };
            format!("@port-change-{port}-{provider}-{domain}-")
        } else {
            format!("@port-change-{port}-")
        };
        let id = match pending.as_deref() {
            Some(p) => p.strip_prefix(&prefix).filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .ok_or("Resolve existing policy transaction first")?.to_owned(),
            None => crate::http::operator::revision().map_err(|_| "Cannot allocate migration generation")?,
        };
        Some((format!("{prefix}{id}"), id))
    } else { None };
    let marker = generation.as_ref().map_or_else(|| format!("@dedicated-oauth-{port}"), |(marker, _)| marker.clone());
    if pending.as_deref().is_some_and(|p|p!=marker) {return Err("Resolve existing policy transaction first".into());}
    let current_bytes = policy.bytes()?;
    let backup_name = generation.as_ref().map_or_else(||format!("clients.pre-dedicated-{port}.json"),|(_, id)|format!("clients.pre-port-{port}-{id}.json"));
    let backup_path = state.join(&backup_name);
    let old_bytes = if pending.is_some() {
        crate::http::admission::read_config(&backup_path)?
    } else {
        current_bytes.clone()
    };
    let old = parse_clients(&cfg, &old_bytes)?;
    verify_approvals(&old)?;
    if let Some(job_state) = old.job_state_path()
        && crate::jobs::has_active_jobs(job_state).map_err(|_| "Cannot verify signed job state")?
    {
        return Err("Wait for active or uncertain jobs to finish before issuer migration".into());
    }
    if old.cloudflare.is_some() {
        return Err("Resolve the configured Cloudflare ingress before Tailscale issuer migration".into());
    }
    let tail = old.tailnet.as_ref().filter(|t| matches!(t.mcp_https_port,443|8443|10000)
        && t.funnel.is_none() && !t.shared_funnel)
        .ok_or("Migration requires an existing native Tailscale OAuth profile")?;
    let old_shared=tail.mcp_https_port==443 && !tail.foreground_oauth_443;
    if !change_port && !old_shared {return Err("Migration requires existing shared OAuth on 443; use change-funnel-port instead".into());}
    if tail.managed_node && target_node.is_none() {
        return Err("Specify --managed-tailnet HOST or --system-tailnet HOST to change the managed issuer".into());
    }
    if old_shared && target_node.is_some() {
        return Err("Move legacy shared ingress to a dedicated port on its original node before changing nodes".into());
    }
    if tail.mcp_https_port == port && target_node.as_ref().is_none_or(|(managed, host)| {
        *managed == tail.managed_node && host == &tail.hostname
    }) {
        return Err("Requested issuer is already configured; use veyl up to resume".into());
    }
    let managed = if target_managed {
        Some(crate::tailnet::managed::Node::start(&home, false)?)
    } else { None };
    let oauth = old.oauth.as_ref().filter(|o| o.enabled)
        .ok_or("Missing enabled OAuth profile")?;
    let old_origin = if old_shared {format!("https://{}/veyl-oauth",tail.hostname)} else {crate::tailnet::oauth_provider::dedicated_origin(&tail.hostname,tail.mcp_https_port)};
    let (binding, _) = crate::http::oauth::unified_state_binding(&old, &cfg)?;
    if change_port && port == 443 && target_node.is_none() {
        crate::tailnet::oauth_provider::clear_retired_veyl_443_tombstones(socket.as_deref())?;
    }
    let plan = if let Some(node) = &managed {
        node.plan(port)?
    } else {
        crate::tailnet::oauth_provider::Plan::detect_dedicated(socket, Some(port), false)?
    };
    if plan.origin() != crate::tailnet::oauth_provider::dedicated_origin(target_domain.unwrap_or(&tail.hostname),port) {
        return Err("Detected Tailscale hostname differs from the requested issuer".into());
    }

    let name = generation.as_ref().map_or_else(||format!("oauth-dedicated-{port}"),|(_, id)|format!("oauth-port-{port}-{id}"));
    let new_state = state.join(&name);
    if oauth.state_dir == new_state {
        return Err("New issuer directory conflicts with the old registry".into());
    }
    let mut doc = parse_document(&old_bytes)?;
    doc["tailscale_serve"]["mcp_https_port"] = json!(port);
    if let Some((managed, host)) = &target_node {
        doc["tailscale_serve"]["hostname"] = json!(host);
        if *managed {
            doc["tailscale_serve"]["managed_node"] = json!(true);
        } else {
            doc["tailscale_serve"].as_object_mut().ok_or("Invalid tailnet policy")?.remove("managed_node");
        }
    }
    if port==443 {doc["tailscale_serve"]["foreground_oauth_443"]=json!(true);} else {doc["tailscale_serve"].as_object_mut().ok_or("Invalid tailnet policy")?.remove("foreground_oauth_443");}
    doc["oauth"]["state_dir"] = json!(new_state);
    let mut encoded = serde_json::to_vec_pretty(&doc).map_err(|_| "Cannot encode new issuer policy")?;
    encoded.push(b'\n');
    let _ = parse_clients(&cfg, &encoded)?;
    if current_bytes != old_bytes && current_bytes != encoded {
        return Err("Interrupted migration policy differs from retained source or target".into());
    }
    let dir = open_operator_dir(&state).map_err(|_| "Private state unavailable")?;
    match std::fs::symlink_metadata(&backup_path) {
        Ok(_) if crate::http::admission::read_config(&backup_path)? == old_bytes => (),
        Ok(_) => return Err("Existing migration backup differs; never overwrite it".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound && pending.is_none() => {
            publish_new(&dir, std::ffi::OsStr::new(&backup_name), &old_bytes)
                .map_err(|_| "Cannot retain original policy")?;
        }
        Err(_) => return Err("Original policy backup unavailable".into()),
    }
    match std::fs::symlink_metadata(&new_state) {
        Ok(meta) if meta.file_type().is_dir()
            && meta.uid() == rustix::process::geteuid().as_raw()
            && meta.permissions().mode() & 0o7777 == 0o700
            && std::fs::read_dir(&new_state).is_ok_and(|mut d| d.next().is_none()) => (),
        Ok(_) => return Err("New issuer directory is not an empty private directory".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::mkdirat(&dir, name.as_str(), Mode::from_raw_mode(0o700))
                .map_err(|_| "Cannot create fresh issuer directory")?;
            fs::fsync(&dir).map_err(|_| "Cannot sync fresh issuer directory")?;
        }
        Err(_) => return Err("Cannot inspect fresh issuer directory".into()),
    }
    let audit = AuditSink::open_with_limits(old.audit_log.as_deref().ok_or("Missing audit ledger")?, old.audit_limits)
        .map_err(|_| "Cannot open audit ledger")?;
    let record = |phase| audit.record_runtime_mode("local_operator", "dedicated_oauth_issuer_migration",
        "standard", phase, SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs());
    // Publish a fail-closed policy intent before retiring the old route or
    // credentials. Retrying this same command recovers either publication side.
    record(AuditPhase::Intent).map_err(|_| "Cannot persist issuer migration intent")?;
    if pending.is_none() {
        policy.begin(&marker).map_err(|_| "Cannot persist issuer migration marker")?;
    }
    if old_shared {plan.retire_shared_for_migration(&cfg)?;}
    oauth_http::retire_stopped_issuer(&oauth.state_dir, &old_origin, &binding, &oauth.local_client, || {
        if current_bytes != encoded {
            policy.replace(&encoded).map_err(|_| "Issuer policy publication requires recovery")?;
        }
        record(AuditPhase::Success).map_err(|_| "Issuer migration audit requires recovery")?;
        policy.finish().map_err(|_| "Issuer migration marker requires recovery")?;
        Ok(())
    })?;
    println!("Retired old OAuth token families; preserved registrations, jobs, goals, audit and original policy.");
    println!("PUBLIC_MCP_URL={}/mcp", plan.origin());
    if port != 443 {
        eprintln!(
            "Note: Port {port} is nonstandard HTTPS; ChatGPT cloud OAuth discovery has failed on nonstandard ports in testing and may time out on {port} before reaching Veyl (free port 443 and run `veyl serve change-funnel-port --public-port 443 --yes` or use --cloudflare)."
        );
    }
    println!("Start Veyl separately, then pair and approve a new OAuth client locally.");
    Ok(())
}

/// Archive the empty prior issuer by switching the authoritative policy to a
/// new private state directory. The old sealed state and policy are retained.
fn migrate_empty_shared_issuer(home:&Path, cfg:&Path, socket:Option<PathBuf>)->Result<(),String>{
    use mcp_gateway::security::{durable_id::DurableObjectId,linux_fs::{open_absolute_dir,publish_new}};
    use rustix::fs::{self,Mode};
    let _guard=unified::acquire_serve_lock(home)?;
    let plan=crate::tailnet::oauth_provider::Plan::detect(socket.clone(),Some(443))?;
    let policy=PolicyFile::lock(cfg,true)?;
    let bytes=policy.bytes()?;
    let old=parse_clients(cfg,&bytes)?;
    verify_approvals(&old)?;
    let tail=old.tailnet.as_ref().filter(|t|matches!(t.mcp_https_port,8443|10000)&&t.funnel.is_none()&&!t.shared_funnel)
        .ok_or("Migration requires the existing dedicated OAuth Funnel profile")?;
    let oauth=old.oauth.as_ref().filter(|o|o.enabled).ok_or("Missing enabled OAuth profile")?;
    let origin=format!("https://{}:{}",tail.hostname,tail.mcp_https_port);
    if plan.origin()!=format!("https://{}/veyl-oauth",tail.hostname) {
        return Err("Shared route hostname differs from saved issuer".into());
    }
    let workspace=old.workspace.as_ref().ok_or("Missing workspace")?;
    let root=open_absolute_dir(workspace).map_err(|_|"Workspace unavailable")?;
    let stat=fs::fstat(&root).map_err(|_|"Workspace identity unavailable")?;
    let id=DurableObjectId::probe(&root,&stat).map_err(|_|"Workspace identity unavailable")?;
    let canonical=cfg.canonicalize().map_err(|_|"Policy unavailable")?;
    let binding=crate::http::oauth::compute_unified_binding(&canonical,&old.oauth_binding_digest,&oauth.local_client,workspace,&id);
    let _old_registry=oauth_http::lock_empty_issuer(&oauth.state_dir,&origin,&binding)?;
    let state=unified::state_root(home);
    if state.join(".migration-pending").symlink_metadata().is_ok() {
        let _ = crate::tailnet::oauth_provider::recover_shared(cfg, socket.as_deref());
        return Err("Interrupted unified migration pending; recover state before migrating issuer".into());
    }
    let dir=open_operator_dir(&state).map_err(|_|"Private state unavailable")?;
    let name="oauth-shared-443";
    let new_state=state.join(name);
    let mut doc=parse_document(&bytes)?;
    doc["tailscale_serve"]["mcp_https_port"]=json!(443);
    doc["oauth"]["state_dir"]=json!(new_state);
    let mut encoded=serde_json::to_vec_pretty(&doc).map_err(|_|"Cannot encode migrated policy")?;
    encoded.push(b'\n');
    let _=parse_clients(cfg,&encoded)?;
    let audit=AuditSink::open_with_limits(old.audit_log.as_deref().ok_or("Missing audit ledger")?,old.audit_limits)
        .map_err(|_|"Cannot open audit ledger")?;
    let backup = state.join("clients.pre-shared-oauth.json");
    match std::fs::symlink_metadata(&backup) {
        Ok(meta) => {
            if meta.file_type().is_symlink()
                || !meta.is_file()
                || meta.permissions().mode() & 0o777 != 0o600
                || std::fs::read(&backup).ok().as_deref() != Some(bytes.as_slice())
            {
                return Err("Cannot retain prior policy; existing backup is never overwritten".into());
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            publish_new(&dir,std::ffi::OsStr::new("clients.pre-shared-oauth.json"),&bytes)
                .map_err(|_|"Cannot retain prior policy; existing backup is never overwritten")?;
        }
        Err(_) => return Err("Cannot inspect prior policy backup".into()),
    }
    match std::fs::symlink_metadata(&new_state) {
        Ok(meta) => {
            if meta.file_type().is_symlink()
                || !meta.is_dir()
                || meta.uid() != rustix::process::geteuid().as_raw()
                || meta.permissions().mode() & 0o777 != 0o700
                || std::fs::read_dir(&new_state).map_or(true, |mut d| d.next().is_some())
            {
                return Err("Cannot reuse shared issuer state directory; inspect existing directory".into());
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::mkdirat(&dir,name,Mode::from_raw_mode(0o700)).map_err(|_|"Cannot create fresh shared issuer state; inspect existing directory")?;
            fs::fsync(&dir).map_err(|_|"Cannot sync new issuer directory")?;
        }
        Err(_) => return Err("Cannot inspect shared issuer state directory".into()),
    }
    policy.commit_edit(&doc,"@shared-oauth-issuer",|phase|{
        audit.record_runtime_mode("local_operator","shared_oauth_issuer_migration","standard",phase,
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs())
    })?;
    println!("Previous OAuth issuer and policy retained; a fresh shared issuer requires new local approval.");
    Ok(())
}

pub(crate) fn up(args: &[OsString]) -> Result<(), String> {
    if args.iter().any(|a| a == "--help") {
        println!("{UP_HELP}");
        return Ok(());
    }
    if rustix::process::geteuid().is_root() {
        return Err("Run veyl up as your normal unprivileged user, not root".into());
    }

    let mut root = None;
    let mut use_tailscale = false;
    let mut use_managed = false;
    let mut use_cloudflare = false;
    let mut local_only = false;
    let mut workspace_images = false;
    let mut yolo = false;
    let mut yes = false;
    let mut service = false;
    let mut adopt_oauth_issuer = false;
    let mut migrate_empty_issuer = false;
    let mut open_ui = false;
    let mut listen: Option<SocketAddrV4> = None;
    let mut funnel_port = None;
    let mut public_port = false;
    let mut funnel_socket = None;
    let mut cf_hostname = None;
    let mut cf_tunnel = None;
    let mut cf_credentials = None;
    let mut cf_config = None;
    let mut cf_bin = None;

    let mut options = args.iter();
    while let Some(arg) = options.next() {
        match arg.to_str() {
            Some("--root") if root.is_none() => {
                root = Some(PathBuf::from(options.next().ok_or(UP_HELP)?));
            }
            Some("--tailscale") => use_tailscale = true,
            Some("--managed-tailnet") => use_managed = true,
            Some("--cloudflare") => use_cloudflare = true,
            Some("--local") => local_only = true,
            Some("--workspace-images") if !workspace_images => workspace_images = true,
            Some("--yolo") => yolo = true,
            Some("--yes" | "--confirm-native") => yes = true,
            Some("--service") => service = true,
            Some("--adopt-oauth-issuer") if !adopt_oauth_issuer => adopt_oauth_issuer = true,
            Some("--migrate-empty-oauth-issuer") if !migrate_empty_issuer => migrate_empty_issuer = true,
            Some("--open-ui") => open_ui = true,
            Some("--no-ui") => open_ui = false,
            Some("--listen") if listen.is_none() => {
                let raw = options.next().and_then(|v| v.to_str()).ok_or(UP_HELP)?;
                listen = Some(raw.parse::<SocketAddrV4>().map_err(|_| "Invalid IPv4 127.0.0.1 listener")?);
            }
            Some("--funnel-port" | "--public-port") if funnel_port.is_none() => {
                public_port=arg=="--public-port";
                let port = options.next().and_then(|v|v.to_str()).and_then(|v|v.parse::<u16>().ok())
                    .filter(|p|matches!(p,443|8443|10000)).ok_or("Public Funnel port must be 443, 8443 or 10000")?;
                funnel_port=Some(port);
            }
            Some("--funnel-socket") if funnel_socket.is_none() => {
                funnel_socket = Some(PathBuf::from(options.next().ok_or(UP_HELP)?));
            }
            Some("--cf-hostname") if cf_hostname.is_none() => {
                cf_hostname = Some(options.next().and_then(|v| v.to_str()).ok_or(UP_HELP)?.to_owned());
            }
            Some("--cf-tunnel") if cf_tunnel.is_none() => {
                cf_tunnel = Some(options.next().and_then(|v| v.to_str()).ok_or(UP_HELP)?.to_owned());
            }
            Some("--cf-credentials") if cf_credentials.is_none() => {
                cf_credentials = Some(PathBuf::from(options.next().ok_or(UP_HELP)?));
            }
            Some("--cf-config") if cf_config.is_none() => {
                cf_config = Some(PathBuf::from(options.next().ok_or(UP_HELP)?));
            }
            Some("--cf-bin") if cf_bin.is_none() => {
                cf_bin = Some(PathBuf::from(options.next().ok_or(UP_HELP)?));
            }
            _ => return Err(UP_HELP.into()),
        }
    }

    if usize::from(use_tailscale) + usize::from(use_managed) + usize::from(use_cloudflare) + usize::from(local_only) > 1 {
        return Err("Choose at most one of --tailscale, --cloudflare, or --local".into());
    }
    if workspace_images && (local_only || adopt_oauth_issuer || migrate_empty_issuer) {
        return Err("--workspace-images requires a fresh public OAuth issuer".into());
    }

    if use_managed && (funnel_socket.is_some() || adopt_oauth_issuer || migrate_empty_issuer || funnel_port==Some(443) && !public_port){return Err("Managed node uses dedicated ingress and its private socket; choose --public-port".into());}
    if use_managed {use_tailscale=true;}
    if adopt_oauth_issuer && (use_cloudflare || funnel_port.is_some() || cf_hostname.is_some()
        || cf_tunnel.is_some() || cf_credentials.is_some() || cf_config.is_some() || cf_bin.is_some())
    {
        return Err("--adopt-oauth-issuer retains the saved Tailscale origin; do not override the provider or port".into());
    }
    if migrate_empty_issuer && (adopt_oauth_issuer || funnel_port != Some(443) || use_cloudflare || local_only || yolo) {
        return Err("Use --migrate-empty-oauth-issuer with --funnel-port 443 alone; do not change permission mode or provider concurrently".into());
    }
    if public_port && (local_only || use_cloudflare || migrate_empty_issuer) {return Err("--public-port selects dedicated Tailscale ingress only".into());}
    if !public_port && !local_only && funnel_port == Some(443)
        && let Some(addr) = listen
    {
        crate::tailnet::oauth_provider::validate_shared_port(addr.port())?;
    }
    if yolo {
        confirm_yolo(yes)?;
    }

    let home = unified::home_dir()?;
    if crate::service_cli::legacy_unit_is_active(&home)? {
        return Err(
            "Legacy mcp-gateway.service is active; stop and disable it before starting unified Veyl (existing routes/service remain untouched)"
                .into(),
        );
    }
    if unified::is_serve_live(&home)? {
        return Err("Veyl gateway is already running; inspect with 'veyl status' or stop with 'veyl down'".into());
    }

    let cfg_path = unified::config_path(&home);
    if workspace_images && cfg_path.exists() {
        let existing=PolicyFile::preview(&cfg_path)?;
        if existing.oauth.as_ref().is_some_and(|o| !o.workspace_images) {
            return Err("Existing OAuth issuer has no image grant; enabling images requires explicit fresh authorization, not a resume flag".into());
        }
    }
    if cfg_path.exists() {
        let _runtime = unified::acquire_serve_lock(&home)?;
        crate::mode_cli::recover_global_mode(&cfg_path)?;
    }
    let reconcile_status = unified::ensure_reconciled_with_issuer(&home, adopt_oauth_issuer).inspect_err(|_| {
        let _ = crate::tailnet::oauth_provider::recover_shared(&cfg_path, funnel_socket.as_deref());
    })?;
    let state_dir = unified::state_root(&home);
    if migrate_empty_issuer {
        migrate_empty_shared_issuer(&home, &cfg_path, funnel_socket.clone())?;
    }

    let cf_from_flags = if use_cloudflare || cf_hostname.is_some() || cf_tunnel.is_some() || cf_credentials.is_some() {
        let host = cf_hostname.ok_or(
            "Cloudflare tunnel requires explicit --cf-hostname, --cf-tunnel, and --cf-credentials (or saved cloudflare_tunnel config); nothing started",
        )?;
        let tunnel = cf_tunnel.ok_or("Cloudflare tunnel requires explicit --cf-tunnel")?;
        let creds = cf_credentials.ok_or("Cloudflare tunnel requires explicit --cf-credentials")?;
        let raw = json!({
            "hostname": host,
            "tunnel": tunnel,
            "credentials_file": creds,
            "config_file": cf_config,
            "binary": cf_bin,
        });
        let parsed = crate::cloudflare::Settings::parse(&raw)?;
        parsed.validate_ready()?;
        Some(raw)
    } else {
        None
    };

    let mut need_bootstrap = reconcile_status == unified::ReconcileStatus::FreshEmpty;
    if !need_bootstrap && cfg_path.exists() {
        let existing = PolicyFile::preview(&cfg_path)?;
        if existing.workspace.is_none() || (existing.oauth.is_none() && !local_only && (use_tailscale || use_cloudflare || (!use_tailscale && !use_cloudflare && existing.tailnet.is_none() && existing.cloudflare.is_none()))) {
            need_bootstrap = true;
        }
    }

    if use_managed && cfg_path.exists() {
        let saved = PolicyFile::preview(&cfg_path)?;
        if saved.cloudflare.is_some() || saved.oauth.as_ref().is_some_and(|oauth| oauth.enabled)
            && !saved.tailnet.as_ref().is_some_and(|tailnet| tailnet.managed_node)
        {
            return Err("Existing issuer: stop Veyl and use serve change-funnel-port --managed-tailnet HOST --public-port PORT --yes".into());
        }
    }
    if need_bootstrap {
        if !cfg_path.exists() {
            unified::ensure_minimal_empty_registry(&home)?;
        }
        let chosen_workspace = match root {
            Some(explicit) => select_workspace(explicit, &state_dir)?,
            None => {
                let existing = PolicyFile::preview(&cfg_path)?;
                if let Some(ws) = existing.workspace {
                    ws
                } else {
                    let cwd = std::env::current_dir().map_err(|_| "Cannot determine workspace")?;
                    select_workspace(cwd, &state_dir)?
                }
            }
        };

        let policy = PolicyFile::lock(&cfg_path, true)?;
        let bytes = policy.bytes()?;
        let mut doc = parse_document(&bytes)?;
        let prev_settings = parse_clients(&cfg_path, &bytes)?;

        doc["workspace"] = json!(chosen_workspace);
        if doc.get("admin_listen").is_none() {
            doc["admin_listen"] = json!("127.0.0.1:0");
        }
        let oauth_dir = state_dir.join("oauth");
        std::fs::create_dir_all(&oauth_dir).map_err(|_| "Cannot initialize oauth state dir")?;
        std::fs::set_permissions(&oauth_dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| "Cannot secure oauth state dir")?;

        if let Some(cf_val) = cf_from_flags.as_ref() {
            doc.as_object_mut().unwrap().remove("tailscale_serve");
            doc["cloudflare_tunnel"] = cf_val.clone();
            doc["oauth"] = json!({
                "enabled": true,
                "state_dir": oauth_dir,
                "local_client": "veyl-oauth",
            });
        } else if !local_only && (use_tailscale || doc.get("cloudflare_tunnel").is_none()) {
            let managed_node=if use_managed {Some(crate::tailnet::managed::Node::start(&home,false)?)} else {None};
            let plan = if let Some(node)=managed_node.as_ref(){node.plan(funnel_port.unwrap_or(443))?} else if public_port || funnel_port!=Some(443) {
                crate::tailnet::oauth_provider::Plan::detect_dedicated(funnel_socket.clone(),funnel_port,false)?
            } else {crate::tailnet::oauth_provider::Plan::detect(funnel_socket.clone(),funnel_port)?};
            let uri: hyper::Uri = plan.origin().parse().map_err(|_| "Invalid Tailscale origin")?;
            let host = uri.host().unwrap_or_default().to_owned();
            let port = uri.port_u16().unwrap_or(443);
            let admin_port = if port == 9443 { 10443 } else { 9443 };
            doc["tailscale_serve"] = json!({
                "hostname": host,
                "mcp_https_port": port,
                "admin_https_port": admin_port,
            });
            if plan.port()==443 && !plan.is_shared() {doc["tailscale_serve"]["foreground_oauth_443"]=json!(true);}
            if use_managed {doc["tailscale_serve"]["managed_node"]=json!(true);}
            doc["oauth"] = json!({
                "enabled": true,
                "state_dir": oauth_dir,
                "local_client": "veyl-oauth",
            });
        }
        if workspace_images {
            if prev_settings.oauth.is_some() || doc.get("oauth").is_none() {
                return Err("--workspace-images requires a new OAuth issuer".into());
            }
            doc["oauth"]["workspace_images"] = json!(true);
        }
        let mut encoded = serde_json::to_vec_pretty(&doc).map_err(|_| "Cannot serialize policy")?;
        encoded.push(b'\n');
        let _ = parse_clients(&cfg_path, &encoded)?;
        let audit_path = prev_settings
            .audit_log
            .as_deref()
            .ok_or("Missing audit log")?;
        let audit = AuditSink::open_with_limits(audit_path, prev_settings.audit_limits)
            .map_err(|_| "Cannot open audit ledger")?;
        policy.commit_edit(&doc, "@up-init", |phase| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            audit.record_runtime_mode(
                "local_operator",
                "unified_up_init",
                doc["default_mode"].as_str().unwrap_or("standard"),
                phase,
                now,
            )
        })?;
    } else if root.is_some() {
        let existing = PolicyFile::preview(&cfg_path)?;
        let chosen = select_workspace(root.unwrap(), &state_dir)?;
        if existing.workspace.as_deref() != Some(chosen.as_path()) {
            return Err("Unified workspace already configured; resume without conflicting --root or update explicitly".into());
        }
    }
    if yolo {
        // The same global transition also handles an existing registry
        // requiring bootstrap, without changing the public URL output format.
        let reauth = crate::mode_cli::apply_global_mode(&home, &cfg_path, crate::http::operator::Mode::NativeYolo)?;
        if reauth {
            eprintln!("Legacy OAuth connections need reauthorization.");
        }
    }

    // Print expected endpoints clearly before starting runtime/service.
    let current = PolicyFile::preview(&cfg_path)?;
    if funnel_port.is_some_and(|p| current.tailnet.as_ref().is_none_or(|t|t.mcp_https_port!=p || public_port && p==443 && !t.foreground_oauth_443)) {
        return Err("Configured Funnel port or route differs; use veyl serve change-funnel-port --public-port PORT --yes while stopped".into());
    }
    if !local_only {
        if let Some(cf) = &current.cloudflare {
            println!("PUBLIC_MCP_URL={}/mcp", cf.origin());
        } else if let Some(t)=current.tailnet.as_ref().filter(|t|t.managed_node) {
            if funnel_socket.is_some(){return Err("Managed node uses its saved private socket".into());}
            println!("PUBLIC_MCP_URL={}/mcp",crate::tailnet::oauth_provider::dedicated_origin(&t.hostname,t.mcp_https_port));
        } else if let Ok(plan) = if current.tailnet.as_ref().is_some_and(|t|t.foreground_oauth_443) {crate::tailnet::oauth_provider::Plan::detect_dedicated(funnel_socket.clone(),Some(443),false)} else {crate::tailnet::oauth_provider::Plan::detect(
            funnel_socket.clone(),
            funnel_port.or_else(|| current.tailnet.as_ref().map(|t| t.mcp_https_port)),
        )} {
            println!("PUBLIC_MCP_URL={}/mcp", plan.origin());
        }
    }
    if !local_only && current.oauth.as_ref().is_some_and(|oauth| oauth.enabled) {
        println!("Pair using veyl connect.");
    }

    if service {
        return crate::service_cli::install_and_start_unified(
            &home,
            true,
            listen,
            funnel_socket.as_deref(),
        );
    }

    let mut serve_args = Vec::new();
    if let Some(addr) = listen {
        serve_args.extend(["--listen".into(), addr.to_string().into()]);
    }
    if local_only {
        serve_args.push("--local".into());
    } else if use_tailscale {
        serve_args.push("--tailscale".into());
    } else if use_cloudflare || current.cloudflare.is_some() {
        serve_args.push("--cloudflare".into());
    }
    if let Some(port) = funnel_port {
        serve_args.extend(["--funnel-port".into(), port.to_string().into()]);
    }
    if let Some(sock) = funnel_socket {
        serve_args.extend(["--funnel-socket".into(), sock.into_os_string()]);
    }
    if open_ui {
        serve_args.push("--open-ui".into());
    }
    serve(&serve_args)
}

pub(crate) fn down(args: &[OsString]) -> Result<(), String> {
    if args.iter().any(|a| a == "--help") {
        println!("{DOWN_HELP}");
        return Ok(());
    }
    if !args.is_empty() {
        return Err(DOWN_HELP.into());
    }
    let home = unified::home_dir()?;
    let cfg = unified::config_path(&home);
    if crate::service_cli::veyl_unit_is_active(&home)? {
        crate::service_cli::run(&["stop".into()])?;
        let _ = crate::tailnet::oauth_provider::recover_shared(&cfg, None);
        println!("Veyl service stopped cleanly.");
        return Ok(());
    }
    if unified::shutdown_live_foreground(&home)? {
        let _ = crate::tailnet::oauth_provider::recover_shared(&cfg, None);
        println!("Veyl gateway stopped cleanly.");
        return Ok(());
    }
    if crate::tailnet::oauth_provider::recover_shared(&cfg, None)? {
        println!("Stale shared OAuth Tailscale route disabled.");
        return Ok(());
    }
    println!("Veyl gateway is not running.");
    Ok(())
}

pub(crate) fn status(args: &[OsString]) -> Result<(), String> {
    if args.iter().any(|a| a == "--help") {
        println!("{STATUS_HELP}");
        return Ok(());
    }
    let mut config_override = None;
    let mut as_json = false;
    let mut options = args.iter();
    while let Some(arg) = options.next() {
        match arg.to_str() {
            Some("--config") if config_override.is_none() => {
                config_override = Some(PathBuf::from(options.next().ok_or(STATUS_HELP)?));
            }
            Some("--json") => as_json = true,
            _ => return Err(STATUS_HELP.into()),
        }
    }

    let home = unified::home_dir()?;
    let legacy_managed_active = home
        .join(crate::protected_paths::MANAGED_LOGIN_DIR)
        .exists()
        && crate::oauth_cli::managed::is_live_dir(&home.join(crate::protected_paths::MANAGED_LOGIN_DIR))
            .unwrap_or(false);

    if let Some(cfg) = config_override {
        let policy = PolicyFile::lock(&cfg, false)?;
        let settings = policy.snapshot()?;
        verify_approvals(&settings)?;
        let out = json!({
            "config": cfg,
            "default_mode": settings.default_mode.as_str(),
            "clients": settings.clients.iter().map(|c| json!({
                "id": c.id,
                "mode": c.mode.public_label(),
                "disabled": c.is_disabled(),
            })).collect::<Vec<_>>(),
        });
        if as_json {
            println!("{}", serde_json::to_string_pretty(&out).unwrap());
        } else {
            println!("Config: {}", cfg.display());
            println!("Default mode: {}", settings.default_mode.as_str());
            println!("Static clients: {}", settings.clients.len());
        }
        return Ok(());
    }

    let legacy_unit_active = crate::service_cli::legacy_unit_is_active(&home)?;
    let veyl_unit_active = crate::service_cli::veyl_unit_is_active(&home)?;
    let reconcile = unified::ensure_reconciled(&home)?;
    let cfg = unified::config_path(&home);
    if reconcile == unified::ReconcileStatus::FreshEmpty {
        let out = json!({
            "initialized": false,
            "state_root": unified::state_root(&home),
            "default_mode": "standard",
            "runtime": "stopped",
            "legacy_service_active": legacy_unit_active,
            "legacy_managed_active": legacy_managed_active,
        });
        if as_json {
            println!("{}", serde_json::to_string_pretty(&out).unwrap());
        } else {
            println!("Unified state: uninitialized (~/.local/state/veyl)");
            println!("Default mode: standard");
            println!("Runtime: stopped");
        }
        return Ok(());
    }

    let policy = PolicyFile::lock(&cfg, false)?;
    let settings = policy.snapshot()?;
    let audit_ok = verify_approvals(&settings).is_ok();
    drop(policy);

    let live = unified::is_serve_live(&home).unwrap_or(false);
    let runtime_info = unified::read_runtime_status(&home).ok().flatten();
    let (_, oauth_regs, _) = unified::fetch_oauth_registrations(&home, &settings)?;

    let out = json!({
        "initialized": true,
        "state_root": unified::state_root(&home),
        "default_mode": settings.default_mode.as_str(),
        "workspace": settings.workspace,
        "runtime": if live { if veyl_unit_active { "running (systemd veyl.service)" } else { "running (foreground)" } } else { "stopped" },
        "runtime_details": runtime_info,
        "audit_verified": audit_ok,
        "veyl_service_active": veyl_unit_active,
        "legacy_service_active": legacy_unit_active,
        "legacy_managed_active": legacy_managed_active,
        "static_clients": settings.clients.iter().map(|c| json!({
            "id": c.id,
            "mode": c.mode.public_label(),
            "disabled": c.is_disabled(),
        })).collect::<Vec<_>>(),
        "oauth_registrations": oauth_regs,
    });
    if as_json {
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return Ok(());
    }
    println!("Veyl: {}", out["runtime"].as_str().unwrap_or("stopped"));
    println!("Mode: {}", settings.default_mode.as_str());
    println!("Clients: {} static, {} OAuth ({} connected)",
        settings.clients.len(), oauth_regs.len(),
        oauth_regs.iter().filter(|r| r["active_families"].as_u64().unwrap_or(0) > 0).count());
    if !audit_ok {
        println!("Warning: audit verification failed");
    }
    if let Some(info) = &runtime_info {
        if let Some(mcp) = info["mcp_listen"].as_str() {
            println!("Local MCP: {mcp}");
        }
        if let Some(url) = info["public_mcp_url"].as_str() {
            println!(
                "Tunnel ({}): {url}",
                info["tunnel_provider"].as_str().unwrap_or("active")
            );
        }
    }
    if legacy_unit_active {
        println!("Warning: legacy mcp-gateway.service is active");
    }
    Ok(())
}

pub(crate) fn clients(args: &[OsString]) -> Result<(), String> {
    if args.iter().any(|a| a == "--help") {
        println!("{CLIENTS_HELP}");
        return Ok(());
    }
    let home = unified::home_dir()?;
    let mut sub = "list";
    let mut target: Option<String> = None;
    let mut yes = false;
    let mut config_override: Option<PathBuf> = None;
    let mut idx = 0;
    if let Some(first) = args.first().and_then(|v| v.to_str())
        && matches!(first, "list" | "revoke" | "remove")
    {
        sub = first;
        idx = 1;
    }
    let mut iter = args[idx..].iter();
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some("--yes") => yes = true,
            Some("--config") if config_override.is_none() => {
                config_override = Some(PathBuf::from(iter.next().ok_or(CLIENTS_HELP)?));
            }
            Some(v) if matches!(sub, "revoke" | "remove") && !v.starts_with('-') && target.is_none() => {
                target = Some(v.to_owned());
            }
            _ => return Err(CLIENTS_HELP.into()),
        }
    }

    let cfg = if let Some(explicit) = config_override {
        explicit
    } else {
        let status = unified::ensure_reconciled(&home)?;
        if status == unified::ReconcileStatus::FreshEmpty {
            if sub == "list" {
                println!("default_mode=standard");
                println!("No clients configured.");
                return Ok(());
            }
            return Err("No clients configured".into());
        }
        unified::config_path(&home)
    };

    if sub == "remove" {
        let id = target.ok_or("Specify the exact disabled static client ID")?;
        confirm_revoke(&format!("disabled static client {id} (permanent removal)"), yes)?;
        crate::mode_cli::transition::remove_disabled_static_client(&cfg, &id)?;
        println!("Removed static client {id}. Audit history retained.");
        return Ok(());
    }
    let policy = PolicyFile::lock(&cfg, false)?;
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    drop(policy);
    let (live, regs, _) = unified::fetch_oauth_registrations(&home, &settings)?;

    if sub == "list" {
        println!("default_mode={}", settings.default_mode.as_str());
        for c in &settings.clients {
            println!(
                "{}\tstatic\t{}\t{}",
                c.id,
                c.mode.public_label(),
                if c.is_disabled() { "disabled" } else { "enabled" }
            );
        }
        for r in &regs {
            println!(
                "{}\toauth\t{}\tactive_families={}\t{}",
                r["client_id"].as_str().unwrap_or("?"),
                r["mode"].as_str().unwrap_or("standard"),
                r["active_families"].as_u64().unwrap_or(0),
                r["client_name"].as_str().unwrap_or("Unnamed"),
            );
        }
        return Ok(());
    }

    let query = target.ok_or("Specify client ID or unambiguous name to revoke")?;
    enum Kind {
        Static(String),
        OAuth(String),
    }
    let mut hits = Vec::new();
    if settings.clients.iter().any(|c| c.id == query) {
        hits.push(Kind::Static(query.clone()));
    }
    for r in &regs {
        if r["client_id"].as_str() == Some(query.as_str()) {
            hits.push(Kind::OAuth(query.clone()));
        }
    }
    if hits.is_empty() {
        for r in &regs {
            if r["client_name"].as_str() == Some(query.as_str())
                && let Some(cid) = r["client_id"].as_str()
            {
                hits.push(Kind::OAuth(cid.to_owned()));
            }
        }
    }
    let hit = match hits.len() {
        0 => return Err(format!("Unknown client: {query}")),
        1 => hits.into_iter().next().unwrap(),
        _ => return Err(format!("Ambiguous client '{query}'; specify exact client ID")),
    };

    match hit {
        Kind::Static(id) => {
            confirm_revoke(&format!("static client {id}"), yes)?;
            crate::mode_cli::transition::revoke_static_client(&cfg, &id)?;
            println!("Revoked static client {id} (disabled and demoted to Standard).");
            Ok(())
        }
        Kind::OAuth(cid) => {
            confirm_revoke(&format!("OAuth client {cid}"), yes)?;
            if live {
                let (status, body) = unified::send_control_command(
                    &home,
                    &json!({"action": "revoke", "client_id": cid, "confirm": true}),
                )?;
                if status != 200 || body["revoked"] != true {
                    return Err("Failed revoking live OAuth client".into());
                }
            } else {
                let _runtime = unified::acquire_serve_lock(&home)?;
                let policy = PolicyFile::lock(&cfg, false)?;
                let settings = policy.snapshot()?;
                verify_approvals(&settings)?;
                let oauth = settings.oauth.as_ref().ok_or("OAuth state not configured")?;
                if !oauth_http::revoke_stopped_client(&oauth.state_dir, &oauth.local_client, &cid)? {
                    return Err(format!("Unknown OAuth client: {cid}"));
                }
            }
            println!("Revoked OAuth client {cid} and all its token families.");
            Ok(())
        }
    }
}
