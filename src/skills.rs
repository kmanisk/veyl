//! Bounded, non-executable instruction packages under an operator-owned root.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::http::admission::Configuration;
use crate::protected_paths::{is_mandatory_for_skills, validate_path};
use crate::tools::MutationRoot;
use crate::tools::registry::{Tool, tool_text};

const MAX_SKILLS: usize = 128;

pub(crate) struct Skills {
    root: MutationRoot,
    pub(crate) disabled: BTreeSet<String>,
    managed: BTreeMap<String, String>,
}

impl Skills {
    pub(crate) fn load(
        config: &Path,
        document: &Value,
        settings: &Configuration,
    ) -> Result<Option<Self>, String> {
        let Some(path) = document.get("skills_dir") else {
            if document.get("skills_disabled").is_some() || document.get("skills_managed").is_some()
                || settings
                    .clients
                    .iter()
                    .any(|client| !client.skills.is_empty())
            {
                return Err("Skill grants require skills_dir".into());
            }
            return Ok(None);
        };
        let path = PathBuf::from(path.as_str().ok_or("Invalid skills directory")?);
        validate_path(&path)?;
        if is_mandatory_for_skills(config, settings, &path)
            || settings.clients.iter().any(|client| {
                overlaps(&path, &client.root)
                    || client
                        .extra_roots
                        .iter()
                        .any(|root| overlaps(&path, root.path()))
            })
        {
            return Err(
                "Skills directory must be separate from gateway state and workspaces".into(),
            );
        }
        let root = MutationRoot::open_owned(&path)
            .map_err(|_| "Unsafe or unavailable skills directory")?;
        Ok(Some(Self {
            root,
            disabled: parse_names(document.get("skills_disabled"))?,
            managed: crate::extensions::managed_map(document.get("skills_managed"))?,
        }))
    }

    pub(crate) fn path(&self) -> &Path {
        self.root.path()
    }

    pub(crate) fn managed_root(&self) -> &rustix::fd::OwnedFd {
        self.root.directory()
    }

    pub(crate) fn is_managed(&self, name: &str) -> bool {
        self.managed.contains_key(name)
    }

    pub(crate) fn read_resource(&self, name: &str, path: &str) -> Result<String, &'static str> {
        let digest = self.managed.get(name).ok_or("Skill has no managed resources")?;
        crate::extensions::managed_read(self.root.directory(), name, digest, path)
    }

    pub(crate) fn read(&self, name: &str) -> Result<Skill, &'static str> {
        if !valid_name(name) {
            return Err("Invalid skill name");
        }
        if self.is_managed(name) {
            let document = self.read_resource(name, "SKILL.md")?;
            let meta = crate::extensions::metadata::parse(&document)?;
            if meta.name != name { return Err("Managed skill name changed"); }
            return Ok(Skill { document, description: meta.description, version: meta.version });
        }
        let document = self
            .root
            .read(&format!("{name}/SKILL.md"))
            .map_err(|_| "Skill unavailable")?;
        Skill::parse(name, document)
    }

    pub(crate) fn catalog(&self) -> Result<Vec<Value>, String> {
        let mut catalog = Vec::new();
        let mut names: BTreeSet<String> = self.managed.keys().cloned().collect();
        for entry in rustix::fs::Dir::read_from(self.root.directory())
            .map_err(|_| "Skills directory unavailable")?
        {
            let entry = entry.map_err(|_| "Skills directory unavailable")?;
            let Ok(name) = entry.file_name().to_str() else {
                continue;
            };
            if !valid_name(name) {
                continue;
            }
            names.insert(name.to_owned());
            if names.len() > MAX_SKILLS {
                return Err("Skills directory exceeds the discovery limit".into());
            }
        }
        for name in &names {
            let enabled = !self.disabled.contains(name);
            let mut row = match self.read(name) {
                Ok(skill) => json!({
                    "name": name, "enabled": enabled, "description": skill.description,
                    "version": skill.version, "validation_error": null
                }),
                Err(error) => json!({"name": name, "enabled": enabled, "validation_error": error}),
            };
            if let Some(digest) = self.managed.get(name) {
                row["managed"] = json!(true);
                row["sha256"] = json!(digest);
            }
            catalog.push(row);
        }
        catalog.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(catalog)
    }

    pub(crate) fn enabled_names(&self) -> BTreeSet<String> {
        self.catalog()
            .unwrap_or_default()
            .into_iter()
            .filter(|v| v["enabled"] == true && v["validation_error"].is_null())
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect()
    }

    pub(crate) fn present(&self, name: &str) -> std::io::Result<bool> {
        if self.is_managed(name) { return Ok(true); }
        match rustix::fs::statat(
            self.root.directory(),
            name,
            rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
        ) {
            Ok(_) => Ok(true),
            Err(rustix::io::Errno::NOENT) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn sync(&self) -> std::io::Result<()> {
        Ok(rustix::fs::fsync(self.root.directory())?)
    }

    pub(crate) fn upsert(&self, name: &str, document: &str) -> std::io::Result<()> {
        if self.is_managed(name) { return Err(std::io::Error::other("Use extensions lifecycle for managed skills")); }
        if self.present(name)? {
            use mcp_gateway::security::linux_fs::{open_beneath_dir, publish_new};
            use rustix::fs::{self, AtFlags};
            use std::ffi::OsStr;
            let dir = open_beneath_dir(self.root.directory(), Path::new(name))?;
            let _ = fs::unlinkat(&dir, "SKILL.md", AtFlags::empty());
            publish_new(&dir, OsStr::new("SKILL.md"), document.as_bytes())?;
            fs::fsync(&dir)?;
            return Ok(());
        }
        self.import(name, document)
    }

    pub(crate) fn remove(&self, name: &str) -> std::io::Result<()> {
        if self.is_managed(name) { return Err(std::io::Error::other("Use extensions lifecycle for managed skills")); }
        use mcp_gateway::security::linux_fs::open_beneath_dir;
        use rustix::fs::{self, AtFlags};
        if !valid_name(name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Invalid skill name",
            ));
        }
        let dir = open_beneath_dir(self.root.directory(), Path::new(name))?;
        let _ = fs::unlinkat(&dir, "SKILL.md", AtFlags::empty());
        drop(dir);
        fs::unlinkat(self.root.directory(), name, AtFlags::REMOVEDIR)?;
        fs::fsync(self.root.directory())?;
        Ok(())
    }

    pub(crate) fn import(&self, name: &str, document: &str) -> std::io::Result<()> {
        if self.is_managed(name) { return Err(std::io::Error::other("Use extensions lifecycle for managed skills")); }
        use mcp_gateway::security::linux_fs::{open_beneath_dir, publish_new};
        use rustix::fs::{self, AtFlags, Mode, RenameFlags};
        use std::ffi::OsStr;
        self.catalog()
            .map_err(std::io::Error::other)
            .and_then(|entries| {
                if entries.len() == MAX_SKILLS {
                    Err(std::io::Error::other("Skills directory is full"))
                } else {
                    Ok(())
                }
            })?;
        let root = self.root.directory();
        let stage = format!(".import-{}", crate::http::operator::revision()?);
        fs::mkdirat(root, stage.as_str(), Mode::RWXU)?;
        let result = (|| {
            let dir = open_beneath_dir(root, Path::new(&stage))?;
            if let Err(error) = publish_new(&dir, OsStr::new("SKILL.md"), document.as_bytes())
                .and_then(|()| {
                    Ok(fs::renameat_with(
                        root,
                        stage.as_str(),
                        root,
                        name,
                        RenameFlags::NOREPLACE,
                    )?)
                })
            {
                let _ = fs::unlinkat(&dir, "SKILL.md", AtFlags::empty());
                return Err(error);
            }
            Ok(fs::fsync(root)?)
        })();
        if result.is_err() {
            let _ = fs::unlinkat(root, stage.as_str(), AtFlags::REMOVEDIR);
        }
        result
    }

    pub(crate) fn call(
        &self,
        tool: Tool,
        args: Option<&Value>,
        grants: &BTreeSet<String>,
        native: bool,
    ) -> Value {
        let args = match args {
            Some(Value::Object(args)) => Some(args),
            None => None,
            _ => return tool_text(true, "Invalid skill tool arguments"),
        };
        match tool {
            Tool::SkillsList if args.is_none_or(serde_json::Map::is_empty) => {
                if native {
                    return match self.catalog() {
                        Ok(entries) => {
                            let total = entries.len();
                            let disabled = entries.iter().filter(|entry| entry["enabled"] == false).count();
                            let invalid = entries.iter().filter(|entry| entry["enabled"] == true && !entry["validation_error"].is_null()).count();
                            let entries: Vec<_> = entries.into_iter().filter(|entry| {
                                entry["enabled"] == true && entry["validation_error"].is_null()
                            }).collect();
                            let value = json!({"skills":entries,"discovery":{
                                "scope":"operator_catalog","searched_directory":self.path(),
                                "candidate_count":total,"disabled_count":disabled,"invalid_enabled_count":invalid,
                                "note":"Only the configured catalog is searched; home and project skill trees are not automatically imported."
                            }}).to_string();
                            if value.len() > 60_000 {
                                tool_text(true, "Skill metadata exceeds the response limit")
                            } else {
                                tool_text(false, &value)
                            }
                        }
                        Err(error) => tool_text(true, &error),
                    };
                }
                let mut skills = Vec::new();
                let mut bytes = 0;
                for name in grants.difference(&self.disabled) {
                    if let Ok(skill) = self.read(name) {
                        let metadata = json!({
                            "name": name, "description": skill.description, "version": skill.version
                        });
                        bytes += metadata.to_string().len() + 1;
                        if bytes > 60_000 {
                            return tool_text(true, "Skill metadata exceeds the response limit");
                        }
                        skills.push(metadata);
                    }
                }
                let count = skills.len();
                let enabled = grants.difference(&self.disabled).count();
                tool_text(false, &json!({ "skills": skills, "discovery":{
                    "scope":"granted_operator_catalog","granted_count":grants.len(),
                    "disabled_grant_count":grants.len()-enabled,
                    "unavailable_or_invalid_grant_count":enabled-count,
                    "note":"Only explicitly granted catalog packages are searched; project and home skill trees are not automatically imported."
                }}).to_string())
            }
            Tool::SkillsRead => {
                let args = args.filter(|a| a.keys().all(|k| matches!(k.as_str(), "name" | "path")));
                let name = args.and_then(|a| a.get("name")).and_then(Value::as_str);
                let Some(name) = name.filter(|name| {
                    valid_name(name) && (native || grants.contains(*name)) && !self.disabled.contains(*name)
                }) else {
                    return tool_text(true, "Skill unavailable or not granted");
                };
                if let Some(path) = args.and_then(|a| a.get("path")) {
                    return match path.as_str().ok_or("Invalid resource path").and_then(|p| self.read_resource(name,p)) {
                        Ok(text) => tool_text(false, &text),
                        Err(error) => tool_text(true, error),
                    };
                }
                match self.read(name) {
                    Ok(skill) => tool_text(false, &skill.document),
                    Err(error) => tool_text(true, error),
                }
            }
            _ => tool_text(true, "Invalid skill tool arguments"),
        }
    }
}

pub(crate) struct Skill {
    pub(crate) document: String,
    description: String,
    version: Option<String>,
}

impl Skill {
    pub(crate) fn parse(name: &str, document: String) -> Result<Self, &'static str> {
        const INVALID: &str = "Invalid skill metadata";
        let mut lines = document.lines();
        if lines.next() != Some("---") {
            return Err(INVALID);
        }
        let (mut id, mut description, mut version) = (None, None, None);
        let mut closed = false;
        for line in lines.by_ref().take(32) {
            if line == "---" {
                closed = true;
                break;
            }
            let (key, value) = line.split_once(':').ok_or(INVALID)?;
            let value = value.trim();
            if value.is_empty() || value.chars().any(char::is_control) {
                return Err(INVALID);
            }
            match key {
                "name" if id.is_none() => id = Some(value),
                "description" if description.is_none() && value.len() <= 256 => {
                    description = Some(value.to_owned());
                }
                "version" if version.is_none() && value.len() <= 40 => {
                    version = Some(value.to_owned());
                }
                _ => return Err(INVALID),
            }
        }
        if !closed || id != Some(name) || !lines.any(|line| !line.trim().is_empty()) {
            return Err(INVALID);
        }
        Ok(Self {
            document,
            description: description.ok_or(INVALID)?,
            version,
        })
    }
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub(crate) fn parse_names(raw: Option<&Value>) -> Result<BTreeSet<String>, String> {
    let mut names = BTreeSet::new();
    let Some(raw) = raw else { return Ok(names) };
    let values = raw.as_array().ok_or("Expected a skill name array")?;
    if values.len() > MAX_SKILLS {
        return Err("Too many skill names".into());
    }
    for item in values {
        let name = item
            .as_str()
            .filter(|name| valid_name(name))
            .ok_or("Invalid skill name")?;
        if !names.insert(name.to_string()) {
            return Err("Duplicate skill name".into());
        }
    }
    Ok(names)
}

fn overlaps(first: &Path, second: &Path) -> bool {
    first.starts_with(second) || second.starts_with(first)
}
