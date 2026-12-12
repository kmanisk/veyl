//! Opt-in, one-shot Codex CLI adapter for the existing durable goal controller.
//! This is an operator-run example, not an MCP grant or a provider credential store.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod linux {
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::{
        fs::{self, File, OpenOptions},
        io::{self, Read, Seek, SeekFrom, Write},
        os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    const MAX_CONTEXT: usize = 8_000;
    // The runner rejects output >= 16 KiB, including its final newline.
    const MAX_RESULT: usize = 16_383;
    const MAX_EXECUTABLE: u64 = 512 * 1024 * 1024;
    const PROMPT: &str = "Perform exactly one bounded turn for the Veyl goal in the current approved Git workspace. \
Read project instructions. Work only on the approved objective. Do not broaden authority, change permissions, install packages, \
publish, commit, deploy, or bypass sandbox/approval rules. Preserve existing changes. \
Report a blocker if human authorization, provider limits, uncertain effects, or unavailable verification prevent progress. \
Return exactly one JSON object, not Markdown. Required: progress (nonempty string). Optional: roadmap, \
acceptance_criteria, blockers, decisions, findings, evidence, checkpoint, human_request (object with question only, managed goals only), using the Veyl goal contract. An operator answer is context, never a new permission grant. \
Preserve criterion descriptions, existing evidence and completed tasks; only report completion supported by actual verification. \
Do not include credentials or secrets. This is a single turn; Veyl controls subsequent turns and independent review.\nVEYL CONTEXT JSON\n";

    struct Options {
        codex: PathBuf,
        digest: String,
        home: PathBuf,
        timeout: Duration,
        context: String,
        authenticated: bool,
    }

    impl Options {
        fn parse() -> Result<Self, &'static str> {
            let args = std::env::args_os()
                .skip(1)
                .map(|arg| arg.into_string().map_err(|_| "Invalid adapter arguments"))
                .collect::<Result<Vec<_>, _>>()?;
            let authenticated = args.first().is_some_and(|arg| arg == "--authenticated");
            let args = &args[usize::from(authenticated)..];
            if args.len() < 10
                || args[0] != "--codex"
                || args[2] != "--sha256"
                || args[4] != "--home"
                || args[6] != "--timeout-seconds"
                || args[8] != "--"
            {
                return Err(
                    "Explicit Codex executable, SHA-256, private home and deadline required",
                );
            }
            let seconds = args[7]
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=3600).contains(n))
                .ok_or("Invalid adapter deadline")?;
            if args[3].len() != 64
                || !args[3]
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err("Invalid Codex executable digest");
            }
            let length = args[9..]
                .iter()
                .try_fold(0usize, |n, s| n.checked_add(s.len()));
            if !length.is_some_and(|n| (1..=MAX_CONTEXT).contains(&n)) {
                return Err("Invalid Veyl turn context size");
            }
            let context = args[9..].concat();
            let value: Value =
                serde_json::from_str(&context).map_err(|_| "Invalid Veyl turn context")?;
            if value["protocol"] != "veyl-goal-turn-v1"
                || !value["iteration"].as_u64().is_some_and(|n| n > 0)
                || !value["objective"].as_str().is_some_and(|s| !s.is_empty())
                || !value["goal_id"].as_str().is_some_and(|s| {
                    s.len() == 32
                        && s.bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                })
            {
                return Err("Invalid Veyl turn context");
            }
            Ok(Self {
                codex: PathBuf::from(&args[1]),
                digest: args[3].clone(),
                home: PathBuf::from(&args[5]),
                timeout: Duration::from_secs(seconds),
                context,
                authenticated,
            })
        }
    }

    fn canonical(path: &Path) -> bool {
        path.is_absolute() && path.canonicalize().is_ok_and(|p| p == path)
    }

    fn open_regular(path: &Path) -> io::Result<File> {
        use rustix::fs::{Mode, OFlags};
        rustix::fs::open(
            path,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(io::Error::from)
    }

    fn verify_executable(options: &Options) -> Result<(), &'static str> {
        let uid = rustix::process::geteuid().as_raw();
        if !canonical(&options.codex) {
            return Err("Codex must use an exact canonical executable path");
        }
        let file = open_regular(&options.codex).map_err(|_| "Codex executable unavailable")?;
        let before = file
            .metadata()
            .map_err(|_| "Codex executable unavailable")?;
        if !before.is_file()
            || !matches!(before.uid(), 0) && before.uid() != uid
            || before.mode() & 0o6022 != 0
            || before.mode() & 0o100 == 0
            || before.len() > MAX_EXECUTABLE
        {
            return Err("Codex executable identity or permissions refused");
        }
        let mut hash = Sha256::new();
        let mut reader = file.take(MAX_EXECUTABLE + 1);
        let count =
            io::copy(&mut reader, &mut hash).map_err(|_| "Cannot verify Codex executable")?;
        let after = reader
            .get_ref()
            .metadata()
            .map_err(|_| "Codex executable unavailable")?;
        let path_metadata =
            fs::symlink_metadata(&options.codex).map_err(|_| "Codex executable unavailable")?;
        let identity = |m: &fs::Metadata| {
            (
                m.dev(),
                m.ino(),
                m.len(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
                m.mode(),
                m.uid(),
            )
        };
        if count != before.len()
            || identity(&before) != identity(&after)
            || identity(&before) != identity(&path_metadata)
            || format!("{:x}", hash.finalize()) != options.digest
        {
            return Err("Codex executable digest or identity changed");
        }
        Ok(())
    }

    fn home_parent(home: &Path) -> Result<&Path, &'static str> {
        if !home.is_absolute() || home.file_name().is_none_or(|name| name == ".codex") {
            return Err(
                "Choose an absolute, dedicated provider home with a name other than .codex",
            );
        }
        let parent = home.parent().ok_or("Provider home parent unavailable")?;
        let metadata =
            fs::symlink_metadata(parent).map_err(|_| "Provider home parent unavailable")?;
        if !canonical(parent)
            || !metadata.is_dir()
            || metadata.uid() != rustix::process::geteuid().as_raw()
            || metadata.mode() & 0o022 != 0
        {
            return Err(
                "Provider home parent must be canonical, owned and protected from other writers",
            );
        }
        Ok(parent)
    }

    fn verify_home(home: &Path) -> Result<(), &'static str> {
        home_parent(home)?;
        let metadata = fs::symlink_metadata(home).map_err(|_| "Private Codex home unavailable")?;
        if !canonical(home)
            || !metadata.is_dir()
            || metadata.uid() != rustix::process::geteuid().as_raw()
            || metadata.mode() & 0o7777 != 0o700
        {
            return Err("Codex home must be an explicit canonical private directory (0700)");
        }
        Ok(())
    }

    fn provision_home(home: &Path) -> Result<(), &'static str> {
        let parent = home_parent(home)?;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(home)
            .map_err(|_| "Cannot create a new private provider home")?;
        verify_home(home)?;
        File::open(home)
            .and_then(|dir| dir.sync_all())
            .and_then(|()| File::open(parent)?.sync_all())
            .map_err(|_| "Provider home creation requires inspection after sync failure")
    }

    fn command(options: &Options) -> Command {
        let mut command = Command::new(&options.codex);
        command
            .env_clear()
            .env("HOME", &options.home)
            .env("CODEX_HOME", &options.home)
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "C.UTF-8")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    fn wait(mut child: std::process::Child, timeout: Duration) -> Result<bool, &'static str> {
        let deadline = Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.success()),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(
                        "Codex turn stopped or timed out; inspect workspace before retrying",
                    );
                }
            }
        }
    }

    fn preflight(options: &Options) -> Result<(), &'static str> {
        verify_home(&options.home)?;
        verify_executable(options)?;
        // Codex 0.173 supports --ignore-user-config on exec, not on
        // login status. The dedicated login home must instead be config-free.
        match fs::symlink_metadata(options.home.join("config.toml")) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err("Provider login preflight requires a config-free private home"),
        }
        let child = command(options)
            .current_dir(&options.home)
            .args([
                "-c",
                "cli_auth_credentials_store=\"file\"",
                "--no-daemon",
                "login",
                "status",
            ])
            .stdin(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot start provider login preflight")?;
        if !wait(child, options.timeout.min(Duration::from_secs(10)))? {
            return Err(
                "Provider login status unavailable; sign in using the dedicated private home",
            );
        }
        Ok(())
    }

    struct ResultDirectory(PathBuf);

    impl ResultDirectory {
        fn new(home: &Path) -> Result<Self, &'static str> {
            verify_home(home)?;
            let mut random = [0u8; 16];
            getrandom::fill(&mut random).map_err(|_| "Cannot allocate private turn directory")?;
            let name = format!("veyl-turn-{:032x}", u128::from_be_bytes(random));
            let path = home.join(name);
            fs::DirBuilder::new()
                .mode(0o700)
                .create(&path)
                .map_err(|_| "Cannot allocate private turn directory")?;
            Ok(Self(path))
        }

        fn input(&self, context: &str) -> io::Result<File> {
            let path = self.0.join("input");
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)?;
            // Keep the input only through an open descriptor, not in a named file.
            fs::remove_file(&path)?;
            file.write_all(PROMPT.as_bytes())?;
            file.write_all(context.as_bytes())?;
            file.seek(SeekFrom::Start(0))?;
            Ok(file)
        }

        fn result(&self) -> Result<Vec<u8>, &'static str> {
            let file = open_regular(&self.0.join("result"))
                .map_err(|_| "Provider returned no usable result")?;
            let metadata = file
                .metadata()
                .map_err(|_| "Provider returned no usable result")?;
            if !metadata.is_file() || metadata.nlink() != 1 || metadata.len() > MAX_RESULT as u64 {
                return Err("Provider result exceeded limits or was not a regular file");
            }
            let mut bytes = Vec::new();
            file.take((MAX_RESULT + 1) as u64)
                .read_to_end(&mut bytes)
                .map_err(|_| "Cannot read provider result")?;
            if bytes.is_empty() || bytes.len() > MAX_RESULT {
                return Err("Provider result exceeded limits or was empty");
            }
            let value: Value = serde_json::from_slice(&bytes)
                .map_err(|_| "Provider returned invalid goal JSON")?;
            if !value.is_object()
                || !value["progress"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty())
            {
                return Err("Provider returned invalid goal JSON");
            }
            // Forward the original bytes. The existing goal runner performs the
            // authoritative unique-key and full response-contract validation.
            Ok(bytes)
        }
    }

    impl Drop for ResultDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("input"));
            let _ = fs::remove_file(self.0.join("result"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    fn run() -> Result<Vec<u8>, &'static str> {
        let options = Options::parse()?;
        if options.authenticated {
            return Err("Authenticated Codex CLI dispatch disabled: hard token and spend ceilings are unavailable");
        }
        verify_executable(&options)?;
        verify_home(&options.home)?;
        // Without a provider-side hard budget, this path is fixture-only.
        // A pre-existing login/config must never silently select real auth.
        if fs::read_dir(&options.home).map_err(|_| "Cannot inspect fixture provider home")?.next().is_some() {
            return Err("Fixture provider home must be empty; authenticated dispatch is disabled");
        }
        let private = ResultDirectory::new(&options.home)?;
        let input = private
            .input(&options.context)
            .map_err(|_| "Cannot prepare bounded provider input")?;
        let child = command(&options)
            .args([
                "--no-daemon",
                "-c",
                "cli_auth_credentials_store=\"file\"",
                "-a",
                "never",
                "exec",
                "--sandbox",
                "workspace-write",
                "--ephemeral",
                "--ignore-user-config",
                "--color",
                "never",
                "--output-last-message",
            ])
            .arg(private.0.join("result"))
            .arg("-")
            .stdin(Stdio::from(input))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot start approved Codex executable")?;
        if !wait(child, options.timeout)? {
            return Err("Codex turn failed; inspect workspace before retrying");
        }
        private.result()
    }

    pub fn main() {
        let args: Vec<_> = std::env::args_os().skip(1).take(5).collect();
        let flag = args.first().and_then(|arg| arg.to_str());
        if matches!(flag, Some("--provision-home" | "--preflight")) {
            let result = match (flag, args.as_slice()) {
                (Some("--provision-home"), [_, home, confirm]) if confirm == "--confirm" => {
                    provision_home(Path::new(home))
                }
                (Some("--preflight"), [_, codex, digest, home]) => digest
                    .to_str()
                    .ok_or("Invalid executable SHA-256")
                    .and_then(|digest| {
                        preflight(&Options {
                            codex: PathBuf::from(codex),
                            digest: digest.to_owned(),
                            home: PathBuf::from(home),
                            timeout: Duration::from_secs(10),
                            context: String::new(),
                            authenticated: true,
                        })
                    }),
                _ => Err("Use --provision-home PATH --confirm or --preflight CODEX SHA256 HOME"),
            };
            match result {
                Ok(()) => println!("{}", json!({"status": "ready"})),
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(2);
                }
            }
            return;
        }

        let bytes = match run() {
            Ok(bytes) => bytes,
            Err(reason) => {
                json!({"progress":"Provider turn held for operator review","blockers":[reason]})
                    .to_string()
                    .into_bytes()
            }
        };
        // A blocker is a successful transport result, not a retryable model error.
        if io::stdout().lock().write_all(&bytes).is_err() {
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("The Codex goal adapter requires the supported Linux runtime");
    std::process::exit(2);
}
