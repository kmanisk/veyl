//! Explicit outbound MCP OAuth for an existing registered public client.
//! Never reuses the inbound MCP bearer or shares one user's token with another.
//! Reauthorization is local/operator-driven. The prior credential is not
//! replaced until the exact issuer, callback, PKCE exchange and scopes pass.
use std::{
    collections::BTreeSet, io::{self, Read, Write}, net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf}, time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hyper::Uri;
use mcp_gateway::http_common::oauth_http::{encode_oauth_component as enc, parse_oauth_form};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::http::operator::{PolicyFile, verify_approvals};
use super::{Catalog, Server, Transport, http, private_input, valid_token};

pub(super) const REAUTH: &str = r#"{"code":"SCOPE_REAUTHORIZATION_REQUIRED","message":"Upstream OAuth credentials are missing, expired or insufficient. Complete local operator reauthorization."}"#;

// Distinguish a local credential admission failure from an upstream response.
// Only this type may select the structured reauthorization result.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReauthRequired;

impl std::fmt::Display for ReauthRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(REAUTH)
    }
}

impl std::error::Error for ReauthRequired {}

pub(super) fn reauth_required(error: &io::Error) -> bool {
    error.get_ref().is_some_and(|cause| cause.is::<ReauthRequired>())
}

#[derive(Clone, Copy)]
pub(crate) struct Principal<'a> {
    pub(crate) id: &'a str,
    pub(crate) digest: [u8; 32],
}

pub(super) struct Config {
    issuer: String,
    authorization: Uri,
    token: Uri,
    route: SocketAddr,
    client_id: String,
    redirect: Uri,
    scopes: BTreeSet<String>,
}

fn https(raw: &str) -> Option<Uri> {
    if raw.len() > 600 || raw.contains('#') || raw.chars().any(char::is_control) { return None; }
    let uri: Uri = raw.parse().ok()?;
    if uri.scheme_str() != Some("https") || uri.authority()?.as_str().contains('@') || uri.query().is_some() { return None; }
    Some(uri)
}
fn scope_valid(scope: &str) -> bool {
    !scope.is_empty() && scope.len() <= 128 &&
        scope.bytes().all(|b| matches!(b,0x21|0x23..=0x5b|0x5d..=0x7e))
}
fn scopes(value: &Value) -> Option<BTreeSet<String>> {
    let list = value.as_array()?;
    if list.is_empty() || list.len() > 32 {return None;}
    let mut set = BTreeSet::new();
    for v in list {
        let s = v.as_str()?;
        if !scope_valid(s) || !set.insert(s.to_owned()) {return None;}
    }
    Some(set)
}
fn response_scopes(raw: &str) -> Option<BTreeSet<String>> {
    if raw.len() > 4096 { return None; }
    let mut set = BTreeSet::new();
    for s in raw.split(' ') {
        if set.len() >= 32 || !scope_valid(s) || !set.insert(s.to_owned()) {return None;}
    }
    Some(set)
}

impl Config {
    pub(super) fn parse(raw: &Value) -> Result<Self, String> {
        let obj = raw.as_object().ok_or("Invalid outbound OAuth configuration")?;
        if obj.keys().any(|k| !matches!(k.as_str(),"issuer"|"authorization_endpoint"|"token_endpoint"|"token_connect_ip"|"client_id"|"redirect_uri"|"required_scopes")) {
            return Err("Unknown outbound OAuth configuration field".into());
        }
        let field = |k: &str| obj.get(k).and_then(Value::as_str).ok_or("Missing outbound OAuth field");
        let issuer = field("issuer")?;
        https(issuer).ok_or("OAuth issuer must be pinned HTTPS without query or fragment")?;
        let authorization = https(field("authorization_endpoint")?).ok_or("Invalid OAuth authorization endpoint")?;
        let token_raw = field("token_endpoint")?;
        https(token_raw).ok_or("Invalid OAuth token endpoint")?;
        let ip = obj.get("token_connect_ip").map(|v|v.as_str().ok_or("Invalid token route")).transpose()?;
        let (token, route) = http::endpoint(token_raw, ip).map_err(|_|"Invalid pinned OAuth token route")?;
        let client_id = field("client_id")?;
        if client_id.is_empty() || client_id.len() > 256 || client_id.chars().any(char::is_control) {
            return Err("Invalid registered OAuth client".into());
        }
        let redirect: Uri = field("redirect_uri")?.parse().map_err(|_|"Invalid OAuth callback")?;
        if redirect.scheme_str()!=Some("http") || redirect.host()!=Some("127.0.0.1") ||
            redirect.port_u16().is_none_or(|p|p<1024) || redirect.path()!="/oauth/callback" ||
            redirect.query().is_some() || redirect.authority().is_none_or(|a|a.as_str().contains('@')) ||
            field("redirect_uri")?.contains('#') {
            return Err("OAuth callback must be a registered unprivileged loopback URI".into());
        }
        Ok(Self {issuer:issuer.to_owned(), authorization, token, route,
            client_id:client_id.to_owned(), redirect, scopes:scopes(&raw["required_scopes"]).ok_or("Invalid required OAuth scopes")?})
    }
    pub(super) fn metadata(&self, server: &Server) -> Result<Value,String> {
        Ok(json!({"binding":self.binding(server)?,"scopes":self.scopes}))
    }
    // Required scopes are deliberately excluded: an old grant remains bound
    // to the same endpoint while the operator requests an incremental upgrade.
    fn binding(&self, server: &Server) -> Result<String, String> {
        let Transport::Http {uri,route,private_ca,..} = &server.transport else {
            return Err("OAuth requires HTTPS".into());
        };
        let input = json!(["VEYL-OUTBOUND-OAUTH-V1",self.issuer,self.authorization.to_string(),
            self.token.to_string(),self.route.to_string(),self.client_id,self.redirect.to_string(),
            uri.to_string(),route.to_string(),private_ca]);
        Ok(format!("{:x}",Sha256::digest(input.to_string())))
    }
}

#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    version: u8,
    binding: String,
    access_token: String,
    refresh_token: Option<String>,
    scopes: BTreeSet<String>,
    expires_at: u64,
}
impl Credential {
    fn valid(&self, binding: &str) -> bool {
        self.version==1 && self.binding==binding && !self.scopes.is_empty() &&
            self.scopes.len()<=32 && self.scopes.iter().all(|s|scope_valid(s)) &&
            valid_token(self.access_token.clone()).is_ok_and(|v|v==self.access_token) &&
            self.refresh_token.as_ref().is_none_or(|t| valid_token(t.clone()).is_ok_and(|v|v==*t))
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}
fn path(config: &Path,id: &str,p: Principal<'_>) -> Result<PathBuf,String> {
    if !super::server_name(id) {return Err("Invalid server identifier".into());}
    let mut h=Sha256::new();
    h.update(b"VEYL-OUTBOUND-OAUTH-OWNER-V1\0");
    h.update(config.as_os_str().as_encoded_bytes());
    h.update([0]);
    h.update(p.id.as_bytes());
    h.update([0]);
    h.update(p.digest);
    Ok(config.parent().ok_or("Invalid config path")?.join(format!(".mcp-upstream-{id}.oauth-{:x}",h.finalize())))
}
fn load(path: &Path,binding: &str) -> Result<Option<(Credential,[u8;32])>,String> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind()==io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Cannot inspect OAuth credential".into()),
        Ok(_) => {}
    }
    let bytes=crate::http::admission::read_config(path)?;
    let value=crate::http::operator::parse_unique_json(&bytes).map_err(|_|"Invalid OAuth credential")?;
    let credential:Credential=serde_json::from_value(value).map_err(|_|"Invalid OAuth credential")?;
    if !credential.valid(binding) {return Err("OAuth credential binding or format mismatch".into());}
    Ok(Some((credential,Sha256::digest(bytes).into())))
}

pub(super) fn access(config:&Path,id:&str,server:&Server,p:Option<Principal<'_>>) -> Result<String,ReauthRequired> {
    let auth=server.oauth.as_ref().ok_or(ReauthRequired)?;
    let p=p.ok_or(ReauthRequired)?;
    let file=path(config,id,p).map_err(|_|ReauthRequired)?;
    let binding=auth.binding(server).map_err(|_|ReauthRequired)?;
    let (cred,_)=load(&file,&binding).map_err(|_|ReauthRequired)?.ok_or(ReauthRequired)?;
    if cred.expires_at<=unix_now().saturating_add(5) || cred.scopes!=auth.scopes {return Err(ReauthRequired);}
    Ok(cred.access_token)
}

fn random() -> Result<String,String> {
    let mut bytes=[0u8;32];
    getrandom::fill(&mut bytes).map_err(|_|"Secure randomness unavailable")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
fn form(pairs:&[(&str,&str)]) -> String {
    pairs.iter().map(|(k,v)|format!("{}={}",enc(k),enc(v))).collect::<Vec<_>>().join("&")
}

fn callback(stream:&mut TcpStream,redirect:&Uri,state:&str,issuer:&str,deadline:Instant) -> Result<Option<String>,()> {
    stream.set_read_timeout(Some(Duration::from_secs(2))).map_err(|_|())?;
    stream.set_write_timeout(Some(Duration::from_secs(2))).map_err(|_|())?;
    let mut data=[0u8;8192];
    let mut used=0;
    while used<data.len() {
        let remaining=deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero(){return Err(());}
        stream.set_read_timeout(Some(remaining.min(Duration::from_secs(2)))).map_err(|_|())?;
        let n=stream.read(&mut data[used..]).map_err(|_|())?;
        if n==0 {return Err(());}
        used+=n;
        if data[..used].windows(4).any(|v|v==b"\r\n\r\n"){break;}
    }
    let raw=std::str::from_utf8(&data[..used]).map_err(|_|())?;
    let (headers,rest)=raw.split_once("\r\n\r\n").ok_or(())?;
    if !rest.is_empty(){return Err(());}
    let mut lines=headers.split("\r\n");
    let mut first=lines.next().ok_or(())?.split(' ');
    if first.next()!=Some("GET"){return Err(());}
    let target=first.next().ok_or(())?;
    if first.next()!=Some("HTTP/1.1")||first.next().is_some(){return Err(());}
    let mut hosts=lines.filter_map(|line|line.split_once(':')).filter(|(k,_)|k.eq_ignore_ascii_case("host"));
    if hosts.next().map(|(_,v)|v.trim())!=redirect.authority().map(|v|v.as_str())||hosts.next().is_some(){return Err(());}
    let (path,query)=target.split_once('?').ok_or(())?;
    if path!=redirect.path(){return Err(());}
    let fields=parse_oauth_form(query.as_bytes()).ok_or(())?;
    if fields.keys().any(|k|!matches!(k.as_str(),"state"|"code"|"iss"|"error"|"error_description"|"error_uri")) {return Err(());}
    let supplied=fields.get("state").ok_or(())?;
    if !bool::from(state.as_bytes().ct_eq(supplied.as_bytes())) || fields.get("iss").map(String::as_str)!=Some(issuer) {
        return Err(());
    }
    if fields.contains_key("error") && !fields.contains_key("code"){return Ok(None);}
    if fields.contains_key("error"){return Err(());}
    let code=fields.get("code").filter(|v|!v.is_empty()&&v.len()<=4096).ok_or(())?;
    Ok(Some(code.clone()))
}

fn authorize(auth:&Config,resource:&str,scope:&str) -> Result<(String,String),String> {
    let state=random()?;
    let verifier=random()?;
    let challenge=URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let port=auth.redirect.port_u16().ok_or("Missing callback port")?;
    let listener=TcpListener::bind(("127.0.0.1",port)).map_err(|_|"Cannot bind registered OAuth callback")?;
    listener.set_nonblocking(true).map_err(|_|"Cannot configure OAuth callback")?;
    let query=form(&[("response_type","code"),("client_id",&auth.client_id),
        ("redirect_uri",&auth.redirect.to_string()),("scope",scope),("resource",resource),
        ("state",&state),("code_challenge",&challenge),("code_challenge_method","S256")]);
    // Only the local authorization URL contains the nonce. Never print code or tokens.
    println!("AUTHORIZATION_URL={}?{}",auth.authorization,query);
    io::stdout().flush().map_err(|_|"Cannot display authorization URL")?;
    let deadline=Instant::now()+Duration::from_secs(180);
    while Instant::now()<deadline {
        match listener.accept() {
            Ok((mut stream,peer)) if peer.ip().is_loopback()=>{
                let result=callback(&mut stream,&auth.redirect,&state,&auth.issuer,deadline.min(Instant::now()+Duration::from_secs(2)));
                let response=if matches!(&result,Ok(Some(_))) {"200 OK"} else {"400 Bad Request"};
                let _=write!(stream,"HTTP/1.1 {response}\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\nContent-Length: 30\r\n\r\nReturn to Veyl for the result.");
                match result {
                    Ok(Some(code))=>return Ok((code,verifier)),
                    Ok(None)=>return Err("OAuth authorization cancelled".into()),
                    Err(())=>continue,
                }
            }
            Ok(_)=>continue,
            Err(e) if e.kind()==io::ErrorKind::WouldBlock=>std::thread::sleep(Duration::from_millis(25)),
            Err(_)=>return Err("OAuth callback unavailable".into()),
        }
    }
    Err("OAuth authorization timed out".into())
}

fn response(value:Value,binding:String,required:&BTreeSet<String>,old_refresh:Option<String>) -> Result<Credential,String> {
    let denied=||"OAuth token exchange returned an invalid or insufficient grant".to_owned();
    if !value.is_object() || value.get("error").is_some() ||
        !value["token_type"].as_str().is_some_and(|s|s.eq_ignore_ascii_case("bearer")) {
        return Err(denied());
    }
    let granted=response_scopes(value["scope"].as_str().ok_or_else(denied)?).ok_or_else(denied)?;
    if &granted!=required {return Err(denied());}
    let expires=value["expires_in"].as_u64().filter(|n|*n>5&&*n<=31_536_000).ok_or_else(denied)?;
    let access_token=value["access_token"].as_str().ok_or_else(denied)?;
    let validated=valid_token(access_token.to_owned()).map_err(|_|denied())?;
    if validated!=access_token{return Err(denied());}
    let access_token=validated;
    let refresh_token=match value.get("refresh_token"){
        Some(v)=>{
            let raw=v.as_str().ok_or_else(denied)?;
            let validated=valid_token(raw.to_owned()).map_err(|_|denied())?;
            if validated!=raw{return Err(denied());}
            Some(validated)
        }
        None=>old_refresh,
    };
    Ok(Credential {version:1,binding,access_token,refresh_token,scopes:granted,expires_at:unix_now().saturating_add(expires)})
}

fn selection<'a>(catalog:&'a Catalog,id:&str) -> Result<(&'a Server,&'a Config),String> {
    let server=catalog.0.get(id).filter(|s|!s.disabled).ok_or("Unknown or disabled upstream")?;
    Ok((server,server.oauth.as_ref().ok_or("Upstream has no registered OAuth configuration")?))
}

/// Local operator flow. Do not hold the authorization lock during browser
/// interaction. CAS the exact policy and old credential before publishing.
pub(super) fn run(config:&Path,params:&[&str]) -> Result<Value,String> {
    let [op,id,client_id]=params else {return Err("usage: oauth-signin|oauth-refresh ID CLIENT".into());};
    if rustix::process::geteuid().is_root() { return Err("Use the local unprivileged operator identity".into()); }
    let policy=PolicyFile::lock(config,false)?;
    let settings=policy.snapshot()?;
    verify_approvals(&settings)?;
    let client=settings.clients.iter().find(|c|c.id==*client_id && !c.is_disabled() &&
        c.expires_at>unix_now() && c.upstreams.servers.contains(*id) &&
        c.tools.contains(&crate::tools::registry::Tool::UpstreamsCall)).ok_or("OAuth requires an enabled explicitly granted client")?;
    let principal=Principal{id:&client.id,digest:client.credential_digest()};
    let (server,auth)=selection(&settings.upstreams,id)?;
    let binding=auth.binding(server)?;
    let path=path(config,id,principal)?;
    let previous=load(&path,&binding)?;
    let old_digest=previous.as_ref().map(|(_,hash)|*hash);
    let scope=auth.scopes.iter().map(String::as_str).collect::<Vec<_>>().join(" ");
    let Transport::Http{uri,private_ca,..}=&server.transport else{return Err("OAuth requires HTTPS".into());};
    let resource=uri.to_string();
    let ca=if *private_ca {Some(private_input(config,id,"ca.pem").map_err(|_|"OAuth trust roots unavailable")?)} else {None};
    let policy_digest=settings.digest;
    drop(policy);
    let refresh=*op=="oauth-refresh";
    let (body,old_refresh)=if refresh {
        let old=previous.and_then(|(c,_)|c.refresh_token).ok_or("No refresh token; sign in locally")?;
        (form(&[("grant_type","refresh_token"),("refresh_token",&old),("client_id",&auth.client_id),
            ("scope",&scope),("resource",&resource)]),Some(old))
    } else if *op=="oauth-signin" {
        let (code,verifier)=authorize(auth,&resource,&scope)?;
        (form(&[("grant_type","authorization_code"),("code",&code),("code_verifier",&verifier),
            ("redirect_uri",&auth.redirect.to_string()),("client_id",&auth.client_id),("resource",&resource)]),None)
    } else {return Err("Invalid OAuth operation".into());};
    let http=http::Http::new(auth.token.clone(),auth.route,None,ca).map_err(|_|"OAuth TLS configuration unavailable")?;
    let value=http.exchange_token(body,Instant::now()+Duration::from_secs(20)).map_err(|_|"OAuth token exchange failed; existing credential unchanged")?;
    let next=response(value,binding.clone(),&auth.scopes,old_refresh)?;
    let policy=PolicyFile::lock(config,true)?;
    let current=policy.snapshot()?;
    verify_approvals(&current)?;
    if current.digest!=policy_digest || load(&path,&binding)?.as_ref().map(|(_,hash)|*hash)!=old_digest {
        return Err("OAuth policy or credential changed; existing credential unchanged".into());
    }
    let bytes=serde_json::to_vec(&next).map_err(|_|"OAuth credential encoding failed")?;
    use mcp_gateway::security::audit::{AuditSink, AuditPhase};
    let ledger=current.audit_log.as_deref().ok_or("OAuth credential rotation requires an audit ledger")?;
    let audit=AuditSink::open_with_limits(ledger,current.audit_limits).map_err(|_|"OAuth audit unavailable")?;
    let record=|phase| audit.record_upstream_change(op,id,Some(client_id),None,phase,unix_now());
    record(AuditPhase::Intent).map_err(|_|"Cannot audit OAuth publication intent")?;
    if policy.replace_upstream_oauth(path.file_name().ok_or("Invalid credential path")?,&bytes).is_err() {
        let _=record(AuditPhase::Uncertain);
        return Err("OAuth publication failed or uncertain; inspect locally before retrying".into());
    }
    record(AuditPhase::Success).map_err(|_|"OAuth published; audit outcome uncertain, inspect locally")?;
    Ok(json!({"status":"authorized","server":id,"client":client_id,"scopes":next.scopes,"expires_at":next.expires_at}))
}

#[cfg(test)]
mod reauth_tests {
    use super::*;

    #[test]
    fn only_typed_local_admission_error_selects_reauthorization() {
        assert!(reauth_required(&io::Error::other(ReauthRequired)));
        assert!(!reauth_required(&io::Error::other(REAUTH)));
        assert!(!reauth_required(&io::ErrorKind::Interrupted.into()));
    }
}
