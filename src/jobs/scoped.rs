//! Operator-authorized, generation-bound Standard snapshot jobs. The caller
//! supplies a server-created operation, never a client-provided policy.
use super::*;
use super::config::Profile;
use crate::http::admission::{Client,Configuration};
use mcp_gateway::security::policy::ExecutionMode;
use crate::tools::registry::Tool;
use serde::{Deserialize,Serialize};
use serde_json::{Value,json};
use sha2::{Digest,Sha256};

#[derive(Clone,Debug,PartialEq,Eq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScopedOperation {
    pub request_id:String,
    pub commit:String,
    pub tree:String,
    pub profile:ReviewProfile,
    pub read_only:bool,
}
impl ScopedOperation {
    pub fn valid(&self)->bool{
        let hex=|s:&str|s.bytes().all(|b|matches!(b,b'a'..=b'f'|b'0'..=b'9'));
        self.request_id.len()==64 && hex(&self.request_id)
            && matches!(self.commit.len(),40|64) && self.tree.len()==self.commit.len()
            && hex(&self.commit) && hex(&self.tree) && self.profile.argv_sha256.len()==64
            && hex(&self.profile.argv_sha256) && (1..=300).contains(&self.profile.timeout_seconds)
            && (10..=100).contains(&self.profile.cpu_percent)
            && (16*1024*1024..=256*1024*1024).contains(&self.profile.memory_bytes)
            && (1..=65536).contains(&self.profile.max_output_bytes)
    }
    pub(super) fn matches_profile(&self,name:&str,p:&Profile)->bool{
        self.profile.name==name && self.profile.argv_sha256==p.argv_hash()
            && self.profile.timeout_seconds==p.timeout_seconds && self.profile.cpu_percent==p.cpu_percent
            && self.profile.memory_bytes==p.memory_bytes && self.profile.max_output_bytes==p.max_output_bytes
            && !p.interactive && !p.pty && !p.extended_runtime && !p.head_tail
    }
    pub fn eligible(&self,c:&Client)->bool{
        let required=if self.read_only{Tool::ReviewRun}else{Tool::WorkerInbox};
        self.valid() && !c.is_disabled() && c.expires_at>crate::http::unix_seconds()
            && c.mode==ExecutionMode::Standard && c.extra_roots.is_empty() && c.job_extra_roots.is_empty()
            && c.tools.contains(&required) && c.actions.contains(&required.action())
            && !c.denied_actions.contains(&required.action())
            // A scoped principal may observe/cancel its own admitted jobs,
            // but cannot bypass its offer through generic job or file tools.
            && c.tools.iter().all(|t|matches!(t,Tool::WorkerInbox|Tool::ReviewRun
                |Tool::JobStatus|Tool::JobLogs|Tool::JobWait|Tool::JobCancel|Tool::ListJobs))
            && self.profile.timeout_seconds<=c.job_runtime_limit_seconds && self.profile.cpu_percent<=c.job_cpu_percent_limit
            && self.profile.memory_bytes<=c.job_memory_bytes_limit && self.profile.max_output_bytes<=c.job_output_limit_bytes
    }
    fn key(&self,owner:&str)->String{
        let mut h=Sha256::new();h.update(owner.as_bytes());h.update([0]);h.update(self.request_id.as_bytes());format!("{:x}",h.finalize())
    }
}
/// Disjoint from every configured Standard file root. Ambient native host
/// access is deliberately outside the single-UID sandbox threat model.
pub(crate) fn scoped_root_safe(settings:&Configuration)->bool{
    let base=PathBuf::from(format!("/tmp/veyl-worktrees-{}",rustix::process::geteuid().as_raw()));
    settings.clients.iter().all(|c|{
        c.mode!=ExecutionMode::Standard || c.is_disabled() ||
            (!base.starts_with(&c.root) && !c.root.starts_with(&base) &&
                c.extra_roots.is_empty() && c.job_extra_roots.is_empty())
    })
}
impl Jobs {
    pub(crate) fn scoped_start(&self,client:&Client,operation:&ScopedOperation)->Result<Value,String>{
        if !self.available() || !operation.eligible(client) || self.scopes.is_none(){
            return Err("Scoped job requires explicit Standard profile grant and resource manager".into());
        }
        let profile=self.profiles.scoped_profile(&operation.profile.name,operation.read_only).filter(|p|operation.matches_profile(&operation.profile.name,p))
            .ok_or("Scoped job profile changed")?;
        let root=JobRoot::open(&client.root).map_err(|_|"Scoped job root unavailable")?;
        let policy=JobPolicy{
            goal_binding:None,confined_authority:None,scoped_operation:Some(operation),oauth_family:false,oauth_bounded_workspace:false,
            yolo:false,session:None,native_authority:None,oauth:None,full:false,
            job_runtime_limit_seconds:client.job_runtime_limit_seconds,native_default_timeout:None,
            job_cpu_percent_limit:client.job_cpu_percent_limit,job_memory_bytes_limit:client.job_memory_bytes_limit,
            job_output_limit_bytes:client.job_output_limit_bytes,job_retention_count:client.job_retention_count,
            broad:None,workspace_mounts:Some(&[]),
        };
        let (receipt,_)=self.start(&client.id,&root,operation.profile.name.clone(),profile,policy,
            Some(&operation.request_id),Some(&client.root),false).map_err(|_|"Scoped job admission uncertain")?;
        Ok(receipt.status())
    }
    pub(crate) fn scoped_status(&self,owner:&str,workspace:&Path,op:&ScopedOperation)->Result<Option<Value>,String>{
        let read=||->io::Result<Option<Value>>{
            let _transaction=self.store.lock(false)?;
            let mut found=None;
            let key=op.key(owner);
            for id in self.store.jobs()?{
                let job=self.store.job(&id)?;
                let Some(r)=self.read_if_published(&job)? else{continue};
                if r.client_id!=owner || r.request_key.as_deref()!=Some(&key){continue;}
                if found.is_some() || !r.goal_pending || r.scoped_operation.as_ref()!=Some(op)
                    || r.root!=workspace || r.cwd!=workspace || r.profile!=op.profile.name
                    || r.argv_sha256!=op.profile.argv_sha256 || r.timeout_seconds!=op.profile.timeout_seconds
                    || r.cpu_percent!=op.profile.cpu_percent || r.memory_bytes!=op.profile.memory_bytes
                    || r.max_output_bytes!=op.profile.max_output_bytes || !r.ephemeral_worktree
                    || r.worktree_repo.as_deref()!=Some(workspace) || r.full || r.yolo || !r.isolated
                    || r.native_authority.is_some() || r.oauth_family || r.broad.is_some() || r.session.is_some()
                    || r.oauth.is_some() || !r.sandbox_roots.is_empty() || r.head_tail {
                    return Err(invalid());
                }
                let mut status=r.status();
                status["receipt_sha256"]=json!(job.read_with_digest()?.1);
                found=Some(status);
            }
            Ok(found)
        };
        read().map_err(|_|"Scoped receipt missing or mismatched".into())
    }
    pub(crate) fn release_scoped_pin(&self,owner:&str,id:&str,op:&ScopedOperation,proof_digest:&str)->io::Result<()>{
        release_pin(&self.store,owner,id,op,proof_digest)
    }
}

pub(crate) fn release_review_pin(state:&Path,owner:&str,id:&str,op:&ScopedOperation,proof_digest:&str)->io::Result<()>{
    let store=Store::open(state,false)?;
    release_pin(&store,owner,id,op,proof_digest)
}

fn release_pin(store:&Store,owner:&str,id:&str,op:&ScopedOperation,proof_digest:&str)->io::Result<()>{
        let _transaction=store.lock(false)?;
        let job=match store.job(id){Ok(j)=>j,Err(e) if e.kind()==ErrorKind::NotFound=>return Ok(()),Err(e)=>return Err(e)};
        let (mut r,digest)=job.read_with_digest()?;
        if r.client_id!=owner || r.request_key.as_deref()!=Some(&op.key(owner))
            || r.scoped_operation.as_ref()!=Some(op) || r.state!=receipt::State::Exited
            || r.exit_code!=Some(0) || r.worktree_cleaned!=Some(true)
            || !r.resource_ceilings_enforced {
            return Err(invalid());
        }
        // A retained proof describes the original, still-pinned receipt.
        // Unpin changes the digest; a replay must not rewrite it again.
        if !r.goal_pending { return Ok(()); }
        if digest!=proof_digest { return Err(invalid()); }
        let _lease=job.idle_lease()?.ok_or_else(invalid)?;
        r.goal_pending=false;
        job.save(&r)
}
