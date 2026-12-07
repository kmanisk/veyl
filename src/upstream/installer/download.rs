//! Bounded marketplace downloads. Resolve and pin every HTTPS hop before
//! opening a socket; curl must never perform an automatic redirect.
use hyper::Uri;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::Read,
    net::{IpAddr, Ipv4Addr},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
    time::{Duration, Instant},
};

const MAX_URL: usize = 8192;
const MAX_DNS: usize = 8192;
const MAX_TRAILER: usize = 64 * 1024;
const MAX_REDIRECTS: usize = 5;

struct Target {
    host: String,
    port: u16,
    local: bool,
}

fn public(ip: Ipv4Addr) -> bool {
    super::super::remote_policy::classify(IpAddr::V4(ip)) == Some("public")
}

impl Target {
    fn parse(raw: &str) -> Result<Self, String> {
        let invalid = || "Invalid artifact URL".to_owned();
        let scoped = raw
            .strip_prefix("https://registry.npmjs.org/@")
            .is_some_and(|p| !p.contains('@'));
        if raw.is_empty()
            || raw.len() > MAX_URL
            || !raw.is_ascii()
            || !(raw.starts_with("https://") || raw.starts_with("http://"))
            || raw.chars().any(|c| c.is_control() || c.is_whitespace())
            || raw.contains(['\\', '#'])
            || (raw.contains('@') && !scoped)
        {
            return Err(invalid());
        }
        let uri: Uri = raw.parse().map_err(|_| invalid())?;
        let authority = uri.authority().ok_or_else(invalid)?;
        let host = uri.host().ok_or_else(invalid)?;
        if authority.as_str().contains('@') {
            return Err(invalid());
        }
        let port = match uri.port_u16() {
            Some(port) if port != 0 => port,
            None if authority.as_str() == host => 443,
            _ => return Err(invalid()),
        };
        if authority.as_str() != host && authority.as_str() != format!("{host}:{port}") {
            return Err(invalid());
        }
        if uri.scheme_str() == Some("http") {
            if host != "127.0.0.1" || uri.port_u16().is_none() {
                return Err(invalid());
            }
            return Ok(Self {
                host: host.into(),
                port,
                local: true,
            });
        }
        if uri.scheme_str() != Some("https") {
            return Err(invalid());
        }
        if let Ok(ip) = host.parse::<Ipv4Addr>() {
            if !public(ip) || host != ip.to_string() {
                return Err("Artifact HTTPS address is not public".into());
            }
        } else {
            // Require an unambiguous ASCII DNS name. Reject IPv6 literals and
            // alternate numeric IPv4 spellings rather than let curl reinterpret.
            let host = host.to_ascii_lowercase();
            let labels = host.split('.').collect::<Vec<_>>();
            if host.len() > 253
                || labels.len() < 2
                || labels
                    .last()
                    .is_none_or(|s| !s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic))
                || host.ends_with(".localhost")
                || host.ends_with(".local")
                || labels.iter().any(|s| {
                    s.is_empty()
                        || s.len() > 63
                        || s.starts_with('-')
                        || s.ends_with('-')
                        || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
            {
                return Err("Invalid artifact HTTPS DNS name".into());
            }
        }
        Ok(Self {
            host: host.into(),
            port,
            local: false,
        })
    }
    fn same_local(&self, explicit: Option<&str>) -> bool {
        self.local
            && explicit
                .and_then(|s| Self::parse(s).ok())
                .is_some_and(|t| t.local && t.port == self.port)
    }
}

pub(super) fn validate(raw: &str) -> Result<bool, String> {
    Target::parse(raw).map(|t| t.local)
}

fn addresses(raw: &[u8]) -> Result<BTreeSet<Ipv4Addr>, String> {
    let text = std::str::from_utf8(raw).map_err(|_| "Invalid artifact DNS reply")?;
    let mut result = BTreeSet::new();
    for line in text.lines() {
        let ip: Ipv4Addr = line
            .split_whitespace()
            .next()
            .ok_or("Invalid artifact DNS reply")?
            .parse()
            .map_err(|_| "Invalid artifact DNS address")?;
        if !public(ip) {
            return Err("Artifact DNS resolved to nonpublic address".into());
        }
        result.insert(ip);
        if result.len() > 32 {
            return Err("Artifact DNS exceeds address limit".into());
        }
    }
    if result.is_empty() {
        return Err("Artifact DNS has no public IPv4 address".into());
    }
    Ok(result)
}

fn resolve(target: &Target, deadline: Instant) -> Result<String, String> {
    let ips = if let Ok(ip) = target.host.parse::<Ipv4Addr>() {
        BTreeSet::from([ip])
    } else {
        let time = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_secs(8));
        if time < Duration::from_millis(1) {
            return Err("Artifact deadline exceeded".into());
        }
        let mut child = Command::new("/usr/bin/timeout")
            .env_clear()
            .args([
                "--kill-after=1s",
                &format!("{:.3}s", time.as_secs_f64()),
                "/usr/bin/getent",
                "ahostsv4",
                &target.host,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Artifact DNS helper unavailable")?;
        let mut raw = Vec::new();
        let read = child
            .stdout
            .take()
            .ok_or("Missing DNS output")
            .and_then(|pipe| {
                pipe.take((MAX_DNS + 1) as u64)
                    .read_to_end(&mut raw)
                    .map_err(|_| "Artifact DNS read failed")
            });
        if read.is_err() || raw.len() > MAX_DNS {
            // The bounded read closes the pipe. Let timeout reap its own
            // resolver child rather than killing the supervisor alone.
            let _ = child.wait();
            return Err("Artifact DNS exceeded bounds or failed".into());
        }
        if !child
            .wait()
            .map_err(|_| "Artifact DNS wait failed")?
            .success()
        {
            return Err("Artifact DNS resolution failed".into());
        }
        addresses(&raw)?
    };
    let list = ips
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    Ok(format!("{}:{}:{list}", target.host, target.port))
}

// Retain ownership until reaped, even on read/size/cancellation errors.
struct Running<'a> {
    child: Child,
    pid: &'a AtomicI32,
}
impl Drop for Running<'_> {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        self.pid.store(0, Ordering::Relaxed);
    }
}

enum Response {
    Complete(Vec<u8>),
    Redirect(String),
}

fn response(mut raw: Vec<u8>, limit: usize) -> Result<Response, String> {
    // curl emits its own JSON on a final line, after arbitrary binary body.
    // JSON escaping prevents response headers from forging status separators.
    let split = raw
        .iter()
        .rposition(|b| *b == b'\n')
        .ok_or("Missing downloader status")?;
    let meta = raw.get(split + 1..).ok_or("Missing downloader status")?;
    if meta.len() > MAX_TRAILER || split > limit {
        return Err("Artifact response exceeded bounds".into());
    }
    let doc: Value = serde_json::from_slice(meta).map_err(|_| "Invalid downloader status")?;
    match doc["http_code"].as_u64() {
        Some(200) => {
            raw.truncate(split);
            Ok(Response::Complete(raw))
        }
        Some(301 | 302 | 303 | 307 | 308) => {
            let next = doc["redirect_url"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= MAX_URL)
                .ok_or("Missing or oversized redirect destination")?;
            Ok(Response::Redirect(next.to_owned()))
        }
        _ => Err("Artifact download did not return HTTP 200".into()),
    }
}

fn transfer(
    url: &str,
    target: &Target,
    limit: usize,
    deadline: Instant,
    cancelled: &AtomicBool,
    child_pid: &AtomicI32,
    bytes_counter: &AtomicU64,
) -> Result<Response, String> {
    let pin = if target.local {
        None
    } else {
        Some(resolve(target, deadline)?)
    };
    let time = deadline.saturating_duration_since(Instant::now());
    if time < Duration::from_millis(1) || cancelled.load(Ordering::Relaxed) {
        return Err("Artifact cancelled or deadline exceeded".into());
    }
    let max_time = format!("{:.3}", time.as_secs_f64());
    let max_size = limit.to_string();
    let mut cmd = Command::new("/usr/bin/curl");
    cmd.env_clear().args([
        "-q",
        "--fail",
        "--silent",
        "--globoff",
        "--noproxy",
        "*",
        "--max-redirs",
        "0",
        "--proto",
        if target.local { "=http" } else { "=https" },
        "--ipv4",
        "--connect-timeout",
        "10",
        "--max-time",
        &max_time,
        "--max-filesize",
        &max_size,
        "--user-agent",
        "Veyl-installer",
        "--write-out",
        "\n%{json}",
    ]);
    if let Some(pin) = &pin {
        cmd.args(["--resolve", pin]);
    }
    let child = cmd
        .args(["--url", url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Failed to execute curl downloader")?;
    let pid = i32::try_from(child.id()).map_err(|_| "Invalid downloader process ID")?;
    child_pid.store(pid, Ordering::Relaxed);
    let mut run = Running {
        child,
        pid: child_pid,
    };
    let mut stdout = run.child.stdout.take().ok_or("Missing curl stdout")?;
    let bound = limit
        .checked_add(MAX_TRAILER + 1)
        .ok_or("Artifact size overflow")?;
    let mut out = Vec::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Operation cancelled".into());
        }
        let n = stdout.read(&mut buf).map_err(|_| "Download interrupted")?;
        if n == 0 {
            break;
        }
        if n > bound.saturating_sub(out.len()) {
            return Err("Artifact exceeded maximum allowed download size".into());
        }
        out.extend_from_slice(&buf[..n]);
        bytes_counter.fetch_add(n as u64, Ordering::Relaxed);
    }
    let status = run.child.wait().map_err(|_| "Downloader wait failed")?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("Operation cancelled".into());
    }
    if !status.success() {
        return Err("Artifact download failed".into());
    }
    response(out, limit)
}

pub(super) fn fetch(
    url: &str,
    explicit_local: Option<&str>,
    limit: usize,
    cancelled: &AtomicBool,
    child_pid: &AtomicI32,
    bytes_counter: &AtomicU64,
    _total_counter: &AtomicU64,
) -> Result<Vec<u8>, String> {
    let mut url = url.to_owned();
    let first = Target::parse(&url)?;
    if first.local && !first.same_local(explicit_local) {
        return Err("Loopback artifact origin was not explicitly selected".into());
    }
    let deadline = Instant::now() + Duration::from_secs(if first.local { 60 } else { 120 });
    for hop in 0..=MAX_REDIRECTS {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Operation cancelled".into());
        }
        let target = Target::parse(&url)?;
        // Local HTTP is a deliberately selected fixture/mirror origin only.
        // Neither remote metadata nor any redirect can introduce one.
        if target.local && (hop != 0 || !target.same_local(explicit_local)) {
            return Err("Loopback redirect or unapproved origin refused".into());
        }
        match transfer(
            &url,
            &target,
            limit,
            deadline,
            cancelled,
            child_pid,
            bytes_counter,
        )? {
            Response::Complete(bytes) => return Ok(bytes),
            Response::Redirect(next) if !target.local && hop < MAX_REDIRECTS => {
                let next_target = Target::parse(&next)?;
                if next_target.local {
                    return Err("HTTPS redirect to HTTP refused".into());
                }
                url = next;
            }
            Response::Redirect(_) => {
                return Err("Artifact redirect refused or limit exceeded".into());
            }
        }
    }
    Err("Artifact redirect limit exceeded".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn url_and_dns_fail_closed() {
        for raw in [
            "https://127.0.0.1:443/a",
            "https://localhost:443/a",
            "https://[::1]/a",
            "https://169.254.169.254/a",
            "https://100.100.100.200/a",
            "https://10.0.0.1/a",
            "https://192.168.0.1/a",
            "https://127.1/a",
            "https://2130706433/a",
            "https://0x7f000001/a",
            "https://127.0.0.0x1/a",
            "https://localhost./a",
            "https://a.local/a",
            "https://%31%32%37.0.0.1/a",
            "https://example.org:0/a",
            "https://example.org:/a",
            "https://example.org:bogus/a",
            "https://example.org/a#x",
            "https://example.org\\@evil.org/a",
            "https://user@example.org/a",
        ] {
            assert!(Target::parse(raw).is_err(), "{raw}");
        }
        assert!(Target::parse("https://registry.npmjs.org/@scope/pkg").is_ok());
        assert!(
            Target::parse("https://release-assets.githubusercontent.com/a?sig=abc%2Fdef").is_ok()
        );
        assert!(addresses(b"8.8.8.8 STREAM x\n127.0.0.1 STREAM x\n").is_err());
        assert!(addresses(b"169.254.169.254 STREAM x\n").is_err());
        assert_eq!(
            addresses(b"8.8.8.8 STREAM x\n8.8.8.8 DGRAM x\n")
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn explicit_local_origin_and_redirect_status() {
        let local = Target::parse("http://127.0.0.1:9001/a").unwrap();
        assert!(local.same_local(Some("http://127.0.0.1:9001/registry")));
        assert!(!local.same_local(None));
        assert!(!local.same_local(Some("http://127.0.0.1:9002")));
        assert!(!local.same_local(Some("https://example.org")));
        let raw = b"a\n200\n{\"http_code\":200,\"redirect_url\":null}".to_vec();
        assert!(matches!(response(raw,32).unwrap(),Response::Complete(b) if b==b"a\n200"));
        let raw = b"data\n{\"http_code\":302,\"redirect_url\":\"https://example.org/a\"}".to_vec();
        assert!(
            matches!(response(raw,32).unwrap(),Response::Redirect(u) if u=="https://example.org/a")
        );
        assert!(response(b"\n{\"http_code\":304}".to_vec(), 32).is_err());
        assert!(response(b"long\n{\"http_code\":200}".to_vec(), 1).is_err());
    }
}
