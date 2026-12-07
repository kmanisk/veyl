//! Strict, bounded metadata preview, not a general YAML interpreter.
//! Original manifest bytes are never rewritten by discovery.

use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAX_MANIFEST: usize = 65_536;
const MAX_HEADER: usize = 8_192;
const MAX_DESCRIPTION: usize = 1_024;

#[derive(Debug, serde::Serialize)]
pub(crate) struct Metadata {
    pub name: String,
    pub description: String,
    pub version: Option<String>,
    pub license: Option<String>,
    pub compatibility: Option<String>,
    pub metadata: BTreeMap<String, serde_json::Value>,
    pub declares_allowed_tools: bool,
}

fn scalar(input: &str) -> Result<String, &'static str> {
    let value = input.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err("Empty or control-bearing metadata scalar");
    }
    if value.starts_with('"') {
        return serde_json::from_str::<String>(value)
            .map_err(|_| "Unsupported quoted metadata scalar")
            .and_then(|s| {
                if s.is_empty() || s.chars().any(char::is_control) {
                    Err("Invalid quoted metadata scalar")
                } else {
                    Ok(s)
                }
            });
    }
    if value.starts_with('\'') {
        let inner = value
            .strip_prefix('\'')
            .and_then(|v| v.strip_suffix('\''))
            .ok_or("Unclosed quoted metadata scalar")?;
        let mut chars = inner.chars().peekable();
        let mut decoded = String::new();
        while let Some(c) = chars.next() {
            if c == '\'' && chars.next() != Some('\'') {
                return Err("Unsupported quoted metadata scalar");
            }
            decoded.push(c);
        }
        return if decoded.is_empty() {
            Err("Empty quoted metadata scalar")
        } else {
            Ok(decoded)
        };
    }
    if value.starts_with(['&', '*', '!', '{', '[', '>', '|', '#', '?', '-']) || value.contains(" #")
    {
        return Err("Unsupported metadata syntax");
    }
    Ok(value.to_owned())
}

pub(crate) fn parse(document: &str) -> Result<Metadata, &'static str> {
    if document.len() > MAX_MANIFEST || document.contains('\0') {
        return Err("Manifest exceeds size limit or contains NUL");
    }
    let mut lines = document.lines();
    if lines.next() != Some("---") {
        return Err("Missing frontmatter");
    }
    let mut header = Vec::new();
    let mut bytes = 0;
    loop {
        let line = lines.next().ok_or("Unclosed frontmatter")?;
        if line == "---" {
            break;
        }
        bytes += line.len() + 1;
        if bytes > MAX_HEADER || header.len() >= 64 || line.contains('\t') {
            return Err("Frontmatter exceeds limits or contains tabs");
        }
        header.push(line);
    }
    if !lines.any(|line| !line.trim().is_empty()) {
        return Err("Empty instruction body");
    }

    let mut fields = BTreeMap::new();
    let mut metadata = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut i = 0;
    while i < header.len() {
        let line = header[i];
        i += 1;
        if line.is_empty() {
            continue;
        }
        if line.starts_with(' ') {
            return Err("Unexpected nested metadata");
        }
        let (key, value) = line.split_once(':').ok_or("Invalid metadata field")?;
        if !seen.insert(key) {
            return Err("Duplicate metadata field");
        }
        if key == "metadata" && value.trim().is_empty() {
            while i < header.len() && header[i].starts_with("  ") {
                let (k, v) = header[i][2..]
                    .split_once(':')
                    .ok_or("Invalid metadata map")?;
                i += 1;
                if k.is_empty()
                    || k.len() > 64
                    || !k
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                    || metadata.contains_key(k)
                {
                    return Err("Invalid or duplicate metadata map key");
                }
                if metadata.len() >= 16 {
                    return Err("Metadata map exceeds limits");
                }
                let value = if v.trim().is_empty() {
                    let mut items = Vec::new();
                    while i < header.len() && header[i].starts_with("    - ") {
                        let item = scalar(&header[i][6..])?;
                        if item.len() > 256 || items.len() >= 16 {
                            return Err("Metadata list exceeds limits");
                        }
                        items.push(item);
                        i += 1;
                    }
                    if items.is_empty() {
                        return Err("Unsupported nested metadata");
                    }
                    serde_json::json!(items)
                } else {
                    let value = scalar(v)?;
                    if value.len() > 256 {
                        return Err("Metadata map exceeds limits");
                    }
                    serde_json::Value::String(value)
                };
                metadata.insert(k.to_owned(), value);
            }
            continue;
        }
        if !matches!(
            key,
            "name" | "description" | "version" | "license" | "compatibility" | "allowed-tools"
        ) {
            return Err("Unsupported metadata field");
        }
        let value = if key == "description" && matches!(value.trim(), ">" | "|" | ">-" | "|-") {
            // Preview only: preserve the original bytes and deliberately do
            // not claim full YAML folding/chomping semantics.
            let mut parts = Vec::new();
            while i < header.len() && header[i].starts_with("  ") {
                let part = header[i].trim();
                if part.chars().any(char::is_control) {
                    return Err("Control-bearing description");
                }
                parts.push(part);
                i += 1;
            }
            let combined = parts.join(" ");
            if combined.trim().is_empty() {
                return Err("Empty description");
            }
            combined
        } else {
            scalar(value)?
        };
        let limit = match key {
            "name" => 64,
            "version" => 40,
            "description" => MAX_DESCRIPTION,
            _ => 512,
        };
        if value.len() > limit {
            return Err("Metadata field exceeds limit");
        }
        fields.insert(key, value);
    }
    let name = fields.remove("name").ok_or("Missing skill name")?;
    if !crate::skills::valid_name(&name) {
        return Err("Invalid skill name");
    }
    Ok(Metadata {
        name,
        description: fields.remove("description").ok_or("Missing description")?,
        version: fields.remove("version"),
        license: fields.remove("license"),
        compatibility: fields.remove("compatibility"),
        metadata,
        declares_allowed_tools: fields.contains_key("allowed-tools"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_bounded_agent_skill_metadata_without_authority() {
        let text = "---\nname: demo\ndescription: >-\n  Read the reference.\n  Never run scripts automatically.\nlicense: MIT\ncompatibility: Linux\nmetadata:\n  version: '1.2'\nallowed-tools: Bash Read\n---\n# Instructions\n";
        let result = parse(text).unwrap();
        assert_eq!(result.name, "demo");
        assert_eq!(
            result.description,
            "Read the reference. Never run scripts automatically."
        );
        assert_eq!(result.metadata["version"], "1.2");
        assert!(result.declares_allowed_tools);
    }

    #[test]
    fn rejects_ambiguous_yaml_and_missing_fields() {
        for text in [
            "name: x",
            "---\nname: x\ndescription: &anchor bad\n---\nbody",
            "---\nname: x\ndescription: !tag bad\n---\nbody",
            "---\nname: x\ndescription: *alias\n---\nbody",
            "---\nname: x\nname: y\ndescription: yes\n---\nbody",
            "---\nname: x\ndescription: yes\nmetadata:\n  <<: alias\n---\nbody",
            "---\nname: X\ndescription: yes\n---\nbody",
            "---\nname: x\ndescription: yes\n---\n",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn quoted_values_and_crlf() {
        let result = parse(
            "---\r\nname: 'demo'\r\ndescription: \"A: quoted description\"\r\n---\r\nbody\r\n",
        )
        .unwrap();
        assert_eq!(result.description, "A: quoted description");
        assert!(parse("---\nname: demo\ndescription: \"\\u0000\"\n---\nbody").is_err());
    }
}
