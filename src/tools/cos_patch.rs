//! Bounded CoS patch grammar and descriptor-relative preflight/publication.
//! All hunks are resolved before any file changes. Publication is atomic per
//! file, not a global filesystem transaction; never replay partial mutations.
use std::{collections::BTreeMap, fs::File, path::{Component, Path, PathBuf}, time::{Duration, Instant}};
use rustix::fs::{self, AtFlags, Stat};
use serde_json::Value;
use super::{
    filesystem::{MutationError, MutationRoot, Target, MAX_TEXT_BYTES, read_text, same_inode, same_snapshot},
    timeshift::project::BatchAudit, write,
};
use MutationError::{Rejected, Uncertain};

const MAX_PATCH: usize = 512*1024;
const MAX_PATHS: usize = 32;
const MAX_LINES: usize = 16384;
const DENIED: &str = "PATH_DENIED: path is outside the approved workspace or is an unsafe alias";

#[derive(Debug)]
pub(super) enum Error {
    Arguments,
    Syntax(&'static str),
    Hunk(usize,&'static str),
    Environment,
    Permission(&'static str),
    Path,
    Missing(String),
    Exists(String),
    Match {path:String, context:bool, expected:String, earlier:Option<usize>, start:usize},
    Mutation(MutationError),
    Budget,
}
impl From<MutationError> for Error {
    fn from(e:MutationError)->Self {Self::Mutation(e)}
}
impl Error {
    pub(super) fn render(&self)->String {
        match self {
            Self::Arguments=>"INVALID_ARGUMENTS: expected only a patch string".into(),
            Self::Syntax(reason)=>format!("apply_patch verification failed: invalid patch: {reason}"),
            Self::Hunk(n,reason)=>format!("apply_patch verification failed: invalid hunk at line {n}, {reason}"),
            Self::Environment=>"apply_patch environment selection is unavailable for this turn".into(),
            Self::Permission(reason)=>format!("TOOL_DISABLED: {reason}"),
            Self::Path=>DENIED.into(),
            Self::Missing(path)=>format!("Not found: /workspace/{path}"),
            Self::Exists(path)=>format!("apply_patch verification failed: target already exists: /workspace/{path}"),
            Self::Match{path,context,expected,earlier,start}=>{
                let guidance=if let Some(line)=earlier {format!("Matching text exists at line {}, before the current search position at line {}. Put edits in file order and avoid overlapping hunks.",line+1,start+1)}else{"Use the current file text as patch context; do not reconstruct or reformat the old lines.".into()};
                format!("apply_patch verification failed: Failed to find {} in /workspace/{path}:\n{guidance}\nExpected text:\n{expected}",if *context {"context"}else{"expected lines"})
            }
            Self::Mutation(Rejected(reason))=>format!("apply_patch verification failed: {reason}"),
            Self::Mutation(Uncertain)=>"Patch outcome uncertain; inspect the workspace and restore the verified checkpoint before retrying".into(),
            Self::Budget=>"apply_patch verification failed: patch exceeds bounded processing limits".into(),
        }
    }
}

#[derive(Clone,Copy)]
pub(crate) struct Permissions {pub read:bool, pub edit:bool, pub write:bool}
#[derive(Default)]
struct Chunk<'a> {anchor:Option<&'a str>, old:Vec<&'a str>, new:Vec<&'a str>, context:Vec<(usize,usize)>, eof:bool}
impl Chunk<'_> {fn empty(&self)->bool {self.old.is_empty()&&self.new.is_empty()}}
enum Kind<'a> {Add(String),Delete,Update {destination:Option<&'a str>, chunks:Vec<Chunk<'a>>}}
struct Hunk<'a> {path:&'a str, kind:Kind<'a>}
fn header(line:&str)->Option<(&str,Kind<'_>)> {
    if let Some(p)=line.strip_prefix("*** Add File: ") {Some((p,Kind::Add(String::new())))}
    else if let Some(p)=line.strip_prefix("*** Delete File: ") {Some((p,Kind::Delete))}
    else {line.strip_prefix("*** Update File: ").map(|p|(p,Kind::Update{destination:None,chunks:Vec::new()}))}
}
fn parse(patch:&str)->Result<Vec<Hunk<'_>>,Error> {
    if patch.len()>MAX_PATCH || patch.contains('\0') {return Err(Error::Budget);}
    let mut lines:Vec<_>=patch.trim().lines().take(MAX_LINES+1).collect();
    if lines.len()>MAX_LINES {return Err(Error::Budget);}
    if lines.len()>=4 && matches!(lines[0],"<<EOF"|" <<EOF"|" <<'EOF'"|"<<'EOF'"|"<<\"EOF\"") && lines.last().is_some_and(|s|s.ends_with("EOF")) {
        lines.pop(); lines.remove(0);
    }
    if lines.first().is_some_and(|s|s.trim()!="*** Begin Patch") {return Err(Error::Syntax("The first line of the patch must be '*** Begin Patch'"));}
    if lines.last().map(|s|s.trim())!=Some("*** End Patch") {return Err(Error::Syntax("The last line of the patch must be '*** End Patch'"));}
    let mut hunks=Vec::new();
    let mut i=1;
    while i+1<lines.len() {
        let start=i+1;
        if lines[i].trim().starts_with("*** Environment ID:") {return Err(Error::Environment);}
        let (path,mut kind)=header(lines[i].trim()).ok_or(Error::Hunk(start,"Invalid hunk header"))?;
        if path.is_empty() {return Err(Error::Hunk(start,"Missing file path"));}
        i+=1;
        while i+1<lines.len() && header(lines[i].trim_end()).is_none() {
            let line=lines[i]; let n=i+1; i+=1;
            if line.trim()=="*** End Patch" {return Err(Error::Syntax("The last line of the patch must be '*** End Patch'"));}
            match &mut kind {
                Kind::Add(text)=>{
                    let added=line.strip_prefix('+').ok_or(Error::Hunk(n,"Invalid add file line"))?;
                    if text.len()+added.len()+1>MAX_TEXT_BYTES {return Err(Error::Budget);}
                    text.push_str(added);text.push('\n');
                }
                Kind::Delete=>return Err(Error::Hunk(n,"Invalid hunk header")),
                Kind::Update{destination,chunks}=>{
                    let marker=line.trim_end();
                    if chunks.is_empty() && destination.is_none() && let Some(p)=marker.strip_prefix("*** Move to: ") {
                        *destination=Some(p);continue;
                    }
                    if marker=="@@" || marker.starts_with("@@ ") {
                        if chunks.last().is_some_and(Chunk::empty) {return Err(Error::Hunk(n,"Update hunk does not contain any lines"));}
                        chunks.push(Chunk{anchor:marker.strip_prefix("@@ "),..Chunk::default()});continue;
                    }
                    if marker=="*** End of File" {
                        let chunk=chunks.last_mut().filter(|c|!c.empty()).ok_or(Error::Hunk(n,"Update hunk does not contain any lines"))?;
                        chunk.eof=true;continue;
                    }
                    if chunks.last().is_some_and(|c|c.eof) {
                        if marker.is_empty(){continue;}
                        return Err(Error::Hunk(n,"Expected update hunk to start with a @@ context marker"));
                    }
                    if chunks.is_empty() {chunks.push(Chunk::default());}
                    let chunk=chunks.last_mut().ok_or(Error::Hunk(n,"Invalid update hunk"))?;
                    if let Some(s)=line.strip_prefix('+') {chunk.new.push(s);}
                    else if let Some(s)=line.strip_prefix('-') {chunk.old.push(s);}
                    else if let Some(s)=line.strip_prefix(' ').or_else(||line.is_empty().then_some("")) {
                        chunk.context.push((chunk.old.len(),chunk.new.len()));chunk.old.push(s);chunk.new.push(s);
                    } else {return Err(Error::Hunk(n,"Every line should start with ' ' (context line), '+' (added line), or '-' (removed line)"));}
                }
            }
        }
        // Explicit move-only extension: unlike the pinned CoS streaming parser,
        // a destination with no chunks is a valid rename, not a text update.
        if let Kind::Update{destination,chunks}=&kind && ((chunks.is_empty()&&destination.is_none())||chunks.last().is_some_and(Chunk::empty)) {
            return Err(Error::Hunk(start,"Update hunk does not contain any lines"));
        }
        hunks.push(Hunk{path,kind});
        if hunks.len()>128 {return Err(Error::Budget);}
    }
    if hunks.is_empty(){return Err(Error::Syntax("No files were modified."));}
    Ok(hunks)
}

#[derive(Clone,Copy)]
struct Line<'a>{text:&'a str,end:&'a str}
fn source_lines(input:&str)->Vec<Line<'_>> {
    let mut lines=Vec::new();
    let bytes=input.as_bytes();let mut start=0;let mut i=0;
    while i<bytes.len() {
        if matches!(bytes[i],b'\r'|b'\n') {
            let e=i+if bytes[i]==b'\r'&&bytes.get(i+1)==Some(&b'\n'){2}else{1};
            lines.push(Line{text:&input[start..i],end:&input[i..e]});i=e;start=e;
        }else{i+=1;}
    }
    if start<input.len(){lines.push(Line{text:&input[start..],end:""});}
    lines
}
fn normalized(ch:char)->char {
    match ch {
        '‐'|'‑'|'‒'|'–'|'—'|'―'|'−'=>'-',
        '‘'|'’'|'‚'|'‛'=>'\'',
        '“'|'”'|'„'|'‟'=>'"',
        '\u{00a0}'|'\u{2002}'|'\u{2003}'|'\u{2004}'|'\u{2005}'|'\u{2006}'|'\u{2007}'|'\u{2008}'|'\u{2009}'|'\u{200a}'|'\u{202f}'|'\u{205f}'|'\u{3000}'=>' ',
        _=>ch,
    }
}
fn seek(lines:&[Line<'_>], pattern:&[&str], start:usize,eof:bool,deadline:Instant)->Result<Option<usize>,Error> {
    if pattern.is_empty(){return Ok(Some(start));}
    let Some(last)=lines.len().checked_sub(pattern.len()) else{return Ok(None);};
    let first=if eof{start.max(last)}else{start};
    for mode in 0..4 {
        for i in first..=last {
            if i%64==0&&Instant::now()>=deadline{return Err(Error::Budget);}
            if lines[i..i+pattern.len()].iter().zip(pattern).all(|(line,p)|match mode {
                0=>line.text==*p,1=>line.text.trim_end()==p.trim_end(),2=>line.text.trim()==p.trim(),
                _=>line.text.trim().chars().map(normalized).eq(p.trim().chars().map(normalized)),
            }) {return Ok(Some(i));}
        }
    }
    Ok(None)
}
fn mismatch(path:&str,lines:&[Line<'_>],pattern:&[&str],start:usize,context:bool,deadline:Instant)->Error {
    let earlier=if start>0{seek(lines,pattern,0,false,deadline).ok().flatten().filter(|&n|n<start)}else{None};
    let mut expected=pattern.iter().take(8).map(|s|s.chars().take(240).collect::<String>()).collect::<Vec<_>>().join("\n");
    if pattern.len()>8{expected.push_str("\n… (expected text truncated)");}
    Error::Match{path:path.into(),context,expected,earlier,start}
}
fn append_line(out:&mut String,text:&str,end:&str)->Result<(),Error>{
    if out.len()+text.len()+end.len()>MAX_TEXT_BYTES{return Err(Error::Budget);}
    out.push_str(text);out.push_str(end);Ok(())
}
fn update(input:&str,path:&str,chunks:&[Chunk<'_>],deadline:Instant)->Result<String,Error>{
    let (bom,text)=if let Some(s)=input.strip_prefix('\u{feff}'){("\u{feff}",s)}else{("",input)};
    let lines=source_lines(text);
    let preferred=lines.iter().find_map(|l|(!l.end.is_empty()).then_some(l.end)).unwrap_or("\n");
    let mut edits:Vec<(usize,usize,&[&str])>=Vec::new();
    let mut cursor=0;
    for chunk in chunks {
        if Instant::now()>=deadline{return Err(Error::Budget);}
        if let Some(anchor)=chunk.anchor {
            cursor=seek(&lines,&[anchor],cursor,false,deadline)?.ok_or_else(||mismatch(path,&lines,&[anchor],cursor,true,deadline))?+1;
        }
        if chunk.old.is_empty(){edits.push((lines.len(),0,&chunk.new));continue;}
        let mut old=chunk.old.as_slice();let mut new=chunk.new.as_slice();
        let mut found=seek(&lines,old,cursor,chunk.eof,deadline)?;
        if found.is_none()&&old.last()==Some(&""){
            old=&old[..old.len()-1];if new.last()==Some(&""){new=&new[..new.len()-1];}
            found=seek(&lines,old,cursor,chunk.eof,deadline)?;
        }
        let i=found.ok_or_else(||mismatch(path,&lines,old,cursor,false,deadline))?;
        let (mut a,mut b)=(0,0);
        for &(oc,nc) in &chunk.context {
            if oc>=old.len()||nc>=new.len(){break;}
            if a!=oc||b!=nc{edits.push((i+a,oc-a,&new[b..nc]));}
            a=oc+1;b=nc+1;
        }
        if a!=old.len()||b!=new.len(){edits.push((i+a,old.len()-a,&new[b..]));}
        cursor=i+old.len();
    }
    edits.sort_by_key(|e|e.0);
    let mut out=String::from(bom);let mut cursor=0;
    for (i,len,new) in edits {
        if i<cursor||i+len>lines.len(){return Err(Error::Syntax("Overlapping update chunks"));}
        for line in &lines[cursor..i]{append_line(&mut out,line.text,if line.end.is_empty(){preferred}else{line.end})?;}
        for line in new{append_line(&mut out,line,preferred)?;}
        cursor=i+len;
    }
    for line in &lines[cursor..]{append_line(&mut out,line.text,if line.end.is_empty(){preferred}else{line.end})?;}
    Ok(out)
}

type Mode=(u32,u32,u32);
struct Entry {parent:Stat,before:Option<Stat>,content:Option<String>,mode:Option<Mode>,changed:bool}
pub(super) struct Plan {files:BTreeMap<String,Entry>,summary:String}
fn resolve(root:&MutationRoot,raw:&str,allowed:&dyn Fn(&str)->bool)->Result<String,Error>{
    if raw.is_empty()||raw.len()>4096||raw.chars().any(char::is_control)||raw.split('/').any(|p|matches!(p,"."|".."|".git")||p.starts_with(".mcp-")){return Err(Error::Path);}
    let path=Path::new(raw);
    let path=if path.is_absolute() {
        if let Ok(p)=path.strip_prefix(root.path()){p}else{
            let mut components=path.components();components.next();
            match components.next(){Some(Component::Normal(n)) if n.to_str().is_some_and(|s|s.eq_ignore_ascii_case("workspace"))=>components.as_path(),_=>return Err(Error::Path)}
        }
    }else{path};
    let mut p=PathBuf::new();
    for component in path.components(){match component{Component::Normal(n)=>p.push(n),Component::CurDir=>{},_=>return Err(Error::Path)}}
    let p=p.to_str().filter(|p|!p.is_empty()&&allowed(p)).ok_or(Error::Path)?;
    Ok(p.into())
}
fn safe_existing(target:&Target<'_>,st:&Stat)->Result<File,MutationError>{
    if st.st_nlink!=1||st.st_mode&0o7000!=0||st.st_uid!=rustix::process::geteuid().as_raw()||st.st_mode&0o200==0 {
        return Err(Rejected("Target is not a plain writable singly-linked owned file"));
    }
    let file=target.open_existing_noatime(st)?;
    match fs::flistxattr_query(&file){Ok(0)|Err(rustix::io::Errno::NOTSUP)=>{},_=>return Err(Rejected("Cannot preserve extended file attributes"))}
    Ok(file)
}
fn load(root:&MutationRoot,path:&str)->Result<Entry,Error>{
    let target=root.snapshot_target(path)?;
    let parent=fs::fstat(&target.directory).map_err(|_|Error::Path)?;
    let before=target.metadata()?;
    let content=if let Some(st)=&before{
        let file=safe_existing(&target,st)?;
        let text=read_text(&file,st)?;
        if text.contains('\0'){return Err(Error::Mutation(Rejected("Target is not valid UTF-8 text")));}
        Some(text)
    }else{None};
    let mode=before.as_ref().map(|st|(st.st_uid,st.st_gid,st.st_mode&0o777));
    Ok(Entry{parent,before,content,mode,changed:false})
}
fn ensure(plan:&mut BTreeMap<String,Entry>,root:&MutationRoot,path:&str)->Result<(),Error>{
    if !plan.contains_key(path){
        if plan.len()>=MAX_PATHS{return Err(Error::Budget);}
        plan.insert(path.into(),load(root,path)?);
    }
    Ok(())
}
impl Plan {
    pub(super) fn prepare(args:Option<&Value>,root:&MutationRoot,permissions:Permissions,allowed:&dyn Fn(&str)->bool)->Result<Self,Error>{
        let patch=args.and_then(Value::as_object).filter(|o|o.len()==1).and_then(|o|o.get("patch")).and_then(Value::as_str).ok_or(Error::Arguments)?;
        if !permissions.read{return Err(Error::Permission("patch verification needs the Read files permission."));}
        let hunks=parse(patch)?;
        let mut files=BTreeMap::new();let mut added=Vec::new();let mut modified=Vec::new();let mut deleted=Vec::new();
        let deadline=Instant::now()+Duration::from_secs(10);
        for hunk in hunks{
            if Instant::now()>=deadline{return Err(Error::Budget);}
            let path=resolve(root,hunk.path,allowed)?;
            ensure(&mut files,root,&path)?;
            let entry=files.get_mut(&path).ok_or(Error::Path)?;
            match hunk.kind{
                Kind::Add(text)=>{
                    if !permissions.write{return Err(Error::Permission("this patch adds a file but Create files and folders is disabled."));}
                    if entry.content.is_some(){return Err(Error::Exists(path));}
                    entry.content=Some(text);entry.changed=true;added.push(hunk.path);
                }
                Kind::Delete=>{
                    if !permissions.write{return Err(Error::Permission("this patch deletes a file but Delete files is disabled."));}
                    if entry.content.take().is_none(){return Err(Error::Missing(path));}
                    entry.changed=true;deleted.push(hunk.path);
                }
                Kind::Update{destination,chunks}=>{
                    if !permissions.edit&&(destination.is_none()||chunks.iter().any(|c|c.old!=c.new)){return Err(Error::Permission("this patch updates a file but Edit files is disabled."));}
                    if destination.is_some()&&!permissions.write{return Err(Error::Permission("this patch moves a file but Move / rename is disabled."));}
                    let output=if chunks.is_empty(){
                        // Moving alone must not normalize the last line or BOM.
                        entry.content.take().ok_or_else(||Error::Missing(path.clone()))?
                    }else{
                        let input=entry.content.as_deref().ok_or_else(||Error::Missing(path.clone()))?;
                        let output=update(input,&path,&chunks,deadline)?;
                        // Even context-only updates can introduce a trailing
                        // newline. A move grant must not authorize that edit.
                        if !permissions.edit&&output!=input{return Err(Error::Permission("this patch updates a file but Edit files is disabled."));}
                        output
                    };
                    if let Some(destination)=destination {
                        let dest=resolve(root,destination,allowed)?;
                        if dest==path{return Err(Error::Path);}
                        let mode=entry.mode;
                        entry.content=None;entry.changed=true;
                        ensure(&mut files,root,&dest)?;
                        let dest_entry=files.get_mut(&dest).ok_or(Error::Path)?;
                        if dest_entry.content.is_some()||dest_entry.before.is_some(){return Err(Error::Exists(dest));}
                        dest_entry.content=Some(output);dest_entry.mode=mode;dest_entry.changed=true;
                    }else{entry.content=Some(output);entry.changed=true;}
                    modified.push(destination.unwrap_or(hunk.path));
                }
            }
        }
        let mut summary=String::from("Success. Updated the following files:\n");
        for (tag,paths) in [("A",added),("M",modified),("D",deleted)]{
            for path in paths {summary.push_str(tag);summary.push(' ');summary.push_str(path);summary.push('\n');}
        }
        Ok(Self{files,summary})
    }
    pub(super) fn paths(&self)->impl Iterator<Item=&str>{self.files.keys().map(String::as_str)}
    fn checked<'a>(root:&'a MutationRoot,path:&'a str,entry:&Entry,lock:bool)->Result<Target<'a>,MutationError>{
        let target=if lock{root.target(path)?}else{root.snapshot_target(path)?};
        let parent=fs::fstat(&target.directory).map_err(|_|Rejected("Cannot inspect patch directory"))?;
        if !same_inode(&entry.parent,&parent){return Err(Rejected("Patch directory changed during verification"));}
        target.check_directory()?;target.check_target(entry.before.as_ref())?;Ok(target)
    }
    pub(super) fn publish(self,root:&MutationRoot,audit:&mut dyn BatchAudit)->Result<String,MutationError>{
        // Recheck the whole plan after pre-turn capture, before any write.
        for (path,entry) in &self.files{Self::checked(root,path,entry,false)?;}
        let mut completed=0;
        // All destinations are published before deleting any source. A crash
        // during a move cannot remove the only copy of its contents.
        for delete in [false,true]{
            for (path,entry) in &self.files{
                if !entry.changed||entry.content.is_none()!=delete||(delete&&entry.before.is_none()){continue;}
                let result=(||{
                    let target=Self::checked(root,path,entry,true)?;
                    let file=entry.before.as_ref().map(|st|safe_existing(&target,st)).transpose()?;
                    if let Some(content)=&entry.content{
                        let original=file.as_ref().zip(entry.before.as_ref());
                        let mode=if original.is_none(){entry.mode}else{None};
                        write::publish_with_permissions(&target,original,content,mode,&mut |proof,_,_|audit.prepare_path(Some(proof)))
                    }else{
                        let st=entry.before.as_ref().ok_or(Rejected("Missing deletion target"))?;
                        let file=file.as_ref().ok_or(Rejected("Missing deletion descriptor"))?;
                        file.sync_all().map_err(|_|Rejected("Cannot sync deletion target"))?;
                        target.check_directory()?;target.check_target(Some(st))?;
                        if !same_snapshot(st,&fs::fstat(file).map_err(|_|Rejected("Cannot inspect deletion target"))?){return Err(Rejected("Deletion target changed"));}
                        audit.prepare_path(None)?;
                        target.check_directory()?;target.check_target(Some(st))?;
                        fs::unlinkat(&target.directory,target.name,AtFlags::empty()).map_err(|_|Rejected("Cannot delete patch target"))?;
                        fs::fsync(&target.directory).map_err(|_|Uncertain)?;
                        target.check_directory().map_err(|_|Uncertain)?;
                        target.check_target(None).map_err(|_|Uncertain)?;
                        if fs::fstat(file).map_err(|_|Uncertain)?.st_nlink!=0{return Err(Uncertain);}
                        Ok(())
                    }
                })();
                if let Err(error)=audit.finish_path(result){return Err(if completed>0{Uncertain}else{error});}
                completed+=1;
                #[cfg(feature="test-hooks")]
                if completed==1&&std::env::var("VEYL_TEST_COS_PATCH_CRASH").as_deref()==Ok("after_first_publication"){
                    let _=rustix::process::kill_process(rustix::process::getpid(),rustix::process::Signal::KILL);
                }
            }
        }
        Ok(self.summary)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn move_only_requires_destination_and_rejects_empty_context(){
        let hunks=parse("*** Begin Patch\n*** Update File: a\n*** Move to: b\n*** End Patch").unwrap();
        assert!(matches!(&hunks[0].kind,Kind::Update{destination:Some("b"),chunks} if chunks.is_empty()));
        assert!(parse("*** Begin Patch\n*** Update File: a\n*** End Patch").is_err());
        assert!(parse("*** Begin Patch\n*** Update File: a\n*** Move to: b\n@@\n*** End Patch").is_err());
    }
    #[test]
    fn mixed_endings_and_unicode_context(){
        let p=parse("*** Begin Patch\n*** Update File: a\n@@ anchor\n-old\n+new\n context\n@@\n-last - line\n+tail\n*** End Patch").unwrap();
        let Kind::Update{chunks,..}=&p[0].kind else{panic!("expected update")};
        assert_eq!(update("\u{feff}anchor\r\nold\r\ncontext\nlast — line","a",chunks,Instant::now()+Duration::from_secs(1)).unwrap(),"\u{feff}anchor\r\nnew\r\ncontext\ntail\r\n");
    }
    #[test]
    fn rejects_invalid_empty_update(){
        assert_eq!(parse("*** Begin Patch\n*** Update File: a\n@@\n*** End Patch").err().unwrap().render(),"apply_patch verification failed: invalid hunk at line 2, Update hunk does not contain any lines");
    }
}
