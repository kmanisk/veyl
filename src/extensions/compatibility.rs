//! Operator-only comparison and reversible managed policy compatibility.
use super::{
    lifecycle::{exists, managed_map, stored_receipt},
    snapshot::{self, Receipt, Snapshot},
};
use crate::http::{
    admission::{parse_clients, parse_document},
    operator::{PolicyFile, verify_approvals},
};
use mcp_gateway::security::{audit::AuditSink, linux_fs::publish_new};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    path::Path,
};

fn verified(root: &rustix::fd::OwnedFd, name: &str, digest: &str) -> Result<Receipt, String> {
    let (dir, r) = stored_receipt(root, digest)?;
    if r.name != name {
        return Err("Skill identity differs".into());
    }
    snapshot::verify(&dir, &r)?;
    Ok(r)
}
pub(super) fn diff(config: &Path, params: &[&str]) -> Result<Value, String> {
    let (name, old, new) =
        match params {
            ["diff", name, old, new] => (*name, *old, Some(verified_snapshot(new)?)),
            ["diff-retained", name, old, _] => (*name, *old, None),
            [
                verb @ ("github-diff" | "git-diff"),
                name,
                old,
                repo,
                commit,
                archive,
                folder,
            ] => {
                let kind = if *verb == "github-diff" {
                    "github"
                } else {
                    "git"
                };
                let spec = super::repository::Spec::new(kind, repo, commit)?;
                (*name, *old, Some(spec.snapshot(archive, folder)?))
            }
            _ => return Err(
                "Expected diff NAME OLD_SHA256 FOLDER or diff-retained NAME OLD_SHA256 NEW_SHA256"
                    .into(),
            ),
        };
    let policy = PolicyFile::lock(config, false)?;
    if policy.pending_client()?.is_some() {
        return Err("Resolve pending policy before comparison".into());
    }
    let settings = parse_clients(config, &policy.bytes()?)?;
    verify_approvals(&settings)?;
    let skills = settings
        .skills
        .as_ref()
        .ok_or("No configured skills directory")?;
    let root = skills.managed_root();
    let a = verified(root, name, old)?;
    let b = match new {
        Some(s) => s.receipt,
        None => verified(root, name, params[3])?,
    };
    if a.name != b.name || a.source != b.source {
        return Err("Cannot compare different skill source identities".into());
    }
    compare(&a, &b)
}
fn verified_snapshot(path: &str) -> Result<Snapshot, String> {
    Snapshot::from_source(Path::new(path))
}
fn compare(a: &Receipt, b: &Receipt) -> Result<Value, String> {
    let old: BTreeMap<_, _> = a.files.iter().map(|f| (&f.path, f)).collect();
    let new: BTreeMap<_, _> = b.files.iter().map(|f| (&f.path, f)).collect();
    let paths: BTreeSet<_> = old.keys().chain(new.keys()).collect();
    let changes:Vec<_>=paths.into_iter().filter_map(|path|{
        let x=old.get(path);let y=new.get(path);
        if x==y{return None}
        Some(json!({"path":path,"change":match(x,y){(None,_)=>"added",(_,None)=>"removed",_=>"modified"},"old":x,"new":y}))
    }).collect();
    Ok(
        json!({"name":a.name,"old_sha256":a.sha256,"new_sha256":b.sha256,"old_provenance":a.provenance,"new_provenance":b.provenance,"changes":changes,"read_only":true,"approved":false,"note":"Review resource hashes and exact bytes before approval; no grants changed."}),
    )
}

fn record_bytes(map: &BTreeMap<String, String>) -> Result<Vec<u8>, String> {
    serde_json::to_vec(map).map_err(|_| "Cannot encode migration record".into())
}
fn verify_map(root: &rustix::fd::OwnedFd, map: &BTreeMap<String, String>) -> Result<(), String> {
    for (name, digest) in map {
        verified(root, name, digest)?;
        if exists(root, name)? {
            return Err("Legacy skill name collision; resolve before migration".into());
        }
    }
    Ok(())
}
pub(super) fn migration(config: &Path, params: &[&str]) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the local unprivileged operator identity".into());
    }
    let (op, expected) = match params {
        ["downgrade-plan"] => ("plan", None),
        ["downgrade", digest] => ("downgrade", Some(*digest)),
        ["restore-policy", digest] => ("restore", Some(*digest)),
        _ => {
            return Err(
                "Expected downgrade-plan, downgrade SHA256 or restore-policy SHA256".into(),
            );
        }
    };
    if expected.is_some_and(|d| !snapshot::valid_digest(d)) {
        return Err("Invalid migration digest".into());
    }
    let policy = PolicyFile::lock(config, op != "plan")?;
    let pending = policy.pending_client()?;
    let marker = format!("managed-skill:{op}:{}", expected.unwrap_or(""));
    if pending.as_deref().is_some_and(|m| m != marker) {
        return Err("Resolve unrelated pending policy".into());
    }
    let bytes = policy.bytes()?;
    let settings = parse_clients(config, &bytes)?;
    verify_approvals(&settings)?;
    let skills = settings
        .skills
        .as_ref()
        .ok_or("No configured skills directory")?;
    let root = skills.managed_root();
    let mut document = parse_document(&bytes)?;
    let current = managed_map(document.get("skills_managed"))?;
    if op == "plan" {
        verify_map(root, &current)?;
        let digest = snapshot::digest(&record_bytes(&current)?);
        return Ok(
            json!({"sha256":digest,"managed":current,"read_only":true,"effect":"Detach managed versions, retain content, disable names and revoke static grants; restore requires explicit approval."}),
        );
    }
    let digest = expected.ok_or("Missing approved migration digest")?;
    let filename = format!(".veyl-downgrade-{digest}.json");
    let record = if exists(root, &filename)? {
        let data = snapshot::read_regular(root, &filename)?;
        if snapshot::digest(&data) != digest {
            return Err("Migration record changed".into());
        }
        let raw: Value = serde_json::from_slice(&data).map_err(|_| "Invalid migration record")?;
        let map = managed_map(Some(&raw))?;
        if record_bytes(&map)? != data {
            return Err("Noncanonical migration record".into());
        }
        map
    } else {
        if op != "downgrade" || pending.is_some() {
            return Err("Approved migration record unavailable".into());
        }
        if snapshot::digest(&record_bytes(&current)?) != digest {
            return Err("Managed policy differs from approved plan".into());
        }
        verify_map(root, &current)?;
        // Bounded record retention; never delete old records automatically.
        let mut count = 0;
        for entry in
            rustix::fs::Dir::read_from(root).map_err(|_| "Cannot inspect migration records")?
        {
            let entry = entry.map_err(|_| "Cannot inspect migration records")?;
            if entry
                .file_name()
                .to_bytes()
                .starts_with(b".veyl-downgrade-")
            {
                count += 1;
                if count >= 16 {
                    return Err("Migration record retention limit".into());
                }
            }
        }
        publish_new(root, OsStr::new(&filename), &record_bytes(&current)?)
            .map_err(|_| "Cannot persist migration record")?;
        current.clone()
    };
    verify_map(root, &record)?;
    if op == "downgrade" && current != record && !(pending.is_some() && current.is_empty()) {
        return Err("Managed policy differs from approved migration".into());
    }
    if op == "restore" && !current.is_empty() && !(pending.is_some() && current == record) {
        return Err("Restore requires an empty managed policy; no silent merge".into());
    }
    if op == "restore" && pending.is_none() && skills.catalog()?.len() + record.len() > 128 {
        return Err("Restored catalog would exceed limit".into());
    }
    let audit = AuditSink::open_with_limits(
        settings
            .audit_log
            .as_deref()
            .ok_or("Migration requires audit logging")?,
        settings.audit_limits,
    )
    .map_err(|_| "Migration requires healthy audit ledger")?;
    if op == "downgrade" {
        document
            .as_object_mut()
            .ok_or("Invalid policy")?
            .remove("skills_managed");
    } else {
        document["skills_managed"] = json!(record);
    }
    let mut disabled = skills.disabled.clone();
    disabled.extend(record.keys().cloned());
    document["skills_disabled"] = json!(disabled);
    for client in document["clients"]
        .as_array_mut()
        .ok_or("Invalid clients")?
    {
        if let Some(names) = client.get_mut("skills").and_then(Value::as_array_mut) {
            names.retain(|v| !v.as_str().is_some_and(|n| record.contains_key(n)));
        }
    }
    let source_digest = snapshot::digest(b"managed-skill-policy-migration");
    policy.commit_edit(&document, &marker, |phase| {
        audit.record_managed_skill_change(
            op,
            "managed-policy",
            (digest, None, &source_digest),
            phase,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        )
    })?;
    Ok(
        json!({"operation":op,"sha256":digest,"retained_versions":record,"enabled":false,"static_grants_revoked":true,"record":filename}),
    )
}
