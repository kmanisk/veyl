//! Operator-configured MCP upstreams. Upstreams never inherit client credentials.
pub(crate) mod admin;
mod backoff;
pub(crate) mod bundle_identity;
mod config_import;
mod cancellation;
pub(crate) use cancellation::Cancellation;
mod http;
pub(crate) use http::system_tls;
mod oauth;
mod remote_policy;
pub(crate) use oauth::Principal as OAuthPrincipal;
pub(crate) mod installer;
pub(crate) mod native;
mod stdio;
mod workspace;

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use hyper::Uri;
use serde_json::{Value, json};

use crate::tools::registry::Tool;

const MAX_SERVERS: usize = 8;
const MAX_TOOLS: usize = 48;
const MAX_FRAME: usize = 65_536;
const REA_COLD_START_SECONDS: u64 = 10;
const REA_DISCOVERY_FRAME: usize = 128 * 1024;
// The reviewed artifact/session REA bundle exposes 51 tools in 6.10.1.
// Bound only its internal inventory; public projection and grants stay at MAX_TOOLS.
const REA_DISCOVERY_TOOLS: usize = 64;
const VERSION: &str = "2025-11-25";
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
pub(crate) struct Grants {
    pub servers: BTreeSet<String>,
    pub tools: Option<BTreeMap<String, BTreeSet<String>>>,
    workspaces: BTreeMap<String, workspace::Grant>,
    native_mode: bool,
}

impl Grants {
    pub(crate) fn parse(entry: &Value, catalog: &Catalog) -> Result<Self, String> {
        let servers = names(entry.get("allowed_servers"), MAX_SERVERS, server_name)?;
        let tools = entry
            .get("allowed_server_tools")
            .map(|value| {
                let map = value
                    .as_object()
                    .ok_or("Expected allowed_server_tools object")?;
                let mut grants = BTreeMap::new();
                for (id, raw) in map {
                    if !servers.contains(id) || !catalog.0.contains_key(id) {
                        return Err(
                            "Tool grants require a registered and granted server".to_owned()
                        );
                    }
                    grants.insert(id.clone(), names(Some(raw), MAX_TOOLS, tool_name)?);
                }
                Ok(grants)
            })
            .transpose()?;
        if servers.iter().any(|id| !catalog.0.contains_key(id)) {
            return Err("Unknown upstream server in client grant".into());
        }
        let mut workspaces = BTreeMap::new();
        if let Some(raw) = entry.get("upstream_workspace_roots") {
            let map = raw
                .as_object()
                .ok_or("Expected upstream_workspace_roots object")?;
            for (id, path) in map {
                if !matches!(id.as_str(), "rea" | "rust-anything")
                    || !servers.contains(id)
                    || tools.is_none()
                    || !catalog.0.get(id).is_some_and(|s| {
                        matches!(&s.transport, Transport::Stdio { bundle: true, .. })
                    })
                {
                    return Err("Workspace access requires a supported, bundled and explicitly granted provider".into());
                }
                let grant = workspace::Grant::parse(path)?;
                if grant.artifact_metadata && id != "rea" { return Err("Expanded metadata is REA-only".into()); }
                workspaces.insert(id.clone(), grant);
            }
        }
        Ok(Self {
            servers,
            tools,
            workspaces,
            native_mode: false,
        })
    }

    pub(crate) fn workspace_metadata(&self) -> Value {
        json!(
            self.workspaces
                .iter()
                .map(|(id, grant)| {
                    let mut meta = json!({"root":grant.root,"provider_only":grant.provider_only});
                    if grant.artifact_metadata { meta["artifact_metadata"] = json!(true); }
                    (id,meta)
                })
                .collect::<BTreeMap<_, _>>()
        )
    }

    pub(crate) fn validate_workspaces(
        &self,
        config: &Path,
        settings: &crate::http::admission::Configuration,
        client: &crate::http::admission::Client,
    ) -> Result<(), String> {
        for grant in self.workspaces.values() {
            grant.validate(config, settings, client)?;
        }
        Ok(())
    }

    pub(crate) fn extra_response_seconds(&self, catalog: &Catalog, payload: &Value) -> u64 {
        if payload["method"] == "tools/list" {
            let has_enabled = self
                .servers
                .iter()
                .any(|id| catalog.0.get(id).is_some_and(|s| !s.disabled));
            return if self.has_tools("rea") && catalog.bundled_rea() {
                REA_COLD_START_SECONDS.max(15)
            } else if has_enabled {
                15
            } else {
                0
            };
        }
        if payload["method"] != "tools/call" {
            return 0;
        }
        let params = &payload["params"];
        let Some(requested) = params["name"].as_str() else {
            return 0;
        };
        if requested == "mcp_servers_list"
            && self
                .servers
                .iter()
                .any(|id| catalog.0.get(id).is_some_and(|s| !s.disabled))
        {
            return 20;
        }
        let (requested, args) = if requested == "mcp_servers_call" {
            let call = &params["arguments"];
            let Some(name) = call["name"].as_str() else {
                return 0;
            };
            (name, &call["arguments"])
        } else {
            (requested, &params["arguments"])
        };
        let Some((id, name)) = requested.split_once("__") else {
            return 0;
        };
        if !self.allows(id, name) || !args.is_object() || args.to_string().len() > MAX_FRAME / 2 {
            return 0;
        }
        if id == "rust-anything" && name == "report"
            && catalog.0.get(id).is_some_and(|server| !server.disabled
                && matches!(server.transport, Transport::Stdio { bundle: true, .. }))
        {
            return 28;
        }
        if id == "rea" && catalog.bundled_rea() && rea_bundle_input(args) {
            return REA_COLD_START_SECONDS.max(20);
        }
        if self.workspaces.get(id).is_some_and(|grant| matches!(grant.prepare(id, name, &mut args.clone()), Ok(Some(_)))) {
            return 20;
        }
        if catalog.0.get(id).is_some_and(|s| !s.disabled) {
            20
        } else {
            0
        }
    }

    // Only locally configured labels enter metadata-only activity records.
    // Neither arbitrary requested suffixes nor provider-returned names are copied.
    pub(crate) fn activity_label(&self, payload: &Value) -> Option<String> {
        let params = &payload["params"];
        let requested = params["name"].as_str()?;
        let requested = match Tool::parse(requested) {
            Some(Tool::UpstreamsCall) => params["arguments"]["name"].as_str()?,
            Some(_) => return None,
            None => requested,
        };
        let (id, name) = requested.split_once("__")?;
        let id = self.servers.get(id)?;
        let name = self.tools.as_ref().and_then(|m| m.get(id)).and_then(|s| s.get(name));
        Some(match name {
            Some(name) => qualified(id, name),
            None => format!("{id}__<unverified>"),
        })
    }

    pub fn allows(&self, id: &str, tool: &str) -> bool {
        self.servers.contains(id)
            && self
                .tools
                .as_ref()
                .is_none_or(|map| map.get(id).is_some_and(|names| names.contains(tool)))
    }

    fn has_tools(&self, id: &str) -> bool {
        self.servers.contains(id)
            && self
                .tools
                .as_ref()
                .is_none_or(|map| map.get(id).is_some_and(|names| !names.is_empty()))
    }
}

#[derive(Default)]
pub(crate) struct Catalog(BTreeMap<String, Server>);

struct Server {
    transport: Transport,
    disabled: bool,
    oauth: Option<oauth::Config>,
    registration_id: Option<String>,
    native_identity: Option<native::Identity>,
    bundle_sha256: Option<String>,
    native_tools_sha256: Option<String>,
    remote_trust: Option<String>,
}

// Durable incarnation of a locally registered provider, not a credential.
fn new_registration_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Secure registration randomness unavailable")?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

fn valid_registration_id(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

enum Transport {
    Stdio {
        command: String,
        args: Vec<String>,
        bundle: bool,
    },
    Http {
        uri: Uri,
        route: SocketAddr,
        use_token: bool,
        private_ca: bool,
    },
}

impl Catalog {
    fn bundled_rea(&self) -> bool {
        self.0.get("rea").is_some_and(|server| !server.disabled
            && matches!(server.transport, Transport::Stdio { bundle: true, .. }))
    }

    pub(crate) fn native_grants(&self) -> Grants {
        Grants {
            servers: self.0.iter().filter(|(_, server)| !server.disabled)
                .map(|(id, _)| id.clone()).collect(),
            native_mode: true,
            ..Grants::default()
        }
    }

    /// Separate, explicit read-only provider delegation for unified OAuth YOLO.
    /// Native YOLO alone never implies a workspace mount. The serialized
    /// grants remain part of the existing durable OAuth policy binding.
    pub(crate) fn native_oauth_grants(&self, raw: Option<&Value>) -> Result<Grants, String> {
        let mut grants = self.native_grants();
        if let Some(raw) = raw {
            let map = raw.as_object().ok_or("Expected oauth.yolo_workspace_roots object")?;
            if map.len() > 2 {
                return Err("Too many OAuth workspace grants".into());
            }
            for (id, value) in map {
                if !matches!(id.as_str(), "rea" | "rust-anything")
                    || !self.0.get(id).is_some_and(|s| matches!(&s.transport, Transport::Stdio { bundle: true, .. }))
                {
                    return Err("OAuth workspace requires a reviewed bundled provider".into());
                }
                let grant = workspace::Grant::parse(value)?;
                if grant.artifact_metadata && id != "rea" {
                    return Err("Expanded metadata is REA-only".into());
                }
                if !grant.provider_only || grant.durable.is_none() {
                    return Err("OAuth workspace requires an explicitly pinned durable folder".into());
                }
                grants.workspaces.insert(id.clone(), grant);
            }
        }
        Ok(grants)
    }

    pub(crate) fn unified_oauth_grants(&self, raw: &Value) -> Result<Grants, String> {
        let servers: Vec<_> = raw.as_object().ok_or("OAuth requires an exact allowed_server_tools map")?.keys().collect();
        let grants = Grants::parse(&json!({"allowed_servers":servers,"allowed_server_tools":raw}), self)?;
        self.oauth_summary_inner(&grants, true)?;
        Ok(grants)
    }

    pub(crate) fn unified_oauth_summary(&self, raw: &Value) -> Result<Value, String> {
        let grants = self.unified_oauth_grants(raw)?;
        self.oauth_summary_inner(&grants, true)
    }

    /// OAuth preview uses explicit per-tool grants, no implicit workspace,
    /// runtime bundle, credential, private CA or arbitrary network route.
    /// Providers are operator-trusted, not a tenant-isolation mechanism.
    pub(crate) fn oauth_summary(&self,grants:&Grants)->Result<Value,String>{
        self.oauth_summary_inner(grants, false)
    }

    fn oauth_summary_inner(&self, grants: &Grants, unified: bool) -> Result<Value, String> {
        use std::os::unix::fs::MetadataExt;
        let tools=grants.tools.as_ref().ok_or("OAuth upstreams require exact per-tool grants")?;
        if grants.servers.is_empty() || grants.servers.len()>4 || !grants.workspaces.is_empty()
            || (!unified && grants.servers.len() != self.0.len()) || tools.len() != grants.servers.len() {
            return Err("OAuth requires 1 to 4 explicitly granted providers without workspace mounts".into());
        }
        let mut result=serde_json::Map::new();
        for id in &grants.servers {
            let server = self.0.get(id).ok_or("OAuth provider unavailable")?;
            let granted=tools.get(id).filter(|t|!t.is_empty() && t.len()<=16 && grants.servers.contains(id))
                .ok_or("Missing exact upstream tool grant")?;
            if server.disabled && !unified {return Err("OAuth upstream provider is disabled".into());}
            if server.managed() {
                return Err("Managed providers require a separately reviewed client-grant binding".into());
            }
            let definition=match &server.transport {
                Transport::Stdio{command,args,bundle:false}=>{
                    let canonical=Path::new(command).canonicalize().map_err(|_|"Upstream executable unavailable")?;
                    if !canonical.starts_with("/usr/bin")
                        || !std::fs::metadata(&canonical).is_ok_and(|m|m.is_file() && m.uid()==0 && m.mode()&0o6022==0)
                        || args.first().is_some_and(|arg|Path::new(arg).is_absolute() && Path::new(arg).extension().is_some_and(|e|e=="py")) {
                        return Err("OAuth stdio requires trusted system executable and no external Python script mount".into());
                    }
                    json!({"transport":"stdio","command":command,"args":args,"allowed_tools":granted})
                }
                Transport::Stdio { command, args, bundle: true } if unified =>
                    json!({"transport":"stdio","runtime_bundle":true,"command":command,"args":args,"allowed_tools":granted}),
                Transport::Http{uri,route,use_token:false,private_ca:false}
                    if uri.scheme_str()==Some("http") && uri.host()==Some("127.0.0.1") && route.ip().is_loopback()=>
                    json!({"transport":"http","url":uri.to_string(),"allowed_tools":granted}),
                _=>return Err("OAuth upstreams require offline stdio or credential-free loopback HTTP".into()),
            };
            result.insert(id.clone(),definition);
        }
        Ok(Value::Object(result))
    }
    pub(crate) fn parse(document: &Value) -> Result<Self, String> {
        let Some(value) = document.get("mcp_servers") else {
            return Ok(Self::default());
        };
        let entries = value.as_object().ok_or("Expected mcp_servers object")?;
        if entries.len() > MAX_SERVERS {
            return Err("Too many upstream servers".into());
        }
        let mut servers = BTreeMap::new();
        for (id, raw) in entries {
            if !server_name(id) {
                return Err("Invalid upstream server identifier".into());
            }
            servers.insert(id.clone(), Server::parse(raw)?);
        }
        Ok(Self(servers))
    }

    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn contains_server(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }

    pub fn fingerprint_and_info(&self, grants: &Grants, id: &str) -> Result<Value, &'static str> {
        use sha2::{Digest, Sha256};

        if !server_name(id) || !grants.servers.contains(id) {
            return Err("PROVIDER_NOT_FOUND");
        }
        let server = self.0.get(id).ok_or("PROVIDER_NOT_FOUND")?;
        let canonical = match &server.transport {
            Transport::Stdio {
                command,
                args,
                bundle,
            } => {
                let mut value = json!({
                    "id": id, "enabled": !server.disabled, "transport": "stdio",
                    "command": command, "args": args,
                });
                if *bundle {
                    value["runtime_bundle"] = json!(true);
                }
                value
            }
            Transport::Http {
                uri,
                route,
                use_token,
                private_ca,
            } => json!({
                "id": id,
                "enabled": !server.disabled,
                "transport": "http",
                "url": uri.to_string(),
                "route": route.to_string(),
                "use_token": use_token,
                "private_ca": private_ca,
            }),
        };
        let mut canonical = canonical;
        if let Some(trust) = &server.remote_trust { canonical["remote_trust"] = json!(trust); }
        if let Some(identity) = &server.native_identity {
            canonical["native_identity"] = json!(identity);
            canonical["native_tools_sha256"] = json!(server.native_tools_sha256);
        }
        if let Some(hash) = &server.bundle_sha256 {
            canonical["bundle_sha256"] = json!(hash);
            canonical["bundle_tools_sha256"] = json!(server.native_tools_sha256);
        }
        if let Some(registration_id) = &server.registration_id {
            canonical["registration_id"] = json!(registration_id);
        }
        if let Some(auth) = &server.oauth { canonical["oauth"] = auth.metadata(server).map_err(|_|"PROVIDER_INVALID")?; }
        if let Some(grant) = grants.workspaces.get(id) {
            canonical["workspace_root"] = json!(grant.root);
            canonical["workspace_identity"] = json!(grant.identity);
            canonical["workspace_provider_only"] = json!(grant.provider_only);
        }
        let provider_fingerprint =
            format!("{:x}", Sha256::digest(canonical.to_string().as_bytes()));
        let mut granted_tools: Vec<&str> = grants
            .tools
            .as_ref()
            .and_then(|map| map.get(id))
            .map(|set| set.iter().map(String::as_str).collect())
            .unwrap_or_default();
        granted_tools.sort();
        Ok(json!({
            "id": id,
            "enabled": !server.disabled,
            "provider_fingerprint": provider_fingerprint,
            "config": {
                "transport": canonical["transport"],
                "command": canonical
                    .get("command")
                    .and_then(Value::as_str)
                    .and_then(|p| Path::new(p).file_name())
                    .and_then(|s| s.to_str()),
                "url": match &server.transport {
                    Transport::Http { uri, .. } => Some(format!(
                        "{}://{}",
                        uri.scheme_str().unwrap_or("https"),
                        uri.authority().map_or("", hyper::http::uri::Authority::as_str)
                    )),
                    Transport::Stdio { .. } => None,
                },
                "credentials": server.oauth.is_some() || matches!(server.transport, Transport::Http { use_token: true, .. }),
                "granted_tools": granted_tools,
                "workspace_root": canonical.get("workspace_root"),
                "workspace_provider_only": canonical.get("workspace_provider_only"),
            },
        }))
    }

    pub fn listing(&self, grants: Option<&Grants>) -> Value {
        Value::Array(self.0.iter().filter_map(|(id, server)| {
            if grants.is_some_and(|grants| !grants.servers.contains(id) || server.disabled) {
                return None;
            }
            Some(server.status(id))
        }).collect())
    }

    /// Metadata only: does not connect to or launch the registered server.
    pub(crate) fn status(&self, id: &str) -> Result<Value, String> {
        self.0
            .get(id)
            .map(|server| server.status(id))
            .ok_or_else(|| "Unknown upstream server".into())
    }

    pub fn discover(&self, config: &Path, grants: &Grants, principal: Option<OAuthPrincipal<'_>>) -> Vec<Value> {
        let Ok(_slot) = Slot::acquire() else {
            return Vec::new();
        };
        let overall = Instant::now() + Duration::from_secs(
            3 + if grants.has_tools("rea") && self.bundled_rea() { REA_COLD_START_SECONDS } else { 0 }
        );
        let mut result = Vec::new();
        for (id, server) in self
            .0
            .iter()
            .filter(|(id, server)| !server.disabled && grants.has_tools(id)
                && (!server.managed() || grants.tools.is_some() || grants.native_mode))
        {
            if Instant::now() >= overall {
                break;
            }
            let rea = id == "rea" && self.bundled_rea();
            let discovered = if rea {
                with_link_budget(config, id, server, overall, Duration::from_secs(REA_COLD_START_SECONDS), LinkInputs { principal, ..LinkInputs::default() }, |link| link.discover())
            } else {
                with_link(config, id, server, overall, principal, |link| link.discover())
            };
            if let Ok(tools) = discovered {
                if server.verify_native_tools(&tools).is_err() { continue; }
                let resource_open = rea && grants.allows(id, "open_bundle_resources") && tools.contains_key("open_bundle_resources");
                for (name, mut value) in tools {
                    if grants.allows(id, &name) {
                        if resource_open && name == "inspect_keyed_archive"
                            && let Some(properties) = value["inputSchema"]["properties"].as_object_mut()
                        {
                            properties.insert("bundle_path".into(), json!({
                                "type":"string",
                                "description":"Optional explicit resource-only app bundle under /upstream/bundle. Opens it and inspects the relative archive path in one isolated connection."
                            }));
                        }
                        let public = qualified(id, &name);
                        if Tool::parse(&public).is_some() {
                            continue;
                        }
                        value["name"] = json!(public);
                        result.push(value);
                    }
                    if result.len() >= MAX_TOOLS {
                        return result;
                    }
                }
            }
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    pub fn call(
        &self,
        config: &Path,
        grants: &Grants,
        principal: Option<OAuthPrincipal<'_>>,
        requested: &str,
        args: Option<&Value>,
        cancellation: Option<&Cancellation>,
        mut audit: impl FnMut(&str, bool, bool) -> bool,
    ) -> Result<Value, &'static str> {
        if grants.servers.is_empty() || Tool::parse(requested).is_some() {
            return Err("Upstream tool not granted");
        }
        let empty = json!({});
        let args = args.unwrap_or(&empty);
        if !args.is_object() || args.to_string().len() > MAX_FRAME / 2 {
            return Err("Invalid upstream arguments");
        }
        let _slot = Slot::acquire().map_err(|_| "Upstream capacity reached")?;
        let overall = Instant::now() + Duration::from_secs(3);
        let (id, name) = if let Some((id, name)) = requested.split_once("__") {
            if !server_name(id) || !tool_name(name) || !grants.allows(id, name) {
                return Err("Upstream tool not granted");
            }
            (id.to_owned(), name)
        } else {
            if !tool_name(requested) || grants.tools.is_some() {
                return Err("Use a granted namespaced upstream tool");
            }
            // Compatibility for explicitly server-wide legacy grants. Never
            // choose an unqualified name if another server might implement it.
            if !audit("upstream_alias_resolution", true, false) {
                return Err("Upstream audit intent unavailable");
            }
            let resolve = || {
                let mut found = None;
                for (id, server) in self
                    .0
                    .iter()
                    .filter(|(id, server)| !server.disabled && !server.managed() && grants.allows(id, requested))
                {
                    let inputs = LinkInputs { cancellation, principal, ..LinkInputs::default() };
                    let tools = with_link_budget(config, id, server, overall, Duration::from_millis(1700), inputs, |link| link.discover())
                        .map_err(|error| match error.kind() {
                            _ if oauth::reauth_required(&error) => oauth::REAUTH,
                            io::ErrorKind::Interrupted => "Upstream call cancelled",
                            _ => "Cannot resolve unqualified upstream tool",
                        })?;
                    if tools.contains_key(requested) && found.replace(id.clone()).is_some() {
                        return Err("Ambiguous upstream name; use the namespaced tool");
                    }
                }
                found.ok_or("Upstream tool not found")
            };
            let selected = resolve();
            if !audit("upstream_alias_resolution", false, selected.is_ok()) {
                return Err("Upstream outcome could not be audited");
            }
            (selected?, requested)
        };
        let server = self
            .0
            .get(&id)
            .filter(|server| !server.disabled)
            .ok_or("Upstream server unavailable")?;
        if server.managed() && grants.tools.is_none() && !grants.native_mode {
            return Err("Managed native provider requires explicit per-tool grants");
        }
        let public = qualified(&id, name);
        if !audit(&public, true, false) {
            return Err("Upstream audit intent unavailable");
        }
        // An explicitly configured runtime bundle may need additional cold-start
        // time for its language runtime. Keep ordinary providers and discovery
        // at their existing limits, and stay below the HTTP request deadline.
        let bundled = matches!(&server.transport, Transport::Stdio { bundle: true, .. });
        let budget = if bundled && id == "rust-anything" && name == "report" {
            Duration::from_secs(30)
        } else if bundled && id == "rea" && rea_bundle_input(args) {
            Duration::from_secs(REA_COLD_START_SECONDS)
        } else if bundled {
            Duration::from_secs(4)
        } else {
            Duration::from_millis(1700)
        };
        let overall = if bundled && requested.contains("__") {
            Instant::now() + budget
        } else {
            overall
        };
        let mut translated = args.clone();
        // Explicit resource selection is limited to the existing read-only bundle
        // mount. Never retain provider state across client requests or bypass a
        // grant for the preliminary provider call.
        let resource_open = if bundled && id == "rea" && name == "inspect_keyed_archive" {
            match translated.as_object_mut().and_then(|object| object.remove("bundle_path")) {
                Some(value) => {
                    let path = value.as_str().filter(|path| {
                        Path::new(path).strip_prefix("/upstream/bundle").is_ok_and(safe_relative)
                    }).ok_or("REA bundle_path must select an artifact under /upstream/bundle");
                    let archive = translated.get("path").and_then(Value::as_str)
                        .is_some_and(|path| safe_relative(Path::new(path)));
                    if !grants.allows(&id, "open_bundle_resources") || !archive || path.is_err() {
                        let _ = audit(&public, false, false);
                        return Err("REA resource selection requires both tool grants and safe bundle-relative paths");
                    }
                    Some(path?.to_owned())
                }
                None => None,
            }
        } else { None };
        let scratch = if bundled && id == "rust-anything" && matches!(name, "diff" | "report") {
            translated.get("crate").and_then(Value::as_str).filter(|value| {
                let path = Path::new(value);
                path.strip_prefix("/upstream/bundle").is_ok_and(|relative| {
                    !relative.as_os_str().is_empty() && relative.components().all(|part| {
                        matches!(part, std::path::Component::Normal(name) if !name.to_string_lossy().starts_with('.'))
                    })
                })
            }).map(str::to_owned)
        } else { None };
        if scratch.is_some() {
            translated["crate"] = json!("/tmp/veyl-crate");
        }
        let result = (|| {
            let workspace = grants
                .workspaces
                .get(&id)
                .map(|grant| grant.prepare(&id, name, &mut translated))
                .transpose()
                .map_err(|reason| io::Error::new(io::ErrorKind::PermissionDenied, reason))?
                .flatten();
            let (overall, budget) = if workspace.is_some() {
                let budget = Duration::from_secs(8);
                (Instant::now() + budget, budget)
            } else {
                (overall, budget)
            };
            with_link_budget(
                config,
                &id,
                server,
                overall,
                budget,
                LinkInputs {
                    workspace: workspace.as_ref(),
                    scratch: scratch.as_deref(),
                    cancellation,
                    principal,
                },
                |link| {
                    let discovered = link.discover()?;
                    server.verify_native_tools(&discovered)?;
                    if !discovered.contains_key(name) {
                        return Err(io::Error::other("Tool not discovered"));
                    }
                    if let Some(path) = &resource_open {
                        if !discovered.contains_key("open_bundle_resources") {
                            return Err(io::Error::other("REA resource session tool not discovered"));
                        }
                        let opening = qualified(&id, "open_bundle_resources");
                        if !audit(&opening, true, false) {
                            return Err(io::Error::other("Upstream audit intent unavailable"));
                        }
                        let opened = link.request("tools/call", json!({"name":"open_bundle_resources","arguments":{"path":path}}));
                        let ok = opened.as_ref().is_ok_and(|v| v["isError"] != true && v["content"].is_array());
                        if !audit(&opening, false, ok) {
                            return Err(io::Error::other("Upstream outcome could not be audited"));
                        }
                        let opened = opened?;
                        if !ok {
                            if opened["isError"] == true && opened["content"].is_array() {
                                return Ok(opened);
                            }
                            return Err(io::Error::other("Invalid resource selection response"));
                        }
                    }
                    let result =
                        link.request("tools/call", json!({"name":name,"arguments":translated}))?;
                    if !result.get("content").is_some_and(Value::is_array) {
                        return Err(io::Error::other("Invalid upstream tool result"));
                    }
                    Ok(result)
                },
            )
        })();
        if !audit(
            &public,
            false,
            result.as_ref().is_ok_and(|value| value["isError"] != true),
        ) {
            return Err("Upstream outcome could not be audited");
        }
        result.map_err(|error| match error.kind() {
            _ if oauth::reauth_required(&error) => oauth::REAUTH,
            io::ErrorKind::TimedOut => "Upstream call timed out",
            _ if backoff::is_cooldown(&error) => "Upstream cooldown active; retry within 30 seconds",
            io::ErrorKind::Interrupted => "Upstream call cancelled",
            io::ErrorKind::PermissionDenied => {
                "Upstream input outside granted workspace or invalid"
            }
            _ => "Upstream rejected the call or became unavailable",
        })
    }

    pub(super) fn managed_probe(&self, config: &Path, id: &str, bundle: bool) -> Result<Value, String> {
        let server = self.0.get(id).filter(|server| if bundle {server.bundle_sha256.is_some()}else{server.native_identity.is_some()})
            .ok_or("Unknown managed provider")?;
        let _slot = Slot::acquire().map_err(|_| "Upstream capacity reached")?;
        let budget = if bundle {Duration::from_secs(4)} else {Duration::from_millis(1700)};
        let deadline = Instant::now() + budget;
        let tools = open_link(config, id, server, deadline, budget,
            LinkInputs::default(), |link| link.discover())
            .map_err(|_| "Native executable or isolated tool probe rejected")?;
        let hash = native_tool_fingerprint(&tools).map_err(|_| "Native fingerprint unavailable")?;
        Ok(json!({"id":id,"health":"ready","tools_sha256":hash,"tools":tools}))
    }

    pub(crate) fn probe(&self, config: &Path, id: &str) -> Result<Value, String> {
        let server = self.0.get(id).ok_or("Unknown upstream server")?;
        if server.disabled {
            return Ok(json!({"id":id,"health":"disabled","tools":[]}));
        }
        let _slot = Slot::acquire().map_err(|_| "Upstream capacity reached")?;
        let bundled = matches!(&server.transport, Transport::Stdio { bundle: true, .. });
        let budget = if bundled && id == "rea" {
            Duration::from_secs(REA_COLD_START_SECONDS)
        } else if bundled {
            Duration::from_secs(4)
        } else {
            Duration::from_millis(1700)
        };
        let deadline = Instant::now() + budget;
        Ok(
            match with_link_budget(config, id, server, deadline, budget, LinkInputs::default(), |link| link.discover()) {
                Ok(discovered) if server.verify_native_tools(&discovered).is_ok() => {
                    json!({"id":id,"health":"ready","tools":discovered.keys().collect::<Vec<_>>()})
                }
                Ok(_) => json!({"id":id,"health":"unavailable","tools":[],"reason":"native tool inventory changed"}),
                Err(error) => {
                    // The operator probe reports a bounded reason; never echo provider frames.
                    let reason = match error.to_string().as_str() {
                        "MCP response too large" => "response exceeded frame budget",
                        "Upstream cooldown active" => "provider cooldown active",
                        "Invalid upstream tool name" => "invalid tool name",
                        "Duplicate upstream tool name" => "duplicate tool name",
                        "Invalid upstream tools list" => "invalid tool inventory",
                        "Invalid upstream cursor" => "invalid pagination cursor",
                        "Upstream discovery exceeded page limit" => "pagination limit reached",
                        "Unexpected upstream message" => "unexpected message",
                        "Invalid response or upstream RPC error" => "RPC error",
                        "Unsupported upstream protocol" => "unsupported protocol",
                        "Missing upstream result" => "missing result",
                        _ if error.kind() == io::ErrorKind::TimedOut => "deadline exceeded",
                        _ if error.kind() == io::ErrorKind::UnexpectedEof => "worker exited",
                        _ => "transport or parse error",
                    };
                    json!({"id":id,"health":"unavailable","tools":[],"reason":reason})
                },
            },
        )
    }
}

fn native_tool_fingerprint(tools: &BTreeMap<String, Value>) -> io::Result<String> {
    use sha2::{Digest, Sha256};
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(tools)?)))
}

fn rea_bundle_input(args: &Value) -> bool {
    ["bundle_path", "path"].iter().any(|field| args[*field].as_str().is_some_and(|value|
        Path::new(value).strip_prefix("/upstream/bundle").is_ok_and(safe_relative)))
}

fn safe_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty() && path.components().all(|component| {
        matches!(component, std::path::Component::Normal(name) if !name.to_string_lossy().starts_with('.'))
    })
}

/// Strict, locally supplied onboarding manifest. Reuse the native catalog
/// and grant parser before writing a new isolated policy.
pub(crate) fn oauth_manifest(bytes:&[u8])->Result<Value,String>{
    let doc=crate::http::operator::parse_unique_json(bytes)?;
    if !doc.as_object().is_some_and(|o|o.len()==2 && o.contains_key("mcp_servers") && o.contains_key("allowed_server_tools")){
        return Err("Expected exactly mcp_servers and allowed_server_tools".into());
    }
    let catalog=Catalog::parse(&doc)?;
    let servers=catalog.0.keys().collect::<Vec<_>>();
    let grants=Grants::parse(&json!({"allowed_servers":servers,"allowed_server_tools":doc["allowed_server_tools"]}),&catalog)?;
    catalog.oauth_summary(&grants)?;
    Ok(doc)
}

impl Server {
    fn managed(&self) -> bool { self.native_identity.is_some() || self.bundle_sha256.is_some() }
    fn verify_native_tools(&self, tools: &BTreeMap<String, Value>) -> io::Result<()> {
        if self.managed()
            && self.native_tools_sha256.as_deref() != Some(native_tool_fingerprint(tools)?.as_str())
        {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "native tool inventory changed"));
        }
        Ok(())
    }

    fn status(&self, id: &str) -> Value {
        let mut status = json!({
            "id": id,
            "enabled": !self.disabled,
            "transport": match &self.transport {
                Transport::Stdio { .. } => "stdio",
                Transport::Http { uri, .. } => uri.scheme_str().unwrap_or("http"),
            },
            "credentials": self.oauth.is_some()
                || matches!(self.transport, Transport::Http { use_token: true, .. }),
        });
        if let Some(identity) = &self.native_identity {
            status["native_identity"] = json!(identity);
            status["native_version"] = json!(identity.version());
            status["native_tools_sha256"] = json!(self.native_tools_sha256);
        }
        if let Some(hash) = &self.bundle_sha256 {
            status["bundle_sha256"] = json!(hash);
            status["bundle_tools_sha256"] = json!(self.native_tools_sha256);
        }
        if let Some(trust) = &self.remote_trust { status["remote_trust"] = json!(trust); }
        status
    }

    fn parse(raw: &Value) -> Result<Self, String> {
        let fields = raw
            .as_object()
            .ok_or("Expected an upstream configuration object")?;
        let disabled = fields
            .get("enabled")
            .map_or(Some(false), |value| value.as_bool().map(|enabled| !enabled))
            .ok_or("Invalid upstream enabled flag")?;
        let registration_id = fields.get("registration_id")
            .map(|value| value.as_str().filter(|id| valid_registration_id(id))
                .map(str::to_owned).ok_or("Invalid upstream registration identity"))
            .transpose()?;
        let transport = match fields.get("transport").and_then(Value::as_str) {
            Some("stdio")
                if fields.keys().all(|k| {
                    matches!(
                        k.as_str(),
                        "transport" | "command" | "args" | "env" | "enabled" | "runtime_bundle" | "registration_id" | "native_identity" | "native_tools_sha256" | "bundle_sha256" | "bundle_tools_sha256"
                    )
                }) =>
            {
                if fields
                    .get("env")
                    .is_some_and(|env| !env.as_object().is_some_and(serde_json::Map::is_empty))
                {
                    return Err("Stdio upstreams run with an isolated environment".into());
                }
                let command = fields
                    .get("command")
                    .and_then(Value::as_str)
                    .filter(|path| absolute(path))
                    .ok_or("Expected an absolute upstream executable path")?;
                let args = match fields.get("args") {
                    None => Vec::new(),
                    Some(args) => args
                        .as_array()
                        .filter(|args| args.len() <= 24)
                        .ok_or("Invalid upstream argv")?
                        .iter()
                        .map(|arg| {
                            arg.as_str()
                                .filter(|arg| arg.len() <= 512 && !arg.contains('\0'))
                                .map(str::to_owned)
                                .ok_or("Invalid upstream argv")
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                };
                let bundle = fields
                    .get("runtime_bundle")
                    .map_or(Some(false), Value::as_bool)
                    .ok_or("Invalid runtime bundle flag")?;
                Transport::Stdio {
                    command: command.to_owned(),
                    args,
                    bundle,
                }
            }
            Some("http")
                if fields.keys().all(|k| {
                    matches!(
                        k.as_str(),
                        "transport" | "url" | "enabled" | "use_token" | "connect_ip" | "private_ca" | "oauth" | "registration_id" | "remote_trust"
                    )
                }) =>
            {
                let url = fields
                    .get("url")
                    .and_then(Value::as_str)
                    .filter(|url| url.len() <= 600)
                    .ok_or("Expected upstream URL")?;
                let address = fields
                    .get("connect_ip")
                    .map(|raw| raw.as_str().ok_or("Expected numeric connect_ip"))
                    .transpose()?;
                let (uri, route) =
                    http::endpoint(url, address).map_err(|error| error.to_string())?;
                let use_token = fields
                    .get("use_token")
                    .map_or(Some(false), Value::as_bool)
                    .ok_or("Invalid upstream credential flag")?;
                let private_ca = fields
                    .get("private_ca")
                    .map_or(Some(false), Value::as_bool)
                    .ok_or("Invalid private_ca flag")?;
                if uri.scheme_str() != Some("https") && (use_token || private_ca) {
                    return Err("Upstream credentials and private CAs require HTTPS".into());
                }
                Transport::Http {
                    uri,
                    route,
                    use_token,
                    private_ca,
                }
            }
            _ => return Err("Invalid or unsupported upstream transport configuration".into()),
        };
        let remote_trust = fields.get("remote_trust").map(|v| {
            let trust=v.as_str().ok_or("Invalid reviewed remote trust")?;
            let url=fields.get("url").and_then(Value::as_str).ok_or("Missing reviewed URL")?;
            let ip=fields.get("connect_ip").and_then(Value::as_str).ok_or("Missing reviewed IP")?;
            if registration_id.is_none() || fields.get("use_token").is_some_and(|v|v!=&json!(false)) || !remote_policy::valid(url,ip,trust,fields.get("private_ca")==Some(&json!(true)),fields.get("oauth")) {return Err("Invalid reviewed remote policy");}
            Ok(trust.to_owned())
        }).transpose()?;
        let oauth = fields.get("oauth").map(oauth::Config::parse).transpose()?;
        if oauth.is_some() && !matches!(&transport, Transport::Http {uri,use_token:false,..} if uri.scheme_str()==Some("https")) {
            return Err("Outbound OAuth requires HTTPS without a static bearer".into());
        }
        let native_identity = fields.get("native_identity").map(|raw| {
            let identity: native::Identity = serde_json::from_value(raw.clone())
                .map_err(|_| "Invalid native executable identity")?;
            if !identity.validate() { return Err("Invalid native executable identity"); }
            Ok(identity)
        }).transpose()?;
        let bundle_sha256 = fields.get("bundle_sha256").map(|raw| raw.as_str().filter(|h|native::valid_hash(h)).map(str::to_owned).ok_or("Invalid reviewed bundle digest")).transpose()?;
        if fields.contains_key("native_tools_sha256") && bundle_sha256.is_some() || fields.contains_key("bundle_tools_sha256") && bundle_sha256.is_none() || bundle_sha256.is_some() && native_identity.is_some() {return Err("Ambiguous managed provider identity".into());}
        let native_tools_sha256 = fields.get(if bundle_sha256.is_some(){"bundle_tools_sha256"}else{"native_tools_sha256"}).map(|raw| {
            raw.as_str().filter(|hash| native::valid_hash(hash)).map(str::to_owned)
                .ok_or("Invalid native tool inventory fingerprint")
        }).transpose()?;
        if native_identity.is_some() {
            if !matches!(&transport, Transport::Stdio { bundle: false, args, .. } if native::safe_args(args))
                || registration_id.is_none() || (!disabled && native_tools_sha256.is_none()) {
                return Err("Managed native provider requires an isolated binary, registration identity and explicit tool approval before activation".into());
            }
        } else if bundle_sha256.is_some() {
            let safe = match &transport {
                Transport::Stdio{command,args,bundle:true} if command=="/usr/bin/node" => args.split_first().is_some_and(|(path,rest)|Path::new(path).strip_prefix("/upstream/bundle").is_ok_and(safe_relative) && native::safe_args(rest)),
                Transport::Stdio{command,args,bundle:true} if command=="/usr/bin/python3" => args.as_slice().starts_with(&["-I".into(),"-S".into(),"/upstream/bundle/entrypoint.py".into()]) && native::safe_args(&args[3..]),
                _=>false,
            };
            if !safe || registration_id.is_none() || (!disabled && native_tools_sha256.is_none()) {return Err("Reviewed bundle requires exact runtime and tool approval".into());}
        } else if native_tools_sha256.is_some() {
            return Err("Native tool fingerprint requires executable identity".into());
        }
        Ok(Self { transport, disabled, oauth, registration_id, native_identity, bundle_sha256, native_tools_sha256, remote_trust })
    }
}

fn names(
    raw: Option<&Value>,
    max: usize,
    valid: fn(&str) -> bool,
) -> Result<BTreeSet<String>, String> {
    let Some(raw) = raw else {
        return Ok(BTreeSet::new());
    };
    let values = raw
        .as_array()
        .filter(|values| values.len() <= max)
        .ok_or("Invalid upstream grant list")?;
    let mut result = BTreeSet::new();
    for item in values {
        let name = item
            .as_str()
            .filter(|name| valid(name))
            .ok_or("Invalid upstream grant target")?;
        if !result.insert(name.to_owned()) {
            return Err("Duplicate upstream grant".into());
        }
    }
    Ok(result)
}

fn absolute(path: &str) -> bool {
    path.len() <= 1024
        && path.starts_with('/')
        && !path.contains('\0')
        && !path.split('/').any(|part| part == "." || part == "..")
}

pub(crate) fn server_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 24
        && !name.contains("__")
        && !name.ends_with('_')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}
pub(crate) fn tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 37
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn qualified(id: &str, name: &str) -> String {
    format!("{id}__{name}")
}

struct Slot;
impl Slot {
    fn acquire() -> io::Result<Self> {
        ACTIVE
            .try_update(Ordering::AcqRel, Ordering::Relaxed, |n| {
                (n < 6).then_some(n + 1)
            })
            .map(|_| Self)
            .map_err(|_| io::ErrorKind::WouldBlock.into())
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::Release);
    }
}

struct Link<'a> {
    cancellation: Option<&'a Cancellation>,
    connection: Connection,
    deadline: Instant,
    next: u32,
    remaining: usize,
    rea_bundle: bool,
    native: bool,
}

enum Connection {
    Stdio(stdio::Process),
    Http(Box<http::Http>),
}

#[derive(Default)]
struct LinkInputs<'a> {
    principal: Option<OAuthPrincipal<'a>>,
    workspace: Option<&'a workspace::Input>,
    scratch: Option<&'a str>,
    cancellation: Option<&'a Cancellation>,
}

fn with_link<T>(
    config: &Path,
    id: &str,
    server: &Server,
    overall: Instant,
    principal: Option<OAuthPrincipal<'_>>,
    f: impl FnOnce(&mut Link<'_>) -> io::Result<T>,
) -> io::Result<T> {
    with_link_budget(
        config,
        id,
        server,
        overall,
        Duration::from_millis(1700),
        LinkInputs { principal, ..LinkInputs::default() },
        f,
    )
}

fn with_link_budget<T>(
    config: &Path,
    id: &str,
    server: &Server,
    overall: Instant,
    budget: Duration,
    inputs: LinkInputs<'_>,
    f: impl FnOnce(&mut Link<'_>) -> io::Result<T>,
) -> io::Result<T> {
    if let Some(token) = inputs.cancellation {
        token.check()?;
    }
    // Existing HTTP credential admission remains separate. Descriptor-scoped
    // workers may exit on a stale/denied input: never turn that client-specific
    // refusal into a shared provider health failure. No automatic replay.
    let generation = if matches!(server.transport, Transport::Stdio { .. })
        && inputs.workspace.is_none()
        && inputs.scratch.is_none()
    {
        let generation = backoff::Generation::read(config)?;
        backoff::check(generation, id)?;
        Some(generation)
    } else {
        None
    };
    let result = open_link(config, id, server, overall, budget, inputs, f);
    if let Some(generation) = generation {
        backoff::observe(generation, id, &result)?;
    }
    result
}

fn open_link<T>(
    config: &Path,
    id: &str,
    server: &Server,
    overall: Instant,
    budget: Duration,
    inputs: LinkInputs<'_>,
    f: impl FnOnce(&mut Link<'_>) -> io::Result<T>,
) -> io::Result<T> {
    let deadline = overall.min(Instant::now() + budget);
    if Instant::now() >= deadline {
        return Err(io::ErrorKind::TimedOut.into());
    }
    let connection = match &server.transport {
        Transport::Stdio {
            command,
            args,
            bundle,
        } => {
            let root = if *bundle {
                Some(
                    config
                        .parent()
                        .ok_or(io::ErrorKind::InvalidInput)?
                        .join("upstream-bundles")
                        .join(id),
                )
            } else {
                None
            };
            if server.bundle_sha256.is_some() && (inputs.workspace.is_some() || inputs.scratch.is_some()) {return Err(io::ErrorKind::PermissionDenied.into());}
            Connection::Stdio(stdio::Process::start(
                command,
                args,
                root.as_deref(),
                inputs.workspace,
                inputs.scratch,
                server.native_identity.as_ref(),
                server.bundle_sha256.as_deref(),
            )?)
        }
        Transport::Http {
            uri,
            route,
            use_token,
            private_ca,
        } => {
            let token = if server.oauth.is_some() {
                Some(oauth::access(config,id,server,inputs.principal).map_err(io::Error::other)?)
            } else if *use_token {
                Some(credential(config, id, server)?)
            } else {
                None
            };
            let ca = if *private_ca {
                Some(private_input(config, id, server, "ca.pem")?)
            } else {
                None
            };
            Connection::Http(Box::new(http::Http::new(uri.clone(), *route, token, ca)?))
        }
    };
    let rea_bundle = id == "rea" && matches!(server.transport, Transport::Stdio { bundle: true, .. });
    let mut link = Link {
        cancellation: inputs.cancellation,
        connection,
        deadline,
        next: 1,
        remaining: if rea_bundle { MAX_FRAME * 4 } else { MAX_FRAME * 2 },
        rea_bundle,
        native: server.managed(),
    };
    let result = (|| {
        let result = link.request(
            "initialize",
            json!({"protocolVersion":VERSION,"capabilities":{},
            "clientInfo":{"name":"Veyl","version":env!("CARGO_PKG_VERSION")}}),
        ).map_err(backoff::startup)?;
        let version = http::version(&result["protocolVersion"])
            .ok_or_else(|| io::Error::other("Unsupported upstream protocol"))?;
        if let Connection::Http(http) = &mut link.connection {
            http.negotiate(version);
        }
        link.notify().map_err(backoff::startup)?;
        f(&mut link)
    })();
    if let Connection::Http(http) = &mut link.connection {
        http.close(overall.min(Instant::now() + Duration::from_millis(200)));
    }
    result
}

impl Link<'_> {
    fn request(&mut self, method: &str, params: Value) -> io::Result<Value> {
        let id = self.next;
        self.next += 1;
        let message = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
        let response = self.exchange(&message, id).inspect_err(|error| {
            if error.kind() == io::ErrorKind::Interrupted && method == "tools/call" {
                self.notify_cancelled(id);
            }
        })?;
        if response["id"] != id || response["jsonrpc"] != "2.0" || response.get("error").is_some() {
            return Err(io::Error::other("Invalid response or upstream RPC error"));
        }
        response
            .get("result")
            .filter(|value| value.is_object())
            .cloned()
            .ok_or_else(|| io::Error::other("Missing upstream result"))
    }

    fn exchange(&mut self, message: &Value, id: u32) -> io::Result<Value> {
        match &mut self.connection {
            Connection::Stdio(process) => {
                process.send(message, self.deadline, self.cancellation)?;
                loop {
                    // REA's combined artifact/session inventory is ~89 KiB.
                    // Tool results and every other provider retain the 64 KiB cap.
                    let max_frame = if self.rea_bundle && message["method"] == "tools/list" {
                        REA_DISCOVERY_FRAME
                    } else { MAX_FRAME };
                    let response = process.read(self.deadline, &mut self.remaining, max_frame, self.cancellation)?;
                    if response["id"] == id {
                        return Ok(response);
                    }
                    // Uncorrelated upstream errors and notifications cannot satisfy this request.
                    if response["jsonrpc"] != "2.0"
                        || !(response.get("id").is_none() && response["method"].is_string()
                            || response["id"].is_null() && response["error"].is_object())
                    {
                        return Err(io::Error::other("Unexpected upstream message"));
                    }
                }
            }
            Connection::Http(http) => http
                .exchange(message, Some(id), self.deadline, self.cancellation)?
                .ok_or_else(|| io::Error::other("Empty upstream response")),
        }
    }

    fn notify_cancelled(&mut self, id: u32) {
        let message = json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}});
        let deadline = self.deadline.min(Instant::now() + Duration::from_millis(100));
        let _ = self.send_notification(&message, deadline, None);
    }

    fn notify(&mut self) -> io::Result<()> {
        let message = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
        self.send_notification(&message, self.deadline, self.cancellation)
    }

    fn send_notification(
        &mut self,
        message: &Value,
        deadline: Instant,
        cancellation: Option<&Cancellation>,
    ) -> io::Result<()> {
        match &mut self.connection {
            Connection::Stdio(process) => process.send(message, deadline, cancellation),
            Connection::Http(http) => http
                .exchange(message, None, deadline, cancellation)
                .map(|_| ()),
        }
    }

    fn discover(&mut self) -> io::Result<BTreeMap<String, Value>> {
        let mut tools = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut catalog_bytes = 0_usize;
        let mut params = json!({});
        for _ in 0..4 {
            let result = self.request("tools/list", params)?;
            let next_cursor = result.get("nextCursor");
            let entries = result["tools"]
                .as_array()
                .ok_or_else(|| io::Error::other("Invalid upstream tools list"))?;
            for tool in entries {
                let name = tool["name"]
                    .as_str()
                    .filter(|name| tool_name(name))
                    .ok_or_else(|| io::Error::other("Invalid upstream tool name"))?;
                if !seen.insert(name.to_owned()) {
                    return Err(io::Error::other("Duplicate upstream tool name"));
                }
                if Tool::parse(name).is_some()
                    || !tool["inputSchema"].is_object()
                    || tool["inputSchema"]["type"] != "object"
                    || tool["inputSchema"].to_string().len() > 4096
                    || !bounded_schema(&tool["inputSchema"], 32)
                {
                    if self.native { return Err(io::Error::other("Invalid native tool definition")); }
                    continue;
                }
                let tool_limit = if self.rea_bundle { REA_DISCOVERY_TOOLS } else { MAX_TOOLS };
                if tools.len() >= tool_limit {
                    return Err(io::Error::other("Upstream tool limit exceeded"));
                }
                if self.native && tool.get("description").is_some_and(|value| {
                    !value.as_str().is_some_and(|text| text.chars().count() <= 512)
                }) {
                    return Err(io::Error::other("Invalid native tool description"));
                }
                let description = tool["description"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(512)
                    .collect::<String>();
                let entry = json!({"name":name,"description":description,"inputSchema":tool["inputSchema"]});
                // Preserve REA's reviewed discovery allowance, never its
                // result-frame limit. Include separators in the projection.
                catalog_bytes = catalog_bytes.saturating_add(entry.to_string().len()).saturating_add(1);
                let limit = if self.rea_bundle { REA_DISCOVERY_FRAME } else { MAX_FRAME };
                if catalog_bytes > limit {
                    return Err(io::Error::other("Upstream catalog size exceeded"));
                }
                tools.insert(name.to_owned(), entry);
            }
            let Some(cursor) = next_cursor else {
                return Ok(tools);
            };
            let cursor = cursor
                .as_str()
                .filter(|s| s.len() <= 256)
                .ok_or_else(|| io::Error::other("Invalid upstream cursor"))?;
            params = json!({"cursor":cursor});
        }
        Err(io::Error::other("Upstream discovery exceeded page limit"))
    }
}

// Depth is bounded before recursively traversing a provider-supplied schema.
fn bounded_schema(value: &Value, remaining: u8) -> bool {
    match value {
        Value::Object(map) if remaining > 0 => map.iter().all(|(key, value)| {
            if key == "$ref" || key == "$dynamicRef" {
                value.as_str().is_some_and(|reference| reference.starts_with('#'))
            } else {
                bounded_schema(value, remaining - 1)
            }
        }),
        Value::Array(list) if remaining > 0 => list.iter().all(|value| bounded_schema(value, remaining - 1)),
        Value::Object(_) | Value::Array(_) => false,
        _ => true,
    }
}

pub(super) fn remove_server_grants(document: &mut Value, id: &str) {
    if let Some(clients) = document["clients"].as_array_mut() {
        for client in clients {
            if let Some(grants) = client
                .get_mut("allowed_servers")
                .and_then(Value::as_array_mut)
            {
                grants.retain(|grant| grant.as_str() != Some(id));
            }
            if let Some(grants) = client
                .get_mut("allowed_server_tools")
                .and_then(Value::as_object_mut)
            {
                grants.remove(id);
            }
            if let Some(grants) = client
                .get_mut("upstream_workspace_roots")
                .and_then(Value::as_object_mut)
            {
                grants.remove(id);
            }
        }
    }
    if let Some(oauth) = document.get_mut("oauth").and_then(Value::as_object_mut) {
        if let Some(grants) = oauth
            .get_mut("allowed_server_tools")
            .and_then(Value::as_object_mut)
        {
            grants.remove(id);
            if grants.is_empty() {
                oauth.remove("allowed_server_tools");
                oauth.insert("workspace_upstreams".into(), json!(false));
            }
        }
        if let Some(grants) = oauth
            .get_mut("yolo_workspace_roots")
            .and_then(Value::as_object_mut)
        {
            grants.remove(id);
            if grants.is_empty() {
                oauth.remove("yolo_workspace_roots");
            }
        }
    }
}

fn sidecar(config: &Path, id: &str, server: &Server, suffix: &str) -> io::Result<PathBuf> {
    if !server_name(id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let parent = config.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let Some(registration) = &server.registration_id else {
        // Read compatibility only for old operator-authored definitions.
        return Ok(parent.join(format!(".mcp-upstream-{id}.{suffix}")));
    };
    let Transport::Http { uri, route, use_token, private_ca } = &server.transport else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    use sha2::{Digest, Sha256};
    let oauth = server.oauth.as_ref().map(|auth| auth.binding(server))
        .transpose().map_err(io::Error::other)?;
    let mut digest = Sha256::new();
    digest.update(b"VEYL-UPSTREAM-SIDECAR-V1\0");
    digest.update(config.file_name().ok_or(io::ErrorKind::InvalidInput)?.as_encoded_bytes());
    digest.update([0]);
    digest.update(json!([id, registration, uri.to_string(), route.to_string(),
        use_token, private_ca, oauth]).to_string());
    Ok(parent.join(format!(".mcp-upstream-{id}.{:x}.{suffix}", digest.finalize())))
}

fn credential(config: &Path, id: &str, server: &Server) -> io::Result<String> {
    String::from_utf8(private_input(config, id, server, "token")?)
        .map_err(io::Error::other)
        .and_then(valid_token)
}

fn private_input(config: &Path, id: &str, server: &Server, suffix: &str) -> io::Result<Vec<u8>> {
    crate::http::admission::read_config(&sidecar(config, id, server, suffix)?).map_err(io::Error::other)
}

fn valid_token(value: String) -> io::Result<String> {
    let token = value.trim_end_matches(['\r', '\n']);
    if token.is_empty()
        || token.len() > 4096
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))
    {
        return Err(io::Error::other("Invalid upstream bearer credential"));
    }
    Ok(token.to_owned())
}

#[cfg(test)]
mod tests {
    use super::remove_server_grants;
    use serde_json::json;

    #[test]
    fn remove_server_grants_clears_client_and_oauth_references() {
        let mut doc = json!({
            "clients": [{
                "id": "c1",
                "allowed_servers": ["rea", "other"],
                "allowed_server_tools": {"rea": ["analyze"], "other": ["ping"]},
                "upstream_workspace_roots": {"rea": "/tmp/ws"}
            }],
            "oauth": {
                "workspace_upstreams": true,
                "allowed_server_tools": {"rea": ["analyze"]},
                "yolo_workspace_roots": {"rea": {"root": "/tmp/ws"}}
            }
        });
        remove_server_grants(&mut doc, "rea");
        assert_eq!(doc["clients"][0]["allowed_servers"], json!(["other"]));
        assert_eq!(doc["clients"][0]["allowed_server_tools"], json!({"other": ["ping"]}));
        assert_eq!(doc["clients"][0]["upstream_workspace_roots"], json!({}));
        assert!(doc["oauth"].get("allowed_server_tools").is_none());
        assert_eq!(doc["oauth"]["workspace_upstreams"], json!(false));
        assert!(doc["oauth"].get("yolo_workspace_roots").is_none());
    }
}
