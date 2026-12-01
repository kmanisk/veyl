//! Explicitly granted CoS-compatible read/find surface. No write authority.
use std::{
    collections::{BTreeSet, VecDeque},
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use mcp_gateway::core::tools::Tool;
use mcp_gateway::security::linux_fs::{open_absolute_dir, open_beneath_dir, reopen_regular};
use rustix::{fd::OwnedFd, fs::{self, Dir, FileType, Mode, OFlags, ResolveFlags, Stat}};
use serde_json::{Map, Value, json};
use super::filesystem::{MutationRoot, birth_time, same_inode, same_snapshot};

const MAX_READ: usize = 512 * 1024;
const DEFAULT_READ: usize = 256 * 1024;
const COUNT_LIMIT: u64 = 4 * 1024 * 1024;
const SCAN_LIMIT: u64 = 32 * 1024 * 1024;
const LINE_LIMIT: usize = 2 * 1024 * 1024;
const SEARCH_LIMIT: u64 = 2 * 1024 * 1024;
const IMAGE_LIMIT: usize = 12 * 1024 * 1024;
const ROOT: &str = "/workspace";
const EXCLUDES: &[&str] = &[
    "node_modules",".git",".svn",".hg","dist","build","out","target",".next",".nuxt",
    ".gradle",".gradle-user",".idea",".vs",".vscode","__pycache__",".venv","venv",
    "coverage",".cache",".turbo",".go-build-cache",".go-module-cache",".go-tools",
    ".gopath",".tmp",".tmp-go-cache",".tmp-go-path",".android",".bun",".claude",
    ".claude-*",".codex",".cursor",".gemini",".npm",".pnpm-store",".yarn",
    "release","release-*","appdata",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Error {
    Arguments(&'static str),
    Disabled(&'static str),
    Path,
    PathSyntax(&'static str),
    NativePath,
    Missing,
    Changed,
    Binary,
    LongLine,
    LongBudget(usize, usize),
    Budget,
    Io,
    Regex,
    RegexUnavailable,
    ImageInvalid,
    ImageTooLarge(u64),
    ImageCap,
    ImageAggregate,
}
impl Error {
    fn text(self) -> String {
        match self {
            Self::Arguments(reason) => format!("INVALID_ARGUMENTS: {reason}"),
            Self::Disabled(reason) => format!("TOOL_DISABLED: {reason}"),
            Self::Path => "PATH_DENIED: path is outside the approved workspace or is an unsafe alias".into(),
            Self::PathSyntax(reason)=>reason.into(),
            Self::NativePath=>"Native path is not inside an approved folder. Approved roots: /workspace".into(),
            Self::Missing => "Not found: requested path".into(),
            Self::Changed => "File or workspace changed during read".into(),
            Self::Binary => "Binary file, so its bytes are not returned. Use exec_command if you need to inspect or convert it.".into(),
            Self::LongLine => "A line exceeds the safe decoded-line limit (2.0 MB). Narrow or transform the file before reading it.".into(),
            Self::LongBudget(line, cap) => format!("Line {line} is larger than max_bytes={cap}. Increase max_bytes (up to {MAX_READ}) or use exec_command to transform it."),
            Self::Budget => "Read scan budget exceeded; narrow the range".into(),
            Self::Io => "Cannot safely inspect requested path".into(),
            Self::Regex => "ripgrep search failed (exit 2)".into(),
            Self::RegexUnavailable => "Regex content search requires the bundled ripgrep runtime.".into(),
            Self::ImageInvalid=>"unable to process image: invalid or unsupported image data".into(),
            Self::ImageTooLarge(size)=>format!("image is too large to return ({}; limit {})",format_bytes(size),format_bytes(super::image_view::ORIGINAL_INPUT_LIMIT as u64)),
            Self::ImageCap=>"Read image output cap reached; read remaining images in another call or use view_image.".into(),
            Self::ImageAggregate=>"Read image output cap reached (12.0 MB base64 per call); read remaining images in another call or use view_image.".into(),
        }
    }
    fn result(self) -> Value {
        json!({"content":[{"type":"text","text":self.text()}],"isError":true})
    }
    fn path_text(self,raw:&str)->String {
        if self==Self::NativePath {
            format!("Native path \"{}\" is not inside an approved folder. Approved roots: /workspace",raw.trim())
        }else{self.text()}
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Permissions {
    pub read: bool,
    pub browse: bool,
    pub metadata: bool,
    pub image: bool,
}

struct Scope<'a, F> {
    root: &'a MutationRoot,
    allowed: F,
    deadline: Instant,
}
impl<F: Fn(&Path) -> bool> Scope<'_, F> {
    fn check_root(&self) -> Result<(), Error> {
        let current = open_absolute_dir(self.root.path()).map_err(|_| Error::Changed)?;
        let current = fs::fstat(current).map_err(|_| Error::Changed)?;
        let prior = fs::fstat(self.root.directory()).map_err(|_| Error::Changed)?;
        if !same_inode(&current, &prior) || !(self.allowed)(self.root.path()) {
            return Err(Error::Changed);
        }
        Ok(())
    }

    fn relative(&self, raw: &str) -> Result<PathBuf, Error> {
        if raw.contains('\0') {return Err(Error::PathSyntax("Path contains a null byte"));}
        if raw.encode_utf16().count()>4096 {return Err(Error::PathSyntax("Path is too long"));}
        let mut segments=raw.split('/').filter(|s|!s.is_empty()).peekable();
        if segments.peek().is_none(){return Err(Error::PathSyntax("Path is empty. Use an approved virtual root such as /<root>/file.txt."));}
        for segment in segments {
            if segment=="." {return Err(Error::PathSyntax("Path contains an empty segment"));}
            if segment==".." {return Err(Error::PathSyntax("Path traversal (\"..\") is not allowed"));}
            if segment.chars().any(char::is_control) {return Err(Error::PathSyntax("Path contains a control character"));}
            if segment.encode_utf16().count()>255 {return Err(Error::PathSyntax("Path segment is too long"));}
        }
        // Native absolute spellings copied from command output are trimmed;
        // a virtual /workspace spelling retains literal filename spaces.
        let native=raw.trim().starts_with('/')&&!raw.trim().split('/').find(|s|!s.is_empty()).is_some_and(|s|s.eq_ignore_ascii_case("workspace"));
        let path = Path::new(if native{raw.trim()}else{raw});
        let rel = if path.is_absolute() {
            if let Ok(rel)=path.strip_prefix(self.root.path()) { rel }
            else {
                let mut parts=path.components();
                let _=parts.next();
                match parts.next() {
                    Some(Component::Normal(name)) if name.to_str().is_some_and(|s|s.eq_ignore_ascii_case("workspace")) => parts.as_path(),
                    _=>return Err(Error::NativePath),
                }
            }
        } else { path };
        let mut result = PathBuf::new();
        for c in rel.components() {
            match c {
                Component::Normal(part) => result.push(part),
                Component::CurDir => {},
                _ => return Err(Error::Path),
            }
        }
        if !(self.allowed)(&self.root.path().join(&result)) { return Err(Error::Path); }
        Ok(result)
    }

    fn open(&self, path: &Path) -> Result<(OwnedFd, Stat), Error> {
        if !(self.allowed)(&self.root.path().join(path)) { return Err(Error::Path); }
        let relative = if path.as_os_str().is_empty() { Path::new(".") } else { path };
        let handle = fs::openat2(self.root.directory(), relative,
            OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS | ResolveFlags::NO_XDEV)
            .map_err(|e| if e == rustix::io::Errno::NOENT { Error::Missing } else { Error::Path })?;
        let stat = fs::fstat(&handle).map_err(|_| Error::Io)?;
        let ty = FileType::from_raw_mode(stat.st_mode);
        if self.root.is_protected(&stat) || ty == FileType::Symlink
            || (ty == FileType::RegularFile && stat.st_nlink != 1)
            || !matches!(ty,FileType::RegularFile|FileType::Directory) {
            return Err(Error::Path);
        }
        Ok((handle, stat))
    }

    fn dir(&self, path: &Path) -> Result<OwnedFd, Error> {
        let (handle, before) = self.open(path)?;
        if FileType::from_raw_mode(before.st_mode) != FileType::Directory { return Err(Error::Path); }
        let dir = open_beneath_dir(self.root.directory(), path).map_err(|_| Error::Path)?;
        if !same_inode(&before, &fs::fstat(&dir).map_err(|_| Error::Io)?)
            || !same_inode(&before,&fs::fstat(handle).map_err(|_| Error::Io)?) { return Err(Error::Changed); }
        Ok(dir)
    }

    fn verify(&self, path: &Path, file: &File, before: &Stat) -> Result<(), Error> {
        let after = fs::fstat(file).map_err(|_| Error::Io)?;
        let (_, current) = self.open(path)?;
        if after.st_nlink != 1 || !same_snapshot(before, &after) || !same_snapshot(before,&current) {
            return Err(Error::Changed);
        }
        Ok(())
    }
}

fn display(path: &Path) -> String {
    if path.as_os_str().is_empty() { ROOT.into() } else { format!("{ROOT}/{}",path.display()) }
}
fn field<'a>(obj: &'a Map<String,Value>, key: &str, min: usize, max: usize) -> Result<Option<&'a str>, Error> {
    obj.get(key).map(|v| v.as_str().filter(|s| (min..=max).contains(&s.encode_utf16().count()))
        .ok_or(Error::Arguments("Invalid string field"))).transpose()
}
fn number(obj: &Map<String,Value>, key: &str, max: u64) -> Result<Option<usize>,Error> {
    obj.get(key).map(|v|v.as_u64().filter(|n|(1..=max).contains(n)).map(|n|n as usize)
        .or_else(||v.as_f64().filter(|n|n.is_finite() && n.fract()==0.0 && *n>=1.0 && *n<=max as f64).map(|n|n as usize))
        .ok_or(Error::Arguments("Integer field outside allowed bounds"))).transpose()
}
fn boolean(obj: &Map<String,Value>, key: &str) -> Result<bool,Error> {
    obj.get(key).map_or(Ok(false),|v|v.as_bool().ok_or(Error::Arguments("Expected boolean field")))
}
fn object<'a>(args: Option<&'a Value>, keys: &[&str]) -> Result<&'a Map<String,Value>,Error> {
    let obj = args.and_then(Value::as_object).ok_or(Error::Arguments("Expected an arguments object"))?;
    if obj.keys().any(|k|!keys.contains(&k.as_str())) {return Err(Error::Arguments("Unknown argument field"));}
    Ok(obj)
}
fn range(raw: &str) -> (&str, Option<(usize,Option<usize>)>) {
    let Some((path, suffix)) = raw.rsplit_once(':') else {return (raw,None)};
    if path.is_empty() || path.ends_with(['/','\\',':']) {return (raw,None);}
    let parse = |s: &str| if !s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse::<usize>().ok().filter(|n|*n>0)
    } else {None};
    let (start,end) = if let Some((a,b))=suffix.split_once('-') {
        let (Some(start),Some(end))=(parse(a),parse(b)) else {return (raw,None)};
        if end<start {return (raw,None);}
        (start,Some(end))
    } else {let Some(start)=parse(suffix) else {return (raw,None)};(start,None)};
    (path,Some((start,end)))
}
fn format_bytes(n: u64) -> String {
    if n<1024 {format!("{n} B")}
    else if n<1024*1024 && ((n as f64/1024.0)*10.0).round()<10240.0 {format!("{:.1} KB",n as f64/1024.0)}
    else if n<1024*1024*1024 && ((n as f64/(1024.0*1024.0))*10.0).round()<10240.0 {format!("{:.1} MB",n as f64/(1024.0*1024.0))}
    else {format!("{:.2} GB",n as f64/(1024.0*1024.0*1024.0))}
}
fn timestamp(seconds: i64, nanos: i64) -> String {
    jiff::Timestamp::new(seconds,nanos as i32).map(|t|format!("{t:.3}")).unwrap_or_else(|_|"unknown".into())
}
fn metadata(path: &Path, stat: &Stat, birth: [i64;2], binary: Option<bool>, lines: Option<usize>) -> String {
    let mut out=format!("--- {} ---\npath: {}\ntype: file\nsize: {}\nmodified: {}\ncreated: {}",
        display(path),display(path),format_bytes(stat.st_size.max(0) as u64),
        timestamp(stat.st_mtime,stat.st_mtime_nsec as i64),timestamp(birth[0],birth[1]));
    if let Some(binary)=binary {out.push_str(&format!("\nbinary: {binary}"));}
    if let Some(lines)=lines {out.push_str(&format!("\nlines: {lines}"));}
    out
}

fn metadata_scan(file:&File,size:u64,deadline:Instant)->Result<(bool,Option<usize>),Error> {
    let mut source=file.take(COUNT_LIMIT+1);
    let mut buf=[0u8;8192];
    let mut seen=0u64;
    let mut lines=0usize;
    let mut final_lf=true;
    loop {
        if Instant::now()>=deadline {return Err(Error::Budget);}
        let n=source.read(&mut buf).map_err(|_|Error::Io)?;
        if n==0 {break;}
        let bytes=&buf[..n];
        if seen==0 {
            let bom=bytes.starts_with(&[0xff,0xfe])||bytes.starts_with(&[0xfe,0xff])||bytes.starts_with(&[0xef,0xbb,0xbf]);
            let bad=bytes.iter().filter(|&&b|(b<32&&!matches!(b,9|10|13))||b==127).count();
            if !bom && (bytes.contains(&0)||bad*10>n*3) {return Ok((true,None));}
            if size>COUNT_LIMIT {return Ok((false,None));}
        }
        seen+=n as u64;
        if seen>COUNT_LIMIT {return Err(Error::Changed);}
        lines+=bytes.iter().filter(|&&b|b==b'\n').count();
        final_lf=bytes.last()==Some(&b'\n');
    }
    Ok((false,Some(lines+usize::from(seen!=0&&!final_lf))))
}

#[derive(Clone,Copy)]
enum Encoding { Utf8, Utf16Le, Utf16Be }
struct Lines<'a> {
    reader: BufReader<std::io::Take<&'a File>>,
    encoding: Encoding,
    raw: Vec<u8>,
    words: Vec<u16>,
    consumed: u64,
    limit: u64,
}
impl<'a> Lines<'a> {
    fn new(file: &'a File, limit: u64) -> Result<Self,Error> {
        let mut reader=BufReader::with_capacity(8192,file.take(limit+1));
        let head=reader.fill_buf().map_err(|_|Error::Io)?;
        let (encoding, skip)=if head.starts_with(&[0xff,0xfe]) {(Encoding::Utf16Le,2)}
        else if head.starts_with(&[0xfe,0xff]) {(Encoding::Utf16Be,2)}
        else if head.starts_with(&[0xef,0xbb,0xbf]) {(Encoding::Utf8,3)}
        else {
            let bad=head.iter().filter(|&&b| (b<32 && !matches!(b,9|10|13))||b==127).count();
            if head.contains(&0) || bad.saturating_mul(10)>head.len().saturating_mul(3) {return Err(Error::Binary);}
            (Encoding::Utf8,0)
        };
        reader.consume(skip);
        Ok(Self{reader,encoding,raw:Vec::new(),words:Vec::new(),consumed:skip as u64,limit})
    }
    fn next(&mut self, text: &mut String) -> Result<bool,Error> {
        self.raw.clear();
        self.words.clear();
        text.clear();
        match self.encoding {
            Encoding::Utf8 => {
                let count=self.reader.by_ref().take((LINE_LIMIT+2) as u64).read_until(b'\n',&mut self.raw).map_err(|_|Error::Io)?;
                if count==0 {return Ok(false);}
                self.consumed+=count as u64;
                if self.consumed>self.limit {return Err(Error::Budget);}
                if self.raw.last()==Some(&b'\n') {self.raw.pop();}
                if self.raw.last()==Some(&b'\r') {self.raw.pop();}
                if self.raw.len()>LINE_LIMIT {return Err(Error::LongLine);}
                if self.raw.contains(&0) {return Err(Error::Binary);}
                text.push_str(std::str::from_utf8(&self.raw).map_err(|_|Error::Binary)?);
            }
            Encoding::Utf16Le | Encoding::Utf16Be => {
                let mut saw=false;
                loop {
                    let mut bytes=[0u8;2];
                    if self.reader.read(&mut bytes[..1]).map_err(|_|Error::Io)?==0 {break;}
                    self.reader.read_exact(&mut bytes[1..]).map_err(|_|Error::Binary)?;
                    self.consumed+=2;
                    if self.consumed>self.limit {return Err(Error::Budget);}
                    saw=true;
                    let word=match self.encoding {Encoding::Utf16Le=>u16::from_le_bytes(bytes),_=>u16::from_be_bytes(bytes)};
                    if word==10 {break;}
                    if word==0 {return Err(Error::Binary);}
                    if self.words.len()>=LINE_LIMIT {return Err(Error::LongLine);}
                    self.words.push(word);
                }
                if !saw {return Ok(false);}
                if self.words.last()==Some(&13) {self.words.pop();}
                for ch in char::decode_utf16(self.words.iter().copied()) {
                    text.push(ch.map_err(|_|Error::Binary)?);
                    if text.len()>LINE_LIMIT {return Err(Error::LongLine);}
                }
            }
        }
        Ok(true)
    }
}
struct Page {
    body: String,
    last: usize,
    total: Option<usize>,
    truncated: bool,
    more: bool,
}
fn page(file: &File, size: u64, first: usize, end: Option<usize>, cap: usize, deadline: Instant) -> Result<Page,Error> {
    if end.is_some_and(|n|n<first) {return Err(Error::Arguments("endLine must be greater than or equal to startLine"));}
    let mut lines=Lines::new(file,SCAN_LIMIT)?;
    let mut text=String::new();
    let mut body=String::new();
    let mut n=0;
    let mut last=first-1;
    let mut raw=0;
    let mut truncated=false;
    let mut more=false;
    let mut eof=false;
    loop {
        if Instant::now()>=deadline {return Err(Error::Budget);}
        if !lines.next(&mut text)? {eof=true;break;}
        n+=1;
        if n<first {continue;}
        if end.is_some_and(|end|n>end) {more=true;}
        else if !truncated {
            let cost=text.len()+1;
            let row=format!("{n}\t{text}");
            if raw+cost>cap || (!body.is_empty() && body.len()+1+row.len()>cap) {
                if last<first {return Err(Error::LongBudget(n,cap));}
                truncated=true;
                more=true;
            } else {
                if !body.is_empty() {body.push('\n');}
                body.push_str(&row);
                raw+=cost;
                last=n;
            }
        }
        if more && size>COUNT_LIMIT {break;}
    }
    Ok(Page{body,last,total:eof.then_some(n),truncated,more})
}

fn is_glob(s: &str) -> bool {s.contains(['*','?'])}
/// Small CoS glob grammar, dynamic programming with two bounded rows.
fn glob(pattern:&str, text:&str, sensitive:bool) -> bool {
    let p=if sensitive {pattern.to_owned()} else {pattern.to_lowercase()};
    let t=if sensitive {text.to_owned()} else {text.to_lowercase()};
    let p:Vec<char>=p.chars().collect();
    let t:Vec<char>=t.chars().collect();
    let mut prior=vec![false;t.len()+1];
    let mut next=prior.clone();
    prior[0]=true;
    let mut i=0;
    while i<p.len() {
        next.fill(false);
        if p[i]=='*' {
            let double=p.get(i+1)==Some(&'*');
            if double && p.get(i+2)==Some(&'/') {
                next[0]=prior[0];
                let mut started=prior[0];
                for j in 1..=t.len() {
                    next[j]=prior[j] || (started && t[j-1]=='/');
                    started|=prior[j];
                }
                i+=3;
            } else {
                next[0]=prior[0];
                for j in 1..=t.len() {
                    next[j]=prior[j] || ((double || t[j-1]!='/') && next[j-1]);
                }
                i+=if double {2}else{1};
            }
        } else {
            for j in 1..=t.len() {next[j]=prior[j-1] && (p[i]==t[j-1] || p[i]=='?' && t[j-1]!='/');}
            i+=1;
        }
        std::mem::swap(&mut prior,&mut next);
    }
    prior[t.len()]
}
fn excluded(name:&str, excludes:&[&str]) -> bool {
    let name=name.to_lowercase();
    excludes.iter().any(|s| {
        let s=s.to_lowercase();
        if let Some(prefix)=s.strip_suffix('*') {name.starts_with(prefix)}else{name==s}
    })
}
fn name_of(path:&Path)->&str {path.file_name().and_then(|s|s.to_str()).unwrap_or("")}

struct Walk {
    files: usize,
    stopped: Option<&'static str>,
}
#[derive(Clone, Copy)]
struct WalkLimits {
    depth: Option<usize>,
    entries: usize,
    directories_as_matches: bool,
    sorted: bool,
}
#[derive(Eq,PartialEq)]
struct GlobName(String);
impl Ord for GlobName {
    fn cmp(&self,other:&Self)->std::cmp::Ordering {
        self.0.encode_utf16().cmp(other.0.encode_utf16())
    }
}
impl PartialOrd for GlobName {
    fn partial_cmp(&self,other:&Self)->Option<std::cmp::Ordering>{Some(self.cmp(other))}
}
fn walk<F:Fn(&Path)->bool>(
    scope:&Scope<'_,F>, base:&Path, excludes:&[&str], limits:WalkLimits,
    mut visit:impl FnMut(&Path,&Stat)->Result<bool,Error>
)->Result<Walk,Error> {
    let mut pending=VecDeque::from([(base.to_path_buf(),0usize)]);
    let mut queued_bytes=base.as_os_str().len();
    let mut files=0;
    let mut entries=0;
    let mut directories=0;
    let mut stopped=None;
    'walk: while let Some((path,depth))=pending.pop_front() {
        queued_bytes=queued_bytes.saturating_sub(path.as_os_str().len());
        if directories>=10_000 {stopped=Some("files");break;}
        directories+=1;
        let dir=match scope.dir(&path) {
            Ok(dir)=>dir,
            Err(error) if path==base=>return Err(error),
            Err(_)=>continue,
        };
        // The source glob walker orders names lexically before visiting them.
        // Keep only the remaining bounded prefix, never an entire directory.
        let mut sorted=BTreeSet::new();
        let mut omitted=false;
        let mut raw=Dir::read_from(&dir).map_err(|_|Error::Io)?;
        if limits.sorted {
            for (index,item) in raw.by_ref().enumerate() {
                if index>=40_000 || Instant::now()>=scope.deadline {omitted=true;break;}
                let item=item.map_err(|_|Error::Io)?;
                let Ok(name)=item.file_name().to_str() else {continue;};
                if matches!(name,"."|"..") || name.chars().any(char::is_control) {continue;}
                sorted.insert(GlobName(name.to_owned()));
                if sorted.len()>limits.entries.saturating_sub(entries) {sorted.pop_last();omitted=true;}
            }
        }
        let mut sorted=sorted.into_iter();
        loop {
            if Instant::now()>=scope.deadline {stopped=Some("time");break 'walk;}
            let name=if limits.sorted {
                let Some(GlobName(name))=sorted.next() else {break;};
                name
            } else {
                let Some(item)=raw.next() else {break;};
                let item=item.map_err(|_|Error::Io)?;
                let Ok(name)=item.file_name().to_str() else {continue;};
                name.to_owned()
            };
            let name=name.as_str();
            if matches!(name,"."|"..") || name.chars().any(char::is_control) {continue;}
            if entries>=limits.entries {stopped=Some("files");break 'walk;}
            entries+=1;
            let child=path.join(name);
            if child.as_os_str().len()>4096 {continue;}
            let Ok((_,stat))=scope.open(&child) else {continue;};
            match FileType::from_raw_mode(stat.st_mode) {
                FileType::Directory => {
                    if limits.directories_as_matches && !visit(&child,&stat)? {stopped=Some("limit");break 'walk;}
                    if excluded(name,excludes) {continue;}
                    if limits.depth.is_some_and(|max|depth>=max) {
                        if limits.depth==Some(64) {stopped=Some("files");}
                        continue;
                    }
                    if pending.len()>=10_000 || queued_bytes+child.as_os_str().len()>4*1024*1024 {
                        stopped=Some("files");break 'walk;
                    }
                    queued_bytes+=child.as_os_str().len();
                    pending.push_back((child,depth+1));
                }
                FileType::RegularFile=>{
                    files+=1;
                    if !visit(&child,&stat)? {stopped=Some("limit");break 'walk;}
                }
                _=>{}
            }
        }
        if omitted {stopped=Some("files");break;}
    }
    Ok(Walk{files,stopped})
}

fn expand<F:Fn(&Path)->bool>(scope:&Scope<'_,F>, pattern:&Path)->Result<(Vec<PathBuf>,Option<&'static str>),Error> {
    let mut base=PathBuf::new();
    let mut rest=PathBuf::new();
    let mut wildcard=false;
    for component in pattern.components() {
        let part=component.as_os_str().to_str().ok_or(Error::Path)?;
        wildcard|=is_glob(part);
        if wildcard {rest.push(part);}else{base.push(part);}
    }
    let rest=rest.to_str().ok_or(Error::Path)?;
    let mut paths=Vec::new();
    let depth=if rest.contains("**") {64}else{rest.split('/').count().saturating_sub(1).min(64)};
    let outcome=walk(scope,&base,EXCLUDES,WalkLimits{depth:Some(depth),entries:5000,directories_as_matches:true,sorted:true},|path,_|{
        let rel=path.strip_prefix(&base).map_err(|_|Error::Path)?.to_str().ok_or(Error::Path)?;
        if glob(rest,rel,false) {
            if paths.len()==20 {return Ok(false);}
            paths.push(path.to_path_buf());
        }
        Ok(true)
    })?;
    Ok((paths,outcome.stopped))
}
type DirectoryEntry=(bool,String,String,u64);
fn directory_entries<F:Fn(&Path)->bool>(scope:&Scope<'_,F>,path:&Path,limit:usize)->Result<(BTreeSet<DirectoryEntry>,bool),Error> {
    let dir=scope.dir(path)?;
    let mut entries=BTreeSet::new();
    let mut truncated=false;
    for (index,item) in Dir::read_from(&dir).map_err(|_|Error::Io)?.enumerate() {
        if index>=40_000 || Instant::now()>=scope.deadline {truncated=true;break;}
        let item=item.map_err(|_|Error::Io)?;
        let Ok(name)=item.file_name().to_str() else {continue;};
        if matches!(name,"."|"..") || name.chars().any(char::is_control){continue;}
        let Ok((_,stat))=scope.open(&path.join(name)) else {continue;};
        let directory=FileType::from_raw_mode(stat.st_mode)==FileType::Directory;
        entries.insert((!directory,name.to_lowercase(),name.to_owned(),stat.st_size.max(0) as u64));
        if entries.len()>limit {entries.pop_last();truncated=true;}
    }
    Ok((entries,truncated))
}
fn list<F:Fn(&Path)->bool>(scope:&Scope<'_,F>, path:&Path)->Result<String,Error> {
    let (entries,truncated)=directory_entries(scope,path,200)?;
    if entries.is_empty() {return Ok(format!("--- {} — empty folder ---",display(path)));}
    let mut out=format!("--- {} — {} {}, one level ---",display(path),entries.len(),if entries.len()==1 {"entry"}else{"entries"});
    for (file,_,name,bytes) in entries {
        if file {out.push_str(&format!("\nf {name}  {}",format_bytes(bytes)));}
        else {out.push_str(&format!("\nd {name}"));}
    }
    if truncated {out.push_str(&format!("\n(stopped at 200 entries — read a subfolder, or use a glob such as {}/**/*.ts)",display(path)));}
    Ok(out)
}
fn missing_text<F:Fn(&Path)->bool>(scope:&Scope<'_,F>,path:&Path,browse:bool)->String {
    let mut out=format!("Not found: {}",display(path));
    if !browse {return out;}
    // Never enumerate beyond the approved descriptor root or a link.
    for parent in path.ancestors().skip(1).take(8) {
        match scope.open(parent) {
            Err(Error::Missing)=>continue,
            Ok((_,stat)) if FileType::from_raw_mode(stat.st_mode)==FileType::Directory=>{
                if let Ok((entries,truncated))=directory_entries(scope,parent,40) {
                    out.push_str(&format!("\nThe nearest existing folder is {}",display(parent)));
                    if entries.is_empty() {out.push_str(", and it is empty.");}
                    else {
                        out.push_str("; it contains: ");
                        for (i,(file,_,name,_)) in entries.into_iter().enumerate() {
                            if i!=0 {out.push_str(", ");}
                            out.push_str(if file {"f "}else{"d "});
                            out.push_str(&name);
                        }
                        if truncated {out.push_str(", …");}
                    }
                }
                break;
            }
            _=>break,
        }
    }
    out
}

fn section<F:Fn(&Path)->bool>(
    scope:&Scope<'_,F>,path:&Path,permissions:Permissions,first:usize,end:Option<usize>,cap:usize,images_left:usize
)->Result<(String,Option<Value>),Error> {
    let (handle,stat)=scope.open(path)?;
    if FileType::from_raw_mode(stat.st_mode)==FileType::Directory {
        return if permissions.browse {Ok((list(scope,path)?,None))}
        else {Err(Error::Disabled("listing folders needs the Browse folders permission."))};
    }
    let birth=birth_time(&handle,"",fs::AtFlags::EMPTY_PATH)
        .unwrap_or([stat.st_ctime,stat.st_ctime_nsec as i64]);
    if !permissions.read {
        if !permissions.metadata {return Err(Error::Disabled("file contents need the Read files permission."));}
        let file=File::from(reopen_regular(handle,OFlags::RDONLY|OFlags::NONBLOCK).map_err(|_|Error::Io)?);
        let (binary,count)=metadata_scan(&file,stat.st_size.max(0) as u64,scope.deadline)?;
        scope.verify(path,&file,&stat)?;
        return Ok((format!("{}\n(file contents need the Read files permission)",metadata(path,&stat,birth,Some(binary),count)),None));
    }
    let extension=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(extension.as_str(),"png"|"jpg"|"jpeg"|"gif"|"webp") {
        if !permissions.image {return Err(Error::Disabled("reading images needs the View image permission."));}
        if images_left==0 {return Err(Error::ImageCap);}
        if stat.st_size as u64>super::image_view::ORIGINAL_INPUT_LIMIT as u64 {return Err(Error::ImageTooLarge(stat.st_size as u64));}
        let file=File::from(reopen_regular(handle,OFlags::RDONLY|OFlags::NONBLOCK).map_err(|_|Error::Io)?);
        let mut result=super::image_view::original(&file,&stat).map_err(|_|Error::ImageInvalid)?;
        scope.verify(path,&file,&stat)?;
        let image=result["content"].as_array_mut().and_then(|v|v.pop()).ok_or(Error::Io)?;
        let bytes=image["data"].as_str().ok_or(Error::Io)?.len();
        if bytes>images_left {return Err(Error::ImageAggregate);}
        let mime=image["mimeType"].as_str().ok_or(Error::Io)?;
        return Ok((format!("--- {} — {} {mime} ---",display(path),format_bytes(stat.st_size as u64)),Some(image)));
    }
    let file=File::from(reopen_regular(handle,OFlags::RDONLY|OFlags::NONBLOCK).map_err(|_|Error::Io)?);
    let result=page(&file,stat.st_size.max(0) as u64,first,end,cap,scope.deadline);
    scope.verify(path,&file,&stat)?;
    let result=match result {
        Ok(page)=>page,
        Err(Error::Binary)=>return Ok((format!("{}\n{}",metadata(path,&stat,birth,Some(true),None),Error::Binary.text()),None)),
        Err(error)=>return Err(error),
    };
    let range=if result.last<first {
        result.total.map_or_else(||"no lines in that range".to_owned(),|n|format!("no lines in that range; the file has {n}"))
    } else {
        result.total.map_or_else(||format!("lines {first}-{}",result.last),|n|format!("lines {first}-{} of {n}",result.last))
    };
    let mut out=format!("--- {} — {range}, {}, modified {} ---",display(path),format_bytes(stat.st_size.max(0) as u64),timestamp(stat.st_mtime,stat.st_mtime_nsec as i64));
    if result.last>=first {out.push('\n');out.push_str(&result.body);}
    if result.truncated {out.push_str(&format!("\n(output cap reached; continue from line {} or raise max_bytes up to {MAX_READ})",result.last+1));}
    else if result.more {out.push_str(&format!("\n(more lines follow — continue from line {})",result.last+1));}
    Ok((out,None))
}
fn append(out:&mut String, text:&str) -> bool {
    let extra=if out.is_empty(){0}else{2};
    if out.len()+extra+text.len()>MAX_READ {return false;}
    if extra!=0 {out.push_str("\n\n");}
    out.push_str(text);
    true
}
fn read<F:Fn(&Path)->bool>(scope:&Scope<'_,F>,args:Option<&Value>,permissions:Permissions)->Result<Value,Error> {
    let obj=object(args,&["paths","start_line","end_line","max_bytes"])?;
    let paths=obj.get("paths").and_then(Value::as_array).filter(|v|(1..=20).contains(&v.len())).ok_or(Error::Arguments("paths must contain 1–20 strings"))?;
    let first=number(obj,"start_line",100_000_000)?;
    let end=number(obj,"end_line",100_000_000)?;
    let cap=number(obj,"max_bytes",MAX_READ as u64)?.unwrap_or(DEFAULT_READ);
    for raw in paths {
        if !raw.as_str().is_some_and(|s|(1..=4096).contains(&s.encode_utf16().count())) {return Err(Error::Arguments("Invalid path string"));}
    }
    let mut targets=Vec::new();
    let mut notes=Vec::new();
    let mut failures=0;
    let mut successes=0;
    let mut out=String::new();
    for raw in paths {
        let raw=raw.as_str().ok_or(Error::Arguments("Invalid path string"))?;
        let (path,range)=range(raw);
        if targets.len()>=40 {notes.push("(stopped expanding at 40 paths)".into());break;}
        if !path.trim().is_empty()&&path.trim().bytes().all(|b|b==b'/') {
            targets.push((None,range,path));
            continue;
        }
        let rel=scope.relative(path);
        match rel {
            Ok(rel) if is_glob(path)=>{
                if !permissions.browse && !permissions.read {return Err(Error::Disabled("glob expansion requires reading or browsing."));}
                let (expanded,stop)=expand(scope,&rel)?;
                if expanded.is_empty() {notes.push(if stop.is_some() {format!("{path}: glob scan stopped after 5000 entries before finding a match; narrow the pattern or start from a deeper folder")}else{format!("{path}: no matches")});}
                else if let Some(stop)=stop {notes.push(if stop=="limit" {format!("{path}: more than 20 matches, narrow the pattern")}else{format!("{path}: glob scan stopped after 5000 entries; more matches may exist, narrow the pattern or start from a deeper folder")});}
                targets.extend(expanded.into_iter().take(40-targets.len()).map(|p|(Some(Ok(p)),range,path)));
            }
            other=>targets.push((Some(other),range,path)),
        }
    }
    let shared=targets.iter().filter(|(_,range,_)|range.is_none()).count();
    if shared>1 && (first.is_some()||end.is_some()) {notes.push(format!("(start_line/end_line applied to each of the {shared} files this call resolved to; every header states the lines actually returned)"));}
    let mut images=Vec::new();
    let mut image_bytes=0;
    let mut exhausted=false;
    for (path,range,raw) in targets {
        let remaining=MAX_READ.saturating_sub(out.len()).saturating_sub(1024);
        if remaining==0 {exhausted=true;break;}
        let (first,end)=range.unwrap_or((first.unwrap_or(1),end));
        let result=match &path {
            None if permissions.browse=>Ok(("--- / — 1 entry, one level ---\nd workspace".into(),None)),
            None=>Err(Error::Disabled("listing folders needs the Browse folders permission.")),
            Some(Ok(path))=>section(scope,path,permissions,first,end,cap.min(remaining),if images.len()<4 {IMAGE_LIMIT-image_bytes}else{0}),
            Some(Err(error))=>Err(*error),
        };
        match result {
            Ok((text,image))=>{
                if !append(&mut out,&text) {exhausted=true;break;}
                successes+=1;
                if let Some(image)=image {
                    image_bytes+=image["data"].as_str().map_or(0,str::len);
                    images.push(image);
                }
            }
            Err(error)=>{
                failures+=1;
                let detail=match (&path,error) {
                    (Some(Ok(path)),Error::Missing)=>missing_text(scope,path,permissions.browse),
                    (Some(Ok(path)),Error::ImageTooLarge(_))=>format!("unable to read image at `{}`: {}",display(path),error.text()),
                    _=>error.path_text(raw),
                };
                if !append(&mut out,&format!("--- {raw} — ERROR ---\n{detail}")) {exhausted=true;break;}
            }
        }
    }
    if exhausted {let _=append(&mut out,"(output cap reached; read the remaining paths in another call)");}
    for note in notes {if !append(&mut out,&note){break;}}
    if out.is_empty() {out.push_str("Nothing to read.");}
    let mut content=vec![json!({"type":"text","text":out})];
    content.extend(images);
    let mut result=json!({"content":content});
    if failures>0 && successes==0 {result["isError"]=true.into();}
    Ok(result)
}

struct Search<'a> {
    query: &'a str,
    content: bool,
    include: Option<&'a str>,
    exclude: Vec<&'a str>,
    sensitive: bool,
    regex: bool,
    max: usize,
}
fn search_args(args:Option<&Value>)->Result<(Search<'_>,Option<&str>),Error> {
    let obj=object(args,&["query","path","mode","include","exclude","case_sensitive","regex","max_results"])?;
    let query=field(obj,"query",1,1000)?.filter(|s|!s.trim().is_empty()).ok_or(Error::Arguments("query must contain non-whitespace text"))?;
    let content=match field(obj,"mode",1,7)? {None|Some("name")=>false,Some("content")=>true,_=>return Err(Error::Arguments("Invalid search mode"))};
    let include=field(obj,"include",0,200)?;
    let path=field(obj,"path",1,4096)?;
    let sensitive=boolean(obj,"case_sensitive")?;
    let regex=boolean(obj,"regex")?;
    if regex&&!content {return Err(Error::Arguments("regex=true is only valid with mode=content"));}
    let max=number(obj,"max_results",500)?.unwrap_or(50);
    let exclude=if let Some(value)=obj.get("exclude") {
        let list=value.as_array().filter(|a|a.len()<=50).ok_or(Error::Arguments("Invalid exclude list"))?;
        let mut names=Vec::with_capacity(list.len());
        for v in list {
            let name=v.as_str().filter(|s|(1..=100).contains(&s.encode_utf16().count())&&!s.contains(['/','\\'])
                && s.find('*').is_none_or(|n|n==s.len()-1)).ok_or(Error::Arguments("exclude entries must be folder names with at most one trailing * prefix wildcard"))?;
            names.push(name);
        }
        names
    } else {EXCLUDES.to_vec()};
    Ok((Search{query,content,include,exclude,sensitive,regex,max},path))
}
fn include(search:&Search<'_>,path:&Path)->bool {
    search.include.is_none_or(|pattern|glob(pattern,path.to_str().unwrap_or(""),search.sensitive)
        || !pattern.contains('/')&&glob(pattern,name_of(path),search.sensitive))
}
fn contains(text:&str,needle:&str,sensitive:bool)->bool {
    if sensitive {text.contains(needle)}else{text.to_lowercase().contains(needle)}
}
fn hit(path:&Path,n:usize,text:&str)->String {
    let trimmed=text.trim();
    let mut units=0usize;
    let end=trimmed.char_indices().find_map(|(i,ch)|{
        units+=ch.len_utf16();
        (units>300).then_some(i)
    }).unwrap_or(trimmed.len());
    format!("{}:{n}: {}{}",display(path),&trimmed[..end],if end<trimmed.len(){"…"}else{""})
}

/// Fixed executable, no shell, no config, and only the already pinned input
/// descriptor. Never allow caller-controlled paths or arguments to select files.
fn regex_hits(file:File,search:&Search<'_>,path:&Path,max:usize,deadline:Instant)->Result<Vec<String>,Error> {
    let mut command=Command::new("/usr/bin/rg");
    command.env_clear().current_dir("/").args(["--no-config","--color","never","--no-filename","--line-number","--max-count"])
        .arg(max.to_string());
    if !search.sensitive {command.arg("--ignore-case");}
    let mut child=command.arg("--regexp").arg(search.query).arg("--").arg("-")
        .stdin(Stdio::from(file)).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|_|Error::RegexUnavailable)?;
    let Some(stdout)=child.stdout.take() else {let _=child.kill();let _=child.wait();return Err(Error::Io);};
    std::thread::scope(|scope|{
        let reader=match std::thread::Builder::new().spawn_scoped(scope,move||{
            let mut bytes=Vec::new();
            stdout.take(SEARCH_LIMIT+16_384).read_to_end(&mut bytes)?;
            Ok::<_,std::io::Error>(bytes)
        }) {
            Ok(reader)=>reader,
            Err(_)=>{let _=child.kill();let _=child.wait();return Err(Error::Io);}
        };
        let status=loop {
            match child.try_wait() {
                Ok(Some(status))=>break Ok(status),
                Ok(None) if Instant::now()<deadline=>std::thread::sleep(Duration::from_millis(2)),
                _=>{let _=child.kill();let _=child.wait();break Err(Error::Budget);}
            }
        };
        let bytes=reader.join().map_err(|_|Error::Io)?.map_err(|_|Error::Io)?;
        match status?.code() {Some(0|1)=>{},_=>return Err(Error::Regex)}
        if bytes.len() as u64>=SEARCH_LIMIT+16_384 {return Err(Error::Budget);}
        let text=std::str::from_utf8(&bytes).map_err(|_|Error::Binary)?;
        let mut hits=Vec::new();
        for line in text.lines().take(max) {
            let (n,text)=line.split_once(':').ok_or(Error::Io)?;
            hits.push(hit(path,n.parse().map_err(|_|Error::Io)?,text));
        }
        Ok(hits)
    })
}
// A sealed anonymous file bounds the regex subprocess's input even when the
// original inode grows concurrently. It is never a named workspace artifact.
fn regex_snapshot(file:&File,expected:u64)->Result<File,Error> {
    let mut snapshot=File::from(fs::memfd_create("veyl-regex",fs::MemfdFlags::CLOEXEC|fs::MemfdFlags::ALLOW_SEALING).map_err(|_|Error::Io)?);
    let copied=io::copy(&mut file.take(SEARCH_LIMIT+1),&mut snapshot).map_err(|_|Error::Io)?;
    if copied!=expected || copied>SEARCH_LIMIT {return Err(Error::Changed);}
    fs::fcntl_add_seals(&snapshot,fs::SealFlags::WRITE|fs::SealFlags::SHRINK|fs::SealFlags::GROW|fs::SealFlags::SEAL).map_err(|_|Error::Io)?;
    snapshot.rewind().map_err(|_|Error::Io)?;
    Ok(snapshot)
}
fn scan<F:Fn(&Path)->bool>(scope:&Scope<'_,F>,path:&Path,search:&Search<'_>,needle:&str,max:usize)->Result<Vec<String>,Error> {
    let (handle,stat)=scope.open(path)?;
    if stat.st_size as u64>SEARCH_LIMIT {return Ok(Vec::new());}
    let file=File::from(reopen_regular(handle,OFlags::RDONLY|OFlags::NONBLOCK).map_err(|_|Error::Io)?);
    let mut snapshot=if search.regex {Some(regex_snapshot(&file,stat.st_size as u64)?)}else{None};
    scope.verify(path,&file,&stat)?;
    let mut lines=Lines::new(snapshot.as_ref().unwrap_or(&file),SEARCH_LIMIT)?;
    let mut text=String::new();
    let mut n=0;
    let mut hits=Vec::new();
    while lines.next(&mut text)? {
        if Instant::now()>=scope.deadline {return Err(Error::Budget);}
        n+=1;
        if !search.regex && hits.len()<max && contains(&text,needle,search.sensitive) {hits.push(hit(path,n,&text));}
    }
    drop(lines);
    if let Some(mut snapshot)=snapshot.take() {
        snapshot.rewind().map_err(|_|Error::Io)?;
        hits=regex_hits(snapshot,search,path,max,scope.deadline)?;
    }
    scope.verify(path,&file,&stat)?;
    Ok(hits)
}
fn find<F:Fn(&Path)->bool>(scope:&Scope<'_,F>,args:Option<&Value>)->Result<Value,Error> {
    let (search,path)=search_args(args)?;
    if search.regex {
        let empty=File::from(fs::memfd_create("veyl-regex-validation",fs::MemfdFlags::CLOEXEC).map_err(|_|Error::Io)?);
        regex_hits(empty,&search,Path::new("."),1,scope.deadline)?;
    }
    let base=match scope.relative(path.unwrap_or(ROOT)){
        Ok(base)=>base,
        Err(Error::NativePath)=>return Ok(json!({"content":[{"type":"text","text":Error::NativePath.path_text(path.unwrap_or(ROOT))}],"isError":true})),
        Err(e)=>return Err(e),
    };
    let (_,stat)=match scope.open(&base){
        Ok(value)=>value,
        Err(Error::Missing)=>return Ok(json!({"content":[{"type":"text","text":format!("Not found: {}",display(&base))}],"isError":true})),
        Err(e)=>return Err(e),
    };
    let single=FileType::from_raw_mode(stat.st_mode)==FileType::RegularFile;
    let needle=if search.sensitive {search.query.to_owned()}else{search.query.to_lowercase()};
    let started=Instant::now();
    let mut hits=Vec::new();
    let mut visited=|path:&Path,stat:&Stat|->Result<bool,Error>{
        let relative=if single {Path::new(name_of(path))}else{path.strip_prefix(&base).map_err(|_|Error::Path)?};
        if !include(&search,relative) {return Ok(true);}
        if search.content {
            if stat.st_size as u64>SEARCH_LIMIT {return Ok(true);}
            match scan(scope,path,&search,&needle,search.max-hits.len()) {
                Ok(found)=>hits.extend(found),
                Err(Error::Binary|Error::Path|Error::Missing|Error::Changed|Error::Io|Error::LongLine)=>{},
                Err(error)=>return Err(error),
            }
        } else if contains(name_of(path),&needle,search.sensitive) {hits.push(display(path));}
        Ok(hits.len()<search.max)
    };
    let outcome=if single {
        if search.content && include(&search,Path::new(name_of(&base))) && stat.st_size as u64>SEARCH_LIMIT {
            return Ok(json!({"content":[{"type":"text","text":"File was not searched: content search skips files over 2.0 MB. Narrow it with read start_line/end_line, or use exec_command when command execution is available."}],"isError":true}));
        }
        visited(&base,&stat)?;
        None
    } else {Some(walk(scope,&base,&search.exclude,WalkLimits{depth:None,entries:40_000,directories_as_matches:false,sorted:false},&mut visited)?)};
    let mut text=if hits.is_empty() {"No matches".to_owned()}else{format!("{} matches\n{}",hits.len(),hits.join("\n"))};
    if let Some(outcome)=outcome {
        text.push_str(&format!("\n\nfiles_scanned: {}\nelapsed_ms: {}\nresults_returned: {}",outcome.files,started.elapsed().as_millis(),hits.len()));
        if search.content {text.push_str("\ncontent_file_limit: 2.0 MB");}
        if let Some(stop)=outcome.stopped {text.push_str(&format!("\ntruncated: {stop}"));}
    }
    Ok(json!({"content":[{"type":"text","text":text}]}))
}

pub(crate) fn call(tool:Tool,args:Option<&Value>,root:Option<&MutationRoot>,permissions:Permissions,allowed:impl Fn(&Path)->bool)->Value {
    let result=(||{
        let root=root.ok_or(Error::Path)?;
        let scope=Scope{root,allowed,deadline:Instant::now()+Duration::from_secs(10)};
        scope.check_root()?;
        let result=match tool {Tool::CosRead=>read(&scope,args,permissions),Tool::CosFind=>find(&scope,args),_=>Err(Error::Arguments("Unknown compatibility tool"))};
        scope.check_root()?;
        result
    })();
    result.unwrap_or_else(Error::result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn immutable_regex_snapshot_bounds() {
        use std::io::Write;
        let mut source=File::from(fs::memfd_create("fixture",fs::MemfdFlags::CLOEXEC).unwrap());
        source.write_all(b"abc").unwrap();
        source.rewind().unwrap();
        let mut snapshot=regex_snapshot(&source,3).unwrap();
        assert!(fs::fcntl_get_seals(&snapshot).unwrap().contains(fs::SealFlags::WRITE|fs::SealFlags::GROW|fs::SealFlags::SHRINK|fs::SealFlags::SEAL));
        assert_eq!(snapshot.write(b"x").unwrap_err().raw_os_error(),Some(rustix::io::Errno::PERM.raw_os_error()));
        assert_eq!(snapshot.set_len(4).unwrap_err().raw_os_error(),Some(rustix::io::Errno::PERM.raw_os_error()));
        source.rewind().unwrap();
        assert_eq!(regex_snapshot(&source,2).unwrap_err(),Error::Changed);
        source.set_len(SEARCH_LIMIT+1).unwrap();
        source.rewind().unwrap();
        assert_eq!(regex_snapshot(&source,SEARCH_LIMIT+1).unwrap_err(),Error::Changed);
    }
    #[test]
    fn source_glob_and_range_contract() {
        assert_eq!(range("src/a.rs:12-14"),("src/a.rs",Some((12,Some(14)))));
        assert_eq!(range("a:0"),("a:0",None));
        assert_eq!(range("a:9-2"),("a:9-2",None));
        assert!(glob("**/*.rs","lib.rs",false));
        assert!(glob("**/*.rs","src/deep/LIB.RS",false));
        assert!(!glob("*.rs","src/lib.rs",false));
        assert!(!glob("a?c","a/c",false));
        assert!(glob("[x].rs","[x].rs",true));
        assert!(excluded("Release-1",EXCLUDES));
    }
    #[test]
    fn search_rejects_exact_schema_errors() {
        let invalid=json!({"query":"x","regex":true});
        assert_eq!(search_args(Some(&invalid)).err(),Some(Error::Arguments("regex=true is only valid with mode=content")));
        let invalid=json!({"query":"x","max_results":0});
        assert_eq!(search_args(Some(&invalid)).err(),Some(Error::Arguments("Integer field outside allowed bounds")));
        let invalid=json!({"query":"x","exclude":["a*b"]});
        assert_eq!(search_args(Some(&invalid)).err(),Some(Error::Arguments("exclude entries must be folder names with at most one trailing * prefix wildcard")));
    }
}
