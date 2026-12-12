#[cfg(target_os = "linux")]
mod audit_cli;
#[cfg(target_os = "linux")]
mod boot_clock;
#[cfg(target_os = "linux")]
mod cloudflare;
mod connector;
#[cfg(target_os = "linux")]
mod extensions;
#[cfg(target_os = "linux")]
mod file_access;
#[cfg(target_os = "linux")]
mod goals;
#[cfg(target_os = "linux")]
mod http;
#[cfg(target_os = "linux")]
mod inspection;
#[cfg(target_os = "linux")]
mod jobs;
#[cfg(target_os = "linux")]
#[path = "platform/linux/browser.rs"]
mod linux_browser;
#[cfg(target_os = "linux")]
#[path = "platform/linux/cli.rs"]
mod linux_cli;
#[cfg(target_os = "linux")]
mod linux_command;
#[cfg(target_os = "linux")]
#[path = "platform/linux/desktop.rs"]
mod linux_desktop;
#[cfg(target_os = "linux")]
#[path = "platform/linux/runtime.rs"]
mod linux_runtime;
#[cfg(target_os = "linux")]
mod local_cli;
#[cfg(target_os = "linux")]
mod mode_cli;
#[cfg(target_os = "linux")]
mod notifications;
mod monitor;
#[cfg(target_os = "linux")]
mod oauth_cli;
#[cfg(target_os = "linux")]
mod protected_cli;
#[cfg(target_os = "linux")]
mod protected_paths;
mod protocol;
#[cfg(target_os = "linux")]
mod serve_cmd;
#[cfg(target_os = "linux")]
mod serve_plan;
#[cfg(target_os = "linux")]
mod service_cli;
#[cfg(target_os = "linux")]
mod skills;
#[cfg(target_os = "linux")]
mod skills_cli;
#[cfg(target_os = "linux")]
mod state_cli;
#[cfg(target_os = "linux")]
mod tailnet;
#[cfg(target_os = "linux")]
mod tools;
mod transport;
#[cfg(target_os = "linux")]
mod unified;
#[cfg(target_os = "linux")]
mod update_cli;
#[cfg(target_os = "linux")]
mod upstream;
#[cfg(target_os = "linux")]
mod workspace_cli;
#[cfg(target_os = "linux")]
mod ssh_project;

#[cfg(target_os = "linux")]
use file_access::FileAccess;
use protocol::Protocol;
use std::io;

const HELP: &str = "Veyl — local-first MCP gateway

  veyl up        Start
  veyl connect   Pair a client
  veyl disconnect Disconnect a client
  veyl down      Stop
  veyl status    Show status
  veyl mode      Show global mode
  veyl yolo      Enable native access for all clients
  veyl standard  Enable Standard for all clients
  veyl tui       Open terminal monitor
  veyl ui        Open dashboard
  veyl workspace Show or stage the default workspace
  veyl ssh-project Read explicitly configured external SSH workspace
  veyl clients   List clients
  veyl goal      Manage goals
  veyl host-job  Review and locally approve privileged YOLO jobs
  veyl human-requests  Inspect or decide inert human requests
  veyl provider-sessions  Inspect or revoke signed provider sessions
  veyl notifications  Configure phone notifications and local controls
  veyl update    Update Veyl

Use veyl help <command> for options, or veyl help advanced.";
const ADVANCED_HELP: &str = "Advanced commands (existing aliases remain supported):
  mode, service, update, skills, mcp-servers, marketplace, extensions
  audit, diagnostics, state, protected-paths
  serve, login, logout, oauth, setup, init, run, portable
  dashboard, monitor, connector, platform, platform-probe, http
Use veyl help <command> for options.";

fn main() {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    // Before aliases or worker dispatch: unaccepted Linux architectures
    // expose only the existing inert platform bootstrap.
    if cfg!(target_os = "linux") && !mcp_gateway::platform::LINUX_BASELINE {
        let permitted = args == ["platform"]
            || args == ["platform-probe"]
            || args == ["version"]
            || args == ["--version"]
            || args == ["-V"];
        if permitted {
            if let Err(message) = run(args) {
                eprintln!("veyl: {message}");
                std::process::exit(2);
            }
        } else {
            eprintln!("Experimental Linux architecture: use platform or platform-probe.");
            std::process::exit(2);
        }
        return;
    }
    let invoked = std::env::args_os()
        .next()
        .and_then(|p| std::path::Path::new(&p).file_name().map(|n| n.to_owned()));
    let alias = invoked.as_deref().and_then(std::ffi::OsStr::to_str);
    if alias == Some("veyl-monitor") || args.first().is_some_and(|a| a == "--monitor-worker") {
        if alias != Some("veyl-monitor") {
            args.remove(0);
        }
        if let Err(error) = text_args(args).and_then(monitor::run) {
            eprintln!("veyl monitor: {error}");
            std::process::exit(2);
        }
        return;
    }
    if alias == Some("veyl-connector") {
        if let Err(error) = text_args(args).and_then(connector::run) {
            eprintln!("veyl connector: {error}");
            std::process::exit(2);
        }
        return;
    }
    if args.first().is_some_and(|arg| arg == "tui") {
        args[0] = "monitor".into();
    }
    if args.len() == 2 && args[0] == "help" && args[1] == "tui" {
        args[1] = "monitor".into();
    }
    let public_command = |arg: &std::ffi::OsString| {
        matches!(
            arg.to_str(),
            Some(
                "up" | "down"
                    | "status"
                    | "clients"
                    | "disconnect"
                    | "init"
                    | "login"
                    | "logout"
                    | "setup"
                    | "connect"
                    | "run"
                    | "portable"
                    | "update"
                    | "ui"
                    | "dashboard"
                    | "monitor"
                    | "service"
                    | "mode"
                    | "diagnostics"
                    | "audit"
                    | "skills"
                    | "mcp-servers"
                    | "marketplace"
                    | "extensions"
                    | "state"
                    | "serve"
                    | "protected-paths"
                    | "yolo"
                    | "standard"
                    | "goal"
                    | "notifications"
                    | "host-job"
                    | "workspace"
                    | "ssh-project"
                    | "http"
                    | "oauth"
                    | "connector"
            )
        )
    };
    if args.len() == 2 && args[0] == "help" && public_command(&args[1]) {
        args.swap(0, 1);
        args[1] = "--help".into();
    }
    if args.len() == 2 && args[1] == "-h" && public_command(&args[0]) {
        args[1] = "--help".into();
    }
    #[cfg(target_os = "linux")]
    {
        if args.first().is_some_and(|arg| arg == "audit") {
            if let Err((status, message)) = audit_cli::run(&args[1..]) {
                eprintln!("veyl: {message}");
                std::process::exit(status);
            }
            return;
        }
    }
    #[cfg(target_os = "linux")]
    let prefix = if args
        .first()
        .is_some_and(|arg| arg == "serve" || arg == "--managed-tailnet-child")
        && std::env::var("JOURNAL_STREAM").is_ok_and(|stream| {
            rustix::fs::fstat(std::io::stderr())
                .is_ok_and(|stat| stream == format!("{}:{}", stat.st_dev, stat.st_ino))
        }) {
        "<3>"
    } else {
        ""
    };
    #[cfg(not(target_os = "linux"))]
    let prefix = "";
    if let Err(message) = run(args) {
        eprintln!("{prefix}veyl: {message}");
        std::process::exit(2);
    }
}

fn text_args(args: Vec<std::ffi::OsString>) -> Result<Vec<String>, String> {
    args.into_iter()
        .map(|a| {
            a.into_string()
                .map_err(|_| "Expected UTF-8 arguments".to_owned())
        })
        .collect()
}

fn run(args: Vec<std::ffi::OsString>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if args.first().is_some_and(|arg|arg=="ssh-project") {
        return ssh_project::run(&text_args(args)?[1..]);
    }
    #[cfg(target_os = "linux")]
    if args.first().is_some_and(|a| a == "provider-sessions") {
        return tools::provider_sessions::session_operator_cli(&text_args(args)?[1..]);
    }
    #[cfg(target_os = "linux")]
    if args.first().is_some_and(|a| a == "notifications") {
        return notifications::cli(&text_args(args)?[1..]);
    }
    #[cfg(target_os = "linux")]
    if args.first().is_some_and(|a| a == "human-requests") {
        return tools::provider_sessions::operator_cli(&text_args(args)?[1..]);
    }
    #[cfg(all(target_os = "linux", feature = "test-hooks"))]
    if args == ["--code-mode-worker-hang"] {
        return jobs::code_mode_worker(true)
            .map_err(|_| "Code Mode sandbox unavailable".to_owned());
    }
    #[cfg(all(target_os = "linux", feature = "test-hooks"))]
    if args == ["--code-mode-evaluate-hang"] {
        return http::code_mode::evaluate(true)
            .map_err(|_| "Code Mode evaluation failed".to_owned());
    }
    #[cfg(target_os = "linux")]
    if args == ["--code-mode-worker"] {
        return jobs::code_mode_worker(false)
            .map_err(|_| "Code Mode sandbox unavailable".to_owned());
    }
    #[cfg(target_os = "linux")]
    if args == ["--code-mode-evaluate"] {
        return http::code_mode::evaluate(false)
            .map_err(|_| "Code Mode evaluation failed".to_owned());
    }
    #[cfg(target_os = "linux")]
    if args == ["--image-export-worker"] {
        return jobs::image_export_worker()
            .map_err(|_| "Image export sandbox unavailable".to_owned());
    }
    #[cfg(target_os = "linux")]
    if args == ["--image-export-decode"] {
        return tools::image_export::worker().map_err(str::to_owned);
    }
    #[cfg(target_os = "linux")]
    if args == ["--image-view-worker"] {
        return jobs::image_decoder_worker(false)
            .map_err(|_| "Image sandbox unavailable".to_owned());
    }
    #[cfg(target_os = "linux")]
    if args == ["--image-view-original-worker"] {
        return jobs::image_decoder_worker(true)
            .map_err(|_| "Image sandbox unavailable".to_owned());
    }
    #[cfg(target_os = "linux")]
    if args == ["--image-view-decode"] {
        return tools::image_view::worker(false).map_err(str::to_owned);
    }
    #[cfg(target_os = "linux")]
    if args == ["--image-view-decode-original"] {
        return tools::image_view::worker(true).map_err(str::to_owned);
    }
    if args.first().is_some_and(|a| a == "connector") {
        return text_args(args.into_iter().skip(1).collect()).and_then(connector::run);
    }
    let invoked_as_veyl = std::env::args_os().next().is_some_and(|p| {
        std::path::Path::new(&p)
            .file_name()
            .is_some_and(|n| n == "veyl")
    });
    if args == ["help", "advanced"] {
        println!("{ADVANCED_HELP}");
        return Ok(());
    }
    if args == ["help"]
        || args == ["--help"]
        || args == ["-h"]
        || (args.is_empty() && invoked_as_veyl)
    {
        println!("{HELP}");
        return Ok(());
    }
    if args == ["version"] || args == ["--version"] || args == ["-V"] {
        println!(
            "{} {}",
            if invoked_as_veyl {
                "veyl"
            } else {
                if std::env::args_os().next().is_some_and(|p| {
                    std::path::Path::new(&p)
                        .file_name()
                        .is_some_and(|n| n == "mcp-gateway")
                }) {
                    "mcp-gateway"
                } else {
                    "veyl"
                }
            },
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    #[cfg(target_os = "android")]
    if args
        .first()
        .is_some_and(|a| a.to_str().is_some_and(|s| s.starts_with("android-")))
    {
        return android_http::run(&args);
    }
    if args == ["platform"] {
        println!("{}", mcp_gateway::platform::report());
        return Ok(());
    }
    if args == ["platform", "--runtime"] {
        #[cfg(target_os = "linux")]
        {
            println!("{}", linux_runtime::report());
            return Ok(());
        }
        #[cfg(not(target_os = "linux"))]
        return Err("Runtime prerequisites are not supported on this platform".into());
    }
    if args
        .get(..2)
        .is_some_and(|prefix| prefix == ["platform", "--browser-tabs"])
    {
        #[cfg(target_os = "linux")]
        return linux_browser::cli(&args[2..]);
        #[cfg(not(target_os = "linux"))]
        return Err("Browser discovery is not supported on this platform".into());
    }
    if args == ["platform", "--desktop-windows"] {
        #[cfg(target_os = "linux")]
        {
            println!("{}", linux_desktop::windows()?);
            return Ok(());
        }
        #[cfg(not(target_os = "linux"))]
        return Err("Desktop windows are not supported on this platform".into());
    }
    if args
        .get(..2)
        .is_some_and(|prefix| prefix == ["platform", "--desktop-screenshot"])
    {
        #[cfg(target_os = "linux")]
        {
            let bytes = linux_desktop::screenshot(&args[2..])?;
            io::Write::write_all(&mut io::stdout().lock(), &bytes).map_err(|e| e.to_string())?;
            return Ok(());
        }
        #[cfg(not(target_os = "linux"))]
        return Err("Desktop capture is not supported on this platform".into());
    }
    if args == ["platform", "--desktop-observe"] {
        #[cfg(target_os = "linux")]
        {
            println!("{}", linux_desktop::observe()?);
            return Ok(());
        }
        #[cfg(not(target_os = "linux"))]
        return Err("Desktop observation is not supported on this platform".into());
    }
    if args == ["platform", "--desktop"] {
        #[cfg(target_os = "linux")]
        {
            println!("{}", linux_desktop::report());
            return Ok(());
        }
        #[cfg(not(target_os = "linux"))]
        return Err("Desktop prerequisites are not supported on this platform".into());
    }
    if args.first().is_some_and(|arg| arg == "platform-probe") {
        let root = match args.as_slice() {
            [_] => None,
            [_, flag, dir] if flag == "--root" => Some(std::path::Path::new(dir)),
            _ => return Err("usage: veyl platform-probe [--root ABSOLUTE_PRIVATE_DIR]".into()),
        };
        return transport::run(
            io::stdin().lock(),
            io::stdout().lock(),
            Protocol::platform_probe(root)?,
        )
        .map_err(|err| format!("stdio communication failed: {err}"));
    }
    #[cfg(target_os = "linux")]
    {
        linux_cli::run(args)
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("Experimental platform: use platform or platform-probe. Native credential containment and remote execution are not yet accepted.".into())
    }
}
