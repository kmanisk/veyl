//! Dedicated, foreground-owned OAuth ingress. No persistent Serve mutation.
//! Tailscaled removes a Foreground session when its IPN bus connection closes.
use super::{API, SOCKET, entries, local_request, node_allows_funnel, state_object};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Method, Request, StatusCode, body::Incoming, client::conn::http1, header};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use std::{net::{Ipv4Addr, SocketAddrV4}, path::{Path, PathBuf}, time::Duration};
use tokio::{net::UnixStream, task::JoinHandle};

mod shared;
pub(crate) use shared::{
    guard_main as shared_guard_main, recover_if_owned as recover_shared,
    validate_port as validate_shared_port,
};

pub(crate) fn runtime_health(config: &Path, runtime: &Value) -> Value {
    let url = runtime["public_mcp_url"].as_str().unwrap_or_default();
    let fallback = || json!({"state":"unavailable-or-colliding","public":false,
        "mcp":url,"provider":"tailscale"});
    if url.ends_with("/veyl-oauth/mcp") {
        return shared::health(config,runtime).unwrap_or_else(|_|fallback());
    }
    // Dedicated ingress uses a foreground lease; inspect the actual lease
    // config and require exactly one matching route, never infer from URL.
    let result = || -> Result<Value,String> {
        let uri: hyper::Uri = url.parse().map_err(|_|"Invalid runtime URL")?;
        let host = uri.host().ok_or("Missing runtime host")?;
        let port = uri.port_u16().unwrap_or(443);
        if !matches!(port,443|8443|10000) { return Err("Invalid runtime port".into()); }
        let target: SocketAddrV4 = runtime["mcp_listen"].as_str().ok_or("Missing listener")?.parse().map_err(|_|"Invalid listener")?;
        let socket = runtime["tailscale_localapi_socket"].as_str().map(PathBuf::from).unwrap_or_else(||PathBuf::from(SOCKET));
        if !socket.is_absolute() || !socket.symlink_metadata().is_ok_and(|m|std::os::unix::fs::FileTypeExt::is_socket(&m.file_type())) {
            return Err("Runtime LocalAPI socket unavailable".into());
        }
        let plan = Plan{socket,origin:dedicated_origin(host,port),host:host.into(),port};
        let expected = plan.config(target)?;
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_|"LocalAPI runtime unavailable")?;
        let (state,_) = rt.block_on(local_request(&plan.socket,Method::GET,API,None,vec![]))?;
        let mut state = state_object(state)?;
        let ids:Vec<_> = entries(&state,"Foreground")?.filter(|(_,scope)| **scope==expected).map(|(id,_)|id.clone()).collect();
        if ids.len()!=1 { return Err("Dedicated ingress lease not found".into()); }
        state["Foreground"].as_object_mut().ok_or("Invalid foreground state")?.remove(&ids[0]);
        free_port(&state,port)?;
        Ok(json!({"state":"active","public":true,"mcp":url,"provider":"tailscale","route":"dedicated-oauth",
            "dashboard":runtime["admin_listen"].as_str().map(|a|format!("http://{a}/dashboard"))}))
    };
    result().unwrap_or_else(|_|fallback())
}

const WATCH: &str = "/localapi/v0/watch-ipn-bus?mask=18";
const STATUS: &str = "/localapi/v0/status?peers=false";
const TIMEOUT: Duration = Duration::from_secs(4);

pub(crate) struct Plan {
    socket: PathBuf,
    origin: String,
    host: String,
    port: u16,
}

fn hostname(status: &Value) -> Result<String, String> {
    let name = status["Self"]["DNSName"].as_str().unwrap_or_default().trim_end_matches('.');
    if status["BackendState"] != "Running" || !name.ends_with(".ts.net") || name.split('.').count()<4
        || name.len()>253 || name.split('.').any(|label| label.is_empty() || label.len()>63
            || label.starts_with('-') || label.ends_with('-') || !label.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-'))
        || !status["CertDomains"].as_array().is_some_and(|v|v.iter().any(|d|d==name))
    {
        return Err("Tailscale must be running with MagicDNS and HTTPS enabled (run 'tailscale up' and enable MagicDNS and HTTPS certificates in Tailscale admin DNS settings)".into());
    }
    Ok(name.to_owned())
}

fn free_port(state: &Value, port: u16) -> Result<(), String> {
    if !state.is_object() {return Err("Invalid Serve state".into());}
    let check=|scope:&Value|->Result<(),String>{
        if !scope.is_object(){return Err("Invalid foreground Serve state".into());}
        let same=|key:&str|key.rsplit_once(':').and_then(|(_,p)|p.parse::<u16>().ok())==Some(port);
        if entries(scope,"TCP")?.any(|(k,_)|k.parse::<u16>()==Ok(port))
            || entries(scope,"Web")?.any(|(k,_)|same(k))
            || entries(scope,"AllowFunnel")?.any(|(k,_)|same(k))
        {return Err(format!("HTTPS port {port} is already occupied"));}
        Ok(())
    };
    check(state)?;
    for (_,foreground) in entries(state,"Foreground")? {check(foreground)?;}
    Ok(())
}

// Startup retries are restricted to read-only readiness probes. Do not
// retry policy, ownership, permission, or configuration failures.
struct DetectionError {
    message: String,
    transient: bool,
}

impl DetectionError {
    fn transient(message: impl Into<String>) -> Self {
        Self { message: message.into(), transient: true }
    }

    fn local_api(message: String) -> Self {
        match message.as_str() {
            "Cannot reach local tailscaled socket"
            | "Tailscale LocalAPI handshake failed"
            | "Tailscale LocalAPI request failed"
            | "Tailscale LocalAPI timed out" => Self::transient(message),
            _ => message.into(),
        }
    }
}

impl From<String> for DetectionError {
    fn from(message: String) -> Self {
        Self { message, transient: false }
    }
}

impl From<&str> for DetectionError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

pub(crate) fn dedicated_origin(host:&str, port:u16)->String {
    if port == 443 {format!("https://{host}")} else {format!("https://{host}:{port}")}
}

fn is_retired_veyl_443_handler(key: &str, value: &Value) -> bool {
    let Some(text) = value.as_object().filter(|m| m.len() == 1).and_then(|m| m.get("Text")).and_then(Value::as_str) else {
        return false;
    };
    match key {
        "/veyl/" => text == "Veyl public MCP disabled",
        "/veyl/.well-known/veyl-serve" => text.starts_with("Veyl route "),
        "/veyl-oauth/"
        | "/.well-known/oauth-protected-resource/veyl-oauth/mcp"
        | "/.well-known/oauth-authorization-server/veyl-oauth" => text == "Veyl OAuth MCP disabled",
        "/veyl-oauth/.well-known/veyl-serve" => text.starts_with("Veyl shared OAuth route "),
        _ => false,
    }
}

/// Remove leftover disabled Veyl-only :443 route placeholders when no root `/`
/// or foreign handler remains on port 443. Never touches BridgeDev or other routes.
pub(crate) fn clear_retired_veyl_443_tombstones(socket: Option<&Path>) -> Result<(), String> {
    let socket = socket.unwrap_or_else(|| Path::new(SOCKET));
    if !socket.is_absolute()
        || !socket
            .symlink_metadata()
            .is_ok_and(|m| std::os::unix::fs::FileTypeExt::is_socket(&m.file_type()))
    {
        return Ok(());
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "LocalAPI runtime unavailable")?;
    rt.block_on(async {
        let (status, _) = local_request(socket, Method::GET, STATUS, None, vec![]).await?;
        let host = hostname(&status)?;
        let (state, etag) = local_request(socket, Method::GET, API, None, vec![]).await?;
        let mut next = state_object(state)?;
        let authority = format!("{host}:443");
        for (_, fg) in entries(&next, "Foreground")? {
            if entries(fg, "TCP")?.any(|(k, _)| k == "443")
                || entries(fg, "Web")?.any(|(k, _)| *k == authority)
            {
                return Ok(());
            }
        }
        let Some(handlers) = next["Web"].get(&authority).and_then(|v| v.get("Handlers")).and_then(Value::as_object) else {
            return Ok(());
        };
        if handlers.is_empty() || !handlers.iter().all(|(k, v)| is_retired_veyl_443_handler(k, v)) {
            return Ok(());
        }
        if etag.is_empty() || etag == "*" {
            return Err("Conditional Serve version unavailable".into());
        }
        if let Some(web) = next["Web"].as_object_mut() {
            web.remove(&authority);
        }
        if let Some(af) = next.get_mut("AllowFunnel").and_then(Value::as_object_mut) {
            af.remove(&authority);
        }
        if let Some(tcp) = next.get_mut("TCP").and_then(Value::as_object_mut) {
            tcp.remove("443");
        }
        local_request(
            socket,
            Method::POST,
            API,
            Some(&etag),
            serde_json::to_vec(&next).map_err(|_| "Invalid Serve config")?,
        )
        .await?;
        Ok(())
    })
}

impl Plan {
    pub(crate) fn retire_shared_for_migration(&self, config: &Path) -> Result<(), String> {
        if !matches!(self.port, 8443 | 10000) {
            return Err("Migration requires a dedicated Funnel port".into());
        }
        shared::retire_for_migration(config, &self.socket, &self.host)
    }

    pub fn detect(socket: Option<PathBuf>, requested: Option<u16>) -> Result<Self, String> {
        Self::detect_once(socket, requested, false).map_err(|error| error.message)
    }

    pub fn detect_dedicated(socket: Option<PathBuf>, requested: Option<u16>, service: bool) -> Result<Self,String> {
        if service {Self::detect_service_mode(socket,requested,true)}
        else {Self::detect_once(socket,requested,true).map_err(|e|e.message)}
    }
    pub fn is_shared(&self)->bool {self.port==443 && self.origin.ends_with("/veyl-oauth")}

    /// User units may start before tailscaled is ready. Wait only at startup,
    /// before publishing routes; no periodic monitor or permission expansion.
    pub fn detect_for_service(
        socket: Option<PathBuf>,
        requested: Option<u16>,
    ) -> Result<Self, String> {
        Self::detect_service_mode(socket,requested,false)
    }
    fn detect_service_mode(socket:Option<PathBuf>, requested:Option<u16>, dedicated:bool)->Result<Self,String> {
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let mut reported = false;
        loop {
            match Self::detect_once(socket.clone(), requested,dedicated) {
                Ok(plan) => return Ok(plan),
                Err(error) if error.transient => {
                    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                    if remaining.is_zero() {
                        return Err(format!("Tailscale startup readiness timed out: {}", error.message));
                    }
                    if !reported {
                        eprintln!("Veyl: waiting for Tailscale startup readiness: {}", error.message);
                        reported = true;
                    }
                    std::thread::sleep(remaining.min(Duration::from_millis(250)));
                }
                Err(error) => return Err(error.message),
            }
        }
    }

    fn detect_once(
        socket: Option<PathBuf>,
        requested: Option<u16>,
        dedicated: bool,
    ) -> Result<Self, DetectionError> {
        if requested.is_some_and(|p| !matches!(p, 443 | 8443 | 10000)) {
            return Err("Use shared Funnel port 443 or dedicated port 8443 or 10000".into());
        }
        let socket = socket.unwrap_or_else(|| PathBuf::from(SOCKET));
        const SOCKET_ERROR: &str = "Tailscaled socket unavailable (start the tailscaled service and confirm /run/tailscale/tailscaled.sock is accessible)";
        if !socket.is_absolute() {
            return Err(SOCKET_ERROR.into());
        }
        match socket.symlink_metadata() {
            Ok(meta) if std::os::unix::fs::FileTypeExt::is_socket(&meta.file_type()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(DetectionError::transient(SOCKET_ERROR));
            }
            _ => return Err(SOCKET_ERROR.into()),
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "LocalAPI runtime unavailable")?;
        rt.block_on(async {
            let (status, _) = local_request(&socket, Method::GET, STATUS, None, vec![])
                .await
                .map_err(DetectionError::local_api)?;
            let host = hostname(&status).map_err(|error| {
                if matches!(status["BackendState"].as_str(), Some("Starting" | "NoState")) {
                    DetectionError::transient(error)
                } else {
                    error.into()
                }
            })?;
            let (state, _) = local_request(&socket, Method::GET, API, None, vec![])
                .await
                .map_err(DetectionError::local_api)?;
            let state = state_object(state)?;
            if requested == Some(443) && !dedicated {
                if !node_allows_funnel(&status, 443) {
                    return Err("Funnel permission for 443 unavailable".into());
                }
                shared::validate(&state, &host)?;
                return Ok(Self {
                    socket,
                    origin: format!("https://{host}/veyl-oauth"),
                    host,
                    port: 443,
                });
            }
            let ports:&[u16] = if dedicated {&[443,8443,10000]} else {&[8443,10000]};
            let port = ports.iter().copied()
                .find(|p| requested.is_none_or(|r| r == *p)
                    && node_allows_funnel(&status, *p)
                    && free_port(&state, *p).is_ok())
                .ok_or("No authorized, unoccupied dedicated Funnel port; existing routes were preserved (check Funnel permission and ports 443, 8443 or 10000)")?;
            Ok(Self {
                socket,
                origin: dedicated_origin(&host,port),
                host,
                port,
            })
        })
    }
    pub fn port(&self)->u16 {self.port}
    pub fn origin(&self)->&str {&self.origin}
    pub fn socket(&self)->&Path {&self.socket}
    fn config(&self, target:SocketAddrV4)->Result<Value,String>{
        if *target.ip()!=Ipv4Addr::LOCALHOST || target.port()==0 {return Err("Expected bound IPv4 loopback MCP listener".into());}
        let authority=format!("{}:{}",self.host,self.port);
        // Tailscale strips non-root mounts; dedicate the entire HTTPS
        // port to the MCP-only listener, which has the exact route allowlist.
        Ok(json!({"TCP":{self.port.to_string():{"HTTPS":true}},
            "Web":{authority.clone():{"Handlers":{"/":{"Proxy":format!("http://{target}")}}}},
            "AllowFunnel":{authority:true}}))
    }
    pub async fn up(&self,target:SocketAddrV4,config:&Path,listener:&tokio::net::TcpListener)->Result<Lease,String>{
        let expected=self.config(target)?;
        let (status,_)=local_request(&self.socket,Method::GET,STATUS,None,vec![]).await?;
        if hostname(&status)?!=self.host || !node_allows_funnel(&status,self.port){
            return Err("Tailscale node or Funnel permission changed".into());
        }
        let mut lease=Lease::connect(&self.socket).await?;
        if self.is_shared() {
            lease.shared=Some(shared::SharedLease::activate(&self.socket,&self.host,target,config,listener).await?);
            return Ok(lease);
        }
        let (state,etag)=local_request(&self.socket,Method::GET,API,None,vec![]).await?;
        let mut next=state_object(state)?;
        free_port(&next,self.port)?;
        if etag.is_empty()||etag=="*" || next["Foreground"].get(&lease.id).is_some(){
            return Err("Conditional Serve version or fresh foreground session unavailable".into());
        }
        next["Foreground"][&lease.id]=expected.clone();
        local_request(&self.socket,Method::POST,API,Some(&etag),serde_json::to_vec(&next).map_err(|_|"Invalid Serve config")?).await?;
        let (mut actual,_)=local_request(&self.socket,Method::GET,API,None,vec![]).await?;
        if actual["Foreground"][&lease.id]!=expected {
            return Err("Foreground route publication could not be verified".into());
        }
        actual["Foreground"].as_object_mut().ok_or("Invalid foreground state")?.remove(&lease.id);
        free_port(&actual,self.port)?;
        lease.expected=Some(expected);
        Ok(lease)
    }
}

struct Driver(JoinHandle<Result<(),hyper::Error>>);
impl Drop for Driver {fn drop(&mut self){self.0.abort();}}

pub(crate) struct Lease {
    socket:PathBuf,
    id:String,
    body:Incoming,
    driver:Driver,
    expected:Option<Value>,
    shared:Option<shared::SharedLease>,
}
impl Lease {
    async fn connect(socket:&Path)->Result<Self,String>{
        tokio::time::timeout(TIMEOUT,async{
            let stream=UnixStream::connect(socket).await.map_err(|_|"Tailscaled unavailable")?;
            let (mut sender,connection)=http1::Builder::new().max_buf_size(32768).handshake(TokioIo::new(stream)).await.map_err(|_|"IPN bus handshake failed")?;
            let driver=Driver(tokio::spawn(connection));
            let request=Request::builder().method(Method::GET).uri(WATCH)
                .header(header::HOST,"local-tailscaled.sock").body(Full::new(Bytes::new())).map_err(|_|"IPN request failed")?;
            let reply=sender.send_request(request).await.map_err(|_|"IPN bus unavailable")?;
            if reply.status()!=StatusCode::OK{return Err("IPN bus denied".into());}
            let mut body=reply.into_body();
            let mut bytes=Vec::new();
            let id=loop {
                let frame=body.frame().await.ok_or("IPN session closed")?.map_err(|_|"IPN session read failed")?;
                let Ok(data)=frame.into_data() else {continue;};
                if bytes.len()+data.len()>131072 {return Err("IPN initial event too large".into());}
                bytes.extend_from_slice(&data);
                let mut values=serde_json::Deserializer::from_slice(&bytes).into_iter::<Value>();
                match values.next(){
                    Some(Ok(value))=>{
                        if value["State"]!=6 {return Err("IPN session is not running".into());}
                        break value["SessionID"].as_str().filter(|s|!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_')))
                            .ok_or("Invalid IPN session ID")?.to_owned();
                    }
                    Some(Err(e)) if e.is_eof()=>{},
                    None=>{},
                    _=>return Err("Invalid IPN session event".into()),
                }
            };
            Ok(Self{socket:socket.to_owned(),id,body,driver,expected:None,shared:None})
        }).await.map_err(|_|"IPN session timed out")?
    }
    /// Return only when the lease connection is lost. Never parse or log
    /// subsequent notifications (they can contain unrelated host metadata).
    pub async fn ended(&mut self) {
        while let Some(Ok(_))=self.body.frame().await {}
    }
    /// Close the owning session and check only its own foreground key.
    /// Never reset Serve or delete another session.
    pub async fn down(self)->Result<(),String>{
        let Self{socket,id,body,driver,expected,shared}=self;
        if let Some(shared)=shared {shared.down().await?;}
        drop(body);
        driver.0.abort();
        drop(driver);
        if expected.is_none(){return Ok(());}
        for _ in 0..10 {
            let (state,_)=local_request(&socket,Method::GET,API,None,vec![]).await?;
            let state=state_object(state)?;
            if state["Foreground"].get(&id).is_none(){return Ok(());}
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err("Foreground route removal not verified; inspect tailscale status".into())
    }
}
