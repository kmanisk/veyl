//! Bounded Git object export. No checkout filters, repository hooks, symlinks,
 //! submodules, or repository metadata are exposed to the workload.
use std::{fs, io::{self, Read, Write}, path::Path, process::{Command, Stdio},
    os::unix::fs::{OpenOptionsExt, DirBuilderExt}, thread, time::{Duration, Instant}};
use super::invalid;

const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 1024;
const MAX_DEPTH: usize = 32;

fn command(repo: &Path) -> Command {
    let mut c = Command::new("/usr/bin/git");
    c.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C")
        .env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL","/dev/null")
        .env("GIT_NO_LAZY_FETCH","1").env("GIT_TERMINAL_PROMPT","0")
        .args(["--no-replace-objects","-c","core.fsmonitor=false","-c","core.hooksPath=/dev/null",
            "-c","protocol.allow=never","-C"]).arg(repo).stderr(Stdio::null());
    c
}

fn bounded(mut cmd: Command, input: Option<&[u8]>, cap: usize, deadline: Instant) -> io::Result<Vec<u8>> {
    cmd.stdin(if input.is_some(){Stdio::piped()}else{Stdio::null()}).stdout(Stdio::piped());
    let mut child=cmd.spawn()?;
    let stdout=child.stdout.take().ok_or_else(invalid)?;
    let stdin=child.stdin.take();
    thread::scope(|scope| {
        let reader=scope.spawn(move || { let mut data=Vec::new(); stdout.take(cap as u64+1).read_to_end(&mut data)?; Ok::<_,io::Error>(data) });
        let writer=scope.spawn(move || { if let (Some(mut pipe),Some(data))=(stdin,input){pipe.write_all(data)?;} Ok::<_,io::Error>(()) });
        let status=loop {
            match child.try_wait() {
                Ok(Some(s))=>break Ok(s),
                Ok(None) if Instant::now()<deadline && !reader.is_finished()=>thread::sleep(Duration::from_millis(2)),
                Ok(None) if Instant::now()<deadline=>thread::sleep(Duration::from_millis(2)),
                _=>{let _=child.kill(); let _=child.wait(); break Err(invalid());}
            }
        };
        let data=reader.join().map_err(|_|invalid())??;
        writer.join().map_err(|_|invalid())??;
        if !status?.success() || data.len()>cap {return Err(invalid());}
        Ok(data)
    })
}

fn object(repo:&Path, kind:&str, oid:&str, cap:usize, deadline:Instant)->io::Result<Vec<u8>>{
    if !matches!(oid.len(),40|64) || !oid.bytes().all(|b|matches!(b,b'0'..=b'9'|b'a'..=b'f')) || Instant::now()>=deadline {return Err(invalid());}
    let mut read=command(repo); read.args(["cat-file",kind,oid]);
    let data=bounded(read,None,cap,deadline)?;
    let mut hash=command(repo); hash.args(["hash-object","-t",kind,"--stdin","--no-filters"]);
    let actual=bounded(hash,Some(&data),128,deadline)?;
    if std::str::from_utf8(&actual).map_err(|_|invalid())?.trim()!=oid {return Err(invalid());}
    Ok(data)
}

struct Export<'a>{repo:&'a Path, deadline:Instant, remaining:usize, entries:usize, oid_bytes:usize}
impl Export<'_>{
    fn tree(&mut self, oid:&str, dst:&Path, depth:usize)->io::Result<()>{
        if depth>MAX_DEPTH{return Err(invalid());}
        let data=object(self.repo,"tree",oid, self.remaining.min(1024*1024),self.deadline)?;
        self.remaining=self.remaining.checked_sub(data.len()).ok_or_else(invalid)?;
        let mut rest=data.as_slice();
        while !rest.is_empty(){
            self.entries+=1;
            if self.entries>MAX_ENTRIES{return Err(invalid());}
            let space=rest.iter().position(|b|*b==b' ').ok_or_else(invalid)?;
            let end=rest.iter().position(|b|*b==0).ok_or_else(invalid)?;
            if end<=space+1 || rest.len()<end+1+self.oid_bytes{return Err(invalid());}
            let mode=&rest[..space];
            let name=std::str::from_utf8(&rest[space+1..end]).map_err(|_|invalid())?;
            if name=="." || name==".." || name.eq_ignore_ascii_case(".git") || name.contains('/') || name.contains('\\') || name.chars().any(char::is_control) {return Err(invalid());}
            let oid=super::store::hex(&rest[end+1..end+1+self.oid_bytes]);
            rest=&rest[end+1+self.oid_bytes..];
            let target=dst.join(name);
            match mode{
                b"40000"=>{fs::DirBuilder::new().mode(0o700).create(&target)?;self.tree(&oid,&target,depth+1)?;}
                b"100644"|b"100755"=>{
                    let data=object(self.repo,"blob",&oid,self.remaining,self.deadline)?;
                    self.remaining=self.remaining.checked_sub(data.len()).ok_or_else(invalid)?;
                    let mut file=fs::OpenOptions::new().create_new(true).write(true).mode(if mode==b"100755"{0o700}else{0o600}).open(target)?;
                    file.write_all(&data)?;
                }
                _=>return Err(invalid())
            }
        }
        Ok(())
    }
}
pub(super) fn export(repo:&Path,commit:&str,tree:&str,dst:&Path,_crash:bool,_hold:bool)->io::Result<()>{
    let deadline=Instant::now()+Duration::from_secs(20);
    if commit.len()!=tree.len(){return Err(invalid());}
    let data=object(repo,"commit",commit,1024*1024,deadline)?;
    let header=format!("tree {tree}\n");
    if !data.starts_with(header.as_bytes()){return Err(invalid());}
    fs::DirBuilder::new().mode(0o700).create(dst)?;
    #[cfg(feature = "test-hooks")]
    if _crash {
        let _ = rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
    #[cfg(feature = "test-hooks")]
    if _hold { thread::sleep(Duration::from_secs(3)); }
    Export{repo,deadline,remaining:MAX_BYTES,entries:0,oid_bytes:commit.len()/2}.tree(tree,dst,0)
}
