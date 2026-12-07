//! Pinned inert repository acquisition. No checkout, hooks, submodules,
//! smudge filters, package execution, or automatic authorization.
use super::{
    linux_inspect::portable,
    metadata,
    snapshot::{self, Snapshot},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    net::Ipv4Addr,
    path::Path,
    process::{Command, Stdio},
};
const MAX_ARCHIVE: usize = 24 * 1024 * 1024;
const MAX_PREVIEW: usize = 9 * 1024 * 1024;
const HOST: &str = "codeload.github.com";
fn lower_hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn github_repo(s: &str) -> Result<String, String> {
    let s = s.strip_prefix("https://github.com/").unwrap_or(s);
    let s = s.strip_suffix(".git").unwrap_or(s);
    let (owner, repo) = s
        .split_once('/')
        .ok_or("Expected GitHub owner/repo or HTTPS repository URL")?;
    let component = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !matches!(s, "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if !component(owner) || !component(repo) {
        return Err("Invalid GitHub repository identity".into());
    }
    Ok(s.to_ascii_lowercase())
}
fn local_repo(s: &str) -> bool {
    s.starts_with('/')
        && s.len() <= 768
        && s.len() > 1
        && !s.chars().any(char::is_control)
        && !s.contains('#')
        && s[1..]
            .split('/')
            .all(|n| !n.is_empty() && !matches!(n, "." | ".."))
}
fn folder_valid(s: &str) -> bool {
    s == "."
        || (!s.is_empty()
            && s.len() <= 1024
            && s.split('/').count() <= 12
            && s.split('/')
                .all(|n| portable(n) && !matches!(n, "." | "..")))
}
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Provenance {
    pub kind: String,
    pub repository: String,
    pub commit: String,
    pub archive_sha256: String,
    pub folder: String,
}
impl Provenance {
    pub fn validate(&self) -> bool {
        lower_hex(&self.commit, 40)
            && snapshot::valid_digest(&self.archive_sha256)
            && folder_valid(&self.folder)
            && match self.kind.as_str() {
                "github" => github_repo(&self.repository).is_ok_and(|s| s == self.repository),
                "git" => local_repo(&self.repository),
                _ => false,
            }
    }
    pub fn origin(&self) -> String {
        format!("{}:{}#{}", self.kind, self.repository, self.folder)
    }
}
#[derive(Clone, Debug)]
pub(super) struct Spec {
    kind: String,
    repo: String,
    commit: String,
}
impl Spec {
    pub fn new(kind: &str, repo: &str, commit: &str) -> Result<Self, String> {
        if !lower_hex(commit, 40) {
            return Err("Expected a full lowercase 40-character Git commit ID".into());
        }
        let repo = match kind {
            "github" => github_repo(repo)?,
            "git" if local_repo(repo) => repo.to_owned(),
            _ => return Err("Expected GitHub repository or absolute local Git checkout".into()),
        };
        Ok(Self {
            kind: kind.to_owned(),
            repo,
            commit: commit.to_owned(),
        })
    }
    pub fn provenance(&self, sha: &str, folder: &str) -> Result<Provenance, String> {
        let p = Provenance {
            kind: self.kind.clone(),
            repository: self.repo.clone(),
            commit: self.commit.clone(),
            archive_sha256: sha.to_owned(),
            folder: folder.to_owned(),
        };
        if !p.validate() {
            return Err("Invalid repository archive digest or selected folder".into());
        }
        Ok(p)
    }
    fn prefix(&self) -> String {
        if self.kind == "github" {
            format!(
                "{}-{}",
                self.repo.split('/').next_back().unwrap_or(""),
                self.commit
            )
        } else {
            "source".into()
        }
    }
    fn acquire(&self) -> Result<Vec<u8>, String> {
        if rustix::process::geteuid().is_root() {
            return Err("Use the local unprivileged operator identity".into());
        }
        if self.kind == "github" {
            download(self)
        } else {
            git_archive(self)
        }
    }
    pub fn inspect(&self) -> Result<serde_json::Value, String> {
        let archive = self.acquire()?;
        let sha = snapshot::digest(&archive);
        let manifests = archive_files(self, &archive, None)?;
        let mut skills = Vec::new();
        let mut rejected = Vec::new();
        let mut counts = BTreeMap::new();
        for (path, data) in manifests {
            match std::str::from_utf8(&data)
                .map_err(|_| "Manifest is not UTF-8")
                .and_then(metadata::parse)
            {
                Ok(meta) => {
                    *counts.entry(meta.name.clone()).or_insert(0usize) += 1;
                    let folder = path.strip_suffix("/SKILL.md").unwrap_or(".");
                    skills.push(serde_json::json!({"path":path,"folder":folder,"metadata":meta,"sha256":snapshot::digest(&data)}));
                }
                Err(reason) => rejected.push(serde_json::json!({"path":path,"reason":reason})),
            }
        }
        let duplicates: Vec<_> = counts
            .into_iter()
            .filter_map(|(n, c)| (c > 1).then_some(n))
            .collect();
        Ok(
            serde_json::json!({"kind":self.kind,"repository":self.repo,"commit":self.commit,"archive_sha256":sha,
            "read_only":true,"approved":false,"skills":skills,"rejected":rejected,"duplicate_names":duplicates,
            "note":"Review selected folder with exact archive digest. Archive integrity is not publisher attestation."}),
        )
    }
    pub fn snapshot(&self, sha: &str, folder: &str) -> Result<Snapshot, String> {
        let provenance = self.provenance(sha, folder)?;
        let archive = self.acquire()?;
        if snapshot::digest(&archive) != sha {
            return Err("Repository archive differs from reviewed SHA-256; inspect again".into());
        }
        Snapshot::from_repository(provenance, archive_files(self, &archive, Some(folder))?)
    }
}
fn bounded(mut command: Command, input: Option<&[u8]>, limit: usize) -> Result<Vec<u8>, String> {
    command
        .env_clear()
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|_| "Repository helper unavailable")?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or("Repository helper stdout unavailable")?;
    let stdin = child.stdin.take();
    std::thread::scope(|scope| {
        let writer = scope.spawn(move || {
            if let (Some(mut pipe), Some(bytes)) = (stdin, input) {
                pipe.write_all(bytes).is_ok()
            } else {
                true
            }
        });
        let mut data = Vec::new();
        let read = (&mut stdout).take(limit as u64 + 1).read_to_end(&mut data);
        // Closing the read end causes the bounded helper to stop writing.
        // Retain timeout as process-group watchdog rather than killing it.
        drop(stdout);
        let status = child.wait().map_err(|_| "Repository helper wait failed")?;
        let written = writer
            .join()
            .map_err(|_| "Repository helper input failed")?;
        if read.is_err() || data.len() > limit || !status.success() || !written {
            return Err(
                "Repository helper failed, exceeded bounds, or rejected unsafe archive".into(),
            );
        }
        Ok(data)
    })
}
fn timed(seconds: &str, program: &str) -> Command {
    let mut cmd = Command::new("/usr/bin/timeout");
    cmd.args(["--kill-after=2s", seconds, program]);
    cmd
}
fn public_ipv4(a: Ipv4Addr) -> bool {
    let [x, y, z, _] = a.octets();
    !matches!(x, 0 | 10 | 127 | 224..=255)
        && !(x == 100 && (64..=127).contains(&y))
        && !(x == 169 && y == 254)
        && !(x == 172 && (16..=31).contains(&y))
        && !(x == 192 && (y == 168 || y == 0 || y == 88))
        && !(x == 198 && (y == 18 || y == 19 || y == 51 && z == 100))
        && !(x == 203 && y == 0 && z == 113)
}
fn download(spec: &Spec) -> Result<Vec<u8>, String> {
    // Fixed host, no proxies, redirects or user config; pin public IPv4.
    let mut resolve = timed("8s", "/usr/bin/getent");
    resolve.args(["ahostsv4", HOST]);
    let raw = bounded(resolve, None, 8192)?;
    let text = std::str::from_utf8(&raw).map_err(|_| "Invalid GitHub DNS reply")?;
    let mut addrs = BTreeSet::new();
    for line in text.lines() {
        let ip: Ipv4Addr = line
            .split_whitespace()
            .next()
            .ok_or("Invalid GitHub DNS reply")?
            .parse()
            .map_err(|_| "Invalid GitHub DNS address")?;
        if !public_ipv4(ip) {
            return Err("GitHub DNS resolved to a nonpublic address".into());
        }
        addrs.insert(ip);
    }
    let ip = addrs.first().ok_or("GitHub has no public IPv4 address")?;
    let address = format!("{HOST}:443:{ip}");
    let url = format!("https://{HOST}/{}/zip/{}", spec.repo, spec.commit);
    let max = MAX_ARCHIVE.to_string();
    let mut cmd = timed("60s", "/usr/bin/curl");
    cmd.args([
        "-q",
        "--fail",
        "--silent",
        "--show-error",
        "--globoff",
        "--noproxy",
        "*",
        "--proto",
        "=https",
        "--max-redirs",
        "0",
        "--ipv4",
        "--connect-timeout",
        "10",
        "--max-time",
        "50",
        "--max-filesize",
        &max,
        "--resolve",
        &address,
        "--user-agent",
        "Veyl-extension-inspector",
        "--write-out",
        "\n%{http_code}",
        "--url",
        &url,
    ]);
    let mut data = bounded(cmd, None, MAX_ARCHIVE + 4)?;
    if !data.ends_with(b"\n200") {
        return Err("GitHub archive did not return HTTP 200; redirects refused".into());
    }
    data.truncate(data.len() - 4);
    Ok(data)
}
fn git_archive(spec: &Spec) -> Result<Vec<u8>, String> {
    // Mount only the selected Git directory; no user home or network.
    let root = mcp_gateway::security::linux_fs::open_absolute_dir(Path::new(&spec.repo))
        .map_err(|_| "Unsafe local checkout")?;
    let git = mcp_gateway::security::linux_fs::open_beneath_dir(&root, Path::new(".git"))
        .map_err(|_| "Expected normal checkout with real .git directory")?;
    let st = rustix::fs::fstat(&git).map_err(|_| "Git directory unavailable")?;
    if !super::linux_inspect::trusted(&st) {
        return Err("Git directory must be operator-owned".into());
    }
    let git_path = format!("{}/.git", spec.repo);
    let mut cmd = timed("40s", "/usr/bin/bwrap");
    cmd.args([
        "--unshare-all",
        "--die-with-parent",
        "--new-session",
        "--cap-drop",
        "ALL",
        "--ro-bind",
        "/usr",
        "/usr",
        "--symlink",
        "usr/bin",
        "/bin",
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib",
        "/lib64",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
        "--ro-bind",
        &git_path,
        "/repo",
        "--chdir",
        "/tmp",
        "--clearenv",
        "--setenv",
        "HOME",
        "/tmp",
        "--setenv",
        "PATH",
        "/usr/bin",
        "--setenv",
        "GIT_CONFIG_NOSYSTEM",
        "1",
        "--setenv",
        "GIT_CONFIG_GLOBAL",
        "/dev/null",
        "--setenv",
        "GIT_NO_LAZY_FETCH",
        "1",
        "--setenv",
        "GIT_TERMINAL_PROMPT",
        "0",
        "--setenv",
        "GIT_OPTIONAL_LOCKS",
        "0",
        "--setenv",
        "GIT_NO_REPLACE_OBJECTS",
        "1",
        "--",
        "/usr/bin/git",
        "--git-dir=/repo",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "protocol.allow=never",
        "archive",
        "--format=zip",
        "--prefix=source/",
        &spec.commit,
    ]);
    let bytes = bounded(cmd, None, MAX_ARCHIVE)?;
    let named = mcp_gateway::security::linux_fs::open_absolute_dir(Path::new(&git_path))
        .map_err(|_| "Git directory changed")?;
    if !super::linux_inspect::stable(
        &st,
        &rustix::fs::fstat(&named).map_err(|_| "Git directory changed")?,
    ) {
        return Err("Git directory changed during archive".into());
    }
    Ok(bytes)
}

// Existing marketplace uses isolated Python zipfile. Never extract archive
// paths to disk or run archive code. Rust validates framed selected bytes.
const ZIP_HELPER: &str = r#"
import io, re, resource, stat, struct, sys, zipfile
resource.setrlimit(resource.RLIMIT_AS,(256*1024*1024,256*1024*1024))
resource.setrlimit(resource.RLIMIT_CPU,(15,15))
prefix, kind, commit, selected = sys.argv[1:]
raw=sys.stdin.buffer.read(24*1024*1024+1)
if len(raw)>24*1024*1024: raise ValueError("archive limit")
def portable(n):
    stem=n.split('.')[0].upper()
    return (0<len(n)<=255 and re.fullmatch(r'[A-Za-z0-9_. -]+',n) and not n.endswith(('.', ' '))
        and n not in ('.','..') and stem not in ('CON','PRN','AUX','NUL')
        and not re.fullmatch(r'(COM|LPT)[0-9]',stem))
with zipfile.ZipFile(io.BytesIO(raw),'r') as z:
    if kind=='git' and z.comment!=commit.encode('ascii'): raise ValueError("not exact commit archive")
    infos=z.infolist()
    if not infos or len(infos)>8192: raise ValueError("entry limit")
    seen=set(); paths={}; types={}; total=0; name_bytes=0; chosen=[]
    for info in infos:
        n=info.orig_filename
        if n!=info.filename or len(n)>1100 or '\\' in n or n.startswith('/'): raise ValueError("unsafe member")
        isdir=info.is_dir()
        parts=n.removesuffix('/').split('/')
        if len(parts)>32 or not all(portable(p) for p in parts) or parts[0].lower()!=prefix.lower(): raise ValueError("unsafe archive path")
        if n in seen: raise ValueError("duplicate entry")
        seen.add(n)
        name_bytes+=len(n)
        if name_bytes>2*1024*1024: raise ValueError("archive name budget")
        for i in range(1,len(parts)+1):
            p='/'.join(parts[:i]); key=p.lower(); prev=paths.setdefault(key,p)
            if prev!=p: raise ValueError("case collision")
            if len(paths)>32768: raise ValueError("archive path count")
            typ='dir' if i<len(parts) or isdir else 'file'
            prior=types.setdefault(key,typ)
            if prior!=typ: raise ValueError("file/directory collision")
        mode=(info.external_attr>>16)&0xffff
        typ=stat.S_IFMT(mode)
        if mode&0o7000 or typ not in (0,stat.S_IFDIR if isdir else stat.S_IFREG):
            raise ValueError("unsafe mode or type")
        if info.flag_bits&1 or info.compress_type not in (zipfile.ZIP_STORED,zipfile.ZIP_DEFLATED): raise ValueError("unsupported zip encoding")
        if isdir:
            if info.file_size: raise ValueError("directory payload")
            continue
        if len(parts)<2 or info.file_size>16*1024*1024 or info.file_size>max(65536,info.compress_size*256): raise ValueError("expansion limit")
        total+=info.file_size
        if total>64*1024*1024: raise ValueError("archive payload limit")
        rel='/'.join(parts[1:])
        if selected=='':
            if parts[-1]=='SKILL.md': chosen.append((rel,info))
        elif selected=='.' or rel.startswith(selected+'/'):
            path=rel if selected=='.' else rel[len(selected)+1:]
            if any(p.startswith('.') for p in path.split('/')): raise ValueError("hidden selected resource")
            if path.lower().endswith('/skill.md') or path.lower()=='skill.md' and path!='SKILL.md': raise ValueError("nested skill")
            chosen.append((path,info))
    if len(chosen)>128 or sum(i.file_size for _,i in chosen)>(8 if selected=='' else 4)*1024*1024: raise ValueError("selection limit")
    for path,info in sorted(chosen):
        if info.file_size>65536: raise ValueError("file limit")
        with z.open(info) as member: data=member.read(65537)
        if len(data)!=info.file_size: raise ValueError("size mismatch")
        name=path.encode('ascii')
        sys.stdout.buffer.write(struct.pack('<II',len(name),len(data))+name+data)
"#;
fn archive_files(
    spec: &Spec,
    archive: &[u8],
    folder: Option<&str>,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut cmd = timed("30s", "/usr/bin/python3");
    cmd.args([
        "-I",
        "-S",
        "-c",
        ZIP_HELPER,
        &spec.prefix(),
        &spec.kind,
        &spec.commit,
        folder.unwrap_or(""),
    ]);
    let data = bounded(cmd, Some(archive), MAX_PREVIEW)?;
    let mut pos = 0usize;
    let mut files = BTreeMap::new();
    while pos < data.len() {
        let header = data.get(pos..pos + 8).ok_or("Truncated archive frame")?;
        let n = u32::from_le_bytes(header[..4].try_into().map_err(|_| "Bad frame")?) as usize;
        let size = u32::from_le_bytes(header[4..].try_into().map_err(|_| "Bad frame")?) as usize;
        pos += 8;
        if n == 0 || n > 1024 || size > 65536 || files.len() >= 128 {
            return Err("Archive frame exceeds bounds".into());
        }
        let name = std::str::from_utf8(data.get(pos..pos + n).ok_or("Truncated archive path")?)
            .map_err(|_| "Invalid archive path")?;
        if !name.split('/').all(portable) || name.split('/').any(|p| matches!(p, "." | "..")) {
            return Err("Unsafe archive path".into());
        }
        if folder.is_some() && !snapshot::resource_path(name) {
            return Err("Unsafe resource path".into());
        }
        pos += n;
        let payload = data
            .get(pos..pos + size)
            .ok_or("Truncated archive data")?
            .to_vec();
        pos += size;
        if files.insert(name.to_owned(), payload).is_some() {
            return Err("Duplicate archive frame".into());
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_and_ssrf_rules() {
        assert_eq!(
            github_repo("https://github.com/Owner/Repo.git").unwrap(),
            "owner/repo"
        );
        for s in [
            "https://evil.test/a/b",
            "github.com/a/b",
            "a/../b",
            "a/b?query",
            "a/b#x",
            "a/b@host",
            "a//b",
            "a/b/",
        ] {
            assert!(github_repo(s).is_err(), "{s}")
        }
        for s in [
            "0.0.0.0",
            "10.0.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.0.1",
            "100.64.0.1",
            "198.18.0.1",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.1.2.3",
            "255.255.255.255",
        ] {
            assert!(!public_ipv4(s.parse().unwrap()), "{s}")
        }
        assert!(public_ipv4("140.82.112.9".parse().unwrap()));
        assert!(Spec::new("github", "a/b", "main").is_err());
    }
    #[test]
    fn malicious_archive_paths_are_rejected() {
        for name in [
            "source/../escape",
            "source/CON.txt",
            "source/skill\\\\name",
            "source/.git/../../escape",
        ] {
            let mut cmd = timed("5s", "/usr/bin/python3");
            cmd.args(["-I","-S","-c","import io,sys,zipfile; b=io.BytesIO(); z=zipfile.ZipFile(b,'w'); z.writestr(sys.argv[1],'x'); z.comment=b'a'*40; z.close(); sys.stdout.buffer.write(b.getvalue())",name]);
            let zip = bounded(cmd, None, 4096).unwrap();
            let spec = Spec::new("git", "/tmp/fixture", &"a".repeat(40)).unwrap();
            assert!(archive_files(&spec, &zip, None).is_err(), "{name}");
        }
    }

    #[test]
    fn archive_limits_types_and_provenance() {
        const FIXTURE: &str = r#"
import io,stat,sys,warnings,zipfile
warnings.simplefilter('ignore')
case=sys.argv[1]
b=io.BytesIO()
with zipfile.ZipFile(b,'w',compression=zipfile.ZIP_DEFLATED) as z:
    z.comment=(b'b' if case=='commit' else b'a')*40
    z.writestr('source/demo/SKILL.md','---\nname: demo\ndescription: test\n---\nbody\n')
    if case=='symlink' or case=='device' or case=='setuid':
        i=zipfile.ZipInfo('source/demo/escape')
        i.create_system=3
        i.external_attr=({'symlink':stat.S_IFLNK|0o777,'device':stat.S_IFCHR|0o600,'setuid':stat.S_IFREG|0o4755}[case])<<16
        z.writestr(i,'/etc/passwd')
    elif case=='duplicate': z.writestr('source/demo/SKILL.md','second')
    elif case=='collision': z.writestr('source/Demo/other.md','other')
    elif case=='ancestor': z.writestr('source/demo','file')
    elif case=='bomb': z.writestr('source/bomb',b'x'*1024*1024)
    elif case=='selected-hidden': z.writestr('source/demo/.env','private')
    elif case=='nested': z.writestr('source/demo/nested/SKILL.md','nested')
    elif case=='valid': z.writestr('source/demo/ref.md','reference')
sys.stdout.buffer.write(b.getvalue())
"#;
        let spec = Spec::new("git", "/tmp/fixture", &"a".repeat(40)).unwrap();
        for case in [
            "symlink",
            "device",
            "setuid",
            "duplicate",
            "collision",
            "ancestor",
            "bomb",
            "commit",
            "selected-hidden",
            "nested",
            "valid",
        ] {
            let mut cmd = timed("5s", "/usr/bin/python3");
            cmd.args(["-I", "-S", "-c", FIXTURE, case]);
            let zip = bounded(cmd, None, 2 * 1024 * 1024).unwrap();
            let result = archive_files(&spec, &zip, Some("demo"));
            if case == "valid" {
                let files = result.unwrap();
                assert_eq!(files["ref.md"], b"reference");
                let provenance = spec.provenance(&snapshot::digest(&zip), "demo").unwrap();
                let snap = Snapshot::from_repository(provenance.clone(), files).unwrap();
                assert_eq!(snap.receipt.format, 2);
                assert_eq!(snap.receipt.provenance, Some(provenance));
                assert!(snap.receipt.validate().is_ok());
            } else {
                assert!(result.is_err(), "{case}")
            }
        }
    }
}
